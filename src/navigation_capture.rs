//! Opt-in exposure-matched offline supervision, isolated from online transport.
use crate::{
    capture::{CameraFov, CaptureSource},
    components::{Controlled, Infantry},
    talos::capture::{TalosCaptureActive, TalosFrameStamp},
};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use crossbeam_channel::{Sender, bounded};
use serde_json::json;
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::Arc,
};

#[derive(Clone)]
struct Geometry {
    vertices: Vec<Vec3>,
    indices: Vec<usize>,
}
#[derive(Clone)]
struct Instance {
    id: u32,
    name: String,
    matrix: Mat4,
    geometry: Arc<Geometry>,
    ground: bool,
    dynamic: bool,
    cull_back: bool,
    cull_front: bool,
    uncertain_alpha: bool,
}
#[derive(Clone)]
pub struct Sample {
    pub seq: u64,
    pub timestamp: u64,
    epoch: u64,
    camera: Mat4,
    body: Mat4,
    fov: f32,
    instances: Vec<Instance>,
    sender: Sender<Job>,
    episode: u64,
    contact_count: usize,
    sampling_view: bool,
    chassis_yaw: f32,
    chassis: Mat4,
    gimbal_angles: [f32; 2],
    scene_generation: u64,
}
struct Job {
    sample: Sample,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}
impl Sample {
    pub fn submit(self, width: u32, height: u32, rgba: &[u8]) {
        let sender = self.sender.clone();
        if sender
            .try_send(Job {
                sample: self,
                width,
                height,
                rgba: rgba.to_vec(),
            })
            .is_err()
        {
            warn!("navigation offline queue full: dropping complete paired sample");
        }
    }
}
#[derive(Resource, Default)]
pub struct ExtractedNavigationSample(pub Option<Sample>);
#[derive(Resource)]
struct Exporter {
    epoch: u64,
    sender: Sender<Job>,
    last_ns: u64,
    meshes: HashMap<AssetId<Mesh>, Arc<Geometry>>,
    interval_ns: u64,
    remaining: u64,
    started: std::time::Instant,
}

pub fn install(app: &mut App, epoch: u64) {
    if !cfg!(feature = "navigation-release") {
        return;
    }
    let Ok(path) = std::env::var("DAEDALUS_NAVIGATION_OUTPUT") else {
        return;
    };
    let path = PathBuf::from(path);
    assert!(path.is_absolute(), "navigation output must be absolute");
    let parent = path
        .parent()
        .expect("output parent")
        .canonicalize()
        .expect("output parent must exist");
    assert!(
        !parent
            .ancestors()
            .any(|p| p.join("release-manifest.json").is_file()),
        "navigation output must be outside formal Release trees"
    );
    fs::create_dir(&path)
        .expect("navigation output must be a new directory (never overwrite datasets)");
    let (sender, receiver) = bounded::<Job>(2);
    std::thread::Builder::new()
        .name("navigation-offline-export".into())
        .spawn(move || {
            for job in receiver {
                if let Err(e) = write_sample(&path, job) {
                    error!("navigation exporter stopped: {e}");
                    break;
                }
            }
        })
        .expect("offline writer");
    app.sub_app_mut(RenderApp)
        .insert_resource(Exporter {
            epoch,
            sender,
            last_ns: 0,
            started: std::time::Instant::now(),
            meshes: HashMap::new(),
            interval_ns: 1_000_000_000
                / std::env::var("DAEDALUS_NAVIGATION_HZ")
                    .ok()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(1)
                    .clamp(1, 20),
            remaining: std::env::var("DAEDALUS_NAVIGATION_MAX_FRAMES")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(u64::MAX),
        })
        .init_resource::<ExtractedNavigationSample>()
        .add_systems(ExtractSchedule, extract);
}

