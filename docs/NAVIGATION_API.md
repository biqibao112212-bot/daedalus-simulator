# Navigation and offline terrain supervision — 1.5.0

Implementation branch: `release/navigation-1.5.0`. Linux x86_64. This is a
navigation research distribution, not a competition-eligible package. Default
presentation is headless; `--visible` opens the same offscreen RGB as a preview.
Normal Map (`armor`), Shooting Range, Energy Mechanism and Outpost remain native
scenes. Transport remains TCP v1 / SHM v7 / ABI r2 / Scene Control v2.

Coordinate erratum (added after packaging, no Release mutation): see
[NAVIGATION_COORDINATES.md](NAVIGATION_COORDINATES.md) for the legacy SDK
`world_frame=1` FLU basis, quaternion conjugation and conversion to OpenCV.
The +Y-up matrix conventions below describe the navigation exporter, not the
legacy SDK `ExposureState.*_world` arrays.

## Input and supervision boundary

An online visual-navigation consumer uses TCP RGB and actual local gimbal angles.
Its one-time initialization may provide position and optionally orientation. It
must not use SHM world exposure poses, offline camera/body truth, masks, depth or
instance IDs as online localization inputs. Legacy metadata retains its ABI;
this is a consumer data-flow restriction, not a security sandbox. Target/rune
truth counts stay locked at zero in the navigation distribution.

`DAEDALUS_NAVIGATION_OUTPUT=/absolute/new/directory` explicitly enables a separate
paired exporter for Normal Map. Other scenes remain usable through the standard
SDK but are not labelled by this terrain exporter. It does not require a TCP client. Both the saved RGBA bytes and
supervision snapshot come from the same GPU capture job. The identity is
`producer_epoch + frame_seq + timestamp_ns`, matching the ordinary image transport
when that exposure is delivered. TCP remains latest-only: an offline sample need
not have been delivered to an online client. No matching by wall-clock proximity
is permitted. The output directory must not exist; existing datasets are never
replaced. `frame.json` is written last and is the complete-sample commit marker.
Incomplete directories after interruption must be excluded.

Each committed sample contains:

- `rgb.rgba`: width × height × 4 bytes, row-major RGBA8.
- `semantic.u8`: width × height class IDs; see `terrain-taxonomy-v1.json`.
- `region.u8`: independently annotated contextual terrain region IDs.
- `instance.u32le`: width × height little-endian mesh primitive IDs, scoped to
  this frame and joined through `frame.json.instances`. These are not stable
  physical-object tracking IDs.
- `frame.json`: identity, dimensions, camera and vehicle-root truth, episode,
  contact count including floor support, instance paths and world transforms.

All matrices are column-major `T_world_from_local`, right-handed metres, +Y up.
The renderer camera looks down -Z with +X right, +Y up. OpenCV optical axes are
obtained with `diag(1,-1,-1)`. Pixel samples are `(x+0.5,y+0.5)` and the pinhole
principal point is `(width/2,height/2)`. The FOV is vertical radians. Truth body
pose is the dynamic root; chassis yaw is a child rotation, not root yaw.
`world_from_chassis_column_major` is the actual BASE global transform, whose
right/forward axes are exactly those used by navigation control. Offline frames
also include `gimbal_chassis_yaw_rad` and `gimbal_pitch_rad` from that exposure.

### Mechanical calibration without world pose

Use `navigation-kinematics.json` for navigation. In this distribution only,
`RuntimeState.gimbal_yaw_rad` and the exposure-history `gimbal_yaw_rad` are the
actual joint yaw **relative to the control chassis**, not root-local or world yaw.
Pitch remains the actual raw Rx joint angle. Read
`TalosMetadataReader::readExposureStateForFrame(image.header.source_sequence)`, require
the returned `timestamp_ns` to equal the image.header.capture_timestamp_ns and the SHM header
`created_ns` to equal its `producer_epoch`. Drop a frame if history has expired;
do not substitute latest state. Only take the two joint angles into online
localization; the other legacy exposure fields remain offline-only.

For column vectors, metres and right-handed rotations:

```
T_chassis_from_optical(q) = Ry(q_yaw) Rx(q_pitch) Trans(t) Rx(25deg) D
t = [-0.0018309999723, 0.194811643337, -0.191965559403] metres
D = diag(1,-1,-1,1)
```

