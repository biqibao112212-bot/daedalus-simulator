//! Public measurement-only navigation sensors. Truth stays inside the producer.
use crate::capture::ExposureWallTimestamp;
use crate::components::{Controlled, Infantry, InfantryChassis};
use crate::navigation::NavigationControl;
use crate::setup::ArenaBoundary;
use avian3d::prelude::*;
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::VecDeque;

const DEFAULT_RAYS_PER_TICK: usize = 20;
const MAX_RAYS_PER_TICK: usize = 400;
const TICKS_PER_SCAN: usize = 25;
const MAX_IMU: usize = 512;
const SCAN_CHUNK_POINTS: usize = 512;
const SCAN_HISTORY: usize = 8;
pub const SENSOR_Y: f32 = crate::navigation_vehicle::BOTTOM_Y + 0.08;

#[derive(Clone, Serialize)]
pub struct ImuSample {
    seq: u64,
    timestamp_ns: u64,
    simulation_time_s: f64,
    dt_s: f32,
    gyro_rad_s: [f32; 3],
    specific_force_m_s2: [f32; 3],
}

#[derive(Clone, Default, Serialize)]
pub struct Scan {
    seq: u64,
    start_ns: u64,
    end_ns: u64,
    start_sim_s: f64,
    end_sim_s: f64,
    // x,y,z in instantaneous sensor frame, offset from start_sim_s in seconds.
    points: Vec<[f32; 4]>,
    emitted_rays: usize,
}

#[derive(Clone)]
struct Previous {
    p: Vec3,
    q: Quat,
    v: Vec3,
    sim_s: f64,
    wall_ns: u64,
}

#[derive(Resource)]
pub struct NavigationSensors {
    enabled: bool,
    noise: bool,
    rays_per_tick: usize,
    seed: u64,
    rng: StdRng,
    epoch: u64,
    episode: u64,
    entity: Option<Entity>,
    seq: u64,
    ray_seq: u64,
    tick: usize,
    previous: Option<Previous>,
    imu: VecDeque<ImuSample>,
    current: Scan,
    completed: Scan,
    scan_history: VecDeque<Scan>,
}

impl Default for NavigationSensors {
    fn default() -> Self {
        Self {
            enabled: false,
            noise: true,
            rays_per_tick: DEFAULT_RAYS_PER_TICK,
            seed: 41,
            rng: StdRng::seed_from_u64(41),
            epoch: 0,
            episode: u64::MAX,
            entity: None,
            seq: 0,
            ray_seq: 0,
            tick: 0,
            previous: None,
            imu: VecDeque::new(),
            current: Scan::default(),
            completed: Scan::default(),
            scan_history: VecDeque::new(),
        }
    }
}

