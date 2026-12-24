# Aircraft design lock

Status: locked in Sprint 03.1. Livery replaced in 03.5 at Daniel's request, see below. The F-14 is the default aircraft, the F-16 is the internal
second variant. Node names, axes, pivots and budgets are in [asset-contract.md](asset-contract.md),
sources and licences in [references.md](references.md).

![Design lock sheet](design-lock.jpg)

The sheet is a concept render, not the game asset, and still shows the first livery. **Binding:** outline and
proportions. **Not binding:** colours (see Livery), panel lines, small antennas, leftover pylons and gear parts, exact edges.

## Base models

**Changed in 03.2:** the F-14 is our own mesh, built from outlines measured in the NASA drawing. Laid over
that drawing, the downloaded F-14 has its whole front fuselage about 0.5 m too high, engine housings that are
too shallow, and gloves and stabilators in the wrong place. 03.1 had only compared length and span. The
file stays in the repository as a visual reference.

**Changed in 03.3:** the F-16 is our own mesh too. Laid over the CC0 drawing, the downloaded F-16 fits from above, but
its nose is about 0.2 m too high, the nozzle too low and the fin about 0.15 m too far aft. Gear, tanks and wings
also share the same objects.

Daniel suggested using a finished free model (2026-12-23). In 03.1 both jets were therefore meant to start
from the CC0 models by **mgg8**. They were chosen because:

- both come from one author, so the two jets share one level of detail
- CC0 allows changes and commercial use, without a duty to credit
- they have real dimensions, and wings, stabilators, fins, gear, tanks and markings are separate parts

## Look

Semi-realistic arcade: true proportions and smooth surfaces, few and large colour areas, little small
detail. The jet is seen from behind and above, so the upper side, the fins and the nozzles matter most.

| View | Scale at 1920x1080 | Consequence |
|---|---|---|
| Chase view | about 20 px/m slow, 15 px/m at top speed | Smallest useful painted feature: 0.15 to 0.2 m |
| Overview | about 4.9 to 3.3 px/m | Only outline and large colour areas survive |

The current jet almost disappears in front of the hazy mountains (luminance contrast about 1.0 to 1.1).
That was the jet of `v0.0.2`. Since 03.5 both jets are darker than the haze and stand out by that.

## Proportions

Both jets are built 1:1 in metres. The real F-16 has half the span of the F-14. In Blender pictures with
the values of the game camera the F-16 is 197 px wide and the F-14 417 px (1920x1080). If that is too
small in play, use one uniform scale factor on the visual child, never a changed model.

**Changed in 03.7:** the F-16 was too small in play. Both jets keep their real size; the chase camera flies closer behind the F-16
(`view_distance: 0.72` in `assets/config/tuning.ron`). The view of the F-14 is unchanged.

| F-14 | Target | Downloaded model | Our model (03.2) |
|---|---|---|---|
| Length without probe | 18.86 m | 18.84 m | 18.86 m |
| Span, wings at 20 degrees | 19.54 m | 18.80 m | 19.54 m |
| Span, wings at 68 degrees | about 11.65 m | 11.52 m | 11.36 m, accepted |
| Stabilator span | 9.97 m | 9.62 m | 9.97 m |
| Fin tip above the wing-hinge water line | 2.7 to 2.9 m | 2.85 m | 2.82 m |

| F-16 | Target | Downloaded model | Our model (03.3) |
|---|---|---|---|
| Length with probe | 15.09 m | 15.12 m | 15.09 m |
| Span over the tip rails | 9.45 m | 9.44 m | 9.45 m |
| Stabilator span | 5.6 m (drawing) | not measured | 5.60 m |

Deliberate deviations of our F-16: probe 0.12 m longer than in the drawing, so that the table length is met; tip rails
rounded; gear doors only painted; air brakes fixed.

Outline features that must stay recognisable:

- **F-14:** wide flat body between two separate engines, long nose with a two-seat canopy, fixed wing
  gloves, swing wings, two slightly outward-canted fins, two round nozzles.
- **F-16:** one engine, one tall fin, bubble canopy, chin intake, strakes that blend into the wing,
  straight wing trailing edge, thin rails on the wing tips, two small ventral fins.

## Livery

**Changed in 03.5:** Daniel asked for realistic colours (2026-12-23). The grey, slate and orange paint of 03.1 is gone. Both jets now wear
the camouflage of their real service, in greys of the US Federal Standard 595 (FS).

| Area | F-14, US Navy tactical scheme | F-16, US Air Force three-tone scheme |
|---|---|---|
| Upper side | FS 35237, `#79878C` | FS 36118, `#595F66`, from the cockpit backwards |
| Sides, nose | FS 36320, `#8B969F` | FS 36270, `#82888B` |
| Fins | FS 36320 | FS 36270, also the stabilators |
| Underside, F-14 engine housings | FS 36375, `#9BA3AA` | FS 36375 |
| Number | FS 36118 | FS 36118 |
| Canopy glass, opaque | `#10161C` | `#10161C` |
| Nozzle metal | `#5A5652` | `#5A5652` |

- **Darker in the texture:** the game's sunlight shows a surface about twice as bright as its paint, so the true greys looked almost white. All
  paint is therefore multiplied by 0.72 (`SUNLIT` in `tools/aircraft_kit.py`). The top of the F-14 then appears as about `#85919A`.
- Borders between the greys are soft, like sprayed paint. Wear is a little stronger than before, the radome slightly darker.
- Numbers: `14` and `16` in B612 Mono Bold (already in the repository, OFL). Real numbers of this kind are also grey on grey.
- No national insignia, service names, squadron marks, manufacturer logos or real serial numbers.
- Roughness: hull about 0.6, canopy about 0.1, nozzle about 0.4 with metal.
- The canopy is opaque. No cockpit interior and no transparent material.

Sources are in [references.md](references.md).

## Details

**Added in 03.7**, because Daniel asked for a higher quality. Outlines and base colours are unchanged.

| | F-14 | F-16 |
|---|---|---|
| Moving parts | spoilers, four panels per wing | leading-edge flaps |
| Shape | raised covers above the wing roots, camera pod under the chin, arresting hook, antennas, air data probes, compressor in the intake | arresting hook, antennas, angle-of-attack probes, strut and compressor in the intake |
| Paint | gun port with vents, matt field before the windscreen, formation lights, rub marks of the swing wings, spoiler wells | gun port with vents on the left strake, formation lights |
| Both | different panels, repairs and streaks on the left and the right side, soot at the engines | nozzles with tempering colours, light petals in the burner |

Fine lines close together (F-16 back, F-14 wing) are painted weaker than the others. At full strength they flickered or looked like
creases at the distance of the chase camera.

## Configuration

Gear closed, no weapons, no tanks, no pylons, no sensor pod under the wings. The camera pod under the
chin of the F-14 is part of the aircraft. The tip rails of the F-16 stay, because
they belong to its outline.