The zero-angle pivot is coincident with the chassis origin (identity fixed
transform). Positive yaw rotates chassis -Z forward toward -X; pitch is not
optical elevation. With yaw=0 and pitch=-25deg, optical forward is chassis -Z
and optical down is chassis -Y. The fixed renderer-camera rotation quaternion
is xyzw `[0.216439577144,0,0,0.976296005227]`; D converts OpenCV optical axes.
The legacy `camera-calibration.json` numeric extrinsic rotation uses renderer
axes despite its historical `camera_optical` label: do not apply it directly
as an optical transform. Intrinsics remain unchanged.

`set_navigation_gimbal {"yaw_rad":0,"pitch_rad":-0.436332313}` sets a desired
chassis-relative yaw at application time and raw pitch (yaw within ±2π, pitch
within ±π). The camera is mechanically independent of the turning chassis:
without another gimbal command its root-relative orientation stays fixed, and
the observed chassis-relative yaw changes as the chassis turns. Existing UDP
commands retain their legacy root-local/degree conventions; prefer this new
operation for navigation. Episode initialization points the camera along the
specified chassis heading at the optical horizon. Detached sampling views have
no mechanical camera-to-chassis chain and must not use this calibration.

The label renderer projects actual exposure meshes with near clipping, material
face culling and perspective-correct z-buffering. It uses one sample per pixel,
matching the release's disabled MSAA. It conservatively writes ignore=255 over projected alpha-texture cutout and
translucent meshes, rather than assigning the potentially visible surface behind
them. RGB shadows and lighting do not change labels.

The first `scene-geometry.json` is a **snapshot** of actual visible mesh triangles,
including moving objects. It is useful for auditing labels but must not be used
as an unfiltered static planning map. The immutable static prior is
`maps/normal-map-v1.json` plus its hashed original GLBs. Preserve mesh hierarchy
transforms and multi-level geometry; never collapse tunnel/bridge geometry to a
single height at each X/Z. Render meshes are not all collision surfaces.

Capture starts after a three-second asset/physics warm-up. Default sampling is 1 Hz. `DAEDALUS_NAVIGATION_HZ=1..20` adjusts the requested
rate; a bounded queue drops whole paired samples when the writer falls behind.
`DAEDALUS_NAVIGATION_MAX_FRAMES=N` caps scheduled samples. Check the actual
committed count; neither requested rate nor sequence span proves delivered rate.

## SDK commands

Use installed `sdk/bin/daedalus_navigation SESSION OP [JSON_ARGS]` or C++17
`NavigationClient` / `SceneControlClient::request`. The SDK owns UDP framing;
consumers must not implement private sockets or SHM layouts. A session must be
created once. Command IDs must increase; replay/out-of-order navigation commands
are rejected. ACK carries command ID, session, application update frame, wall
clock timestamp and response status. Application update frame is not the TCP
exposure sequence. ACK means the controller accepted/applied its state; observed
physical displacement requires later RGB or isolated scoring truth.

```bash
CLI=/path/to/1.5.0/linux-x86_64/sdk/bin/daedalus_navigation
"$CLI" nav create_session
"$CLI" nav set_scene '{"scene":"armor"}'
"$CLI" nav get_vehicle_geometry
"$CLI" nav initialize_navigation_episode '{"x_m":-4,"y_m":1,"z_m":-3.8,"yaw_rad":0}'
"$CLI" nav set_chassis_velocity '{"right_mps":0,"forward_mps":1,"yaw_rate_rad_s":0,"ttl_ms":250}'
"$CLI" nav stop_chassis
```

For a continuous closed loop renew velocity at 10–50 Hz, with TTL 1–500 ms.
The input is chassis-local right/forward m/s and positive yaw about +Y in rad/s.
The controlled dynamic body follows an acceleration-limited horizontal velocity
servo: max speed 4 m/s, acceleration/braking 8 m/s², yaw rate 3 rad/s. Gravity,
collisions and vertical motion remain owned by physics. Commands do not move
range targets or prescribe a world path. Zero/stale commands brake; stopping
from 4 m/s may require about 0.5 s absent external forces. Session replacement
and scene resets cancel drive state. Navigation ownership suppresses keyboard
translation; gimbal commands continue independently.

`initialize_navigation_episode` is an explicit reset, never an online trajectory
command. It resets body velocity/root orientation and sets chassis yaw; it does
not claim collision-free placement or deterministic wall-clock timing. Allow
settling and verify the starting surface before collecting a sequence. Current
bounds: X ±14 m, Z ±8 m, root Y 0.3–3 m. Repeating initialization does not reset
all dynamic targets/rune phases; reset the scene first when these matter.

A detached view is only for dataset sampling (no flight dynamics):