impl NavigationSensors {
    fn clear(&mut self, epoch: u64, episode: u64, entity: Entity) {
        self.epoch = epoch;
        self.episode = episode;
        self.entity = Some(entity);
        self.seq = 0;
        self.ray_seq = 0;
        self.tick = 0;
        self.previous = None;
        self.imu.clear();
        self.current = Scan::default();
        self.completed = Scan::default();
        self.scan_history.clear();
        self.rng = StdRng::seed_from_u64(self.seed);
    }
    pub fn request(&mut self, op: &str, args: &Value) -> Result<Value, String> {
        if !cfg!(feature = "navigation-release") || !crate::navigation_vehicle::enabled() {
            return Err("navigation sensors require low-clearance navigation profile".into());
        }
        match op {
            "configure_navigation_sensors" => {
                let rays = configured_rays(args)?;
                self.enabled = args["enabled"]
                    .as_bool()
                    .ok_or("enabled boolean required")?;
                self.rays_per_tick = rays;
                self.noise = args["noise"].as_bool().unwrap_or(true);
                self.seed = args["seed"].as_u64().unwrap_or(41);
                self.entity = None;
                Ok(calibration(self.noise, self.seed, self.rays_per_tick))
            }
            "get_navigation_sensors" => {
                if !self.enabled {
                    return Err("configure sensors first".into());
                }
                let after = args["after_imu_seq"].as_u64().unwrap_or(0);
                let epoch_matches = args["epoch"].as_u64() == Some(self.epoch);
                let after = if epoch_matches { after } else { 0 };
                let first = self.imu.front().map_or(0, |x| x.seq);
                let imu: Vec<_> = self.imu.iter().filter(|x| x.seq > after).take(16).collect();
                let has_scan = args["after_scan_seq"].as_u64().unwrap_or(0) != self.completed.seq
                    || !epoch_matches;
                Ok(
                    json!({"schema":"daedalus.navigation-sensors/2", "epoch":self.epoch,
                    "episode":self.episode, "clock":"UNIX ns shared with RGB exposure; simulation_time_s for integration",
                    "imu_gap":epoch_matches && after > 0 && after + 1 < first,
                    "imu":imu, "scan":if has_scan && self.completed.seq > 0 { Some(scan_chunk(&self.completed,0)?) } else { None }}),
                )
            }
            "get_navigation_scan_chunk" => {
                if !self.enabled || args["epoch"].as_u64() != Some(self.epoch) {
                    return Err("sensor disabled or epoch mismatch".into());
                }
                let seq = args["scan_seq"].as_u64().ok_or("scan_seq required")?;
                let offset = args["point_offset"]
                    .as_u64()
                    .ok_or("point_offset required")? as usize;
                let scan = self
                    .scan_history
                    .iter()
                    .find(|scan| scan.seq == seq)
                    .ok_or("scan expired from bounded history")?;
                Ok(
                    json!({"schema":"daedalus.navigation-scan-chunk/1","epoch":self.epoch,"scan":scan_chunk(scan,offset)?}),
                )
            }
            "get_navigation_sensor_calibration" => {
                Ok(calibration(self.noise, self.seed, self.rays_per_tick))
            }
            _ => Err("unknown sensor operation".into()),
        }
    }
    fn normal(&mut self) -> f32 {
        let u = self.rng.gen_range(1e-7_f32..1.0);
        let v = self.rng.gen_range(0.0_f32..1.0);
        (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
    }
}

fn scan_chunk(scan: &Scan, offset: usize) -> Result<Value, String> {
    if offset > scan.points.len() {
        return Err("point_offset exceeds scan size".into());
    }
    let end = (offset + SCAN_CHUNK_POINTS).min(scan.points.len());
    Ok(
        json!({"seq":scan.seq,"start_ns":scan.start_ns,"end_ns":scan.end_ns,
        "start_sim_s":scan.start_sim_s,"end_sim_s":scan.end_sim_s,
        "points":&scan.points[offset..end],"emitted_rays":scan.emitted_rays,
        "point_offset":offset,"total_points":scan.points.len(),
        "next_point_offset":if end<scan.points.len(){Some(end)}else{None}}),
    )
}

fn configured_rays(args: &Value) -> Result<usize, String> {
    let rays = if let Some(value) = args.get("rays_per_physics_sample") {
        value
            .as_u64()
            .ok_or("rays_per_physics_sample must be an integer")? as usize
    } else {
        DEFAULT_RAYS_PER_TICK
    };
    if !(DEFAULT_RAYS_PER_TICK..=MAX_RAYS_PER_TICK).contains(&rays) {
        return Err(format!(
            "rays_per_physics_sample must be {}..={}",
            DEFAULT_RAYS_PER_TICK, MAX_RAYS_PER_TICK
        ));
    }
    Ok(rays)
}

pub fn calibration(noise: bool, seed: u64, rays_per_tick: usize) -> Value {
    json!({"schema":"daedalus.navigation-sensor-calibration/1", "axes":"+X right,+Y up,-Z forward",
        "sensor_from_chassis_rotation_xyzw":[0,0,0,1], "sensor_position_chassis_m":[0,SENSOR_Y,0],
        "lidar":{"model":"MID-360-FOV low-discrepancy approximation", "manufacturer_pattern":false,
            "horizontal_fov_deg":360,"vertical_fov_deg":[-7,52],"range_m":[0.10,40.0],
            "rays_per_physics_sample":rays_per_tick,"rays_per_physics_sample_range":[DEFAULT_RAYS_PER_TICK,MAX_RAYS_PER_TICK],"samples_per_scan":TICKS_PER_SCAN,
            "nominal_physics_hz":250,"nominal_scan_hz":10,"nominal_rays_per_second":rays_per_tick*250,
            "point_columns":["x_m","y_m","z_m","offset_sim_seconds"],
            "range_noise_std_m":if noise {0.01} else {0.0},"drop_probability":if noise {0.01} else {0.0},
            "scope":"nearest physical collider; own proxy and invisible arena containment colliders excluded; no reflectivity/glass/multipath; ego pose interpolated within sample, other bodies at current physics pose"},
        "imu":{"measurement":"angular velocity and specific force R_inverse*(world_acceleration-gravity)",
            "position_chassis_m":[0,0,0],"gyro_noise_std_rad_s":if noise {0.002} else {0.0},
            "accel_noise_std_m_s2":if noise {0.04} else {0.0},
            "bias_model":"fixed per-axis offset; no thermal or random-walk model", "gravity_world_m_s2":[0,-9.81,0]},
        "noise_enabled":noise,"seed":seed,"online_truth_fields":false,
        "real_robot_mount":false,"mount_note":"virtual low-clearance proxy, not physical MID-360 at 20cm",
        "transport":{"schema":"daedalus.navigation-sensors/2","imu_batch_max":16,"scan_chunk_points":SCAN_CHUNK_POINTS,"scan_history_count":SCAN_HISTORY,"scan_chunk_operation":"get_navigation_scan_chunk"},
        "sampling_note":"one observation per changed physics time; catch-up steps can be coalesced and dt_s records actual interval; not hardware-rate certified"})
}

fn direction(index: u64) -> Vec3 {
    let az = ((index as f64 * 0.6180339887498949).fract() * std::f64::consts::TAU) as f32;
    let el = (-7.0 + (index as f64 * 0.4142135623730951).fract() * 59.0).to_radians() as f32;
    Vec3::new(el.cos() * az.sin(), el.sin(), -el.cos() * az.cos())
}

pub fn sample(
    time: Res<Time<Physics>>,
    stamp: Res<ExposureWallTimestamp>,
    nav: Res<NavigationControl>,
    mut sensors: ResMut<NavigationSensors>,
    spatial: SpatialQuery,
    bodies: Query<(Entity, &Transform, &LinearVelocity), (With<Infantry>, With<Controlled>)>,
    bases: Query<&InfantryChassis, With<Controlled>>,
    boundaries: Query<Entity, With<ArenaBoundary>>,
) {
    if !sensors.enabled {
        return;
    }
    let (Ok((entity, body, velocity)), Ok(base)) = (bodies.single(), bases.single()) else {
        return;
    };
    if sensors.entity != Some(entity) || sensors.episode != nav.episode {
        sensors.clear(stamp.timestamp_ns, nav.episode, entity);
    }
    let q = body.rotation * Quat::from_rotation_y(base.yaw);
    let sim_s = time.elapsed_secs_f64();
    let now = Previous {
        p: body.translation,
        q,
        v: velocity.0,
        sim_s,
        wall_ns: stamp.timestamp_ns,
    };
    let Some(prev) = sensors.previous.clone() else {
        sensors.previous = Some(now);
        return;
    };
    let dt = (sim_s - prev.sim_s) as f32;
    if dt <= 0.0001 {
        return;
    }
    if dt > 0.1 {
        sensors.previous = Some(now);
        sensors.current = Scan::default();
        sensors.tick = 0;
        return;
    }
    let mut gyro = (prev.q.inverse() * q).to_scaled_axis() / dt;
    let mut accel = q.inverse() * ((velocity.0 - prev.v) / dt - Vec3::new(0.0, -9.81, 0.0));
    if sensors.noise {
        for i in 0..3 {
            gyro[i] += sensors.normal() * 0.002 + [0.0007, -0.001, 0.0005][i];
            accel[i] += sensors.normal() * 0.04 + [0.02, -0.01, 0.015][i];
        }
    }
    sensors.seq += 1;
    let seq = sensors.seq;
    sensors.imu.push_back(ImuSample {
        seq,
        timestamp_ns: stamp.timestamp_ns,
        simulation_time_s: sim_s,
        dt_s: dt,
        gyro_rad_s: gyro.to_array(),
        specific_force_m_s2: accel.to_array(),
    });
    while sensors.imu.len() > MAX_IMU {
        sensors.imu.pop_front();
    }
    if sensors.tick == 0 {
        sensors.current = Scan {
            seq: sensors.completed.seq + 1,
            start_ns: prev.wall_ns,
            start_sim_s: prev.sim_s,
            ..default()
        };
    }
    let filter = SpatialQueryFilter::from_excluded_entities(
        std::iter::once(entity).chain(boundaries.iter()),
    );
    let rays_per_tick = sensors.rays_per_tick;
    for i in 0..rays_per_tick {
        let alpha = (i as f32 + 1.0) / rays_per_tick as f32;
        let r = prev.q.slerp(q, alpha);
        let origin = prev.p.lerp(body.translation, alpha) + r * Vec3::new(0.0, SENSOR_Y, 0.0);
        let d = direction(sensors.ray_seq);
        sensors.ray_seq += 1;
        sensors.current.emitted_rays += 1;
        if sensors.noise && sensors.rng.gen_range(0.0_f32..1.0) < 0.01 {
            continue;
        }
        if let Some(hit) = spatial.cast_ray(origin, Dir3::new_unchecked(r * d), 40.0, true, &filter)
        {
            if hit.distance < 0.10 {
                continue;
            }
            let distance = hit.distance
                + if sensors.noise {
                    sensors.normal() * 0.01
                } else {
                    0.0
                };
            if !(0.10..=40.0).contains(&distance) {
                continue;
            }
            let p = d * distance;
            let offset =
                (prev.sim_s + alpha as f64 * dt as f64 - sensors.current.start_sim_s) as f32;
            sensors.current.points.push([p.x, p.y, p.z, offset]);
        }
    }
    sensors.tick += 1;
    if sensors.tick == TICKS_PER_SCAN {
        sensors.current.end_ns = stamp.timestamp_ns;
        sensors.current.end_sim_s = sim_s;
        sensors.completed = sensors.current.clone();
        let finished = sensors.completed.clone();
        sensors.scan_history.push_back(finished);
        while sensors.scan_history.len() > SCAN_HISTORY {
            sensors.scan_history.pop_front();
        }
        sensors.tick = 0;
    }
    sensors.previous = Some(now);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invisible_containment_is_skipped_but_scene_collider_is_hit() {
        use bevy::ecs::system::SystemState;
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::scene::ScenePlugin,
            PhysicsPlugins::default(),
        ));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(0.02),
        ));
        let own = app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::cuboid(0.2, 0.2, 0.2),
                Transform::IDENTITY,
            ))
            .id();
        let boundary = app
            .world_mut()
            .spawn((
                ArenaBoundary,
                RigidBody::Static,
                Collider::cuboid(2.0, 2.0, 0.2),
                Transform::from_xyz(0.0, 0.0, -2.0),
            ))
            .id();
        let scene = app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::cuboid(2.0, 2.0, 0.2),
                Transform::from_xyz(0.0, 0.0, -4.0),
            ))
            .id();
        app.finish();
        app.cleanup();
        for _ in 0..5 {
            app.update();
        }
        let mut state =
            SystemState::<(SpatialQuery, Query<Entity, With<ArenaBoundary>>)>::new(app.world_mut());
        let (spatial, boundaries) = state.get(app.world()).unwrap();
        let old = SpatialQueryFilter::from_excluded_entities([own]);
        assert_eq!(
            spatial
                .cast_ray(Vec3::ZERO, Dir3::NEG_Z, 10.0, true, &old)
                .unwrap()
                .entity,
            boundary
        );
        let filter = SpatialQueryFilter::from_excluded_entities(
            std::iter::once(own).chain(boundaries.iter()),
        );
        let hit = spatial
            .cast_ray(Vec3::ZERO, Dir3::NEG_Z, 10.0, true, &filter)
            .unwrap();
        assert_eq!(hit.entity, scene);
        assert!((hit.distance - 3.9).abs() < 1e-4);
    }
    #[test]
    fn ray_density_is_bounded_and_described_by_calibration() {
        assert_eq!(configured_rays(&json!({})).unwrap(), 20);
        assert_eq!(
            configured_rays(&json!({"rays_per_physics_sample":200})).unwrap(),
            200
        );
        for value in [json!(0), json!(401), json!(-1), json!(2.5), json!("200")] {
            assert!(configured_rays(&json!({"rays_per_physics_sample":value})).is_err());
        }
        assert_eq!(
            calibration(true, 41, 200)["lidar"]["nominal_rays_per_second"],
            50000
        );
    }
    #[test]
    fn chunking_preserves_snapshot_order_and_rejects_stale_epochs() {
        let mut s = NavigationSensors::default();
        s.enabled = true;
        s.epoch = 7;
        let scan = Scan {
            seq: 3,
            start_ns: 100,
            end_ns: 200,
            start_sim_s: 1.,
            end_sim_s: 1.1,
            points: (0..1700)
                .map(|i| [i as f32 * 0.001, 1., 2., i as f32 * 0.00005])
                .collect(),
            emitted_rays: 5000,
        };
        s.completed = scan.clone();
        s.scan_history.push_back(scan.clone());
        let first = s
            .request("get_navigation_sensors", &json!({"epoch":7}))
            .unwrap();
        assert!(serde_json::to_vec(&first).unwrap().len() < 60000);
        let mut recovered = first["scan"]["points"].as_array().unwrap().clone();
        s.completed = Scan {
            seq: 4,
            ..Scan::default()
        };
        let mut offset = first["scan"]["next_point_offset"].as_u64();
        while let Some(start) = offset {
            let next = s
                .request(
                    "get_navigation_scan_chunk",
                    &json!({"epoch":7,"scan_seq":3,"point_offset":start}),
                )
                .unwrap();
            assert_eq!(next["scan"]["seq"], 3);
            recovered.extend(next["scan"]["points"].as_array().unwrap().iter().cloned());
            offset = next["scan"]["next_point_offset"].as_u64();
        }
        assert_eq!(recovered, json!(scan.points).as_array().unwrap().clone());
        assert!(
            s.request(
                "get_navigation_scan_chunk",
                &json!({"epoch":6,"scan_seq":3,"point_offset":512})
            )
            .is_err()
        );
        assert!(
            s.request(
                "get_navigation_scan_chunk",
                &json!({"epoch":7,"scan_seq":3,"point_offset":2000})
            )
            .is_err()
        );
        s.clear(8, 1, Entity::PLACEHOLDER);
        assert!(s.scan_history.is_empty());
    }
    #[test]
    fn approximate_pattern_respects_fov_and_has_azimuth_coverage() {
        let mut quadrants = [false; 4];
        for i in 0..500 {
            let d = direction(i);
            assert!((d.length() - 1.0).abs() < 1e-5);
            assert!((-7.001..=52.001).contains(&d.y.asin().to_degrees()));
            quadrants[(d.x >= 0.0) as usize + 2 * (d.z >= 0.0) as usize] = true;
        }
        assert!(quadrants.into_iter().all(|x| x));
    }
    #[test]
    fn stationary_specific_force_rotates_gravity_and_reset_erases_history() {
        let q = Quat::from_rotation_z(0.3);
        let f = q.inverse() * Vec3::new(0.0, 9.81, 0.0);
        assert!((q * f - Vec3::new(0.0, 9.81, 0.0)).length() < 1e-5);
        let mut s = NavigationSensors::default();
        s.seq = 20;
        s.completed.seq = 3;
        s.clear(17, 4, Entity::PLACEHOLDER);
        assert_eq!(s.seq, 0);
        assert_eq!(s.completed.seq, 0);
        assert!(s.imu.is_empty());
    }
}