fn extract(
    mut exporter: ResMut<Exporter>,
    mut out: ResMut<ExtractedNavigationSample>,
    stamp: Extract<Res<TalosFrameStamp>>,
    active: Extract<Res<TalosCaptureActive>>,
    fov: Extract<Res<CameraFov>>,
    meshes: Extract<Res<Assets<Mesh>>>,
    materials: Extract<Res<Assets<StandardMaterial>>>,
    camera: Extract<Query<&GlobalTransform, With<CaptureSource>>>,
    body: Extract<
        Query<
            (
                &GlobalTransform,
                Option<&avian3d::prelude::CollidingEntities>,
            ),
            (With<Infantry>, With<Controlled>),
        >,
    >,
    renderables: Extract<
        Query<(
            Entity,
            &Mesh3d,
            &GlobalTransform,
            Option<&InheritedVisibility>,
            Option<&MeshMaterial3d<StandardMaterial>>,
        )>,
    >,
    ancestors: Extract<Query<(Option<&Name>, Option<&ChildOf>, Option<&Infantry>)>>,
    nav: Extract<Res<crate::navigation::NavigationControl>>,
    chassis: Extract<
        Query<(&GlobalTransform, &crate::components::InfantryChassis), With<Controlled>>,
    >,
    gimbal: Extract<Query<&crate::components::InfantryGimbal, With<Controlled>>>,
    scene: Extract<Res<crate::setup::AutoAimSceneState>>,
) {
    out.0 = None;
    if scene.current != crate::setup::AutoAimSceneMode::Armor
        || exporter.started.elapsed().as_secs_f32() < 3.0
        || !active.0
        || exporter.remaining == 0
        || stamp.timestamp_ns.saturating_sub(exporter.last_ns) < exporter.interval_ns
    {
        return;
    }
    let (Ok(camera), Ok((body, contacts))) = (camera.single(), body.single()) else {
        return;
    };
    let mut instances = Vec::new();
    for (entity, handle, transform, visible, material) in &renderables {
        if visible.is_some_and(|v| !v.get()) {
            continue;
        }
        let mut names = Vec::new();
        let mut dynamic = false;
        let mut current = entity;
        for _ in 0..32 {
            let Ok((name, parent, infantry)) = ancestors.get(current) else {
                break;
            };
            dynamic |= infantry.is_some();
            if let Some(name) = name {
                names.push(name.as_str().to_string());
            }
            let Some(parent) = parent else {
                break;
            };
            current = parent.parent();
        }
        names.reverse();
        let name = names.join("/");
        let ground = names
            .iter()
            .any(|n| n == "GROUND_DENSE" || n == "GROUND_SPLAT");
        let mat = material.and_then(|m| materials.get(&m.0));
        let geometry = if let Some(g) = exporter.meshes.get(&handle.id()) {
            g.clone()
        } else {
            let Some(mesh) = meshes.get(handle.id()) else {
                continue;
            };
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                continue;
            };
            let vertices = positions
                .iter()
                .map(|v| Vec3::from_array(*v))
                .collect::<Vec<_>>();
            let indices = mesh
                .indices()
                .map(|i| i.iter().collect())
                .unwrap_or_else(|| (0..vertices.len()).collect());
            let g = Arc::new(Geometry { vertices, indices });
            exporter.meshes.insert(handle.id(), g.clone());
            g
        };
        instances.push(Instance {
            id: 0,
            name,
            matrix: transform.to_matrix(),
            geometry,
            ground,
            dynamic,
            cull_back: mat
                .is_some_and(|m| m.cull_mode == Some(bevy::render::render_resource::Face::Back)),
            uncertain_alpha: mat.is_none_or(|m| m.alpha_mode != AlphaMode::Opaque),
            cull_front: mat
                .is_some_and(|m| m.cull_mode == Some(bevy::render::render_resource::Face::Front)),
        });
    }
    // Canonical instance order avoids ECS allocation IDs in the public data.
    instances.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then_with(|| a.matrix.w_axis.x.total_cmp(&b.matrix.w_axis.x))
            .then_with(|| a.matrix.w_axis.z.total_cmp(&b.matrix.w_axis.z))
    });
    for (i, instance) in instances.iter_mut().enumerate() {
        instance.id = (i + 1) as u32;
    }
    if !instances.iter().any(|i| i.ground) {
        return;
    }
    exporter.last_ns = stamp.timestamp_ns;
    exporter.remaining = exporter.remaining.saturating_sub(1);
    out.0 = Some(Sample {
        seq: stamp.frame_seq,
        timestamp: stamp.timestamp_ns,
        epoch: exporter.epoch,
        camera: camera.to_matrix(),
        body: body.to_matrix(),
        fov: fov.0,
        instances,
        sender: exporter.sender.clone(),
        episode: nav.episode,
        contact_count: contacts.map_or(0, |c| c.len()),
        sampling_view: nav.sampling_view.is_some(),
        chassis_yaw: chassis.single().map_or(0.0, |(_, c)| c.yaw),
        chassis: chassis
            .single()
            .map_or(body.to_matrix(), |(t, _)| t.to_matrix()),
        gimbal_angles: gimbal.single().map_or([0.0; 2], |g| {
            [
                g.local_yaw - chassis.single().map_or(0.0, |(_, c)| c.yaw),
                g.pitch,
            ]
        }),
        scene_generation: scene.generation(),
    });
}

