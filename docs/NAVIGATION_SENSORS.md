# Navigation 1.6.3 sensor measurements

Development contract, 2026-10-08. User approved the previously proposed sensor extension and a three-hour local GPU development window. This version uses the low-clearance vehicle and navigation mechanical calibration v2; it is not real MID-360 mounting geometry.

## SDK

`NavigationClient::configureSensors`, `sensorCalibration` and `sensors` wrap Scene Control v2. The packaged `daedalus_navigation_stream SESSION` accepts `OP JSON_ARGS` lines and prints one JSON result. Sensor and motion clients may run in separate processes. All simulator transport remains SDK-owned.

Operations: `configure_navigation_sensors {enabled:true,noise:true,seed:41}`, `get_navigation_sensor_calibration {}`, `get_navigation_sensors {epoch:0,after_imu_seq:0,after_scan_seq:0}`. Persist returned epoch and cursors; drain all IMU samples (up to 64/request) before advancing. `imu_gap` means the 512-sample ring overflowed. Reset/vehicle recreation changes epoch and clears history. Latest complete scan only, so scan-sequence gaps must be recorded; no hidden interpolation by the SDK.

No world pose, world velocity, object IDs, triangle labels or depth images are transmitted. Producer physics is used only to synthesize sensor measurements. Truth may go to the existing separate offline scoring channel.

## Coordinates and timing

Sensor/chassis right-handed axes are +X right,+Y up,-Z forward. Virtual LiDAR translation in chassis is [0,-0.151298,0] m; it rotates with the BASE chassis, independent of gimbal. IMU is at the chassis/root origin. RGB uses exposure-matched actual gimbal yaw/pitch and v2 optical conversion. The proxy sensor is an ideal point; its mount is not the real ~20cm installation.

`timestamp_ns` is UNIX wall-clock, same timestamp source as RGB exposures. `simulation_time_s` and measured `dt_s` integrate physics; wall scheduling is not an exact hardware clock. One sensor observation is generated per changed physics time in PostUpdate; catch-up ticks may be coalesced, explicitly reflected in dt. This is not a certified hardware-rate sensor simulator.

The IMU emits rad/s angular velocity and m/s² specific force R^-1(a_world-g_world), with g=[0,-9.81,0]. Stationary level reading is approximately [0,+9.81,0]. Noise enabled: gyro sigma .002 rad/s, accel sigma .04 m/s², small fixed offsets. No thermal or random-walk model.

Each scan has start/end wall and simulation times; points are [x,y,z,offset_sim_seconds] in the instantaneous sensor frame. Ego pose is interpolated within each physics interval, so point motion distortion is retained. Consumers deskew; no true trajectory accompanies points. Moving obstacle geometry uses the current collision snapshot, an approximation for within-tick motion.

## LiDAR approximation

360° horizontal, -7°..52° vertical; 0.10..40m range. Low-discrepancy angular sampling is not the manufacturer's non-repeating pattern. 20 rays per observed physics step, 25 steps/scan: nominal 5,000 rays/s and 10Hz at 250Hz; actual rate is measured and may be lower under load. This is deliberately lower than hardware point rate. Nearest collider return, no fabricated intensity. Optional range sigma .01m and 1% dropout. Own proxy envelope excluded; full physical sensor casing/self-occlusion, reflectivity, glass and multipath are not modeled. Missing ray is no return, not free-space truth.

Sensor sampling is explicitly enabled, off by default. Baseline simulator performance with sensors disabled does not certify throughput with sensors enabled. Runtime evidence must report enabled sensors and measured sample/scan rates separately.

## 1.6.1 sensor fidelity correction

Invisible `ArenaBoundary` containment walls have no RGB surface and now produce no LiDAR return. They still constrain physics; rendered scene geometry remains ray-testable. 1.6.0 included those invisible colliders, so cross-modal experiments from that version are not directly comparable. Online packets still contain no object IDs or world pose, and schema / wire ABI are unchanged. Consumer nominal geometry should not synthesize the invisible arena planes. This is a collision-geometry ray model, not a material-faithful optical simulation.

## 1.6.2 configurable measurement density

`configure_navigation_sensors` additionally accepts integer `rays_per_physics_sample` from 20 through 400. Omission keeps the previous 20-ray / nominal 5k-ray/s default. For example, 200 requests nominal 50k rays/s and 5k emitted rays per 25-sample scan. Calibration reports the selected count and nominal rate; actual measurement rate must be measured, since physics catch-up steps can coalesce. Range, FOV, timestamps, distortion, noise and occlusion rules are unchanged. Invalid density fails before changing configuration. This does not claim manufacturer-pattern fidelity or 200k points/s hardware equivalence.

## 1.6.3 complete high-density scan reads

Measurement packet schema is now `daedalus.navigation-sensors/2`. A poll returns at most16 IMU samples and512 scan points to stay below the Scene Control datagram limit. Scan metadata adds `point_offset`, `total_points`, `next_point_offset` (null at completion). Follow `get_navigation_scan_chunk {epoch,scan_seq,point_offset}` using SDK `NavigationClient::scanChunk` or the packaged stream adapter until all points have arrived. Each chunk repeats scan identity and timing; consumers must validate these and count/order before processing a scan. Eight complete scans are retained. Expired sequences, invalid offsets and stale epochs fail explicitly. Never advance after_scan_seq on a partial scan. On epoch/error discard the partial assembly. Consumers needing schema1 must remain on older immutable releases;1.6.2 high-density reads can exceed UDP payload size and are superseded by this version. No world pose/object identity is added.
