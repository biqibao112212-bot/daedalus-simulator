//! Navigation-only low-clearance proxy. Stock assets and competition vehicles stay intact.
use avian3d::prelude::*;
use bevy::prelude::*;
use serde_json::{Value, json};
use std::sync::OnceLock;

use crate::components::{
    Controlled, GameLayer, Infantry, InfantryChassis, InfantryGimbal, InfantryLaunchOffset,
    InfantryViewOffset, VehicleBodyCollider,
};
use crate::config::SimulationConfig;
use crate::robomaster::prelude::{INFANTRY_THREE_CONFIG, Team};
use crate::robomaster::vehicle::movement::VehicleDynamic;
use crate::setup::SceneScoped;

pub const RADIUS: f32 = 0.2593615;
pub const BOTTOM_Y: f32 = -0.231298;
pub const MARGIN: f32 = 0.005;
pub const HEIGHT: f32 = 0.10;
pub const VISIBLE_HULL_HEIGHT: f32 = 0.06;
pub const CAMERA_Y: f32 = BOTTOM_Y + 0.08;

#[derive(Component)]
pub struct LowClearanceVehicle;

pub fn enabled() -> bool {
    if !cfg!(feature = "navigation-release") {
        return false;
    }
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        match std::env::var("DAEDALUS_NAVIGATION_VEHICLE")
            .unwrap_or_else(|_| "low-clearance".into())
            .as_str()
        {
            "low-clearance" => true,
            "stock" => false,
            _ => panic!("DAEDALUS_NAVIGATION_VEHICLE must be low-clearance or stock"),
        }
    })
}

pub fn body_collider() -> Collider {
    Collider::compound(vec![(
        Vec3::new(0.0, BOTTOM_Y + HEIGHT * 0.5, 0.0),
        Quat::IDENTITY,
        Collider::cylinder(RADIUS, HEIGHT),
    )])
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    config: &SimulationConfig,
    position: Vec3,
    yaw: f32,
) {
    let root = commands
        .spawn((
            SceneScoped,
            Name::new("low-clearance-navigation-proxy"),
            Infantry::new(Team::Red, INFANTRY_THREE_CONFIG),
            Controlled,
            LowClearanceVehicle,
            Transform::from_translation(position),
        ))
        .id();
    commands.entity(root).insert((
        RigidBody::Dynamic,
        body_collider(),
        CollisionMargin(MARGIN),
        GameLayer::vehicle_body_collision_layers(true),
        VehicleBodyCollider,
        Mass(15.0),
        Restitution::new(0.01),
        AngularDamping(50.0),
        LinearVelocity::ZERO,
        AngularVelocity::ZERO,
        CollidingEntities::default(),
        VehicleDynamic::new(
            config.vehicle.max_speed,
            config.vehicle.linear_acceleration,
            config.vehicle.acceleration_exponent,
        ),
    ));
    // The full collision envelope also protects the camera clearance above the visible chassis.
    let visual = commands
        .spawn((
            Name::new("navigation-hull"),
            Mesh3d(meshes.add(Cylinder::new(RADIUS, VISIBLE_HULL_HEIGHT))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.16, 0.33, 0.48),
                ..default()
            })),
            Transform::from_xyz(0.0, BOTTOM_Y + VISIBLE_HULL_HEIGHT * 0.5, 0.0),
        ))
        .id();
    let base = commands
        .spawn((
            Name::new("BASE"),
            Controlled,
            InfantryChassis {
                yaw,
                yaw_velocity: 0.0,
            },
            Transform::from_rotation(Quat::from_rotation_y(yaw)),
        ))
        .id();
    // Idealized point gimbal inside the envelope; not the real robot's mast calibration.
    let gimbal = commands
        .spawn((
            Name::new("GIMBAL"),
            Controlled,
            InfantryGimbal {
                local_yaw: yaw,
                pitch: 0.0,
            },
            Transform::from_xyz(0.0, CAMERA_Y, 0.0).with_rotation(Quat::from_rotation_y(yaw)),
        ))
        .id();
    let sensor = commands
        .spawn((
            Name::new("CAM_DIRECTION"),
            Controlled,
            InfantryLaunchOffset,
            InfantryViewOffset,
            Transform::IDENTITY,
        ))
        .id();
    commands.entity(gimbal).add_child(sensor);
    commands.entity(root).add_children(&[visual, base, gimbal]);
}

pub fn camera_pose(body: &Transform, gimbal: &Transform) -> Transform {
    Transform::from_translation(body.translation + body.rotation * gimbal.translation)
        .with_rotation(body.rotation * gimbal.rotation)
}

