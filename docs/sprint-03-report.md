# Sprint 03 report: Aircraft Models & Animations

Status: **03.1 done** (baseline, art direction, design lock), accepted by Daniel on 2026-12-23. 03.2 not started.

## 03.1 Repository, aircraft art direction and design lock

Start: `main` at `223c54b` (`v0.0.2`), working tree clean. No game code, tuning value or shipped asset was
changed in 03.1.

### Result

| Document | Content |
|---|---|
| [aircraft/design-lock.md](aircraft/design-lock.md) | Look, proportions, colours, sheet with all views |
| [aircraft/asset-contract.md](aircraft/asset-contract.md) | Folders, axes, node names, pivots, movement, budget, export |
| [aircraft/references.md](aircraft/references.md) | Sources with creator, date, licence and purpose |
| `art/aircraft/f14/source/`, `art/aircraft/f16/source/` | The two CC0 base models, unchanged |
| `tools/baseline_aircraft.txt` | Scripted 25-second comparison flight |

### Decisions

- **Finished models instead of modelling from zero.** Daniel suggested this on 2026-12-23. Base is a CC0
  pair by mgg8. This changes 03.2 and 03.3 from "model" to "clean up, cut, reduce, paint".
- **The current F-14 stays until 03.5.** It is CC BY and usable, but carries real NAVY, squadron and
  national markings and has missiles modelled in.
- **Movement stays procedural** in Bevy. No animation clips in the GLB.

### What the repository had

- Rust 2024, rustc 1.99.1, Bevy 0.20.1 (locked).
- The aircraft entity carries flight state; the GLB scene is its child. `rig_model` in `src/effects.rs`
  finds `body`, `wing_l`, `wing_r`, `stab_l`, `stab_r` by name and moves them every frame.
- Nose -Z, right +X, up +Y, 1 unit = 1 metre, no correction transform.
- Positions of nozzles, wing tips and lights are constants in `src/effects.rs`, tied to the current file.
- Current `f14.glb`: 19,830 triangles, 3 materials, 1.9 MB, wings stored at 68 degrees.

### Baseline

![Baseline v0.0.2](aircraft/baseline-v0.0.2.jpg)

Repeat it with the commands in `tools/baseline_aircraft.txt`. The ten full-size screenshots of each run are in
`screenshots/aircraft_baseline_nvidia` and `screenshots/aircraft_baseline_radeon` (git-ignored).

Framework Laptop 16, Ryzen AI 9 HX 370, Fedora 45, release build, 1920x1080, VSync off, hidden KWin window:

| GPU | Section | Average | Median | 99 % | Max |
|---|---|---|---|---|---|
| RTX 5070 Laptop | chase over sea | 113.0 fps | 7.00 ms | 22.65 ms | 53.46 ms |
| RTX 5070 Laptop | chase over forest | 109.8 fps | 8.26 ms | 24.80 ms | 33.23 ms |
| Radeon 890M | chase over sea | 85.3 fps | 9.39 ms | 28.26 ms | 57.68 ms |
| Radeon 890M | chase over forest | 66.8 fps | 14.03 ms | 33.83 ms | 40.21 ms |

**Do not use these times as a performance reference.** Two other programs used several CPU cores
during the run, and the laptop was in its power-saving profile. 03.5 needs a clean run before and after.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 74 passed, 1 ignored |
| `cargo build --release --locked` | PASS |
| Scripted flight on both GPUs, screenshots viewed | PASS, no errors |
| Base models open in Blender 5.3 | PASS |
| F-14 wings cut and turned from 68 to 20 degrees | PASS as a test; inner trailing edge must be added |
| Export and re-import of names, pivots, empties and axes | PASS |
| New model loaded in the game | NOT RUN, part of 03.5 |
| Radeon 780M, Windows, gamepad | NOT RUN |

### Acceptance of 03.1

| Point | Result |
|---|---|
| Prototype and tests checked | PASS |
| Design lock, source manifest, folder and naming policy, animation and transform convention in English | PASS |
| Views and allowed sources traceable | PASS; no true rear drawing exists, see `references.md` |
| Baseline reproducible | PASS for the pictures, frame times only provisional |
| No change to Sprint 02 behaviour | PASS |

### Open points

1. 13 parked F-14s on the airfield and the carrier use the old model and paint. They will not match
   the player's jet after 03.5. Agreed with Daniel on 2026-12-23: derive them from the new model after
   03.5. No package covers this yet.
2. The licence of the base models is stated on Sketchfab, the files came from the author's own site.
   Download both once from Sketchfab before a public release.
3. The F-16 is half as wide as the F-14 on screen. Whether that is too small shows in 03.5.
