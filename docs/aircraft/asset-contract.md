# Aircraft asset contract

Applies from Sprint 03.2. It describes what a finished aircraft file must look like so that the game can
load it. Both files exist: `art/aircraft/f14/f14.glb` since 03.2, `art/aircraft/f16/f16.glb` since 03.3. The game does
not load them yet and still flies `assets/models/f14.glb` from `v0.0.2`.

## Folders and files

| Path | Content | In git |
|---|---|---|
| `art/aircraft/<id>/source/` | Downloaded model, visual reference only, never edited | yes |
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
- The model origin is the point the game turns the jet around.

| | Origin |
|---|---|
| F-14 | centre line, at the wing hinges, 10.95 m behind the hull nose |
| F-16 | centre line, wing height, at the NASA reference centre of gravity: 8.6 m behind the probe tip of the drawing, 8.72 m behind ours |

The aircraft entity keeps flight state and gameplay. The model is a child of it and may only move its
own parts. `crash_clearance` is 2.6 m; the lowest model points are the ventral fins, 1.75 m (F-14) and
1.32 m (F-16) below the origin.

## Nodes

The game finds parts by node name (`rig_model` in `src/effects.rs`), so names are fixed.

| Node | F-14 | F-16 | Pivot (glTF, metres) |
|---|---|---|---|
| `body` | yes | yes | origin |
| `wing_l`, `wing_r` | yes | - | (±2.72, 0.24, 0) |
| `stab_l`, `stab_r` | yes | yes | F-14 (±2.0, -0.42, 5.65); F-16 (±1.04, -0.02, 4.75) |
| `rudder_l`, `rudder_r` | yes | - | (±1.461, 0.20, 6.05), local +Y runs along the hinge line |
| `rudder` | - | yes | (0, 1.205, 4.44), local +Y runs along the hinge line |
| `flaperon_l`, `flaperon_r` | - | yes | (±1.052, 0.045, 1.302), local +X runs along the hinge line, to the right on both sides |
| `anchor_nozzle_l`, `anchor_nozzle_r` | yes | - | (±1.40, -0.43, 7.35), centre of the nozzle exit |
| `anchor_nozzle` | - | yes | (0, 0.02, 5.88), centre of the nozzle exit |
| `anchor_wingtip_l`, `anchor_wingtip_r` | child of the wing | child of `body` | rear corner of the wing tip; F-14 (±9.77, 0.25, 3.15) with spread wings; F-16 (±4.66, 0.05, 2.42), rear end of the rail |
| `anchor_light_fin_l`, `anchor_light_fin_r` | yes | - | (±1.694, 2.86, 7.65), top of each fin |
| `anchor_light_fin` | - | yes | (0, 3.35, 6.30), top of the fin |
| `anchor_light_spine` | yes | yes | F-14 (0, 0.62, 0.45); F-16 (0, 0.81, -1.20) |

`_l` is the left side seen by the pilot (-X). Anchors are empties. All values are read from the exported
files. The F-16 has no wing nodes and no sweep.

**Rudders and flaperons have a rest rotation**, because their hinge lines are not parallel to an axis. The game
must multiply: rest rotation, then `rotation_y(angle)` for rudders or `rotation_x(angle)` for flaperons. Setting the
rotation directly would tilt them. All other parts rest without rotation.

Positive angles move the rear edge of stabilators and flaperons **down** and the rear edge of rudders to the **right**,
on both sides of the jet. So equal signs pitch, opposite signs roll.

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
- F-16 surfaces need no extra limit. Flaperon and stabilator stay at least 1.24 m apart. At full deflection the hinge
  edges enter the airframe by 4 mm at most, which cannot be seen.

## Budget

| | F-14 | F-16 |
|---|---|---|
| Triangles, target | up to 35,000 | up to 30,000 |
| **Finished file** | **21,136** | **16,172** |
| Downloaded model, reference only | 165,095 | 109,952 |
| Materials | 2: `f14_hull` (with canopy and intakes), `f14_nozzle` | 2: `f16_hull`, `f16_nozzle` |
| Textures | one set of three, 2048 px, about 119 px/m | the same, about 184 px/m |
| File size | 1.94 MB | 1.73 MB |

Both stay below their target because the shapes do not need more: outlines are smooth in the chase view and
in the close-ups. The nozzle material uses the same textures as the hull and is separate only so that the game can make it glow.

- Sampler wrap mode must be **Repeat**: the game only builds mipmaps for such textures, others shimmer.
- Do not export WebP textures or Meshopt compression, the game cannot read them.
- Each texture is listed only once in the file. Bevy loads every list entry on its own, so duplicates would
  cost graphics memory twice. The build scripts take care of this.
- No custom shader and no LOD.

## How the aircraft are built

One script per aircraft builds everything: mesh, UVs, textures, `.blend` and GLB. Each takes well under a minute:

    blender -b --factory-startup -P tools/build_f14.py
    blender -b --factory-startup -P tools/build_f16.py

`tools/aircraft_kit.py` holds what both share: mesh and wing helpers, UV packing, paint, baked shadows, export. The scripts
hold only shapes and paint of their aircraft. After a change in the kit, build and check **both**.

**The scripts overwrite the files in `art/aircraft/<id>/`.** Change shapes and paint in the script, or edit the `.blend`
by hand and do not run the script again.

## Export

Blender 5.3, glTF binary, +Y up, modifiers applied, no animations, no cameras or lights. Names, parents,
hinge origins, empties and axes were checked in an export and re-import test. Loading a new file in
the game has not been tested; that is part of 03.5.

## What 03.5 has to change with the new file

`src/effects.rs` has positions of the current model written into the code: `NOZZLE`, `WING_TIP`,
`WING_TRAVEL`, the strobe lights, the burner light and the vapour offsets. They must be taken from the
anchors, and the wing rotation must follow the new default pose, in the same change as the new file.
`assets/CREDITS.md` needs the new entries then.
