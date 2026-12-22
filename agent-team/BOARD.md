## Active 1.6.1 sensor consistency fix (2026-10-09)

User extended local GPU development through 08:42 CST. 1.6.0 immutable package completed previously (56 manifest files; source 5dc12bd). Native fusion testing exposed LiDAR returns from invisible ArenaBoundary containment walls. Fix excludes those entities only from sensor rays, preserving physics; schema/ABI unchanged. Clean committed-source build, tests and performance/package validation remain required. Unrelated radar-capture work in canonical checkout is owned elsewhere and must not be included or reset.

# Daedalus Simulator board

## Current 1.6.0 fusion-sensor delivery (2026-10-08)

- User approved prior sensor proposal and local GPU window 19:18–22:18 CST.
- Added SDK LiDAR FOV approximation and IMU history. Runtime stationary/rotation/
  stop checks passed, gyro at requested .4 rad/s measured .3993; gravity ~9.80,
  no IMU ring gaps, reset epoch changed. Nominal 250Hz, observed 224–250Hz.
- Rust 223/223 and SDK CTest 8/8 passed. Source runtime smoke is not package
  acceptance; clean-source performance and immutable packaging remain next.
- Low-clearance change committed as 768e291. Old 1.5.0 package is preserved.
- Public sensor limitations: 5k emitted rays/s approximation, own proxy collider
  excluded, no material optics, sample coalescing explicit. No online world pose.

## Completed low-clearance development (2026-10-08)

- Implemented a navigation-only closed collision envelope, lowered camera and
  explicit calibration v2. Stock GLB and formal 1.5.0 package remain immutable.
- CPU validation: 3/3 passed. Actual GROUND_DENSE physics crossed both outer
  openings with a closed roof collider, no vertical position override, and <5cm
  lateral departure. Evidence: docs/evidence/navigation-low-clearance-cpu-20261008.json.
  This fixture excludes other assets and localization/navigation.
- 19:18 CST user reopened local GPU use and approved a three-hour local fusion
  development window. Complete the prior commit/performance gate, then implement
  the proposed public LiDAR/IMU extension. AutoDL is asset storage without GPU.
- Formal new-version calibration, render and closed-loop acceptance are outstanding;
  source changes must not be represented as a certified new Release.
- Retention: decisions in these three private context files; public geometry docs
  and CPU evidence stay owner-controlled. Existing GLBs/releases/captures are
  protected. Current build/log outputs are reproducible; no assets were deleted.

## Completed 1.5.0 navigation release

- Branch `release/navigation-1.5.0` from `48240c3` (contains main); user approved
  simulator changes and latest RM2026 rule references. Existing untracked TeX,
  output and tmp remain untouched.
- Development runtime passed actual controlled-body drive: 0.933 m displacement,
  zero measured horizontal drift after command timeout; detached views at 2/8/16 m
  kept body position unchanged; SDK switched all three requested native maps.
  Evidence: `/home/potato/Projects/仿真/runtime/navigation-1.5-dev/smoke-b.json`.
- Frozen implementation `518fc8f0`: Rust 218/218, SDK 8/8; clean-source headless
  474.965/199.985/0 Hz main/capture/preview with DISPLAY and Wayland removed;
  visible 380.640/199.811/59.943 Hz. Evidence in runtime/navigation-1.5-acceptance.
- Source acceptance: actual drive 0.935917 m, TTL drift 0.0000275 m; 40 committed
  pairs, 1 interrupted sample excluded; 1,585 SDK exposures and 16 exact offline
  matches. Mechanical chain max matrix error 2.72e-7; real BASE chassis truth,
  chassis-relative joint yaw and explicit optical calibration now public.
- Completed: immutable 1.5.0/linux-x86_64 at formal release root; package source
  `f8ff2581914be1aa88796ab5078b88e70e36c421`, binary SHA-256
  `8b408da1f77b577ec123def0018042b4e10268d188b959ea3dc5ba76cae7ebd5`.
  All 53 payload hashes and both archives verified. Default launcher (no mode
  flag) passed without display environment: 0 Hz preview, 1,588 SDK exposures,
  41 complete pairs/no incomplete samples, 16 exact joint-angle matches,
  0.934097 m drive, zero measured timeout drift, max chain error 3.14e-7.
  Evidence: runtime/navigation-1.5-acceptance/package-{integrity.json,runtime/}.
