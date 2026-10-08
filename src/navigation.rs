//! Public navigation control; scene initialization is separate from continuous drive.
use crate::components::{Controlled, Infantry, InfantryChassis, InfantryGimbal};
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const MAX_SPEED: f32 = 4.0;
pub const MAX_ACCEL: f32 = 8.0;
pub const MAX_YAW_RATE: f32 = 3.0;

#[derive(Resource, Default)]
pub struct NavigationControl {
    pub owned: bool,
    velocity: Vec2,
    yaw_rate: f32,
    deadline: Option<Instant>,
    last_command: u64,
    pub episode: u64,
    pub sampling_view: Option<Transform>,
}
impl NavigationControl {
    pub fn stop(&mut self) {
        self.velocity = Vec2::ZERO;
        self.yaw_rate = 0.0;
        self.deadline = None;
    }
}

fn number(args: &Value, name: &str) -> Result<f32, String> {
    let value = args[name]
        .as_f64()
        .ok_or_else(|| format!("{name} must be a finite number"))?;
    if !value.is_finite() || value.abs() > f32::MAX as f64 {
        return Err(format!("invalid {name}"));
    }
    Ok(value as f32)
}
fn drive_values(args: &Value) -> Result<(Vec2, f32, Duration), String> {
    let v = Vec2::new(number(args, "right_mps")?, number(args, "forward_mps")?);
    let yaw = number(args, "yaw_rate_rad_s")?;
    let ttl = args["ttl_ms"]
        .as_u64()
        .filter(|x| (1..=500).contains(x))
        .ok_or("ttl_ms must be 1..500")?;
    if v.length() > MAX_SPEED || yaw.abs() > MAX_YAW_RATE {
        return Err("command exceeds navigation motion limits".into());
    }
    Ok((v, yaw, Duration::from_millis(ttl)))
}

#[derive(SystemParam)]
pub struct NavigationApi<'w, 's> {
    control: ResMut<'w, NavigationControl>,
    bodies: Query<
        'w,
        's,
        (
            &'static mut Transform,
            &'static mut Position,
            &'static mut Rotation,
            &'static mut LinearVelocity,
            &'static mut AngularVelocity,
        ),
        (With<Infantry>, With<Controlled>),
    >,
    chassis: Query<
        'w,
        's,
        (&'static mut Transform, &'static mut InfantryChassis),
        (
            With<Controlled>,
            With<InfantryChassis>,
            Without<Infantry>,
            Without<InfantryGimbal>,
        ),
    >,
    gimbal: Query<
        'w,
        's,
        (&'static mut Transform, &'static mut InfantryGimbal),
        (
            With<Controlled>,
            Without<Infantry>,
            Without<InfantryChassis>,
        ),
    >,
}
impl NavigationApi<'_, '_> {
    pub fn cancel_motion(&mut self) {
        self.control.stop();
        self.control.sampling_view = None;
    }
    pub fn reset_session(&mut self) {
        self.cancel_motion();
        self.control.last_command = 0;
    }
    pub fn request(&mut self, op: &str, args: &Value, id: u64) -> Result<Value, String> {
        if !cfg!(feature = "navigation-release") {
            return Err("navigation-release required".into());
        }
        if op == "get_vehicle_geometry" {
            return Ok(geometry());
        }
        if id <= self.control.last_command {
            return Err("navigation command_id must increase; replay rejected".into());
        }
        if self.bodies.single().is_err() || self.chassis.single().is_err() {
            return Err("controlled vehicle is not ready".into());
        }
        match op {
            "set_navigation_gimbal" => {
                let yaw = number(args, "yaw_rad")?;
                let pitch = number(args, "pitch_rad")?;
                if yaw.abs() > std::f32::consts::TAU || pitch.abs() > std::f32::consts::PI {
                    return Err("gimbal angles outside finite calibration range".into());
                }
                let (_, chassis) = self.chassis.single().map_err(|e| e.to_string())?;
                let root_yaw = yaw + chassis.yaw;
                let (mut transform, mut gimbal) =
                    self.gimbal.single_mut().map_err(|e| e.to_string())?;
                gimbal.local_yaw = root_yaw;
                gimbal.pitch = pitch;
                transform.rotation = Quat::from_euler(EulerRot::YXZ, root_yaw, pitch, 0.0);
            }
            "set_chassis_velocity" => {
                if self.control.sampling_view.is_some() {
                    return Err("leave sampling view before driving".into());
                }
                let (v, yaw, ttl) = drive_values(args)?;
                self.control.velocity = v;
                self.control.yaw_rate = yaw;
                self.control.deadline = Some(Instant::now() + ttl);
                self.control.owned = true;
            }
            "set_sampling_view" => {
                let p = Vec3::new(
                    number(args, "x_m")?,
                    number(args, "y_m")?,
                    number(args, "z_m")?,
                );
                let target = Vec3::new(
                    number(args, "look_x_m")?,
                    number(args, "look_y_m")?,
                    number(args, "look_z_m")?,
                );
                if p.x.abs() > 16.0
                    || p.z.abs() > 10.0
                    || !(0.3..=20.0).contains(&p.y)
                    || target.abs().max_element() > 100.0
                    || (p - target).length() < 0.01
                {
                    return Err("invalid sampling viewpoint".into());
                }
                self.control.stop();
                self.control.owned = true;
                self.control.sampling_view = Some(Transform::from_translation(p).looking_at(
                    target,
                    if (target - p).normalize().dot(Vec3::Y).abs() > 0.999 {
                        Vec3::Z
                    } else {
                        Vec3::Y
                    },
                ));
            }
            "leave_sampling_view" => {
                self.control.sampling_view = None;
                self.control.stop();
            }
            "stop_chassis" => {
                self.control.stop();
                self.control.owned = true;
            }
            "initialize_navigation_episode" => {
                let p = Vec3::new(
                    number(args, "x_m")?,
                    number(args, "y_m")?,
                    number(args, "z_m")?,
                );
                let yaw = number(args, "yaw_rad")?;
                if p.x.abs() > 14.0 || p.z.abs() > 8.0 || !(0.3..=3.0).contains(&p.y) {
                    return Err("initial root position outside arena bounds (y 0.3..3 m)".into());
                }
                let (mut t, mut position, mut rotation, mut linear, mut angular) =
                    self.bodies.single_mut().map_err(|e| e.to_string())?;
                t.translation = p;
                t.rotation = Quat::IDENTITY;
                position.0 = p;
                rotation.0 = Quat::IDENTITY;
                linear.0 = Vec3::ZERO;
                angular.0 = Vec3::ZERO;
                let (mut ct, mut c) = self.chassis.single_mut().map_err(|e| e.to_string())?;
                c.yaw = yaw;
                c.yaw_velocity = 0.0;
                ct.rotation = Quat::from_rotation_y(yaw);
                self.control.stop();
                self.control.owned = true;
                if let Ok((mut transform, mut g)) = self.gimbal.single_mut() {
                    g.local_yaw = yaw;
                    g.pitch = if crate::navigation_vehicle::enabled() {
                        0.0
                    } else {
                        -25.0_f32.to_radians()
                    };
                    transform.rotation = Quat::from_euler(EulerRot::YXZ, g.local_yaw, g.pitch, 0.0);
                }
                self.control.episode += 1;
                self.control.sampling_view = None;
            }
            _ => return Err("unknown navigation operation".into()),
        }
        self.control.last_command = id;
        Ok(
            json!({"accepted_command_id":id,"episode":self.control.episode,"control":"dynamic_body_velocity_servo","timeout_action":"brake_to_zero"}),
        )
    }
}

