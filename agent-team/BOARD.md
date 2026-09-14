# Daedalus Simulator board

## Current status

- `1.3.1-contest-r5` is packaged as the Linux x86_64 competition release at
  `/home/potato/Projects/仿真/releases/daedalus-simulator/1.3.1-contest-r5/linux-x86_64`.
  Its manifest source revision is `8474931` (retained locally as tag
  `release-source/1.3.1-contest-r5`), and all 43 manifest entries rehashed
  successfully. The immutable archive SHA-256 values are ZIP
  `0b081463e55025f4997e1f1ef43c52799193b765961dfa5c659e082bfb4e9826`
  and TAR.GZ
  `a17e278295cb8172f19548a689124a1223ce847f8a3058b33bb137fdf18cda4b`.
  Clean native Vulkan performance evidence at `704f16e` measured 416.667 Hz
  main update and 199.840 Hz capture submit, exceeding the 171.190/163.228 Hz
  gates. The package keeps SDK `1.3.1-contest-r4`, SHM v7 and ABI revision 2
  unchanged; it adds only the simulator-owned bounded contest referee.

- `1.3.1-contest-r4` is the next Linux x86_64-only competition package,
  sourced from commit `bb580f3`. It adds the participant-facing read-only
  `ContestClient::getLatestArmorHit()` API and the matching
  `daedalus-contest armor-hit` launcher command. A response only contains the
  latest valid, authoritative full-size vehicle-armor hit and its monotonic
  event ID; it does not expose misses, unhit armor, target pose or target
  enumeration. The source Release tests passed `218/218`, installed C++ SDK
  tests passed `8/8`, and the package launcher started the headless Vulkan
  Shooting Range then returned `has_hit=0 latest_event_id=0` before any shot.
  Clean exact-commit Linux performance evidence measured `420.868 Hz` main
  update and `199.937 Hz` capture submit, exceeding the 171.190/163.228 Hz
  acceptance minima. The immutable local package is retained at
  `/home/potato/Projects/仿真/releases/daedalus-simulator/1.3.1-contest-r4/linux-x86_64`.
  It is publicly published at
  `https://github.com/biqibao112212-bot/daedalus-simulator-contest-releases/releases/tag/1.3.1-contest-r4-linux`
  on branch `contest/1.3.1-contest-r4`; downloaded ZIP, tarball and manifest
  matched local SHA-256 values `4f93687d48e6ebf9aa838b1b749654b6cb2dfb7b9b1838b887fa72e1eb6f94af`,
  `e0ecea1f989ba3f2d2c70c2df398863e60ce0415e294dde673f8da1f85f9b106`, and
  `31a9c18da4fb245a619869396d2921a7cfe1a0ee0ddde307dbf390c0c5ce1329`.
  Prior r2 and every learning Release remain unmodified.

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