- No consumers edited or version locks advanced. Old releases and all datasets
  preserved. Clean frozen archives/indexes and verification binaries are current-
  task reproducible temporaries; raw frames/masks and formal archives protected.
- Truth limits: mesh primitive instances are frame-scoped; contextual region masks
  do not prove traversability; opaque geometry labels ignore alpha surfaces.
  Step/slope capability and full official-drawing conformity remain uncertified.
- Retention: paired development captures under runtime are protected; no cleanup
  or edits to prior releases/models/consumers. Public docs/contracts are resources;
  this context holds private decisions, not cross-repository delivery copies.

## Coordinate clarification after 1.5.0 packaging

- Public docs/evidence added without modifying the immutable package: 1,601
  SDK frames, 16 exact offline matches verify world_frame=1, camera/chassis
  two-sided basis conversion and camera optical conversion. Source/raw evidence
  under runtime/navigation-1.5-coordinate-check; protected captures retained.
- No consumer edits or cross-thread messages; consumers can use public docs.

## CPU-only terrain audit for Argus Vision

- Constraint: no local GPU simulator runs; consumer empirical work is on AutoDL.
- Added public NORMAL_MAP_TERRAIN_AUDIT_ZH.md, CPU NumPy audit utility and exact
  GLB face-selector JSON. GROUND_DENSE: 22 primitives / 96,609 triangles; 26
  conservative features. Four short overhead openings verified by point segments.
  Outer internal clearance ~0.25 m (south boundary lip can reduce to 0.183 m);
  inner slope-dependent clearance 0.258819–0.325806 m. Single-step risers are
  0.20 m. No multi-step staircase or periodic undulating-road positives asserted.
- Eight octagon crossing probes were blocked; this does not exclude all possible
  routes. Keep those undersides unconfirmed as through-passages.
- Independent trimesh CPU decoding agreed to 7.11e-15 m. No implementation,
  package, old labels, consumers or models changed. Public docs/script/JSON are
  retained resources; runtime/navigation-terrain-cpu-audit contains reproducible
  current-task analysis. Formal packages and existing data remain protected.

## Current status

- `1.4.0-learning-r2` fixes the learning mode parser that treated an explicit
  `performance` value as Visible. Source commit `e3a3d5c` is on
  `release/learning-linux-1.4.0`. Default and explicit performance launches now
  run persistently in the background without a window; only `--visible` opens
  a window. The runtime smoke removed DISPLAY/WAYLAND_DISPLAY/WAYLAND_SOCKET,
  observed zero X11 windows and zero preview presentations, received consecutive
  1440x1080 RGBA frames, applied SDK aim, switched Shooting Range to large Energy,
  verified learning truth and its opt-out, and survived SIGHUP. Visible smoke
  opened a real 2560x1440 window and continued the same SDK flows.
- Rust Release tests passed `216/216`; C++ SDK CTest passed `8/8`. Native clean
  source evidence at `benchmarks/1.4.0-learning-r2/performance-release-linux.json`
  records `448.761 Hz` main update, `199.893 Hz` capture submit and `0 Hz` preview
  over 20 seconds on Ubuntu/RTX 4060. This is a machine-specific observation.
  Validation used an exact clean Git archive of `e3a3d5c` and its matching native
  artifacts, preserving the user's untracked TeX/output/tmp files in place.
- The new immutable local package is
  `/home/potato/Projects/仿真/releases/daedalus-simulator/1.4.0-learning-r2/linux-x86_64`.
  Its source is `e3a3d5c`; all `43/43` manifest hashes and both archive integrity
  checks passed. The packaged launcher also passed no-display startup, SDK
  image and truth checks. SDK remains `1.4.0-learning-r1`, TCP v1 / SHM v7 / ABI r2.
  ZIP SHA-256: `49b27877416c50ba2b5f33563ba1419d1b6b455ef9acd8f8d59806b3741c1f89`.
  TAR.GZ SHA-256: `bee7c582e226380797e0fa48a6bfd66d25f50ba3f769ff99b376cfdd68107eba`.
  Prior packages remain unchanged. This r2 package is local, not a GitHub binary Release.