pub fn geometry() -> Value {
    if crate::navigation_vehicle::enabled() {
        return crate::navigation_vehicle::geometry();
    }
    json!({"schema":"daedalus.vehicle-geometry/1","vehicle":"controlled-infantry",
        "units":"m","world_axes":"right-handed +Y up","body_axes":"+X right,+Y up,-Z forward",
        "motion_model":"holonomic_dynamic_rigid_body","body_collider":{"shape":"cylinder","radius_m":0.2593615,"height_m":0.231298,"center_m":[0.0,-0.115649,0.0],"margin_m":0.005},
        "additional_colliders":"armor mesh colliders; see vehicle.glb and map geometry export",
        "render_rest_aabb_m":[[-0.25930044,-0.21005949,-0.25451398],[0.25918052,0.68690114,0.23940615]],
        "render_rest_dimensions_xyz_m":[0.51848096,0.89696063,0.49392013],
        "render_aabb_scope":"asset rest pose, includes all mesh variants; gimbal motion changes bounds; not the physics envelope",
        "minimum_body_clearance_m":0.0,
        "max_speed_mps":MAX_SPEED,"max_acceleration_mps2":MAX_ACCEL,"max_yaw_rate_rad_s":MAX_YAW_RATE,
        "minimum_turning_radius_m":0.0,"max_step_height_m":null,"max_slope_deg":null,
        "terrain_limit_status":"not certified; physics contacts decide, no automatic step climbing",
        "command_ttl_ms":[1,500],"stop":"horizontal braking limited to 8 m/s2; gravity and contacts remain active"})
}

pub fn drive(
    time: Res<Time>,
    mut control: ResMut<NavigationControl>,
    mut bodies: Query<(Forces, &Mass, &Rotation), (With<Infantry>, With<Controlled>)>,
    mut chassis: Query<
        (&mut Transform, &mut InfantryChassis),
        (With<Controlled>, Without<Infantry>),
    >,
) {
    if !control.owned {
        return;
    }
    if control
        .deadline
        .is_some_and(|deadline| Instant::now() >= deadline)
    {
        control.stop();
    }
    let Ok((mut forces, mass, rotation)) = bodies.single_mut() else {
        return;
    };
    let Ok((mut transform, mut c)) = chassis.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    c.yaw_velocity = control.yaw_rate;
    c.yaw += c.yaw_velocity * dt;
    transform.rotation = Quat::from_rotation_y(c.yaw);
    let desired =
        rotation.0 * transform.rotation * Vec3::new(control.velocity.x, 0.0, -control.velocity.y);
    let current = forces.linear_velocity().with_y(0.0);
    let delta = (desired - current).clamp_length_max(MAX_ACCEL * dt);
    forces.apply_linear_impulse(delta * mass.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_reject_unsafe_or_incomplete_commands() {
        assert!(
            drive_values(&json!({"right_mps":3,"forward_mps":3,"yaw_rate_rad_s":0,"ttl_ms":200}))
                .is_err()
        );
        assert!(
            drive_values(&json!({"right_mps":0,"forward_mps":1,"yaw_rate_rad_s":0,"ttl_ms":501}))
                .is_err()
        );
        assert!(
            drive_values(&json!({"right_mps":0,"forward_mps":1,"yaw_rate_rad_s":0,"ttl_ms":200}))
                .is_ok()
        );
    }
}

pub fn sampling_camera(
    control: Res<NavigationControl>,
    mut cameras: Query<&mut Transform, With<crate::capture::CaptureSource>>,
) {
    if let Some(view) = control.sampling_view {
        for mut transform in &mut cameras {
            *transform = view;
        }
    }
}
