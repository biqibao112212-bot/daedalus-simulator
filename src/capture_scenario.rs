//! Learning-only, explicit 3D capture fixture. No inference or mechanical-controller semantics.
use crate::components::MainCamera;
use crate::setup::{AutoAimSceneMode, AutoAimSceneState};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CaptureScenario {
    pub seed: u64,
    pub target: u8,
    /// World FLU: x forward, y left, z up, in metres.
    pub camera_position_world_m: [f32; 3],
    pub camera_look_at_world_m: [f32; 3],
    pub camera_roll_deg: f32,
    pub target_position_world_m: [f32; 3],
    /// Intrinsic roll/pitch/yaw in the world FLU convention, composed yaw*pitch*roll.
    pub target_rpy_deg: [f32; 3],
    pub ambient_brightness: f32,
    pub ambient_rgb: [f32; 3],
    pub directional_illuminance_lux: f32,
    /// Direction in which light rays travel, world FLU; normalized internally.
    pub light_direction_world: [f32; 3],
    pub directional_rgb: [f32; 3],
    pub shadows: bool,
    /// Explicit offline v2 export; unlisted plates remain unknown, never negative.
    #[serde(default)]
    pub allow_partial_corner_labels: bool,
}

pub fn ros_to_bevy(p: [f32; 3]) -> Vec3 {
    Vec3::new(-p[1], p[2], -p[0])
}

impl CaptureScenario {
    pub fn validate(&self) -> Result<(), String> {
        let finite = |v: &[f32]| v.iter().all(|x| x.is_finite());
        for v in [
            &self.camera_position_world_m,
            &self.camera_look_at_world_m,
            &self.target_position_world_m,
            &self.target_rpy_deg,
            &self.light_direction_world,
            &self.ambient_rgb,
            &self.directional_rgb,
        ] {
            if !finite(v) {
                return Err("all scenario vectors must be finite".into());
            }
        }
        if self.target != 3 {
            return Err("capture scenario currently supports target3 only".into());
        }
        for p in [self.camera_position_world_m, self.target_position_world_m] {
            if p[0].abs() > 30. || p[1].abs() > 30. || !(0.0..=3.0).contains(&p[2]) {
                return Err("world positions require |x,y|<=30m and 0<=z<=3m".into());
            }
        }
        if self.camera_position_world_m[2] < 0.05
            || !self.camera_roll_deg.is_finite()
            || self.camera_roll_deg.abs() > 180.
            || self.target_rpy_deg.iter().any(|x| x.abs() > 180.)
        {
            return Err(
                "camera height must be>=0.05m; angles must be finite in[-180,180]deg".into(),
            );
        }
        let light_norm = ros_to_bevy(self.light_direction_world).length_squared();
        let view_norm = ros_to_bevy(self.camera_look_at_world_m)
            .distance_squared(ros_to_bevy(self.camera_position_world_m));
        if !light_norm.is_finite()
            || !view_norm.is_finite()
            || light_norm < 1e-8
            || view_norm < 0.0025
        {
            return Err(
                "light direction must be nonzero and camera look-at distance must be>=0.05m".into(),
            );
        }
        if !self.ambient_brightness.is_finite()
            || !(0.0..=5000.).contains(&self.ambient_brightness)
            || !self.directional_illuminance_lux.is_finite()
            || !(0.0..=200000.).contains(&self.directional_illuminance_lux)
            || self
                .ambient_rgb
                .iter()
                .chain(self.directional_rgb.iter())
                .any(|x| !(0.0..=1.0).contains(x))
        {
            return Err(
                "invalid light intensity or RGB; ambient[0,5000],lux[0,200000],RGB[0,1]".into(),
            );
        }
        Ok(())
    }
    pub fn target_transform(&self) -> Transform {
        let [roll, pitch, yaw] = self.target_rpy_deg.map(f32::to_radians);
        Transform::from_translation(ros_to_bevy(self.target_position_world_m)).with_rotation(
            Quat::from_rotation_y(yaw)
                * Quat::from_rotation_x(-pitch)
                * Quat::from_rotation_z(-roll),
        )
    }
    pub fn camera_transform(&self) -> Transform {
        let eye = ros_to_bevy(self.camera_position_world_m);
        let direction = ros_to_bevy(self.camera_look_at_world_m) - eye;
        let mut t = Transform::from_translation(eye).looking_to(direction, stable_up(direction));
        t.rotation *= Quat::from_rotation_z(-self.camera_roll_deg.to_radians());
        t
    }
}
fn stable_up(direction: Vec3) -> Vec3 {
    if direction.normalize().dot(Vec3::Y).abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    }
}