fn write_new(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(bytes)
}
fn write_sample(root: &std::path::Path, job: Job) -> std::io::Result<()> {
    let s = &job.sample;
    let dir = root.join(format!("{}-{}", s.epoch, s.seq));
    fs::create_dir(&dir)?;
    write_new(&dir.join("rgb.rgba"), &job.rgba)?;
    let (semantic, instance, region) = raster(s, job.width, job.height);
    write_new(&dir.join("region.u8"), &region)?;
    write_new(&dir.join("semantic.u8"), &semantic)?;
    write_new(
        &dir.join("instance.u32le"),
        &instance
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>(),
    )?;
    let objects=s.instances.iter().map(|i| json!({"id":i.id,"path":i.name,"world_from_mesh_column_major":i.matrix.to_cols_array(),"terrain":i.ground,"dynamic_vehicle":i.dynamic})).collect::<Vec<_>>();
    // Static map export uses actual imported/rendered triangles and their world transforms.
    if !root.join("scene-geometry.json").exists() {
        let geometry=s.instances.iter().map(|i|json!({"id":i.id,"path":i.name,"terrain":i.ground,"dynamic_vehicle":i.dynamic,
            "world_from_mesh_column_major":i.matrix.to_cols_array(),
            "positions_m":i.geometry.vertices.iter().map(|v|v.to_array()).collect::<Vec<_>>(),"triangle_indices":i.geometry.indices})).collect::<Vec<_>>();
        write_new(
            &root.join("scene-geometry.json"),
            &serde_json::to_vec(
                &json!({"schema":"daedalus.scene-geometry/1","snapshot_only":true,"objects":geometry}),
            )?,
        )?;
    }
    let record = json!({"schema":"daedalus.navigation-frame/1","producer_epoch":s.epoch,"frame_seq":s.seq,"timestamp_ns":s.timestamp,
        "episode":s.episode,"scene":"armor","scene_generation":s.scene_generation,"map_id":"normal-map-1.5.0","body_contact_count_including_support":s.contact_count,"camera_mode":if s.sampling_view {"detached_sampling"}else{"vehicle_mounted"},"chassis_local_yaw_rad":s.chassis_yaw,"width":job.width,"height":job.height,"rgb_format":"rgba8","semantic_format":"u8","instance_format":"u32le",
        "world_from_camera_column_major":s.camera.to_cols_array(),"world_from_body_column_major":s.body.to_cols_array(),
        "world_from_chassis_column_major":s.chassis.to_cols_array(),"gimbal_chassis_yaw_rad":s.gimbal_angles[0],"gimbal_pitch_rad":s.gimbal_angles[1],
        "camera_axes":"+X right,+Y up,-Z forward","fov_y_rad":s.fov,"instances":objects,"instance_scope":"per-frame mesh primitives; no temporal object tracking ID",
        "label_method":"opaque triangle centre-sample z-buffer; no MSAA; conservative ignore=255 over alpha-tested/translucent mesh projection",
        "supervision_only":true,"complete":true});
    write_new(
        &dir.join("frame.json"),
        &serde_json::to_vec_pretty(&record)?,
    )?;
    info!("navigation paired frame written: {}", dir.display());
    Ok(())
}

