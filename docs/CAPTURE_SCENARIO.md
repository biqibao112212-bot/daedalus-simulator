# Learning capture scenario API v1

Simulator/SDK 1.4.0-learning-r3 adds set_capture_scenario, get_capture_scenario and reset_capture_scenario to Scene Control v2. Only the learning distribution accepts these operations; set/reset require Shooting Range with no pending scene/scenario change. Invalid input is rejected atomically. The image TCP v1, SHM v7 and ABI r2 are unchanged.

Use SceneControlClient::setCaptureScenario(CaptureScenario) or the ContestClient facade. The C++ encoder and JSON schema ship in this Release. create_session is required. Set is an absolute configuration, never an incremental offset. The response data contains accepted settings, revision and applied state. ACK is delayed until both source-camera/lighting and target transforms have been applied; applied_frame_seq identifies a completed pose snapshot at or after application. Collectors must ignore older queued images and match image/truth/labels by producer_epoch, frame_seq and timestamp_ns. Camera pose and labels come from the actual exposure; requested coordinates are not a replacement for measured output.

## Coordinates and limits

All world positions/directions use the existing SDK FLU world convention: x forward, y left, z up, metres. Position bounds are |x,y|<=30m and 0<=z<=3m; camera z must be>=0.05m. Target rpy=[roll,pitch,yaw] is composed Rz(yaw)*Ry(pitch)*Rx(roll) in that world basis, angles in[-180,180] degrees. The camera looks at camera_look_at_world_m with world-up z; camera_roll_deg rotates about its forward ray. A vertical look direction uses a nonparallel fallback up vector. Look-at distance must be>=0.05m. Intrinsics, projection, 1440x1080 pixel grid and fixed sensor exposure setting remain unchanged.

Ambient brightness uses Bevy GlobalAmbientLight brightness units in[0,5000]; directional illuminance is lux in[0,200000]. RGB values are linear settings supplied as sRGB Color inputs in[0,1]. light_direction_world is the direction of ray travel and is normalized internally. shadows controls real directional shadow rendering. In this opt-in fixture, previously unlit StandardMaterial surfaces become PBR-lit so scene illumination changes affect them; their original flags and light settings are restored on reset. Emissive materials retain their emission. This is rendered scene lighting, not a pixel brightness filter; radiometric/real-camera fidelity is not calibrated by this API.

## Fixture semantics and resets

The camera is an explicitly detached 3D capture fixture. Moving its world pose changes actual perspective and occlusion; it does not simulate a mechanically valid gimbal mount or a navigation controller. The existing same-exposure camera world pose is authoritative. Gimbal/muzzle observations remain their physical entities, and the camera-from-gimbal mechanical chain is invalid while the fixture is enabled; do not substitute mechanical calibration for the measured fixture camera pose.

Target3 uses its original mesh, marker dimensions and kinematic collision hierarchy. Setting a target pose also resets its prescribed-motion origin and wall-time motion phase; subsequent public range-motion commands move around that configured origin. Heights and roll/pitch are actual 3D transforms, but prescribed elevated targets are sampling fixtures, not terrain/suspension physics. Reset restores the original target spawn/orientation, lighting and ordinary source-camera following. New sessions and scene resets also clear the fixture. Other vehicle identities are not enabled by this version.

seed is a configuration identifier. A collector may deterministically expand a seed into all explicit settings; the simulator itself adds no hidden randomization and does not promise bitwise GPU/image determinism or reset the scene animation clock. Reproducibility claims must record actual exposures, accepted configuration and source/asset hashes.

## Explicit fidelity boundary

Runtime capabilities, release.json and SDK contract advertise physical_exposure_integration=false and physical_motion_blur=false. No shutter integration, sensor gain/noise, rolling shutter or physical motion-blur model is introduced. Offline brightness/noise/blur augmentation may be used for training if separately labeled; it is not physical-camera validation. Online input remains RGB and permitted camera metadata. Ground truth and exact-corner exports are only supervision/scoring inputs, never detector/PnP/predictor inputs.

Normal operation remains headless/performance with offscreen capture. This learning feature is unavailable in contest distributions and adds no inference upload or target-truth injection endpoint.

Reset reports `camera_mode=mechanical_follow_camera`; active fixtures report
`detached_capture_fixture`. Finite input vectors whose squared magnitude
overflows f32 are rejected before normalization. The SDK header version is
`1.4.0-learning-r3`, matching the release contract; CMake uses numeric 1.4.0.