#[derive(Resource, Default, Debug)]
pub struct CaptureScenarioState {
    pub config: Option<CaptureScenario>,
    pub revision: u64,
    pub camera_applied_revision: u64,
    pub target_applied_revision: u64,
}
impl CaptureScenarioState {
    pub fn set(&mut self, config: CaptureScenario) {
        self.revision += 1;
        self.config = Some(config);
    }
    pub fn clear(&mut self) {
        self.revision += 1;
        self.config = None;
    }
    pub fn applied(&self) -> bool {
        self.camera_applied_revision == self.revision
            && self.target_applied_revision == self.revision
    }
    pub fn describe(&self) -> serde_json::Value {
        serde_json::json!({"revision":self.revision,"applied":self.applied(),"enabled":self.config.is_some(),
            "camera_mode":if self.config.is_some() {"detached_capture_fixture"} else {"mechanical_follow_camera"},"mechanical_gimbal_camera_chain_valid":self.config.is_none(),
            "physical_exposure_integration":false,"physical_motion_blur":false,"config":self.config})
    }
}

#[derive(Default)]
pub struct LightingBaseline {
    ambient: Option<GlobalAmbientLight>,
    lights: HashMap<Entity, (DirectionalLight, Transform)>,
    unlit: HashMap<AssetId<StandardMaterial>, bool>,
    generation: Option<u64>,
    revision: u64,
}

