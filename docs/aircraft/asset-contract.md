# Aircraft asset contract

Applies from Sprint 03.2. It describes what a finished aircraft file must look like so that the game can
load it. Both files exist: `art/aircraft/f14/f14.glb` since 03.2, `art/aircraft/f16/f16.glb` since 03.3. The game flies
exact copies of them since 03.5.

## Folders and files

| Path | Content | In git |
|---|---|---|
| `art/aircraft/<id>/source/` | Downloaded model, visual reference only, never edited | yes |
| `art/aircraft/<id>/<id>.blend` | Working file, textures beside it with relative paths | yes, at the end of a package |
| `art/aircraft/<id>/<id>.glb` | Trial export | yes, at the end of a package |
| `art/aircraft/references/` | Local copies of the reference images | no, only listed in `references.md` |
| `assets/models/f14.glb`, `f16.glb` | Files the game loads, byte for byte the exports above | yes |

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

The game finds parts and anchors by node name (`src/aircraft.rs`, `src/effects.rs`), so names are fixed.

| Node | F-14 | F-16 | Pivot (glTF, metres) |
|---|---|---|---|
| `body` | yes | yes | origin |
| `wing_l`, `wing_r` | yes | - | (±2.72, 0.24, 0) |
| `stab_l`, `stab_r` | yes | yes | F-14 (±2.0, -0.42, 5.65); F-16 (±1.04, -0.02, 4.75) |
| `rudder_l`, `rudder_r` | yes | - | (±1.461, 0.20, 6.05), local +Y runs along the hinge line |
| `rudder` | - | yes | (0, 1.205, 4.44), local +Y runs along the hinge line |
| `flaperon_l`, `flaperon_r` | - | yes | (±1.047, 0.045, 1.301), local +X runs along the hinge line, to the right on both sides |
| `spoiler_l`, `spoiler_r` | child of the wing | - | (±3.50, 0.365, 1.61), front edge of the panels, local +X runs along the hinge line |
| `slat_l`, `slat_r` | - | yes | (±1.351, 0.044, -0.970), rear edge of the leading-edge flap, local +X runs along the hinge line |
| `anchor_nozzle_l`, `anchor_nozzle_r` | yes | - | (±1.40, -0.43, 7.35), centre of the nozzle exit |
| `anchor_nozzle` | - | yes | (0, 0.02, 5.88), centre of the nozzle exit |
| `anchor_wingtip_l`, `anchor_wingtip_r` | child of the wing | child of `body` | rear corner of the wing tip; F-14 (±9.77, 0.25, 3.15) with spread wings; F-16 (±4.66, 0.05, 2.42), rear end of the rail |
| `anchor_light_fin_l`, `anchor_light_fin_r` | yes | - | (±1.694, 2.86, 7.65), top of each fin |
| `anchor_light_fin` | - | yes | (0, 3.35, 6.30), top of the fin |
| `anchor_light_spine` | yes | yes | F-14 (0, 0.62, 0.45); F-16 (0, 0.81, -1.20) |

`_l` is the left side seen by the pilot (-X). Anchors are empties. All values are read from the exported
files. The F-16 has no wing nodes and no sweep.

**Rudders, flaperons, spoilers and slats have a rest rotation**, because their hinge lines are not parallel to an axis. Setting their
rotation directly would tilt them.

## Default pose and movement

The file stores the default pose: wings at 20 degrees, all surfaces neutral, gear closed.

Axes, angles, directions, limits and reset are in [animation-contract.md](animation-contract.md). The game moves the parts; the GLB
contains **no** animation clips and no root motion.

## Budget

| | F-14 | F-16 |
|---|---|---|
| Triangles, target | up to 35,000 | up to 30,000 |
| **Finished file** | **23,476** | **18,344** |
| Downloaded model, reference only | 165,095 | 109,952 |
| Materials | 2: `f14_hull` (with canopy and intakes), `f14_nozzle` | 2: `f16_hull`, `f16_nozzle` |
| Textures | one set of three, 2048 px, about 105 px/m on the upper side | the same, about 165 px/m |
| File size | 2.05 MB | 1.81 MB |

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
hold only shapes and paint of their aircraft. After a change in the kit, build **both** and run
`tools/check_aircraft.py` on both, see the [animation contract](animation-contract.md). The build prints two
warnings to watch: "texels painted by two charts" must say `none`, and "UV corners moved to a neighbour" may only name
`stab_low` (its hinge pin). Anything else tears the texture or puts shadows in the wrong place.

**The scripts overwrite the files in `art/aircraft/<id>/`.** Change shapes and paint in the script, or edit the `.blend`
by hand and do not run the script again.

## Export

Blender 5.3, glTF binary, +Y up, modifiers applied, no animations, no cameras or lights. When exporting by hand, switch
animations **off**, because the `.blend` contains a preview clip. Names, parents,
hinge origins, empties and axes were checked in an export and re-import test.

**After a new export, copy the GLB to `assets/models/`.** A test fails as long as the two files differ.

## In the game

| | F-14 | F-16 |
|---|---|---|
| ID (`Aircraft` in `src/aircraft.rs`) | `f14`, the default | `f16` |
| File | `assets/models/f14.glb` | `assets/models/f16.glb` |
| Start | `cargo run --release` | `cargo run --release -- --aircraft f16` |
| Correction of axes or scale | none | none |
| Moving nodes | 8 | 7 |
| Flames, nozzle glow, engine trails | 2 | 1 |
| Distance of the chase camera (`view_distance`) | 1.0 | 0.72, so that the smaller jet is not lost in the picture |
| Flight values | `flight.f14` in `tuning.ron` | `flight.f16`, see [flight-values.md](flight-values.md) |

Both can be compared with the same scripted flight, see `tools/baseline_aircraft.txt`.

- **Entities:** the aircraft entity holds flight state, position and pose. Camera and collision use only this one. Its child
  `Model` holds the loaded scene. If a model ever needs a correction, the transform of `Model` is the only place for it.
- **Anchors:** flames, glow, burner light, trails and lamps are attached to the `anchor_*` nodes. No position of a model is
  written in the code. Only the size of the vapour clouds depends on the aircraft (F-16: 0.65).
- **Missiles and pylons** are not in the GLB files. Their places are the `slots` of each aircraft in `tuning.ron`, in metres from the origin
  of the model, and `src/stores.rs` hangs simple shapes there as children of the scene. They were chosen for the looks of our models and are no plan of a
  real aircraft. After a change of the outline the test `nothing_floats_and_nothing_touches_the_aircraft` says whether they still fit.
- **Damage** is not in the GLB files either. `src/wear.rs` lays soot over the triangles of `body`, `wing_*` and `stab_*` at made-up places, lets smoke rise from there, and hides `flaperon_*` or `spoiler_*`
  when a wing fails. After a change of the outline the test `every_part_of_both_models_has_a_place_on_its_surface` says whether the places still fit.
- **Loading** runs in the background behind the title screen. The model is rigged once, when it is complete.
- **A missing or damaged file** is reported in the log and on the screen, and a plain pink dart takes its place. The flight goes
  on, and nothing is loaded a second time. A file that lacks one of the nodes above is flown as far as possible and reported
  with the names of the missing nodes.
