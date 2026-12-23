# Aircraft asset contract

Applies from Sprint 03.2. It describes what a finished aircraft file must look like so that the game can
load it. The F-14 file exists since 03.2 (`art/aircraft/f14/f14.glb`). The game does not load it yet and still
flies `assets/models/f14.glb` from `v0.0.2`.

## Folders and files

| Path | Content | In git |
|---|---|---|
| `art/aircraft/<id>/source/` | Downloaded base model, never edited | yes |
| `art/aircraft/<id>/<id>.blend` | Working file, textures beside it with relative paths | yes, at the end of a package |
| `art/aircraft/<id>/<id>.glb` | Trial export | yes, at the end of a package |
| `art/aircraft/references/` | Local copies of the reference images | no, only listed in `references.md` |
| `assets/models/f14.glb`, `f16.glb` | Files the game loads; written in 03.5 | yes |

`<id>` is `f14` or `f16`. Sources stay out of `assets/`, because `tools/package_linux.sh` ships every
tracked file in there.

## Axes, scale and origin

| | glTF and Bevy | Blender |
|---|---|---|
| Nose | -Z | +Y |
| Right wing | +X | +X |
| Up | +Y | +Z |

- 1 unit = 1 metre. All transforms applied, no negative scale, no correction node.
- The downloaded models point the other way (nose at Blender -Y): turn them by 180 degrees about the vertical axis.
- The model origin is the point the game turns the jet around.

| | Origin | Origin in the downloaded file (Blender) |
|---|---|---|
| F-14 | centre line, at the wing hinges, 10.95 m behind the hull nose | not used, own mesh |
| F-16 | centre line, at the NASA reference centre of gravity, 8.6 m behind the probe tip, wing height | (0, 1.04, 1.85) |

The aircraft entity keeps flight state and gameplay. The model is a child of it and may only move its
own parts. `crash_clearance` is 2.6 m; the lowest model points are 1.75 m (F-14, ventral fins) and about
1.4 m (F-16) below the origin.

## Nodes

The game finds parts by node name (`rig_model` in `src/effects.rs`), so names are fixed.

| Node | F-14 | F-16 | Pivot (glTF, metres) |
|---|---|---|---|
| `body` | yes | yes | origin |
| `wing_l`, `wing_r` | yes | - | (±2.72, 0.24, 0) |
| `stab_l`, `stab_r` | yes | yes | F-14 (±2.0, -0.42, 5.65); F-16 about (±1.0, -0.13, 4.75) |
| `rudder_l`, `rudder_r` | yes | - | (±1.461, 0.20, 6.05), local +Y runs along the hinge line |
| `rudder` | - | yes | on the hinge line of the fin |
| `flaperon_l`, `flaperon_r` | - | yes | on the front edge of the flaperon |
| `anchor_nozzle_l`, `anchor_nozzle_r` | yes | - | (±1.40, -0.43, 7.35), centre of the nozzle exit |
| `anchor_nozzle` | - | yes | about (0, -0.15, 5.97) |
| `anchor_wingtip_l`, `anchor_wingtip_r` | child of the wing | child of `body` | rear corner of the wing tip; F-14 (±9.77, 0.25, 3.15) with spread wings |
| `anchor_light_fin_l`, `anchor_light_fin_r` | yes | - | (±1.694, 2.86, 7.65), top of each fin |
| `anchor_light_fin` | - | yes | top of the fin |
| `anchor_light_spine` | yes | yes | F-14 (0, 0.62, 0.45) |

`_l` is the left side seen by the pilot (-X). Anchors are empties. F-14 values are read from the exported
file. "About" values (F-16) come from the downloaded model and are confirmed when the part is cut.

**The rudders have a rest rotation**, because their hinge line leans back and outwards. The game must
multiply: rest rotation, then `rotation_y(angle)`. Setting the rotation directly would tilt them. All other
F-14 parts rest without rotation.

## Default pose and movement

The file stores the default pose: wings at 20 degrees, all surfaces neutral, gear closed. This is
different from the current file, which stores the wings at 68 degrees.

| Part | Movement | Axis (local) | Range |
|---|---|---|---|
| Wings | `rotation_y(-side * 48 deg * sweep)`, `sweep` 0..1, `side` = +1 right, -1 left | vertical | 20 to 68 degrees |
| Stabilators | pitch together, roll against each other | lateral | ±0.4 rad with spread wings |
| Rudders | yaw | hinge line | ±0.35 rad |
| Flaperons | roll | hinge line | ±0.35 rad |

- Movement is computed in Bevy, as today. The GLB contains **no** animation clips and no root motion. A
  preview action in the `.blend` is fine but is not exported.
- F-14 wing and stabilator never touch between 20 and 68 degrees and ±0.4 rad. The smallest distance is
  0.04 m at full sweep and -0.4 rad, which is too close. At ±0.2 rad it is 0.33 m. **Limit the stabilators to
  ±0.2 rad at full sweep** in 03.4.

## Budget

| | F-14 | F-16 |
|---|---|---|
| Triangles, target | up to 35,000 | up to 30,000 |
| **Finished file** | **21,136** | not built yet |
| Downloaded model | 165,095, reference only | 109,952, about 62,500 after clean-up (test) |
| Materials | 2: `f14_hull` (with canopy and intakes), `f14_nozzle` | up to 4 |
| Textures | one set of three, 2048 px, about 119 px/m | one set, up to 2048 px |
| File size | 1.96 MB | - |

The F-14 stays below its target because the shape does not need more: outlines are smooth in the chase view and
in the close-ups. `f14_nozzle` uses the same textures and is separate only so that the game can make it glow.

- Sampler wrap mode must be **Repeat**: the game only builds mipmaps for such textures, others shimmer.
- Do not export WebP textures or Meshopt compression. The base files use both, and the game cannot read
  them, so every file goes through Blender.
- Each texture is listed only once in the file. Bevy loads every list entry on its own, so duplicates would
  cost graphics memory twice. `tools/build_f14.py` takes care of this.
- No custom shader and no LOD.

## How the F-14 is built

`tools/build_f14.py` builds everything: mesh, UVs, textures, `f14.blend` and `f14.glb`. It takes about 15 seconds:

    blender -b --factory-startup -P tools/build_f14.py

**It overwrites the files in `art/aircraft/f14/`.** Change shapes and paint in the script, or edit the `.blend` by
hand and do not run the script again.

## Known work on the F-16 model

For 03.3: first compare the outline with the drawing, as the F-14 file failed there (see the design lock).
Then delete gear, tanks, pylons, cockpit and markings, reduce part by part, make new UVs and our own
paint. The stabilators and flaperons are already separate. **The rudder is not** and
must be cut along the line from 13.03 m (fin root) to 14.38 m (fin tip) behind the probe tip.

## Export

Blender 5.3, glTF binary, +Y up, modifiers applied, no animations, no cameras or lights. Names, parents,
hinge origins, empties and axes were checked in an export and re-import test. Loading a new file in
the game has not been tested; that is part of 03.5.

## What 03.5 has to change with the new file

`src/effects.rs` has positions of the current model written into the code: `NOZZLE`, `WING_TIP`,
`WING_TRAVEL`, the strobe lights, the burner light and the vapour offsets. They must be taken from the
anchors, and the wing rotation must follow the new default pose, in the same change as the new file.
`assets/CREDITS.md` needs the new entries then.
