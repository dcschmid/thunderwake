# Sprint 03 report: Aircraft Models & Animations

Status: **03.1 done** (baseline, art direction, design lock), accepted by Daniel on 2026-12-23.
**03.2 done** (F-14 model), accepted by Daniel on 2026-12-23.
**03.3 done** (F-16 model), accepted by Daniel on 2026-12-23.
**03.4 done** (moving parts), accepted by Daniel on 2026-12-23.
**03.5 done** (both jets in the game, own flight values), accepted by Daniel on 2026-12-23.
**03.6** not run on its own; its checklist was worked through in 03.7.
**03.7 done** (aircraft improved at Daniel's request, mini-release), `v0.0.3` accepted by Daniel on 2026-12-24. Sprint 03 is finished.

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

## 03.2 F-14 master model

Start: `main` at `8715fb3`, working tree clean. No game code, tuning value or shipped asset was changed.

![Contact sheet](aircraft/f14-contact-sheet.jpg)

### Result

| File | Content |
|---|---|
| `tools/build_f14.py` | Builds mesh, UVs, textures, `.blend` and GLB in about 15 seconds |
| `art/aircraft/f14/f14.blend` | Editable source: collections `airframe`, `moving_parts`, `anchors` |
| `art/aircraft/f14/f14_basecolor.jpg`, `f14_orm.jpg`, `f14_normal.png` | Texture set, 2048 px |
| `art/aircraft/f14/f14.glb` | Static export, 21,136 triangles, 2 materials, 1.96 MB, no animation |
| [aircraft/f14-contact-sheet.jpg](aircraft/f14-contact-sheet.jpg) | All views, rendered from the exported GLB |

### Decision: own mesh instead of the downloaded model

03.1 chose a CC0 model as the base after comparing length and span only. The full outline comparison in 03.2
showed that its front fuselage sits about 0.5 m too high and that engine housings, gloves and stabilators are
off. Correcting that would have meant rebuilding most of it. The new mesh follows the measured drawing.

### Correction rounds

1. **Blockout against the drawing** (top, side, front): fuselage, engine housings, gloves, wing slot.
2. **Textured model against drawing and photos:** rear deck lowered between the engines, tail end closed,
   intake roof cleared, rudder axis put on the real hinge line, canopy and all tips rounded.
3. **Measured check:** 10 of 108,054 hits went through an open ring, 2.5 cm wide, between engine housing
   and nozzle. It could not be seen in the renders. Closed; the repeated check found none.

The overlay on the NASA drawing is kept locally (`art/aircraft/references/f14-overlay-sprint-03.2.jpg`), because the
repository does not redistribute the drawings.

### Checks

| Check | Result |
|---|---|
| Length, span, stabilator span | 18.86 / 19.54 / 9.97 m, equal to the targets |
| Outline over the drawing, top and side | PASS, judged by eye: about one line width, except small antennas and the wing tip, which is about 0.2 m longer because the table span counts |
| Outline over the drawing, front | PASS with the known 0.16 m offset of the drawing |
| `.blend` copied to another folder, opened, edit mode, textures found | PASS, relative paths |
| GLB re-imported: names, parents, pivots, axes, scale 1, no mirroring | PASS |
| Holes: 760,266 rays from 26 directions, wings at 20 and at 68 degrees | PASS, 0 |
| Overlapping faces closer than 4 mm (flicker), same rays | PASS, 0 |
| Wing against stabilator, 5 sweep angles, 13 deflections, both sides | PASS, never touch; limit needed, see contract |
| Zero-size faces, loose points, UVs outside the texture | PASS, none |
| `cargo fmt --check`, `cargo test --locked` | PASS |
| Loaded in the game, frame time, Radeon 780M | NOT RUN, part of 03.5 |
| Movement in the game | NOT RUN, part of 03.4 and 03.5 |

### Provisional quality rating

Own estimate from the renders, not an approval. Open criteria are not converted to 100.

| Criterion | Points | Reason |
|---|---|---|
| Silhouette and proportions | 32 of 35 | Outline matches; small sensors, probe and antennas are left out |
| Geometry and shading | 17 of 20 | Clean and closed; simple intake interior and burner |
| Materials | 12 of 15 | Consistent paint; little wear, left and right share the texture except the fins |
| Functional movement | NOT RUN (15) | Pivots, neutral pose and clearance are checked, movement is not |
| Readability in the game | NOT RUN (15) | Only a Blender picture with the game's camera values: 417 px wide at 1920x1080 |

### Acceptance of 03.2

| Point | Result |
|---|---|
| Source file exists, reopens, is editable | PASS |
| Static GLB exported and re-imported | PASS |
| Recognisable F-14 with our own look | PASS, accepted by Daniel on 2026-12-23 |
| Moving parts in a stable hierarchy with pivots and neutral pose | PASS |
| No visible holes, flicker, shading or export errors | PASS in Blender, NOT RUN in the game |
| Portable materials, complete source list | PASS |

### Known limits

1. At full sweep the stabilators must be limited to ±0.2 rad.
2. The rudders need their rest rotation in the game code, see the contract.
3. Slats, flaps and spoilers are only painted lines.
4. The span at 68 degrees is 11.36 m instead of about 11.65 m. The cause was not examined and the
   difference was accepted, because the spread position matches exactly.

## 03.3 F-16 second aircraft

Start: `main` at `06c1ee5`, working tree clean. No game code, tuning value or shipped asset was changed.

![F-14 and F-16](aircraft/f14-f16-comparison.jpg)

Both jets in each row use the same camera, distance and scale. All views of the F-16:
[aircraft/f16-contact-sheet.jpg](aircraft/f16-contact-sheet.jpg).

### Result

| File | Content |
|---|---|
| `tools/build_f16.py` | Shapes and paint of the F-16 |
| `tools/aircraft_kit.py` | Helpers shared by both aircraft, moved out of `build_f14.py` |
| `art/aircraft/f16/f16.blend` | Editable source: collections `airframe`, `moving_parts`, `anchors` |
| `art/aircraft/f16/f16_basecolor.jpg`, `f16_orm.jpg`, `f16_normal.png` | Texture set, 2048 px |
| `art/aircraft/f16/f16.glb` | Static export, 16,172 triangles, 2 materials, 1.73 MB, no animation |

### Decisions

- **Own mesh again.** The outline check came first this time. The downloaded F-16 failed it, see the
  [design lock](aircraft/design-lock.md).
- **One shared helper file** instead of 600 copied lines. After the move the F-14 script still produced byte-identical files.
- **F-14 rudders repainted.** The comparison showed a bug from 03.2: the rudders were darker than the fins, because they
  got no baked shadow value. Only the rudder paint changed; mesh, UVs and nodes are identical to 03.2.

### Corrections after the first complete version

1. Reversed faces on fuselage, underside and canopy (30,807 of the test rays), which also made the fuselage too grey.
2. Outline: wider transition from fuselage to wing, rounder lower fuselage, stabilators at the drawn angle.
3. Overlapping faces at the air brakes and a 4 cm gap at the top of the rudder closed.
4. A grey band and wavy panel lines on the strakes removed.

### Checks

| Check | Result |
|---|---|
| Length, span, stabilator span | 15.09 / 9.45 / 5.60 m, equal to the targets |
| Outline over the drawing, top, side, front | PASS, judged by eye: about one line width, except the rounded tip rails, the fin cap in front view and the nozzle, about 5 cm wider from above; there the side view counts |
| `.blend` copied to another folder, opened, edit mode, textures found | PASS, relative paths |
| GLB re-imported: names, parents, pivots, axes, scale 1, no mirroring | PASS |
| Holes: 760,266 rays from 26 directions | PASS, 0 |
| Overlapping faces closer than 4 mm (flicker), same rays | PASS, 0 |
| Stabilators ±0.4, flaperons and rudder ±0.35 rad against airframe and each other | PASS, no limit needed |
| Zero-size faces, loose points, UVs outside the texture | PASS, none |
| F-14 after the repaint: rays at 20 and 68 degrees, `.blend` reopened | PASS, 0 holes, 0 overlaps |
| Both scripts run again, output compared with the repository | PASS, GLB and textures byte-identical |
| `cargo fmt --check`, `cargo test --locked` | PASS, 74 passed, 1 ignored |
| Loaded in the game, frame time, Radeon 780M | NOT RUN, part of 03.5 |
| Movement in the game | NOT RUN, part of 03.4 and 03.5 |

The overlay is kept locally (`art/aircraft/references/f16-overlay-sprint-03.3.jpg`).

### Provisional quality rating

Own estimate from the renders, not an approval. Open criteria are not converted to 100.

| Criterion | F-14 | F-16 | Reason for the F-16 |
|---|---|---|---|
| Silhouette and proportions (35) | 32 | 32 | Outline matches; gun port, sensors and antennas are left out |
| Geometry and shading (20) | 17 | 17 | Clean and closed; simple intake interior and burner |
| Materials (15) | 12 | 12 | Same paint method; little wear, left and right share the texture except the fin |
| Functional movement (15) | NOT RUN | NOT RUN | Pivots, neutral pose and clearance are checked, movement is not |
| Readability in the game (15) | NOT RUN | NOT RUN | Only Blender pictures with the game's camera values |

### Acceptance of 03.3

| Point | Result |
|---|---|
| Two separate editable masters and two static GLBs | PASS |
| F-16 clearly different from the F-14 in the normal view, same standard | PASS in Blender, NOT RUN in the game |
| Axes, scale, paths and node names documented, GLB re-imported | PASS |
| Moving parts neutral and correctly aligned, no sweep | PASS |
| Comparison, corrections and rating documented | PASS |

### Known limits

1. The F-16 is 197 px wide in the chase view, the F-14 417 px. If that is too small in play, scale the visual child.
2. Straight from behind, the orange fin is seen edge-on and almost disappears. Outline, off-white hull and dark
   tips still separate the jets, but the F-16 has less contrast against a bright sky. Check in 03.5.
3. Rudder and flaperons need their rest rotation in the game code, see the contract.
4. Leading-edge flaps and air brakes do not move.

## 03.4 Moving parts

Start: `main` at `a52719e`, working tree clean. No game code, tuning value or shipped asset was changed.

![All poses](aircraft/animation-poses.jpg)

Film of both preview clips, 22 seconds: [aircraft/animation-preview.mp4](aircraft/animation-preview.mp4).

### Result

| File | Content |
|---|---|
| [aircraft/animation-contract.md](aircraft/animation-contract.md) | Parts, axes, formulas, limits, neutral pose, reset |
| `tools/check_aircraft.py` | Repeatable check of an exported aircraft against the contract |
| `tools/aircraft_kit.py` | Movement formulas and the preview clip |
| `art/aircraft/f14/f14.blend`, `art/aircraft/f16/f16.blend` | Now with preview clip `f14_preview`, `f16_preview` |
| `art/aircraft/f14/f14.glb` and textures | Intake fix, see below. `f16.glb` is unchanged |

### Decisions

- **The game moves all parts, the GLB has no clips.** The game already works this way, and there is only one place that
  controls each part.
- **F-14 stabilators move half as far with swept wings.** This replaces the fixed limit from 03.2.

### Model fault found and fixed

Inside the F-14 intakes the roof and the underside of the fuselage crossed each other almost in parallel over nearly a metre. Light
splinters showed in the dark intake when seen from the front and below. The ray test of 03.2 was too coarse to hit it, so its
"0 overlapping faces" was wrong at this spot. The inner intake walls were moved inwards by up to 8 cm (10 cm at the hidden
end). Nodes and moving parts are identical to before, and no point outside the intakes has moved.
The contact sheet was not rendered again, because the change cannot be seen in it.

### Checks

Command: `blender -b --factory-startup -P tools/check_aircraft.py -- <file>`, both files end with exit code 0.

| Check | F-14 | F-16 |
|---|---|---|
| Node names, parents, no scaling, no clips in the GLB | PASS | PASS |
| Same rest pose in `.blend` and GLB | PASS | PASS |
| Preview clip: only rotations of moving parts, contract poses, no jumps, neutral at both ends | PASS | PASS |
| Left side is the mirror image of the right side | PASS | PASS |
| Directions for pitch, roll and yaw | PASS | PASS |
| Sweep | PASS, span 19.54 / 16.08 / 11.35 m | no sweep, no wing nodes |
| Stabilator against wing or flaperon, all combined end poses | PASS, at least 0.33 m | PASS, at least 1.24 m |
| Deflected parts enter the airframe deeper than in neutral | PASS, 0 mm | PASS, at most 6 mm |
| Holes and overlapping faces, 751,400 rays per pose | PASS, 0 in 7 poses | PASS, 0 in 3 poses |

| Other check | Result |
|---|---|
| Finer ray test, 5.3 million rays per pose, both jets neutral and F-14 swept | PASS, 0 holes, 0 overlaps |
| Check script notices built-in faults (wrong roll direction, missing limit, wrong axis, missing faces) | PASS, 4 of 4 |
| Both `.blend` files copied to another folder and opened, textures found | PASS |
| `cargo fmt --check`, `cargo test --locked` | PASS, 74 passed, 1 ignored |
| Movement in the game, smoothing, reset, interrupted movement | NOT RUN, part of 03.5 |

Calculated movement in the chase view at 1920x1080, from one end to the other:

| | Sweep | Stabilator, pitch | Stabilator, roll | Rudder | Flaperon |
|---|---|---|---|---|---|
| F-14 | 96 px | 25 px | 15 px | 16 px | - |
| F-16 | - | 13 px | 8 px | 11 px | 12 px |

### Acceptance of 03.4

| Point | Result |
|---|---|
| Stable, checkable hierarchy in both GLBs and sources | PASS |
| F-14 with symmetric visible sweep, F-16 without, surfaces as in the contract | PASS |
| Evidence for neutral and end poses, no visible intersections or scaling | PASS in Blender |
| Re-import confirmed, names match the contract | PASS |
| Parts that are not animated are listed | PASS, see contract |

The rating "Functional movement" stays NOT RUN until the parts move in the game.

### Known limits

1. The movement of the F-16 is small in the chase view, because the jet is small. Judge it in 03.5; the factors can be tuned.
2. `v0.0.2` tilts the stabilators the wrong way when rolling. Not changed here, because game code belongs to 03.5.

## 03.5 Both aircraft in the game

Start: `main` at `4e41e35`, working tree clean.

![Both aircraft in the game](aircraft/in-game.jpg)

The close-ups were taken with a camera moved closer for the picture only.

### Result

| File | Content |
|---|---|
| `src/aircraft.rs` (new) | The two aircraft: ID, file, node names, moving parts, pose, missing files |
| `src/effects.rs` | Flames, glow, light, trails and lamps now hang on the anchors of the model, for one or two engines |
| `src/config.rs`, `assets/config/tuning.ron` | One set of flight values per aircraft |
| `src/capture.rs`, `src/main.rs`, `src/hud.rs` | Option `--aircraft f14` or `f16`, start-up, message for an unusable model |
| `src/flight.rs`, `src/tests.rs` | Tests for both aircraft; the flight model itself is unchanged |
| `assets/models/f14.glb`, `assets/models/f16.glb` | Copies of the finished exports; the old CC BY F-14 is gone |
| [aircraft/flight-values.md](aircraft/flight-values.md) (new) | Reasons, sources and measured result of the flight values |
| `tools/aircraft_kit.py`, `tools/build_f14.py`, `tools/build_f16.py`, `art/aircraft/` | New paint, both models built again; shapes unchanged (21136 and 16172 triangles) |
| Sheets and preview clip in `docs/aircraft/` | Rendered again with the new paint |
| Contracts, `assets/CREDITS.md`, `README.md`, `tools/prepare_models.py` | Brought in line |

### Decisions

- **Own flight values for each aircraft.** Daniel asked for this during the package ("weil sich beide realistisch unterschiedlich
  fliegen sollen"). It outranks the sentence "no invented flight physics" of the package. The F-14 keeps its approved values, the F-16 is
  derived from the ratios of the real aircraft. The flight model is the same for both.
- **Realistic colours.** Daniel asked for this after the first version of 03.5. It replaces the livery accepted in 03.1. The F-14 wears the
  three greys of the US Navy, the F-16 those of the US Air Force, without insignia or squadron marks. Values and sources:
  [aircraft/design-lock.md](aircraft/design-lock.md).
- **Paint darker than the standard.** With the exact values the F-14 still looked almost white and vanished in front of the mountains. Factors
  1, 0.86 and 0.72 were compared in the game; 0.72 was chosen.
- **`--aircraft` is the switch.** The game already had command line options for development. No menu, no key.
- **Real size for both.** The F-16 stays about half as wide as the F-14 on screen. It is clearly visible in all pictures, so it is not enlarged.
- **A pink dart replaces an unusable model.** The project had no placeholder. Without one the player would steer something invisible.

### Corrected on the way

- The stabilators moved the wrong way when rolling (fault of `v0.0.2`).
- A model that cannot be loaded no longer holds up the title screen for 25 seconds.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 84 passed, 1 ignored (prints measurements) |
| `cargo build --release --locked` | PASS |
| Real files loaded in a test: all nodes found, right number of parts, engines, trails and lights, nothing added after 20 restarts | PASS, both |
| Movement in a test: directions, limits, no jumps, exact rest pose after a restart, aircraft transform untouched | PASS, both |
| `tools/check_aircraft.py` after the new paint | PASS, F-14 31 of 31, F-16 25 of 25 |
| F-14 flight values, gamepad and camera values compared with `v0.0.2` | PASS, identical |

Runs of the release build in a hidden window, F-14 and F-16 each:

The first script was flown again with the new paint. The others ran before it; only textures have changed since.

| Script | Result |
|---|---|
| `tools/baseline_aircraft.txt`: both cameras, sweep, afterburner, turns, climb, dive, restart | PASS. F-14 on the RTX 5070, F-16 on the Radeon 890M |
| `tools/baseline_states.txt`: pause, restart in a turn and in the pause, map edge, crash | PASS |
| `tools/baseline_stunts.txt`: loops and rolls, also with afterburner and in the overview camera | PASS |
| `tools/baseline_resets.txt`: 24 restarts | PASS, always the same start and the same number of entities (F-14 1606, F-16 1597) |
| Missing `f16.glb`, truncated `f14.glb` | PASS, message on screen and in the log, dart, game flies on and restarts |

| Not checked | |
|---|---|
| Flown by hand, keyboard and gamepad on the real window | NOT RUN |
| Radeon 780M, Windows | NOT RUN, not available |

### Frame times

Measured before the new paint, texture sizes are the same. 1920x1080, VSync off, release build, old and new one after the other. Median in ms, range over the runs:

| | Sea | Forest | Mountains, afterburner |
|---|---|---|---|
| RTX 5070, `v0.0.2` model (4 runs) | 6.7 to 7.6 | 6.5 to 7.7 | 6.7 to 7.1 |
| RTX 5070, F-14 (3 runs) | 6.8 to 7.3 | 7.0 to 8.8 | 6.8 to 7.5 |
| RTX 5070, F-16 (1 run) | 6.8 | 6.8 | 6.8 |
| Radeon 890M, `v0.0.2` model (2 runs) | 8.7 | 12.0 to 12.9 | 12.2 to 13.0 |
| Radeon 890M, F-14 (1 run) | 8.6 | 12.5 | 12.5 |
| Radeon 890M, F-16 (1 run) | 8.6 | 12.3 | 12.8 |

No difference beyond the scatter between runs of the same version. Other programs were open, so small differences would not show.

### Quality rating, open criteria

Own estimate, not an approval. The other criteria are rated in 03.2 and 03.3.

| Criterion | F-14 | F-16 | Reason |
|---|---|---|---|
| Functional movement (15) | 13 | 12 | All parts move correctly and smoothly; spoilers, slats and flaps do not; small on the F-16 |
| Readability in the game (15) | 13 | 11 | Outlines are clear and the greys tell the jets apart; both are camouflaged, the F-16 is small |

### Acceptance of 03.5

| Point | Result |
|---|---|
| Project compiles; format, lint, tests and build run | PASS |
| F-14 and F-16 visible in the flight prototype with correct direction, size and camera | PASS |
| Animation stable in neutral and active state | PASS |
| Missing assets give a visible message instead of a crash | PASS |
| Restart and reset clean up | PASS |
| Controls, HUD, pause and camera work as before | PASS in tests and scripted flights, by hand NOT RUN |
| Pictures of both jets, commands and results | PASS |

### Known limits

1. Nobody has flown the F-16 by hand yet. Its values are calculated; how they feel is for Daniel to judge.
2. The jets no longer have signal colours. Against bright mountains they stand out better than before, against dark sea a little less.
3. The 13 parked F-14s still use the old model and paint. No package covers this yet.
4. The picture in `README.md` still shows the old F-14. (Replaced in 03.7.)

## 03.6 and 03.7 Final check and mini-release v0.0.3

Start: `main` at `facd61d`, working tree clean. Build, archive, tests and open points are in the [release record](release/0.0.3.md).

The first candidates (`rc.1`, `rc.2`) contained the aircraft of 03.5 unchanged. Their quality was estimated at 87 (F-14) and 84 (F-16) of 100, below the
proposed 90. On 2026-12-24 Daniel asked whether more could be done. The aircraft were improved; outlines, base colours and flight values stayed.

### What changed

| Area | Change |
|---|---|
| F-14 | spoilers that open on the lower wing in a roll, raised covers above the wing roots, camera pod under the chin, hook, antennas, probes, compressor in the intake |
| F-16 | leading-edge flaps that sink with nose up, hook, antennas, probes, strut and compressor in the intake, closed gaps at the hinges |
| Both | different paint on the left and the right side, wear, soot, repairs, formation lights, gun port, nozzles with tempering colours |
| Camera | the F-16 is followed at 72 percent of the F-14 distance: `view_distance` in `assets/config/tuning.ron`. The F-14 view is unchanged |
| Build scripts | warn when two parts paint the same texels or when a texture corner had to be moved |
| `tools/check_aircraft.py` | knows the new parts: 32 checks for the F-14, 28 for the F-16, all PASS |

Triangles: F-14 23,476 (before 21,136), F-16 18,344 (before 16,172). Files: 2.05 and 1.81 MB.

### Quality rating

Three blind reviews, each by a fresh AI reviewer. Every reviewer got pictures of the version of 03.5 and of the new one with neutral letters, plus the
drawings, and was not told which one was new or that 90 was the target. The reviewers judged from pictures only; one of them put the accuracy at
about 3 points.

| Review | F-14 of 03.5 | F-14 new | F-16 of 03.5 | F-16 new |
|---|---|---|---|---|
| 1 | 80 | 85 | 79 | 82 |
| 2, after fixing the findings of 1 | 74 | 82 | 74 | 83 |
| 3, after fixing the findings of 2 | 80 | 86 | 79 | 87 |

| Criterion, review 3 | F-14 | F-16 |
|---|---|---|
| Silhouette and proportions (35) | 32 | 32 |
| Geometry and shading (20) | 17 | 17 |
| Materials (15) | 12 | 12 |
| Movement (15) | 13 | 13 |
| Readability in the game (15) | 12 | 13 |
| **Total** | **86** | **87** |

- **The proposed 90 is still not reached.** The improvement over 03.5 is 5 to 8 points for the F-14 and 3 to 9 for the F-16.
- The old estimate of 87 and 84 was too friendly: the reviewers gave the same models 74 to 80. Old and new numbers must not be compared directly.
- Much of the better readability of the F-16 comes from the closer camera, not from the model.
- After review 3, two more findings were fixed and not rated again: small panels on the back of the F-16 looked like ribs from behind; the
  undersides of the F-14 spoilers are now dark, so that they show from the chase camera.
- What still costs points: plain areas at game distance, notches beside the drooped leading edge of the F-16, a broken dark line between glove and wing
  of the F-14.

### Found on the way, not changed

- Under X11 with two graphics cards, the game stops at the start when it is told to use the card that does not draw the desktop. Also in
  `v0.0.2`. Written down in both READMEs.
- A thin, faint yellow line can show in front of the distant mountains. It was already there in 03.5 and has nothing to do with the aircraft.
- Both `.blend` files still contain an unused link to the number font with a path of the build machine. The textures are linked correctly, and the
  release archive does not contain these files.
