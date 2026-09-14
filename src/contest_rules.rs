//! Contest-only round adjudication, built above the stable simulator SDK.

use bevy::prelude::{GlobalTransform, Query, Res, ResMut, Resource};

use crate::robomaster::power_rune::prelude::{
    BigRuneScores, MechanismState, PowerRune, PowerRuneMechanism,
};
use crate::robomaster::prelude::Team;
use crate::setup::{AutoAimSceneMode, AutoAimSceneState};
use crate::statistic::ProjectileStatistics;

pub const SHOOTING_RANGE_AMMO_LIMIT: u32 = 50;
pub const ENERGY_COMPLETION_LIMIT: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnergyPhase {
    WaitingForFace,
    Activating,
    Activated,
    BetweenRuns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnergyFinish {
    Completed,
    Failed,
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ContestRound {
    Boot,
    ShootingRange {
        finished: bool,
    },
    Energy {
        team: Option<Team>,
        phase: EnergyPhase,
        completions: u8,
        score: u16,
        finish: Option<EnergyFinish>,
    },
}

/// Private competition state.  It cannot be changed or queried through Scene
/// Control, so scoring remains simulator-authoritative without changing SDK ABI.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ContestReferee {
    scene_generation: u64,
    round: ContestRound,
}

impl Default for ContestReferee {
    fn default() -> Self {
        Self {
            scene_generation: 0,
            round: ContestRound::Boot,
        }
    }
}

impl ContestReferee {
    pub fn allows_fire(&self) -> bool {
        !matches!(
            self.round,
            ContestRound::ShootingRange { finished: true }
                | ContestRound::Energy {
                    finish: Some(_),
                    ..
                }
        )
    }

    pub fn hud_line(&self, stats: &ProjectileStatistics, scene: AutoAimSceneMode) -> String {
        match &self.round {
            ContestRound::ShootingRange { finished }
                if scene == AutoAimSceneMode::ShootingRange =>
            {
                let suffix = if *finished {
                    " | FINISHED: ammo exhausted"
                } else {
                    ""
                };
                format!(
                    " | contest-range shots={}/{} hits={} score={:.1}/100{suffix}",
                    stats.launch_count,
                    SHOOTING_RANGE_AMMO_LIMIT,
                    stats.accurate_count,
                    shooting_range_score(stats)
                )
            }
            ContestRound::Energy {
                team,
                completions,
                score,
                finish,
                ..
            } if scene == AutoAimSceneMode::Energy => {
                let status = match finish {
                    Some(EnergyFinish::Completed) => "FINISHED: completed",
                    Some(EnergyFinish::Failed) => "FINISHED: failed",
                    Some(EnergyFinish::TimedOut) => "FINISHED: timeout",
                    None => "active",
                };
                format!(
                    " | contest-energy team={} completed={}/{ENERGY_COMPLETION_LIMIT} score={score} status={status}",
                    team.map_or("pending", team_label),
                    completions
                )
            }
            _ => String::new(),
        }
    }
}

pub fn shooting_range_score(stats: &ProjectileStatistics) -> f32 {
    100.0 * stats.accurate_count.min(SHOOTING_RANGE_AMMO_LIMIT) as f32
        / SHOOTING_RANGE_AMMO_LIMIT as f32
}

/// All firing paths call the same projectile system, so this gates keyboard,
/// UDP and Talos commands uniformly.
pub fn contest_allows_projectile_launch(
    scene: &AutoAimSceneState,
    referee: &ContestReferee,
    stats: &ProjectileStatistics,
) -> bool {
    !crate::distribution::is_contest_release()
        || (referee.allows_fire()
            && (scene.current != AutoAimSceneMode::ShootingRange
                || stats.launch_count < SHOOTING_RANGE_AMMO_LIMIT))
}

pub fn adjudicate_contest_round(
    scene: Res<AutoAimSceneState>,
    stats: Res<ProjectileStatistics>,
    scores: Res<BigRuneScores>,
    mut referee: ResMut<ContestReferee>,
    mut runes: Query<(&PowerRune, &mut PowerRuneMechanism, &GlobalTransform)>,
) {
    if !crate::distribution::is_contest_release() {
        return;
    }
    if referee.scene_generation != scene.generation() {
        referee.scene_generation = scene.generation();
        referee.round = match scene.current {
            AutoAimSceneMode::ShootingRange => ContestRound::ShootingRange { finished: false },
            AutoAimSceneMode::Energy => ContestRound::Energy {
                team: None,
                phase: EnergyPhase::WaitingForFace,
                completions: 0,
                score: 0,
                finish: None,
            },
            AutoAimSceneMode::Armor | AutoAimSceneMode::Outpost => ContestRound::Boot,
        };
    }
    if let ContestRound::ShootingRange { finished } = &mut referee.round {
        *finished = stats.launch_count >= SHOOTING_RANGE_AMMO_LIMIT;
        return;
    }
    let ContestRound::Energy {
        team,
        phase,
        completions,
        score,
        finish,
    } = &mut referee.round
    else {
        return;
    };
    if finish.is_some() {
        return;
    }

    // The two asset faces represent opposite sides.  The active participant
    // owns the face nearest to the competition spawn; the hidden reverse face
    // must not decide their timeout or score.
    if team.is_none() {
        *team = runes
            .iter()
            .min_by(|left, right| {
                left.2
                    .translation()
                    .length_squared()
                    .total_cmp(&right.2.translation().length_squared())
            })
            .map(|(rune, _, _)| rune.team());
    }
    let Some(team) = *team else {
        return;
    };
    let Some((_, mechanism, _)) = runes.iter_mut().find(|(rune, _, _)| rune.team() == team) else {
        return;
    };
    match (*phase, mechanism.state()) {
        (EnergyPhase::WaitingForFace | EnergyPhase::BetweenRuns, MechanismState::Activating(_)) => {
            *phase = EnergyPhase::Activating
        }
        (EnergyPhase::Activating, MechanismState::Activated { .. }) => {
            *completions = completions.saturating_add(1);
            *score = score.saturating_add(scores.for_team(team).total_points());
            if *completions >= ENERGY_COMPLETION_LIMIT {
                *finish = Some(EnergyFinish::Completed);
            } else {
                *phase = EnergyPhase::Activated;
            }
        }
        (EnergyPhase::Activating, MechanismState::Failed { .. }) => {
            *finish = Some(EnergyFinish::Failed)
        }
        // A live run returning straight to inactive is its global timeout.
        (EnergyPhase::Activating, MechanismState::Inactive { .. }) => {
            *finish = Some(EnergyFinish::TimedOut)
        }
        (EnergyPhase::Activated, MechanismState::Inactive { .. }) => {
            *phase = EnergyPhase::BetweenRuns
        }
        _ => {}
    }
    if finish.is_some() {
        for (_, mut mechanism, _) in &mut runes {
            let mode = mechanism.state().mode();
            *mechanism.state_mut() = MechanismState::Failed {
                mode,
                remaining: f32::MAX,
            };
        }
    }
}

fn team_label(team: Team) -> &'static str {
    match team {
        Team::Red => "red",
        Team::Blue => "blue",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_score_is_normalized_to_fixed_ammunition_budget() {
        let stats = ProjectileStatistics {
            launch_count: 50,
            accurate_count: 37,
        };
        assert_eq!(shooting_range_score(&stats), 74.0);
    }
    #[test]
    fn range_score_cannot_exceed_one_hundred() {
        let stats = ProjectileStatistics {
            launch_count: 99,
            accurate_count: 99,
        };
        assert_eq!(shooting_range_score(&stats), 100.0);
    }
}
