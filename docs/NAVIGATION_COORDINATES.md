# Navigation 1.5.0 coordinate clarification

This is an additive documentation erratum for the immutable **1.5.0 Linux
x86_64** package, source `f8ff2581914be1aa88796ab5078b88e70e36c421`.
It does not change its binary, SDK ABI, assets, calibration or captured labels.
The navigation exporter and legacy SDK exposure fields use different coordinate
bases. Apply the conversions below only in isolated offline scoring; online
visual navigation continues to use RGB and actual joint angles.

## Frame identifiers and storage

`ExposureState.world_frame` uses these public SDK constants:

| Value | C++ constant | Meaning |
|---|---|---|
| 0 | `kGroundTruthFrameUnknown` | Unspecified; do not assume a basis |
| 1 | `kGroundTruthFrameRosOdom` | Fixed simulator world in ROS/FLU axes, +Z up |
| 2 | `kGroundTruthFrameChassisLocalRos` | Chassis-local ROS basis; not the basis of 1.5.0 ExposureState |

The 1.5.0 publisher sets **1**. `RosOdom` names the coordinate convention; it
is simulator world truth, not estimated/drifting odometry or the current
vehicle-relative frame. SDK position arrays are XYZ metres. Quaternion arrays
`*_quaternion_world_wxyz` are **w,x,y,z**, unit rotations mapping local vectors
to world vectors. A quaternion and its negation describe the same rotation.
Check `state_flags` for the respective pose: chassis bit 0, gimbal bit 1,
camera bit 2.

The navigation `frame.json` matrices are **column-major**, and map local
renderer/Bevy axes to Bevy world axes. Bevy world is +Y up. Renderer camera
local axes are +X right, +Y up, -Z forward; OpenCV optical axes are +X right,
+Y down, +Z forward. The SDK camera quaternion's **local axes are FLU**
(+X forward, +Y left, +Z up), not OpenCV optical and not renderer camera axes.
This local-axis conversion is why a world-only rotation conversion is wrong.

## Exact transforms

All equations use column vectors. Matrices displayed here are written by rows.
Let B be Bevy world, C the renderer camera, F the SDK world, L the SDK camera
local FLU frame, and O the OpenCV optical frame. Define:

```text
A = [ 0  0 -1 ]       D = [ 1  0  0 ]
    [-1  0  0 ]           [ 0 -1  0 ]
    [ 0  1  0 ]           [ 0  0 -1 ]

p_F = A p_B = [-z_B, -x_B, y_B]
p_B = Aᵀ p_F = [-y_F, z_F, -x_F]

R_F_from_L = A R_B_from_C Aᵀ       # quaternion in SDK ExposureState
R_B_from_C = Aᵀ R_F_from_L A       # renderer orientation in frame.json
R_B_from_O = Aᵀ R_F_from_L A D    # OpenCV orientation in Bevy world
R_F_from_O = R_F_from_L A D       # OpenCV orientation in SDK world
```

Here `A D` maps optical vectors into local FLU: `[x,y,z] -> [z,-x,-y]`.
Only the rotation changes when switching local camera axes; the camera origin
and its world position do not. Build the full homogeneous transform as:

```text
T_B_from_O = [ Aᵀ R_F_from_L A D    Aᵀ p_F ]
            [       0 0 0             1    ]
```

For example, SDK position `[4.0566,4.0007,0.086]` maps to Bevy position
`[-4.0007,0.086,-4.0566]`. This is a basis change with no added translation.
When converting the **chassis** quaternion, use the same conjugation
`R_B_from_chassis = Aᵀ R_F_from_chassisFLU A`, with **no D**. It matches
`world_from_chassis_column_major`, whose axes are control right/up/backward.
The physics root is a separate pose and cannot replace this chassis transform.

`gimbal_quaternion_world_wxyz` includes the legacy launch/camera alignment in
the publisher; it is not the raw yaw/pitch pivot quaternion. Use the documented
joint angles and `navigation-kinematics.json` for mechanical extrinsics, or the
camera pose above for offline camera scoring. Detached sampling camera poses
remain convertible by the same camera formulas, but have no mechanical chain.

## Reference conversion for an isolated scorer

```python
import numpy as np

A = np.array([[0., 0., -1.], [-1., 0., 0.], [0., 1., 0.]])
D = np.diag([1., -1., -1.])

def quaternion_wxyz_to_matrix(q):
    w, x, y, z = np.asarray(q, dtype=np.float64) / np.linalg.norm(q)
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

def sdk_camera_to_bevy_optical(position_xyz, quaternion_wxyz):
    T = np.eye(4)
    T[:3, :3] = A.T @ quaternion_wxyz_to_matrix(quaternion_wxyz) @ A @ D
    T[:3, 3] = A.T @ np.asarray(position_xyz)
    return T

# Offline navigation file, for comparison:
# T_B_C = np.asarray(frame['world_from_camera_column_major']).reshape(4, 4, order='F')
# T_B_O = T_B_C @ np.diag([1., -1., -1., 1.])
```

Match SDK and offline data by **producer_epoch, frame_seq/source_sequence and
exposure timestamp_ns/capture_timestamp_ns** before comparing. The SDK entry
point is `TalosMetadataReader::readExposureStateForFrame(source_sequence)`;
compare its timestamp and `readHeader().created_ns` against the image identity.
Reject expired/missing history, incompatible `world_frame`, invalid flags and
non-finite/zero quaternions. Do not match by nearest wall-clock time.

## Evidence and provenance

Implementation evidence at package revision:

- `src/talos/plugin.rs`, `M_ALIGN_MAT3`: A as written above.
- `src/talos/ground_truth.rs`, `to_ros_vec3` and `ros_rotation`: position A p,
  quaternion conjugation `q_A * q_B * inverse(q_A)`.
- The same publisher's camera block passes the capture camera GlobalTransform
  directly through that helper. The navigation exporter serializes that camera
  matrix without axis conversion. The chassis block uses actual BASE in the
  navigation profile.
- `sdk/cpp/include/daedalus_sim_sdk/talos_v1.hpp`: public constants, field order
  and unchanged ExposureState ABI.

Runtime evidence from the **installed immutable package** is recorded in
[evidence/navigation-1.5-coordinate-check.json](evidence/navigation-1.5-coordinate-check.json).
It compares independently obtained SDK exposures with the offline exporter at
three actual joint configurations and nonzero chassis heading. The report also
records the large error from intentionally omitting the right-hand A factor.
Raw scoring captures remain outside the Release tree. This verification does
not consume world truth in a navigation controller.

Surface-label note: 1.5.0 surface orientation classes use the source triangle's
signed winding normal; they are not guaranteed to be visible-side or upward
traversable-ground normals. Preserve originals when deriving research labels.
No reclassification or old-package modification accompanies this clarification.