fn surface(normal: Vec3) -> u8 {
    let y = normal.normalize_or_zero().y;
    if y > 0.985 {
        1
    } else if y > 0.174 {
        2
    } else if y.abs() <= 0.174 {
        3
    } else {
        4
    }
}
fn clip_near(input: &[Vec3]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for i in 0..input.len() {
        let a = input[i];
        let b = input[(i + 1) % input.len()];
        let ia = a.z <= -0.1;
        let ib = b.z <= -0.1;
        if ia {
            out.push(a);
        }
        if ia != ib {
            let t = (-0.1 - a.z) / (b.z - a.z);
            out.push(a.lerp(b, t));
        }
    }
    out
}
fn raster(sample: &Sample, width: u32, height: u32) -> (Vec<u8>, Vec<u32>, Vec<u8>) {
    let n = (width * height) as usize;
    let mut depth = vec![f32::INFINITY; n];
    let mut semantic = vec![0; n];
    let mut ids = vec![0; n];
    let mut region = vec![0; n];
    let view = sample.camera.inverse();
    let f = height as f32 / (2.0 * (sample.fov / 2.0).tan());
    for instance in &sample.instances {
        let world = instance.matrix;
        for tri in instance.geometry.indices.chunks_exact(3) {
            if tri.iter().any(|i| *i >= instance.geometry.vertices.len()) {
                continue;
            }
            let p = [tri[0], tri[1], tri[2]]
                .map(|i| world.transform_point3(instance.geometry.vertices[i]));
            let normal = (p[1] - p[0]).cross(p[2] - p[0]);
            let facing = normal.dot(sample.camera.w_axis.truncate() - p[0]);
            if (instance.cull_back && facing < 0.0) || (instance.cull_front && facing > 0.0) {
                continue;
            }
            let center = (p[0] + p[1] + p[2]) / 3.0;
            let region_id = if instance.ground {
                region_for_point(center)
            } else {
                0
            };
            let label = if instance.uncertain_alpha {
                255
            } else if instance.ground {
                surface((p[1] - p[0]).cross(p[2] - p[0]))
            } else if instance.dynamic {
                6
            } else {
                5
            };
            let polygon = clip_near(&p.map(|p| view.transform_point3(p)));
            for j in 1..polygon.len().saturating_sub(1) {
                let cam = [polygon[0], polygon[j], polygon[j + 1]];
                let q = cam.map(|p| {
                    Vec3::new(
                        f * p.x / (-p.z) + width as f32 / 2.0,
                        -f * p.y / (-p.z) + height as f32 / 2.0,
                        1.0 / (-p.z),
                    )
                });
                let area = edge(q[0], q[1], q[2].truncate());
                if area.abs() < 1e-7 {
                    continue;
                }
                let minx = q
                    .iter()
                    .map(|p| p.x)
                    .fold(f32::INFINITY, f32::min)
                    .floor()
                    .max(0.0) as u32;
                let maxx = q
                    .iter()
                    .map(|p| p.x)
                    .fold(f32::NEG_INFINITY, f32::max)
                    .ceil()
                    .min(width as f32) as u32;
                let miny = q
                    .iter()
                    .map(|p| p.y)
                    .fold(f32::INFINITY, f32::min)
                    .floor()
                    .max(0.0) as u32;
                let maxy = q
                    .iter()
                    .map(|p| p.y)
                    .fold(f32::NEG_INFINITY, f32::max)
                    .ceil()
                    .min(height as f32) as u32;
                for y in miny..maxy {
                    for x in minx..maxx {
                        let pixel = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let a = edge(q[1], q[2], pixel) / area;
                        let b = edge(q[2], q[0], pixel) / area;
                        let c = 1.0 - a - b;
                        if a < 0.0 || b < 0.0 || c < 0.0 {
                            continue;
                        }
                        let z = 1.0 / (a * q[0].z + b * q[1].z + c * q[2].z);
                        let index = (y * width + x) as usize;
                        if z < depth[index] {
                            depth[index] = z;
                            semantic[index] = label;
                            ids[index] = instance.id;
                            region[index] = region_id;
                        }
                    }
                }
            }
        }
    }
    (semantic, ids, region)
}