/// Runs after normal camera controls and before copying CaptureSource to the GPU capture camera.
#[allow(clippy::type_complexity)]
pub fn apply_capture_scenario(
    scene: Res<AutoAimSceneState>,
    mut state: ResMut<CaptureScenarioState>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut cameras: Query<&mut Transform, (With<MainCamera>, Without<DirectionalLight>)>,
    mut lights: Query<(Entity, &mut DirectionalLight, &mut Transform), Without<MainCamera>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut baseline: Local<LightingBaseline>,
) {
    if baseline.generation != Some(scene.generation()) {
        for (id, unlit) in baseline.unlit.drain() {
            if let Some(mut m) = materials.get_mut(id) {
                m.unlit = unlit;
            }
        }
        *baseline = LightingBaseline {
            generation: Some(scene.generation()),
            ..default()
        };
    }
    if scene.current != AutoAimSceneMode::ShootingRange {
        return;
    }
    if let Some(cfg) = state.config.as_ref() {
        let Ok(mut camera) = cameras.single_mut() else {
            return;
        };
        *camera = cfg.camera_transform();
        if baseline.ambient.is_none() {
            baseline.ambient = Some((*ambient).clone());
        }
        ambient.color = Color::srgb(cfg.ambient_rgb[0], cfg.ambient_rgb[1], cfg.ambient_rgb[2]);
        ambient.brightness = cfg.ambient_brightness;
        for (entity, mut light, mut transform) in &mut lights {
            baseline
                .lights
                .entry(entity)
                .or_insert_with(|| (light.clone(), *transform));
            light.color = Color::srgb(
                cfg.directional_rgb[0],
                cfg.directional_rgb[1],
                cfg.directional_rgb[2],
            );
            light.illuminance = cfg.directional_illuminance_lux;
            light.shadow_maps_enabled = cfg.shadows;
            light.contact_shadows_enabled = cfg.shadows;
            let dir = ros_to_bevy(cfg.light_direction_world);
            transform.rotation = Transform::default()
                .looking_to(dir, stable_up(dir))
                .rotation;
        }
        if baseline.revision != state.revision {
            for (id, material) in materials.iter_mut() {
                baseline.unlit.entry(id).or_insert(material.unlit);
                material.unlit = false;
            }
            baseline.revision = state.revision;
        }
    } else if let Some(original) = baseline.ambient.take() {
        *ambient = original;
        for (entity, mut light, mut transform) in &mut lights {
            if let Some((old_light, old_transform)) = baseline.lights.remove(&entity) {
                *light = old_light;
                *transform = old_transform;
            }
        }
        for (id, unlit) in baseline.unlit.drain() {
            if let Some(mut material) = materials.get_mut(id) {
                material.unlit = unlit;
            }
        }
        baseline.revision = state.revision;
    }
    state.camera_applied_revision = state.revision;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> CaptureScenario {
        CaptureScenario {
            seed: 1,
            target: 3,
            camera_position_world_m: [5.2, 5.8, 0.35],
            camera_look_at_world_m: [0.2, 5.8, 0.3],
            camera_roll_deg: 0.,
            target_position_world_m: [0.2, 5.8, 0.23],
            target_rpy_deg: [0.; 3],
            ambient_brightness: 220.,
            ambient_rgb: [0.92, 0.95, 1.],
            directional_illuminance_lux: 10000.,
            light_direction_world: [1., 0., -1.],
            directional_rgb: [0.9, 0.95, 1.],
            shadows: false,
            allow_partial_corner_labels: false,
        }
    }
    #[test]
    fn positions_and_rotation_use_world_flu_axes() {
        assert_eq!(ros_to_bevy([1., 2., 3.]), Vec3::new(-2., 3., -1.));
        let mut f = fixture();
        f.target_rpy_deg = [0., 0., 90.];
        let t = f.target_transform();
        assert!(
            t.rotation
                .mul_vec3(ros_to_bevy([1., 0., 0.]))
                .distance(ros_to_bevy([0., 1., 0.]))
                < 1e-5
        );
        let c = f.camera_transform();
        assert!(
            c.forward()
                .dot((ros_to_bevy(f.camera_look_at_world_m) - c.translation).normalize())
                > 0.9999
        );
    }
    #[test]
    fn validation_rejects_unusable_or_nonfinite_geometry() {
        let mut f = fixture();
        assert!(f.validate().is_ok());
        f.camera_look_at_world_m = f.camera_position_world_m;
        assert!(f.validate().is_err());
        f = fixture();
        f.light_direction_world = [0.; 3];
        assert!(f.validate().is_err());
        f = fixture();
        f.target_rpy_deg[0] = f32::NAN;
        assert!(f.validate().is_err());
        f = fixture();
        f.light_direction_world = [f32::MAX; 3];
        assert!(f.validate().is_err());
        f = fixture();
        f.camera_look_at_world_m = [f32::MAX; 3];
        assert!(f.validate().is_err());
    }
    #[test]
    fn scenario_is_atomic_and_revision_requires_both_appliers() {
        let mut s = CaptureScenarioState::default();
        s.set(fixture());
        assert!(!s.applied());
        s.camera_applied_revision = s.revision;
        assert!(!s.applied());
        s.target_applied_revision = s.revision;
        assert!(s.applied());
        s.clear();
        assert!(!s.applied());
        assert!(s.config.is_none());
        assert_eq!(s.describe()["camera_mode"], "mechanical_follow_camera");
    }
    #[test]
    fn vertical_camera_view_has_finite_rotation() {
        let mut f = fixture();
        f.camera_look_at_world_m = [5.2, 5.8, 2.];
        assert!(f.camera_transform().rotation.is_finite());
    }
    #[test]
    fn real_height_and_light_changes_restore_without_accumulation() {
        use crate::components::MainCamera;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AutoAimSceneState::new(AutoAimSceneMode::ShootingRange))
            .insert_resource(CaptureScenarioState::default())
            .insert_resource(GlobalAmbientLight::default())
            .insert_resource(Assets::<StandardMaterial>::default())
            .add_systems(Update, apply_capture_scenario);
        let original = app.world().resource::<GlobalAmbientLight>().brightness;
        let camera = app
            .world_mut()
            .spawn((
                MainCamera {
                    follow_offset: Vec3::ZERO,
                },
                Transform::default(),
            ))
            .id();
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                unlit: true,
                ..default()
            });
        let mut cfg = fixture();
        cfg.camera_position_world_m[2] = 1.2;
        cfg.ambient_brightness = 35.;
        app.world_mut()
            .resource_mut::<CaptureScenarioState>()
            .set(cfg.clone());
        app.update();
        assert!((app.world().get::<Transform>(camera).unwrap().translation.y - 1.2).abs() < 1e-6);
        assert_eq!(app.world().resource::<GlobalAmbientLight>().brightness, 35.);
        assert!(
            !app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&material)
                .unwrap()
                .unlit
        );
        app.world_mut()
            .resource_mut::<CaptureScenarioState>()
            .clear();
        app.update();
        assert_eq!(
            app.world().resource::<GlobalAmbientLight>().brightness,
            original
        );
        assert!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&material)
                .unwrap()
                .unlit
        );
    }
    #[test]
    fn unknown_configuration_fields_are_rejected() {
        let mut v = serde_json::to_value(fixture()).unwrap();
        v["hidden_target_truth"] = serde_json::json!(1);
        assert!(serde_json::from_value::<CaptureScenario>(v).is_err());
    }
}