- The existing source repository
  `https://github.com/biqibao112212-bot/daedalus-simulator` is PUBLIC under the
  user's explicit 2026-09-22 instruction. All four origin branch histories were
  scanned (1,563 text blobs) with no common credential-pattern hits or protected
  ML/dataset paths found. Source attribution and AGPL-3.0 remain intact; the
  user's unrelated untracked documents and runtime artifacts are not pushed.
- Retention: conclusions are in the owning context, code/docs and benchmark
  summary are public resources, formal r1/r2 releases are protected, and the
  task's source archive/staging links are reproducible temporary artifacts.
  Runtime reproduction logs and smoke results remain under
  `/home/potato/Projects/仿真/runtime/learning-headless-before-xvo98vhb`.

- `1.4.0-learning-r1` is a Linux x86_64-only learning distribution on
  `release/learning-linux-1.4.0`, derived from the final contest-r2 source
  lineage (`8bdb184`) and packaged from `2983e553`.  Its protected local
  package is at
  `/home/potato/Projects/仿真/releases/daedalus-simulator/1.4.0-learning-r1/linux-x86_64`,
  and its public download page is
  `https://github.com/biqibao112212-bot/daedalus-simulator-contest-releases/releases/tag/1.4.0-learning-r1-linux`.
  It shares the release repository under dedicated branch
  `learning/1.4.0-learning-r1`; competition assets/tags remain unchanged and
  `1.3.1-contest-r2-linux` remains that repository's Latest release.  The package
  declares `distribution_profile=learning`, `competition_eligible=false`, and
  `future_truth_included=false`, exposes truth by default only through the
  existing frame-synchronised SDK reader, and keeps the contest input/scenes.
  Its Rust learning and contest-lock regression suites, Release build, and
  installed C++ SDK CTest `8/8` passed; the package ZIP/TAR integrity checks
  passed.  Runtime smoke on Ubuntu/RTX 4060 received Shooting Range truth
  (`3` targets), switched to Energy (`1` target, `2` runes), and verified the
  opt-out (`DAEDALUS_LEARNING_TRUTH=0`) returns zero target/rune truth.  The
  old local `1.4.0-learning` draft is retained unmodified and superseded.

- Formal performance evidence was explicitly skipped for `1.4.0-learning-r1`;
  the package contains `docs/PERFORMANCE_NOT_MEASURED.md` and must not be used
  for a performance-baseline claim.

- `1.3.1-contest-r2` is published as a separate Linux x86_64-only revision at
  `https://github.com/biqibao112212-bot/daedalus-simulator-contest-releases/releases/tag/1.3.1-contest-r2-linux`.
  It is built from source commit `8fd0558`; its archive manifest contains 43
  files, both archive formats passed local integrity reads, and a tarball
  downloaded back from the public Release has SHA-256
  `b3574cfb537142aaea8b2c5594bc46f767f299f1ce5322cf48742007f2823377`.
  Simulator contest tests and all 8 installed C++ SDK tests passed. It fixes
  SDK commands in manual mode, removes the legacy auto-aim/bridge HUD fields,
  and classifies target hits against full-size armor plates only. The prior
  `1.3.1-contest-linux` Release is preserved unchanged but superseded.

- The publisher explicitly waived **formal r2 performance verification** for
  this release. The package has no performance-evidence JSON and instead
  contains `docs/PERFORMANCE_NOT_MEASURED.md`; do not make a performance
  comparison or baseline-acceptance claim from r2. `package-release.sh`
  requires the named `--skip-performance-validation` override for this state,
  so a normal package still requires clean benchmark evidence.