fn edge(a: Vec3, b: Vec3, p: Vec2) -> f32 {
    (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn z_buffer_keeps_foreground_occlusion_and_background_identity() {
        let (sender, _) = bounded(1);
        let geometry = Arc::new(Geometry {
            vertices: vec![
                Vec3::new(-2., -2., -2.),
                Vec3::new(2., -2., -2.),
                Vec3::new(0., 2., -2.),
            ],
            indices: vec![0, 1, 2],
        });
        let far = Instance {
            id: 1,
            name: "floor".into(),
            matrix: Mat4::IDENTITY,
            geometry: geometry.clone(),
            ground: true,
            dynamic: false,
            cull_back: false,
            cull_front: false,
            uncertain_alpha: false,
        };
        let near = Instance {
            id: 2,
            name: "vehicle".into(),
            matrix: Mat4::from_translation(Vec3::Z),
            geometry,
            ground: false,
            dynamic: true,
            cull_back: false,
            cull_front: false,
            uncertain_alpha: false,
        };
        let sample = Sample {
            seq: 1,
            timestamp: 1,
            epoch: 1,
            camera: Mat4::IDENTITY,
            body: Mat4::IDENTITY,
            fov: std::f32::consts::FRAC_PI_2,
            instances: vec![near, far],
            sender,
            episode: 0,
            contact_count: 0,
            sampling_view: false,
            chassis_yaw: 0.,
            chassis: Mat4::IDENTITY,
            gimbal_angles: [0.0; 2],
            scene_generation: 0,
        };
        let (labels, ids, _) = raster(&sample, 8, 8);
        assert_eq!(labels[4 * 8 + 4], 6);
        assert_eq!(ids[4 * 8 + 4], 2);
        assert!(
            labels
                .iter()
                .zip(&ids)
                .all(|(label, id)| (*label == 0) == (*id == 0))
        );
    }
    #[test]
    fn near_plane_clips_crossing_triangles() {
        let p = clip_near(&[
            Vec3::new(0., 0., -1.),
            Vec3::new(1., 0., -1.),
            Vec3::new(0., 1., 1.),
        ]);
        assert_eq!(p.len(), 4);
        assert!(p.iter().all(|p| p.z <= -0.09999));
    }
    #[test]
    fn labels_distinguish_orientation() {
        assert_eq!(surface(Vec3::Y), 1);
        assert_eq!(surface(Vec3::new(1., 1., 0.)), 2);
        assert_eq!(surface(Vec3::X), 3);
        assert_eq!(surface(-Vec3::Y), 4);
    }
}

// Geometric regions are coarse contextual annotations, independent of surface class.
fn region_for_point(p: Vec3) -> u8 {
    if p.x.abs() < 1.5 && p.z.abs() > 5.35 && p.z.abs() < 7.51 {
        return if p.z > 0.0 { 1 } else { 2 };
    }
    if (p.x < -5.0 && p.x > -10.6 && p.z > 3.0) || (p.x > 5.0 && p.x < 10.6 && p.z < -3.0) {
        return 3;
    }
    0
}