pub fn geometry() -> Value {
    json!({"schema":"daedalus.vehicle-geometry/1", "vehicle":"controlled-infantry",
        "profile":"low-clearance", "real_robot_dimensions":false, "units":"m",
        "world_axes":"right-handed +Y up", "body_axes":"+X right,+Y up,-Z forward",
        "motion_model":"holonomic_dynamic_rigid_body",
        "body_collider":{"shape":"cylinder","radius_m":RADIUS,"height_m":HEIGHT,
            "center_m":[0.0,BOTTOM_Y+HEIGHT*0.5,0.0],"margin_m":MARGIN},
        "additional_colliders":"none; full-height closed cylinder includes the roof",
        "render_rest_aabb_m":[[-RADIUS,BOTTOM_Y,-RADIUS],[RADIUS,BOTTOM_Y+VISIBLE_HULL_HEIGHT,RADIUS]],
        "render_rest_dimensions_xyz_m":[2.0*RADIUS,VISIBLE_HULL_HEIGHT,2.0*RADIUS],
        "render_aabb_scope":"visible chassis; collider includes extra protected sensor clearance; no exterior mast",
        "camera_kinematics":{"schema":"daedalus.navigation-kinematics/2",
            "legacy_1_5_calibration_valid":false,
            "pivot_translation_m":[0.0,CAMERA_Y,0.0],"optical_horizon_pitch_rad":0.0,
            "composition":"T_chassis_from_optical=Trans(pivot)*Ry(yaw)*Rx(pitch)*diag(1,-1,-1,1)",
            "joint_source":"same-exposure chassis-relative gimbal angles"},
        "minimum_body_clearance_m":0.0, "max_speed_mps":crate::navigation::MAX_SPEED,
        "max_acceleration_mps2":crate::navigation::MAX_ACCEL,
        "max_yaw_rate_rad_s":crate::navigation::MAX_YAW_RATE,
        "minimum_turning_radius_m":0.0,"max_step_height_m":null,"max_slope_deg":null,
        "terrain_limit_status":"full-map physical traversal not yet certified; no jumping controller",
        "command_ttl_ms":[1,500],"stop":"acceleration-limited horizontal brake"})
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::collision::collider::contact_query::intersection_test;

    // Read the owner's actual collidable terrain, including its GLB hierarchy transform.
    fn ground_mesh() -> Collider {
        let bytes =
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/GROUND.glb")).unwrap();
        let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&bytes[20..20 + n]).unwrap();
        let blob = &bytes[28 + n..];
        fn array<const N: usize>(v: &Value, default: [f32; N]) -> [f32; N] {
            if v.is_null() {
                default
            } else {
                std::array::from_fn(|i| v[i].as_f64().unwrap() as f32)
            }
        }
        fn transform(doc: &Value, node: usize) -> Mat4 {
            let v = &doc["nodes"][node];
            let t = if v["matrix"].is_null() {
                Mat4::from_scale_rotation_translation(
                    Vec3::from_array(array(&v["scale"], [1.0; 3])),
                    Quat::from_array(array(&v["rotation"], [0.0, 0.0, 0.0, 1.0])),
                    Vec3::from_array(array(&v["translation"], [0.0; 3])),
                )
            } else {
                Mat4::from_cols_array(&array(&v["matrix"], [0.0; 16]))
            };
            for (i, parent) in doc["nodes"].as_array().unwrap().iter().enumerate() {
                if parent["children"]
                    .as_array()
                    .is_some_and(|c| c.iter().any(|x| x.as_u64() == Some(node as u64)))
                {
                    return transform(doc, i) * t;
                }
            }
            t
        }
        let view = |accessor: &Value, packed: usize| {
            let v = &doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
            (
                v["byteOffset"].as_u64().unwrap_or(0) as usize
                    + accessor["byteOffset"].as_u64().unwrap_or(0) as usize,
                v["byteStride"].as_u64().unwrap_or(packed as u64) as usize,
            )
        };
        let node = 9;
        assert_eq!(doc["nodes"][node]["name"], "GROUND_DENSE");
        let t = transform(&doc, node);
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for primitive in
            doc["meshes"][doc["nodes"][node]["mesh"].as_u64().unwrap() as usize]["primitives"]
                .as_array()
                .unwrap()
        {
            let a =
                &doc["accessors"][primitive["attributes"]["POSITION"].as_u64().unwrap() as usize];
            assert_eq!(a["componentType"], 5126);
            assert_eq!(a["type"], "VEC3");
            let (offset, stride) = view(a, 12);
            let base = vertices.len() as u32;
            for i in 0..a["count"].as_u64().unwrap() as usize {
                let p = std::array::from_fn(|k| {
                    f32::from_le_bytes(
                        blob[offset + i * stride + k * 4..offset + i * stride + k * 4 + 4]
                            .try_into()
                            .unwrap(),
                    )
                });
                vertices.push(t.transform_point3(Vec3::from_array(p)));
            }
            let a = &doc["accessors"][primitive["indices"].as_u64().unwrap() as usize];
            let size = match a["componentType"].as_u64().unwrap() {
                5123 => 2,
                5125 => 4,
                _ => panic!("unexpected index type"),
            };
            let (offset, stride) = view(a, size);
            let indices: Vec<u32> = (0..a["count"].as_u64().unwrap() as usize)
                .map(|i| {
                    let p = offset + i * stride;
                    base + if size == 2 {
                        u16::from_le_bytes(blob[p..p + 2].try_into().unwrap()) as u32
                    } else {
                        u32::from_le_bytes(blob[p..p + 4].try_into().unwrap())
                    }
                })
                .collect();
            triangles.extend(indices.chunks_exact(3).map(|c| [c[0], c[1], c[2]]));
        }
        Collider::trimesh(vertices, triangles)
    }

    #[test]
    fn actual_outer_openings_pass_in_cpu_physics() {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;
        let ground = ground_mesh();
        for sign in [-1.0_f32, 1.0] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, PhysicsPlugins::default()));
            app.init_resource::<Assets<Mesh>>();
            app.add_message::<AssetEvent<Mesh>>();
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 250.0,
            )));
            app.insert_resource(Time::<Fixed>::from_hz(250.0));
            app.insert_resource(SubstepCount(8));
            app.finish();
            app.cleanup();
            app.world_mut().spawn((
                RigidBody::Static,
                ground.clone(),
                Transform::IDENTITY,
                GameLayer::environment_collision_layers(),
            ));
            let id = app
                .world_mut()
                .spawn((
                    RigidBody::Dynamic,
                    body_collider(),
                    Mass(15.0),
                    CollisionMargin(MARGIN),
                    LinearVelocity::ZERO,
                    AngularVelocity::ZERO,
                    AngularDamping(50.0),
                    Restitution::new(0.01),
                    GameLayer::vehicle_body_collision_layers(true),
                    Transform::from_xyz(sign * 1.4, -0.245722294 - BOTTOM_Y + 0.05, sign * 5.95),
                ))
                .id();
            for _ in 0..250 {
                app.update();
            }
            let mut reached = false;
            for _ in 0..4000 {
                // Horizontal drive only. Gravity/terrain contacts determine height and tilt.
                app.world_mut().get_mut::<LinearVelocity>(id).unwrap().x = -sign * 0.20;
                app.update();
                let p = app.world().get::<Position>(id).unwrap().0;
                assert!(p.y < 0.20 && p.y > -0.20, "unexpected height {p:?}");
                assert!(
                    (p.z - sign * 5.95).abs() < 0.05,
                    "left opening corridor {p:?}"
                );
                if sign * p.x <= 0.4 {
                    reached = true;
                    println!("passed outer opening sign={sign} endpoint={p:?}");
                    break;
                }
            }
            assert!(
                reached,
                "did not pass: {:?}",
                app.world().get::<Position>(id).unwrap().0
            );
        }
    }

    #[test]
    fn low_hull_clears_beam_but_roof_collision_is_not_disabled() {
        let hull = body_collider();
        let beam = Collider::cuboid(0.25, 0.1, 0.797482);
        for k in 0..=120 {
            let x = -0.6 + k as f32 * 0.01;
            assert!(
                !intersection_test(
                    &hull,
                    Vec3::new(x, -BOTTOM_Y + MARGIN, 0.0),
                    Quat::IDENTITY,
                    &beam,
                    Vec3::new(0.0, 0.25 + 0.05, 0.0),
                    Quat::IDENTITY
                )
                .unwrap()
            );
        }
        assert!(
            intersection_test(
                &hull,
                Vec3::new(0.0, -BOTTOM_Y + 0.2, 0.0),
                Quat::IDENTITY,
                &beam,
                Vec3::new(0.0, 0.30, 0.0),
                Quat::IDENTITY
            )
            .unwrap()
        );
        // Tilted full support envelope, including floor/roof margins, fits the audited minimum.
        let angle = 15.0_f32.to_radians();
        assert!(HEIGHT * angle.cos() + 2.0 * RADIUS * angle.sin() + 2.0 * MARGIN < 0.258819);
    }

    #[test]
    fn point_gimbal_changes_direction_without_moving_above_roof() {
        let body = Transform::from_xyz(1.0, 2.0, 3.0).with_rotation(Quat::from_rotation_z(0.1));
        for pitch in [-1.0, 0.0, 1.0] {
            let g = Transform::from_xyz(0.0, CAMERA_Y, 0.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                0.7,
                pitch,
                0.0,
            ));
            let pose = camera_pose(&body, &g);
            assert!(
                (pose.translation - (body.translation + body.rotation * g.translation)).length()
                    < 1e-6
            );
            assert!(CAMERA_Y > BOTTOM_Y + VISIBLE_HULL_HEIGHT && CAMERA_Y < BOTTOM_Y + HEIGHT);
            assert!(pose.rotation.angle_between(body.rotation * g.rotation) < 1e-5);
        }
        assert_eq!(
            geometry()["camera_kinematics"]["legacy_1_5_calibration_valid"],
            false
        );
    }
}