- Contest branch `release/contest-linux-1.3.1` is implementing the Linux-only
  `1.3.1-contest` package. Its C++ client, constrained scene control and
  participant launcher passed clean Release Rust validation and SDK CTest
  `8/8`. Its high-performance Vulkan gate measured `349.598 Hz` main update
  and `197.772 Hz` capture submit against the 171.190/163.228 Hz acceptance
  minima. The final Linux package is at
  `/home/potato/Projects/仿真/releases/daedalus-simulator/1.3.1-contest/linux-x86_64`;
  its manifest rehash passed `43/43`, and its package source is `74fd730`.
- Contest runtime now defaults to direct participant vehicle control and no
  longer displays unsupported F-key controls: WASD/left Shift movement,
  arrows/right mouse gimbal, and Space firing are live; automatic aim is off
  at startup so manual gimbal input owns the controlled vehicle. Q/E turns the
  chassis in Shooting Range and switches small/large rune mode in Energy.
- Package-runtime acceptance passed on Ubuntu/RTX 4060: the default visible
  launcher opened an actual 2560x1440 X11 Vulkan window; the installed C++ SDK
  read a 1440x1080 TCP frame, sent aim/fire, and switched both allowed scenes.
  A focused X11 Right-arrow injection changed the observed gimbal yaw from
  `0.0000°` to `-85.6756°`, proving the released keyboard input path is live.
- Energy-scene visual acceptance now starts the vehicle on the flat west apron
  rather than the central ramp, locks the root body against overturning, and
  uses the range-proven initial camera pitch. The SDK reports `63°` initial
  pitch and an X11 capture shows the energy mechanism in view. The HUD uses
  ASCII English controls because the packaged default font has no CJK glyphs.
- Package-runtime acceptance on Ubuntu/RTX 4060 passed: `daedalus-contest`
  started visible Shooting Range, created an actual 2560x1440 `daedalus` X11
  window, reported `1.3.1-contest` / Vulkan / RTX 4060, returned RGBA32
  1440x1080 TCP frames, applied a C++ SDK gimbal command, then switched to
  large Energy Mechanism. The desktop lacks
  the screenshot tools required for a PNG capture, so the saved proof is the
  command/runtime evidence rather than a screenshot asset.
- `daedalus-contest start` defaults to visible Vulkan rendering for the
  competition. `--performance` is the explicit opt-in headless mode.
- Selecting large Energy through the C++ contest SDK now leaves the simulator
  in its live large-rune state machine rather than applying a frozen empty
  target snapshot: it starts with two active leaves, advances after hits and
  recovers through its timeouts.
- Package-runtime acceptance after the lifecycle fix passed on Ubuntu/RTX 4060:
  the visible 2560x1440 X11 Vulkan window stayed open through Energy →
  Shooting Range → Energy, while the installed C++ SDK received 1440x1080
  RGBA frames before and after the switches. The host has no desktop key
  injector, so Q/E is covered by the contest input unit tests and the visible
  scene-specific HUD rather than an artificial X11 key event.

- Linux x86_64 Release `1.3.1` is packaged at
  `/home/potato/Projects/仿真/releases/daedalus-simulator/1.3.1/linux-x86_64`.
  Its default-off Release collector now owns raw full-frame export; consumers
  must use `--save-rgba-frames --until-eof` and validator
  `--require-raw-frames`, not a copied TCP implementation.

- Windows x86_64 Release `1.3.0` remains accepted and immutable at
  `D:\仿真\releases\daedalus-simulator\1.3.0\windows-x86_64`, manifest
  source `2bce032ebcc55bfc4cfa0e6e793802a55ea22c70`.
- Linux `1.3.0` native build and runtime validation passed on Ubuntu x86_64 /
  RTX 4060. Vulkan high-performance mode reached `316.921 Hz` main update and
  `199.321 Hz` capture submit; visible Vulkan reached `282.194 Hz` main,
  `197.436 Hz` capture and `59.829 Hz` preview.
- The Linux high-performance acceptance line for `1.3.0` is the accepted
  Windows evidence: at least `171.190 Hz` main update and `163.228 Hz`
  capture submit. Visible mode is measured and retained separately.

