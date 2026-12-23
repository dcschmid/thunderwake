# Aircraft asset contract

Applies from Sprint 03.2. It describes what a finished aircraft file must look like so that the game can
load it. Nothing here is implemented yet; the game still flies `assets/models/f14.glb` from `v0.0.2`.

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
- The base models point the other way (nose at Blender -Y): turn them by 180 degrees about the vertical axis.
- The model origin is the point the game turns the jet around.

| | Origin | Origin in the base file (Blender) |
|---|---|---|
| F-14 | centre line, at the wing hinges, 10.95 m behind the hull nose | (0, 1.71, 2.04) |
| F-16 | centre line, at the NASA reference centre of gravity, 8.6 m behind the probe tip, wing height | (0, 1.04, 1.85) |

The aircraft entity keeps flight state and gameplay. The model is a child of it and may only move its
own parts. `crash_clearance` is 2.6 m; the lowest model points are 1.5 m (F-14) and 1.4 m (F-16) below
the origin.

## Nodes

The game finds parts by node name (`rig_model` in `src/effects.rs`), so names are fixed.

| Node | F-14 | F-16 | Pivot (glTF, metres) |
|---|---|---|---|
| `body` | yes | yes | origin |
| `wing_l`, `wing_r` | yes | - | (±2.72, 0.35, 0) |
| `stab_l`, `stab_r` | yes | yes | F-14 about (±2.0, -0.27, 5.4); F-16 about (±1.0, -0.13, 4.75) |
| `rudder_l`, `rudder_r` | yes | - | on the hinge line of the fin |
| `rudder` | - | yes | on the hinge line of the fin |
| `flaperon_l`, `flaperon_r` | - | yes | on the front edge of the flaperon |
| `anchor_nozzle_l`, `anchor_nozzle_r` | yes | - | about (±1.45, -0.38, 7.0) |
| `anchor_nozzle` | - | yes | about (0, -0.15, 5.97) |
| `anchor_wingtip_l`, `anchor_wingtip_r` | child of the wing | child of `body` | rear corner of the wing tip |
| `anchor_light_fin`, `anchor_light_spine` | yes | yes | where the strobes sit |

`_l` is the left side seen by the pilot (-X). Anchors are empties. "About" values were read from the base
models and are confirmed when the part is cut.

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
- With swept wings the F-14 wing lies only about 0.3 m above the stabilator. 03.4 must check this
  and limit the stabilator if they touch; start with ±0.2 rad at full sweep.

## Budget

| | F-14 | F-16 |
|---|---|---|
| Triangles, target | up to 35,000 | up to 30,000 |
| Base model as downloaded | 165,095 | 109,952 |
| After removing gear, tanks, cockpit and markings (test) | about 110,000 | about 62,500 |
| Materials | up to 4: hull, canopy, nozzle, dark interior | same |
| Textures | one set, up to 2048 px, PNG or JPEG | same |

- Sampler wrap mode must be **Repeat**: the game only builds mipmaps for such textures, others shimmer.
- Do not export WebP textures or Meshopt compression. The base files use both, and the game cannot read
  them, so every file goes through Blender.
- No custom shader and no LOD.

## Known work on the base models

F-14 (03.2):

1. Delete gear, gear doors, tanks, pylons, sensor pod, cockpit and all marking meshes.
2. Cut the wings at the glove. The file has them fixed at 68 degrees.
3. Add the inner trailing edge of the wing. It is hidden in the body when swept and therefore missing;
   with spread wings there is a notch.
4. Lengthen the wing panels (see the design lock).
5. Reduce part by part. A test with one factor for everything kept the outline at 32,000 triangles but
   left dirty shading on the fins.
6. New UVs and our own paint.

F-16 (03.3): the same clean-up; the stabilators and flaperons are already separate. **The rudder is not** and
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