```bash
"$CLI" nav set_sampling_view '{"x_m":0,"y_m":8,"z_m":6,"look_x_m":0,"look_y_m":0,"look_z_m":0}'
"$CLI" nav leave_sampling_view
```

Positions are bounded to X ±16, Z ±10, Y 0.3–20 m. Driving is rejected while the
sampling camera is detached. A sampling command stops the chassis and leaves the
vehicle body in place. Ground-mounted views resume on `leave_sampling_view`.
Aerial camera pose supervision does not assert an implemented UAV physics model.

## Capture and validation

```bash
DAEDALUS_NAVIGATION_HZ=2 DAEDALUS_NAVIGATION_MAX_FRAMES=100 \
  ./start-simulator.sh --navigation-output /absolute/new/run --performance
python3 tools/verify-navigation-capture.py /absolute/new/run \
  --manifest /absolute/new/run-manifest.json
# Optional PNG previews require Pillow:
python3 tools/verify-navigation-capture.py /absolute/new/run --png
```

The verifier checks byte counts, identity uniqueness, class IDs, instance joins,
background agreement and matrices. Its manifest computes SHA-256 per payload.
Never mix train/test splits by adjacent image frame alone: split by position,
viewpoint and episode to avoid near-duplicate leakage.

Terrain geometry clarification (CPU audit, no package mutation): see
[NORMAL_MAP_TERRAIN_AUDIT_ZH.md](NORMAL_MAP_TERRAIN_AUDIT_ZH.md) for exact
GLB face selectors, four short low-beam openings, measured clearance,
single-step edges and actual ramps. Region IDs are not structure-class labels.

## Geometry and rules

Development update (not part of the immutable 1.5.0 package): navigation builds
now provide a low-clearance test vehicle; see
[NAVIGATION_LOW_CLEARANCE.md](NAVIGATION_LOW_CLEARANCE.md). Its complete hull and
camera kinematics differ from the stock asset. Consumers must inspect
`get_vehicle_geometry`; stock 1.5.0 camera calibration is not valid for the new
profile. The dimensions below describe the stock vehicle.

`get_vehicle_geometry` publishes implementation dimensions, collision cylinder,
render rest-pose bounds and motion constraints. Armor plates add mesh colliders.
The current hull does not model full roof collision or wheels/suspension. Maximum
step height and slope are null until physical traversal tests establish them.
Use these limitations when constructing a conservative planner; do not interpret
render dimensions as a certified collision envelope.

The official RoboMaster hub, checked 2026-10-07, lists rule manual V2.2.0 dated
2026-08-07 and robot specification V2.0.0 dated 2026-06-26:
<https://bbs.robomaster.com/wiki/20204847/809871?source=7>.
The imported map is retained at its measured dimensions. Complete conformity to
all latest official dimension drawings has not been certified. The source GLB
and runtime collider definitions, identified by release hashes, are the exact
geometry authority for this simulator version.

## Validation status

Frozen implementation `518fc8f04e760cd745cc0cee6e7eb3abe2cb12a0` passed 218 Rust
unit tests and 8 SDK CTests on Linux x86_64 / RTX 4060 Laptop GPU. Clean-source
20-second measurements: performance 474.965 Hz main update, 199.985 Hz capture
submit, **0 Hz preview** with DISPLAY/WAYLAND_DISPLAY/WAYLAND_SOCKET removed;
visible 380.640 / 199.811 / 59.943 Hz respectively. Capture-submit throughput is
not a guarantee of client-delivered FPS or offline supervision throughput.

SDK/runtime acceptance: 0.935917 m actual drive, 0.0000275 m horizontal drift
after TTL braking, stationary body for 2/8/16 m sampling, all three native scene
switches and invalid-command rejection. Camera-chain maximum matrix error was
2.72e-7 across three gimbal poses at nonzero chassis heading. The SDK received
1,585 exact-exposure online frames, including 16 pairs with identical offline
joint angles; target/rune truth counts stayed zero. Forty complete RGB/mask pairs
passed checks and ground/aerial contours were inspected; one interrupted
uncommitted directory was reported and excluded as specified above.

The package includes `docs/performance-release.json` and an immutable file hash
manifest. No consumer click-to-goal success, maximum traversable step/slope or
trained-model accuracy is claimed by this interface.

## Navigation 1.6.0 sensor extension

See [measurement contract](NAVIGATION_SENSORS.md) for LiDAR/IMU history, SDK stream access, reset semantics and approximation limits. Default navigation vehicle is the low-clearance proxy with calibration v2. Sensor streaming is opt-in and is not simulator pose telemetry.