- Package scenario acceptance covers both Energy modes: Q/E select small/large
  for normal local use, while C++ RuneScenario can apply either rules-driven
  motion or a stopped five-leaf state made only from the four supported visual
  appearances. The installed package accepted a static small scenario and a
  rule-driven large scenario, then completed Energy to Shooting Range to Energy
  switching while returning a 1440x1080 frame from the RTX 4060 Vulkan runtime.

## Freeze and blockers

- Never overwrite or mutate any existing formal Release, especially `1.2.1`.
- Retain only one repository-local build: the currently usable Linux x86_64
  Release binary plus its matching Linux SDK build/install. Reuse an exact
  stamped build; never accumulate Windows, debug or prior-revision products.
- The accepted Windows package is immutable. Labels, TCP identity ledgers, raw
  RGBA, successful/failed experiment sessions, and prior failed packages are
  protected assets and remain retained.
- The former Linux packager incorrectly validated a Windows `.exe` evidence
  path. A platform-specific Linux measurement/evidence path is now being
  validated before any package is created.

## Ordered next steps

1. Linux `1.3.0` has been packaged at the version/platform-scoped location,
   rehashed 54/54, and package-smoke-tested at `198.849 Hz` capture / `249.811
   Hz` physics on the selected NVIDIA Vulkan device.
2. The immutable Linux `1.1.1` package rehashed 47/47 and its package SDK TCP
   consumer received `197.288 FPS` for 15 seconds on this host. This is a
   same-host startup/data-plane observation, not a revision of its AutoDL
   baseline or a cross-machine regression claim.
3. The immutable 1.3.0 Linux package source is `ee39776`; do not overwrite it.
   The new immutable 1.3.1 Linux package source is `d7637d0`; later
   documentation-only context commits do not alter either package binary or
   evidence hash.
4. 1.3.1 full-frame export passed source Rust `196/196`, SDK `7/7`, a clean
   20-second Linux performance gate (`357.044/198.468 Hz` main/capture),
   package integrity, and a package-runtime raw-frame/label smoke. Consumers
   may now update only through its release manifest and SDK contract.

## Validation still required

- Windows and Linux package integrity/runtime checks are complete. `pwsh` and
  three X11 development headers are unavailable on this host without sudo
  credentials, so the PowerShell compatibility script was not rerun locally;
  native Rust/SDK/format/clippy validation did pass.
- Strict workspace clippy remains pre-existing frozen-baseline debt and is not
  a Release gate: `crates/exact` range-loop and `talos-ipc` derivable-Default.
- Build-retention validation must show no repository-local build directory
  outside `target/x86_64-unknown-linux-gnu/release` and
  `build/release/linux-x86_64`; the build script must reuse a matching stamp.


## Source repository sync (2026-12-22)

- User requested updating the public Daedalus simulator source repository.
  Publish `release/navigation-1.5.0` from navigation 1.6.3 implementation
  `bc86b520`, plus this README/context checkpoint; fast-forward the contest
  and multiplatform source branches to their existing local heads. Learning
  r3 is already synchronized on its independent branch.
- `main` has five independent 1.0.3 integration commits, including fire-rate
  and headless-loop changes. Keep that source lineage intact; update its README
  version index separately. No force-push or unvalidated cross-line merge.
- Navigation README now identifies each product line, 1.6.3 sensor chunking,
  the Linux build/launcher and current SDK/image contracts. Preserve 3SE and
  upstream attribution and AGPL-3.0.
- Reuse existing version-bound Release/runtime evidence; this synchronization
  changes documentation only and does not establish a new binary Release or
  performance result. New unpublished history was checked for common credential
  patterns and protected/bulk artifact paths (144 blobs, no findings).
- Retention: this sync decision belongs in the owning context; source, SDK and
  version guides are public resources. Existing formal Releases, models and
  captures remain protected. Pre-existing unstaged radar/SRTP work, TeX drafts,
  output/tmp and unrelated context hunks remain local and are excluded from
  this publication checkpoint. No temporary source checkout or build was made.
