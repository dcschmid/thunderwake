# Sprint 05 report: 3D Environments & Atmospheric Effects

The packages of this sprint are 05.1 to 05.9. It ends with the internal mini-release `v0.0.5`, which is a package of its own (05.9).

Status: **05.1 and 05.2 built, checked and committed at Daniel's request on 2026-12-25.** Daniel flew the F-14 of 05.2 in free flight on the same day and approved it. **05.3 built, checked and committed at Daniel's request on 2026-12-25.** Daniel flew it with the F-16 in free flight on the same day and approved it. **05.4 built, checked and committed at Daniel's request on 2026-12-25.** Daniel
flew it with the F-14 in free flight on the same day and approved it. **05.5 built, checked and committed at Daniel's request on 2026-12-25**, not yet flown by a person. **05.6 built and checked on 2026-12-25, committed at Daniel's request on 2026-12-26**, not yet flown by a person. A fight over the new land has not been flown by a person.

## 05.1 Environment art direction and level blockout

The world, its limits and its look are written down in [docs/environment/art-direction.md](environment/art-direction.md), with a map. The game itself plays and looks
exactly as in `v0.0.4.5`: this package changed no line that runs in it.

### Why nothing new was built

The package asks for a blockout with sea, islands, coast, mountains, valleys, airfield, buildings and a carrier, and to keep the place that is there. All of this has been in the
game since Sprint 02, detailed and approved by playing. A rough blockout beside it would have been a step back. So the existing coast **is** the blockout. This package measured it,
wrote down its rules and guards them with tests.

### What was added

| File | Change |
|---|---|
| `docs/environment/art-direction.md` | New: axes, scale, limits, camera, three zones, ways, what is solid, colours, light, depth, what is only there for now and which package replaces it |
| `docs/environment/map.jpg`, `tools/draw_map.sh` | New: the map with ways and limits, drawn from the height function of the game |
| `tools/environment.txt` | New: the test flight of the sprint, 82 seconds, eleven measured legs, pause and two restarts |
| `src/terrain.rs` | Only tests: two that guard ways, start and ceiling, one (ignored) that draws the map and prints sizes |
| `AGENTS.md`, `README.md` | Where to find these |

No new dependency, control, asset or tuning value.

### What was found

| Subject | Found |
|---|---|
| Ways | Fjord, pass and the valley behind it 24.8 km, side arm 8.5 km. 200 m above the floor at least 620 m wide. A full turn at the speed of the start needs 490 m, so nobody can be trapped |
| Start | open sea for the first ten seconds, 400 m to both sides |
| Highest land in the flying area | 1986 m, 1214 m below the ceiling |
| Edge | the autopilot turns but does not climb, see below |
| Beyond the map | land is coarse and angular, without trees. Visible from the edge in the east, west and north |

**The edge in the mountains.** It was suspected that the autopilot flies people into mountains, because it turns back in the middle of them. Measured with 1800 flights over the edge for each case, it is hardly more dangerous than flying straight on:
739 against 694 lost at 100 m above the ground, 525 against 499 at 300 m, 296 against 295 at 600 m. Whoever pulls back at the warning loses 385, 140 and 21. Climbing was always left to the
pilot. The limits therefore stay as they are; whether the warning comes early enough is a question for a person (05.6).

### Baseline

`tools/environment.txt`, F-14, 1920x1080, VSync off, on 2026-12-25. Program: the release build of the archive `v0.0.4.5`; the game code is the same as now. Fedora 45, kernel 7.3.8, Ryzen AI 9 HX 370,
Mesa 26.2.8 (RADV) and NVIDIA 620.85.02, Vulkan, in a hidden window. The laptop was in its power profile `low-power`, and other programs kept 4 to 12 of its 24 threads busy, for a moment 17 during the flight of the F-16. So these are numbers to compare with, not
the best this computer can do. For a fair comparison measure old and new program one after the other.

| Leg | 890M, run 1 | 890M, run 2 | 890M, slow graphics, run 1 | 890M, slow graphics, run 2 | 890M, F-16 | RTX 5070 |
|---|---|---|---|---|---|---|
| `bay` | 88 / 14.8 / 1 % | 89 / 14.7 / 2 % | 103 / 12.6 / 0 % | 95 / 14.4 / 3 % | 69 / 32.1 / 23 % | 130 / 9.6 / 0 % |
| `airfield` | 71 / 17.2 / 7 % | 73 / 17.6 / 9 % | 81 / 17.2 / 8 % | 82 / 15.8 / 3 % | 74 / 16.0 / 3 % | 132 / 9.4 / 0 % |
| `town` | 70 / 17.5 / 6 % | 76 / 15.5 / 2 % | 81 / 17.6 / 7 % | 89 / 13.5 / 2 % | 71 / 16.6 / 4 % | 132 / 9.4 / 0 % |
| `fjord` | 78 / 15.9 / 3 % | 76 / 17.8 / 8 % | 82 / 17.9 / 6 % | 100 / 12.4 / 0 % | 84 / 14.1 / 1 % | 134 / 9.5 / 0 % |
| `pass` | 65 / 18.9 / 23 % | 65 / 20.1 / 24 % | 68 / 25.8 / 22 % | 87 / 14.5 / 2 % | 82 / 13.4 / 0 % | 138 / 9.0 / 0 % |
| `mountains` | 75 / 17.3 / 7 % | 77 / 17.6 / 8 % | 76 / 21.9 / 16 % | 103 / 12.4 / 0 % | 94 / 12.7 / 0 % | 134 / 9.0 / 0 % |
| `islands` | 92 / 13.9 / 1 % | 96 / 13.2 / 0 % | 113 / 11.3 / 0 % | 120 / 9.8 / 0 % | 117 / 11.5 / 0 % | 134 / 9.2 / 0 % |
| `edge` | 93 / 14.2 / 1 % | 94 / 13.4 / 0 % | 111 / 11.1 / 0 % | 116 / 10.2 / 0 % | 79 / 16.1 / 3 % | 135 / 9.0 / 0 % |
| `high` | 90 / 14.4 / 0 % | 85 / 14.4 / 1 % | 116 / 10.3 / 0 % | 123 / 9.2 / 0 % | 82 / 15.9 / 2 % | 133 / 9.5 / 0 % |
| `above_airfield` | 85 / 14.4 / 2 % | 72 / 17.6 / 9 % | 106 / 11.3 / 1 % | 110 / 10.4 / 0 % | 80 / 15.6 / 2 % | 136 / 9.1 / 0 % |
| `above_pass` | 91 / 13.9 / 1 % | 85 / 15.5 / 2 % | 111 / 11.0 / 1 % | 111 / 10.5 / 0 % | 86 / 14.3 / 0 % | 135 / 9.3 / 0 % |

Each cell: average FPS / time of the 95 % frame in ms / share of frames over 16.8 ms. "Slow graphics" is `antialiasing: 1` and `damage_effects: 1`.

- **890M, default settings:** 85 to 96 FPS over the sea and from high above, 70 to 78 over forest, town, fjord and mountains, **65 over the pass, where every fourth frame takes longer than 16.8 ms**. This is the
  place to improve. The two runs agree within about 10 % on most legs, `above_airfield` differs by 15 %.
- **Slow graphics:** faster in most places. The two runs differ by up to 36 %, probably because of the other programs, so only the direction counts and not the number.
- **F-16:** one run only, with the most disturbance (`bay`). It says nothing about a difference between the aircraft.
- **RTX 5070:** 130 to 138 FPS everywhere, hardly a frame over 16.8 ms. The same speed on every leg suggests that something else than the graphics card limits it; not examined.
- **Radeon 780M, the main target:** NOT RUN, not available.

![Nine legs of the test flight](environment/baseline.jpg)

### Problems seen in the pictures

| What | Leg | For |
|---|---|---|
| Land beyond the map is angular, with straight beaches. In the north rock and snow change into smooth white domes at a visible line | flights over the edge | 05.2 |
| Rock shows the same pattern again and again on large walls | `pass`, `fjord` | 05.2 |
| One kind of tree, spread evenly | `airfield`, `pass` | 05.3 |
| The wake of the carrier looks like a stencil | `bay` | 05.3 |
| Buildings are plain boxes, the town is hardly noticed from the coast | `airfield`, `town` | 05.3 |
| The water below the sun is almost white | `edge` | 05.4 |
| Far mountains all look alike from high above, haze is weak there | `high` | 05.4 |
| Clouds are small and alike | `islands`, `high` | 05.5 |

### QA report of 05.1

| | |
|---|---|
| Version | `v0.0.4.5` (`9a25c68`) with the changes of this package |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 341 tests, run in five parts at the same time | PASS, 333 passed, 0 failed, 8 ignored (one of them draws the map and was run on its own) |
| `cargo build --release` | PASS |
| Test flight: six measured flights, five with the F-14 and one with the F-16 | PASS, no flight ended early, 1708 (F-14) and 1696 (F-16) entities after both restarts |
| Edge in the north, north-east, west, south, and in the east with afterburner | PASS, the autopilot brought the F-14 back each time |
| Start, pause, restart | PASS |
| Fight: encounter A with the F-16, encounter B with the F-14, each won, lost, paused and restarted | PASS |
| Pictures looked at | the views of the test flight in both cameras, twelve of the edge, nine of encounter A |
| Baseline on 890M and RTX 5070 | PASS as a measurement. **60 FPS on the 890M: not stable over the pass** |
| Radeon 780M, Windows, physical gamepad | **NOT RUN**, not available |
| Flight by a person | **NOT RUN**, up to Daniel |

**FAIL:** none open.

### Open points

| Point | For |
|---|---|
| Everything under "Only there for now" in the [art direction](environment/art-direction.md#only-there-for-now) | 05.2 to 05.5 |
| The carrier circles slowly and is a model of somebody else (CC BY 4.0). The plan asks for an own one that stands still. **Decided by Daniel on 2026-12-25: it stays as it is** | done |
| 60 FPS on the Radeon 780M is not confirmed. The faster 890M does not hold it over the pass with default settings | 05.7 |
| Whether the warning at the edge is early enough in the mountains, felt by a person | 05.6 |

## 05.2 Terrain, coastline and surfaces

The land now goes on beyond the edge of the map as if there were none, rock looks like rock, the mountains stand in groups, and what is seen is exactly what is hit. Flight, camera, controls, fights, ways and limits are the same.

### What was there

Pictures from 18 places before the first change showed that the land within the map was in order: smooth coast, surf, forest, meadows, snow. The crash already asked the real heights of land and sea
(since Sprint 02), and solid buildings have their own boxes. So nothing was built anew. These were the faults:

| Fault | Cause |
|---|---|
| At the edge of the map the beach jumped, surf and shallow water ended, trees stopped at a straight line, mountains turned into white domes | beyond the map there was one height every 384 m, no trees, no depth for the water and no shadows |
| Sunlit walls looked like a pavement of stones as large as houses | one photo of stones, enlarged to 317 m, the same everywhere |
| From high above all mountains looked alike | one height for all of them |
| Beyond the map the crash asked another height than the one that was drawn | the picture had 384 m between two heights, the crash had none |
| On the map picture and crash differed a little within each square of 12 m | two triangles are drawn, the crash asked a curved surface between four points |

### What was changed

| File | Change |
|---|---|
| `src/terrain.rs` | A second grid around the map, 49 x 49 km, one height every 24 m, with the same chunks, levels of detail, shading data and skirts. Trees as far beyond the map as they can be seen. The land at the horizon takes its slope from the land itself, so it has rock instead of domes. `height` follows the triangles that are drawn. Mountains in high and low groups. Fine levels are left out where nobody can come close |
| `assets/shaders/terrain.wesl` | Rock far away from two sizes of the same photo, stretched down the wall and pushed about by noise |
| `assets/shaders/water.wesl`, `src/environment.rs` | A second coast map for shallow water, surf and shadows beyond the map |
| `docs/environment/` | Art direction and map as they are now |

No new asset, dependency, control or tuning value. The five photos of the ground are the CC0 ones that were there.

**The mountains.** Each has the shape it had, only its height is multiplied by 0.5 to 1.05, in groups about 6 km wide. The groups were placed so that the fjord and the pass keep their walls. Coast, islands, valleys, airfield, towns and all
start places did not move.

### Picture and crash

The drawn ground and the ground of the crash were compared over the whole land of the map:

| | Before | Now |
|---|---|---|
| Difference on the map | 0.4 m on average, over 1 m on 11 % of the land, up to 17 m on sharp ridges | none (below 0.05 m, `what_is_seen_is_what_is_hit`) |
| Difference 12.4 km from the middle, beyond the map | 22 m on average, up to 116 m | none |

Nothing was added to the crash itself: it still looks at every metre of the way, at sea level 0, at the boxes of solid buildings, and goes through the one `flight::crash`. `nobody_gets_through_the_ground` flies 6000 times with afterburner
into mountains and sea from everywhere. What is only for the eye (trees, houses and more) is listed in the [art direction](environment/art-direction.md#solid-and-not-solid).

Lower mountains also make the edge safer. Of 1800 flights over it at 300 m above the ground 47 are lost with the stick back at the warning, before it were 140. At 600 m it is 1 instead of 21.

### Frame times, old against new

1920x1080, VSync off, F-14, release build, same computer and power profile as the [baseline](#baseline). Old is the archive `v0.0.4.5`.

Whole test flights gave no clear answer on the 890M: once the new program was faster, once 15 % slower, and each time the second of the two won. So both were flown eight times in the order old, new, new,
old, old, new, new, old, for 25 seconds each, with hardly any other program running. Median time of a frame on the **Radeon 890M**, mean of four runs, in brackets the fastest and the slowest:

| Leg | Old | New |
|---|---|---|
| `pass` | 12.8 ms (11.8 to 14.0) | 12.5 ms (12.1 to 13.1) |
| `mountains` | 10.9 ms (9.9 to 12.3) | 10.9 ms (10.5 to 11.4) |
| `islands` | 8.5 ms (7.7 to 9.9) | 8.0 ms (7.8 to 8.2) |
| `high` | 9.1 ms (8.2 to 11.0) | 8.8 ms (8.5 to 9.1) |
| `airfield` | 11.8 ms (11.4 to 12.2) | 12.0 ms (11.6 to 12.4) |

**No measurable difference.** The same program varies more between two runs than old and new differ. In the one pair of whole flights without load from other programs the new one had 66 to 111 FPS on average, lowest at the pass, where 16 % of the frames took longer than
16.8 ms. So low above land the 890M still does not hold 60 FPS all the time with default settings (05.7).

**RTX 5070:** 135 to 153 FPS on all legs, before 134 to 156, one pair of whole flights.

| What it costs | Old | New |
|---|---|---|
| Building the land at the start | 0.8 s | 2.1 to 2.5 s without load |
| Graphics memory, RTX 5070 | 1124 MiB | 1270 MiB |
| Entities in free flight | 1708 F-14, 1696 F-16 | 2051 F-14, 2039 F-16 |

### Pictures

![Before and after](environment/terrain-before-after.jpg)

### QA report of 05.2

| | |
|---|---|
| Version | `2c99bf1` with the changes of this package |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop, hidden window |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings`, `cargo build --release` | PASS |
| `cargo test`: 345 tests, run in five parts at the same time | PASS, 337 passed, 0 failed, 8 ignored |
| The two long searches over the new land: eight hours of flight of enemies, three hours of fights with random input | PASS, no enemy lost to a mountain, no rule broken |
| Files of textures, models and shaders are found | PASS, no error of the game in any log |
| 18 places before and after, eleven views close to the edge and straight down on it, F-14 and F-16 | PASS: no gap, no step, no double surface seen |
| Edge in the north, north-east, west, south and in the east with afterburner, F-16 | PASS, back each time |
| Crash with afterburner into a wall, into the sea and into land at the edge of the map | PASS, the wreck lies on the surface that is seen |
| Restart: whole test flight, crashes, encounters | PASS, the same number of entities after each |
| Fight: encounter A with the F-14, encounter B with the F-16, each won, lost, paused and restarted | PASS |
| Frame times on 890M and RTX 5070 | PASS as a comparison: not slower than before. **60 FPS on the 890M: not stable at the pass** |
| Mountains, edge of the map and shimmering in motion, seen by a person | PASS. Daniel, short free flight with the F-14 on the RTX 5070, 2026-12-25, asked about these three: it fits |
| Radeon 780M, Windows, physical gamepad | **NOT RUN**, not available |
| F-16 and a fight over the new land, flown by a person | **NOT RUN**, up to Daniel |

**FAIL:** none open.

### Open points

| Point | For |
|---|---|
| The start takes about 1.5 s longer, behind the title | 05.7, if it disturbs |
| 150 MB more graphics memory | 05.7 |
| Very close to a wall the photo of the rock looks stretched, and edges show where it changes from one side to the other | seen only in the last second before a crash, left as it is |
| Trees, buildings, carrier and its wake | 05.3 |
| The bright water in the south-west, haze | 05.4 |

## 05.3 Scenery, landmarks and world dressing

Each part of the coast now has a sign of its own that no other part has, and towns, woods and airfield look lived in. The land, the ways, the limits, flight, camera, controls and fights are the same.

### What was there

Pictures from 25 places before the first change showed what was missing:

| Fault | Now |
|---|---|
| The town was a few white dots from the sea, nothing marked the east of the plain | harbour with cranes, silos, freighter and two breakwaters |
| Nothing to find the way by at the mouth of the side arm in the west | sea arch with six needles |
| Nothing at the entrance of the green valley | listening station with three dishes |
| The lighthouse vanished between trees | 48 m high, the wood around it is cleared |
| Houses stood in a loose crowd, the village in the west had none, because its place was on a mountain | streets, rows of houses with gardens and a church in each place. The west village moved from (-4700, 4550) to (-4000, 4290), down to the shore |
| Woods of one kind of tree, no roads, no fields, no rocks | two kinds, five roads, fields with hedges, rocks in groups |
| Houses in the shade of a mountain were lit as if in the sun | they use the calculated shade of the land, as the trees do |
| Parked jets were an older F-14 of somebody else | our own F-14 and F-16 |
| A few dark blue dots on the far coast: at the edge of a triangle seen from the side, multisampling asks for values outside of it, and the light became negative | both shaders keep the values within their limits. Counted in the same 25 pictures: 21 such pixels before, 91 with the new fields, 0 now |
| The wake of the carrier was straight, although the ship circles, and ended in a dark rectangle | it follows the circle. The rectangle was the shadow of the foam, which it no longer has |

### What was changed

| File | Change |
|---|---|
| `src/scenery.rs` | New: harbour, listening station, sea arch, and what of them is solid |
| `src/landmarks.rs` | Roads, streets, towns, tower, lighthouse, parked jets, wake. `solids` is the one list of everything solid but land and carrier |
| `src/terrain.rs`, `assets/shaders/terrain.wesl` | A skerry below the arch, a second kind of tree, rocks, fields with hedges, room for roads and landmarks in the woods |
| `assets/shaders/tree.wesl` | Also for buildings and roads. Shade within its limits |
| `src/loading.rs` | The view from above behind the title now also shows a road, so that its shader is ready before the flight |
| `src/enemy.rs` | `BUILDINGS` can be read by a test. No change of what enemies do |
| `tools/build_parked.py`, `assets/models/f14_parked.glb`, `f16_parked.glb` | New: the parked jets, about 5200 triangles each, from our own models |
| `tools/prepare_models.py` | The part for the old parked F-14 is gone |
| `tools/draw_map.sh`, `docs/environment/`, `assets/CREDITS.md`, `README.md`, `AGENTS.md` | Map, art direction, licences and notes as they are now |

No new dependency, control or tuning value. All of it is made by our own code and tools. **One licence less:** the parked F-14 by dwsd (CC BY 4.0) is out of the game. The carrier (CC BY 4.0) is the only model of somebody else that is left.

### Solid or not

The whole table is in the [art direction](environment/art-direction.md#solid-and-not-solid). New and solid are the quay with halls, silos, cranes and freighter, the breakwaters, the three dishes and the rock of the arch. Its opening is free, and one can fly through.
Houses, trees, small rocks, containers, boats and parked jets are only for the eye. There is no system and no physics for any of it.

Enemies only know the land and come down to 60 m above it. So nothing solid is higher than 54 m, and the look of the three landmarks was chosen for that.

### New tests

| Test | What it guards |
|---|---|
| `nothing_solid_stands_in_the_way` | every corner of every solid box: 400 m from the ways, out of the bay at the start and of the approach to the runway, below 54 m |
| `what_is_solid_is_also_seen` | no invisible walls: each box is filled by what is drawn and does not reach beyond it |
| `the_arch_is_open` | free in the middle, solid at the feet and the top |
| `towns_have_houses_on_good_ground` | more than 25 houses in each place, on land from 5 m on, not on a road, not in the harbour, no street above or below the ground, the same result each time |
| `roads_run_over_gentle_dry_land` | every 20 m: dry, less than 20 % of slope, past everything solid |

The last one found a real fault while it was written: the road through the valley climbed a wall behind the village up to 408 m. It now ends at the village.

### Frame times, old against new

1920x1080, VSync off, F-14, release build. Old is the commit before this package. Four legs of 3 to 4 seconds each, old and new by turns in changing order. The limits in the shaders came after the measurement, they are one `clamp`. Median time of a frame:

**Radeon 890M**, mean of five runs each, in brackets the fastest and the slowest:

| Leg | Old | New |
|---|---|---|
| `airfield` | 12.2 ms (11.6 to 12.9) | 12.2 ms (11.4 to 13.1) |
| `town` | 12.5 ms (12.0 to 13.3) | 12.6 ms (11.8 to 13.5) |
| `harbour`, new for this comparison: over the sea towards it | 11.3 ms (10.6 to 12.1) | 11.4 ms (10.6 to 12.1) |
| `pass` | 12.7 ms (11.9 to 13.0) | 12.8 ms (12.0 to 13.7) |

**No measurable difference.** Programs of other projects ran at the same time and made both versions up to 15 % slower in some runs.

**RTX 5070**, two usable runs each: old 6.3 to 6.8 ms, new 6.2 to 7.3 ms, so 135 FPS and more. Only over the town the new one was slower in both, by about 0.6 ms. Four more runs, two of each version, were
useless. In three of them other programs took 12 to 19 processor cores, in the fourth nobody recorded the load.

| What it costs | Old | New |
|---|---|---|
| Building the land at the start | 2.3 s | 2.4 to 2.6 s |
| Graphics memory, RTX 5070 | 1270 MiB | 1270 MiB |
| Entities in free flight | 2051 F-14, 2039 F-16 | 2351 F-14, 2339 F-16 |

### Pictures

![Before and after](environment/scenery-before-after.jpg)

### QA report of 05.3

| | |
|---|---|
| Version | `efe94bf` with the changes of this package |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop, hidden window |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings`, `cargo build --release` | PASS |
| `cargo test`: 349 tests, run in five parts at the same time | PASS, 341 passed, 0 failed, 8 ignored |
| The eight ignored ones, run on their own: eight hours of flight of enemies, three hours of fights with random input, whole fights, map and measurements | PASS, no enemy lost to a mountain, no rule broken |
| Land, ways and edge measured again for the map | PASS, the same numbers as in 05.1 |
| Pictures from the same 25 places before and after, and 63 more of the new things, from behind and from above, F-14 and F-16 | PASS after corrections: nothing floats, no wrong axis or scale, no missing material seen |
| From harbour, sea arch, listening station, lighthouse, airfield and carrier over the edge and back | PASS, the autopilot turns back each time. Two flights without any steering, at 250 and 900 m, hit a mountain. This is the known limit of the autopilot, which does not climb. They passed higher up |
| Flying into crane, freighter, silos, halls, breakwater, dish, foot and top of the arch, needle, lighthouse, tower | PASS, lost each time |
| Flying through the opening of the arch, over the breakwater, through houses and trees | PASS, never lost |
| Marks of targets in front of harbour, station, arch and airfield | PASS, readable |
| Encounter A with the F-14, B with the F-16: won, lost, paused, restarted | PASS |
| Two restarts after each of six flights, eight in each encounter | PASS, the same number of entities after each: 2351 F-14, 2339 F-16, 2398 in A, 2478 in B. Before this package it were 2051 and 2039 |
| Frame times on 890M and RTX 5070 | PASS as a comparison, see above |
| Radeon 780M, Windows, physical gamepad | **NOT RUN**, not available |
| Flight by a person | PASS. Daniel, free flight with the F-16 on the RTX 5070, 2026-12-25: it fits very well |
| F-14 and a fight over the new scenery, flown by a person | **NOT RUN**, up to Daniel |

**FAIL:** none open.

### Open points

| Point | For |
|---|---|
| Levels of detail for trees, rocks and houses. So far each square is drawn up to a fixed distance | 05.7 |
| Houses, halls and containers have no windows or doors. From 100 m on nobody sees it | stays, unless a mission leads closer |
| Nothing moves in harbour and towns: no cars, no people, no cranes at work | not planned |

## 05.4 Sky, lighting and atmospheric perspective

The sky is blue now and almost white at the horizon, mountains stand in rows that melt into it, sunlight is warm, and the sea below the sun no longer dazzles. Land, ways, flight, camera, controls and fights are the same.

### What was there

Bevy's physical atmosphere, one sun, an environment light made from the sky, three shadow cascades and the calculated shadows of the mountains were there since Sprint 02 and stay. No other pipeline was needed.
Pictures from 32 places in all directions and heights and of nine moments of fights showed these faults:

| Fault | Cause |
|---|---|
| Below the sun the sea was white. The panel with target and weapon could hardly be read in front of it, contrast 1.9:1 | the sun in the waves is many times brighter than white |
| The whole sky was pale | Bevy's `ScatteringMedium::earth` is made for 60 km of air, its `Atmosphere::earth` spreads it over 100 km. So there was two thirds too much air, and our factor of 1.5 came on top |
| A line of wrong colour, one pixel high, ran over every mountain at the height of the horizon | the same: so much air that the blue in Bevy's tables became 0 |
| Far mountains all looked alike from high above, and the sea ended in a hard step below the sky | the blue of the air alone does not separate them |
| Close to the horizon the sea got darker again | the table for the air ended after 40 km, the sea after 70 |
| Clouds were pinkish grey in front of the sky | they had a haze colour of their own that did not fit |

### What was changed

| File | Change |
|---|---|
| `assets/config/tuning.ron`, `src/config.rs` | New section `light` with eight values, and `shadow_distance` in `graphics`. All with limits |
| `src/environment.rs` | The air is 60 km high. `environment::light` applies the section at the start, and after a restart if the file has other values |
| `src/camera.rs` | Bevy's own `DistanceFog`, and the air is calculated as far as the sea reaches |
| `assets/shaders/water.wesl` | The light on the water is weakened by a logarithm, so waves stay visible in it. Foam is left out |
| `assets/shaders/puff.wesl` | Clouds and smoke use the haze of the land instead of a colour of their own |
| `docs/environment/art-direction.md`, `AGENTS.md`, `README.md` | What each value does, and what to look at after changing one |

No new dependency, asset, control or render pipeline. The values and what they do are in the [art direction](environment/art-direction.md#light).

### What it does to the picture

Measured in the same pictures before and after, F-14, 1280x720:

| | Old | New |
|---|---|---|
| Nearly white pixels in seven views into the sun | 1.1 to 1.8 % | 0 to 0.04 % |
| Contrast of the panel in front of the glitter, no target | 1.8 to 2.0 : 1 | 2.6 to 3.0 : 1 |
| The same with a locked target | 2.6 to 2.7 : 1 | 4.3 to 4.4 : 1 |
| Brightness of a valley floor in the shade, linear | 0.045 | 0.039 |
| Brightness of the rock above it | 0.084 | 0.102 |
| Contrast that haze takes at 3, 6, 15 and 35 km, besides the blue of the air | 0 | 1, 4, 24 and 77 % |

The valley floor is a little darker than before. Light from the sky is stronger to make up for the clearer air, more of it would have made the shade flat.

**Shadows** stay as they were. 1400 and 2200 m were compared at 11 places from 40 to 1300 m high, 3000 m at six of them. The pictures hardly differ, and 1400 m saved no time that could be measured (see below).
So the range stays at 2200 m, and is a value now. No acne, no double shadow and no visible seam between the cascades.

### New tests

| Test | What it guards |
|---|---|
| `a_restart_applies_other_light_and_the_same_light_changes_nothing` | the values of the file arrive, a restart with the same ones does not touch the sky, one with others does, and haze hides less than 5 % of a target at 6 km |
| `unusable_values_are_refused_by_name`, nine new cases | the limits of the new values |

### Frame times, old against new

1920x1080, VSync off, F-14, release build. Old is the commit before this package. Four legs of 3 seconds each, old and new by turns, four runs each. Median time of a frame, mean of the runs, in brackets the fastest and the slowest:

| Leg | 890M old | 890M new | 890M new, shadows 1400 m | RTX 5070 old | RTX 5070 new |
|---|---|---|---|---|---|
| `airfield` | 13.7 ms (11.8 to 14.9) | 13.7 ms (12.2 to 15.1) | 12.9 ms (11.9 to 13.9) | 7.3 ms (7.0 to 7.7) | 7.3 ms (7.1 to 7.6) |
| `sun_sea`, low over the sea into the sun | 9.2 ms (8.2 to 9.7) | 9.1 ms (8.6 to 9.8) | 8.9 ms (8.2 to 9.7) | 6.8 ms (6.5 to 7.2) | 6.7 ms (6.4 to 7.2) |
| `pass` | 13.6 ms (12.5 to 15.2) | 14.1 ms (13.0 to 15.4) | 13.7 ms (12.4 to 14.9) | 6.8 ms (6.6 to 7.2) | 6.8 ms (6.6 to 7.1) |
| `high`, 2800 m | 9.8 ms (8.9 to 10.8) | 9.8 ms (9.0 to 10.8) | 9.6 ms (8.8 to 10.7) | 6.9 ms (6.6 to 7.3) | 6.9 ms (6.8 to 7.0) |

**No measurable difference.** All differences are smaller than the spread between two runs of the same program. On the 890M the first half of the runs was up to 20 % slower than the second for every version, on average.
On the RTX 5070 another program used about one processor core during most runs.

### Pictures

![Before and after](environment/light-before-after.jpg)

### QA report of 05.4

| | |
|---|---|
| Version | `ba0e9d2` with the changes of this package |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop, hidden window |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings`, `cargo build --release` | PASS |
| `cargo test`: 350 tests, run in five parts at the same time | PASS, 342 passed, 0 failed, 8 ignored |
| The eight ignored ones, run on their own: eight hours of flight of enemies, three hours of fights with random input, whole fights, map and measurements | PASS, no enemy lost to a mountain, no rule broken |
| Pictures from the same 32 places before and after, in all directions, 14 to 3100 m high, both cameras | PASS after corrections. The first values made the sea below the sun one flat patch and the shade too dark |
| Sky in eight directions at 300 and 2600 m, and during a loop into the sun | PASS, no seam, no jump of brightness |
| The line of wrong colour on mountains at the height of the horizon | PASS, gone |
| Nine moments of fights with F-14 and F-16, in front of sky, clouds, sun, sea, woods, rock and mountains: jets, enemies, marks, tracers, flares, missiles and smoke | PASS, readable. A target 0.5 miles away is a few pixels, as before. The mark shows where it is |
| Shadows from 40 to 1300 m high, with three ranges | PASS |
| `tools/environment.txt` with F-14 and F-16 | PASS |
| Encounter A with the F-14, B with the F-16: won, lost, paused, restarted, crashed | PASS |
| Restarts, number of entities | PASS, as before: 2351 F-14, 2339 F-16, 2398 in A, 2478 in B |
| Other light in the file while the game runs, R, the old light again, R | PASS, applied each time, the last picture is like the first |
| Pause for more than a second | PASS, the picture stands still |
| Pictures in windows of 1024x768 without antialiasing, 1280x720 and 2560x1080, each started in its size | PASS |
| Changing the size of a window while the game runs | **NOT RUN**, the hidden window cannot do it |
| Frame times on 890M and RTX 5070 | PASS as a comparison, see above |
| Radeon 780M, Windows, physical gamepad | **NOT RUN**, not available |
| Flight by a person | PASS. Daniel, free flight with the F-14 on the RTX 5070, 2026-12-25: it fits |
| F-16 and a fight in the new light, flown by a person | **NOT RUN**, up to Daniel |

**FAIL:** none open.

### Limits

- Where the far sea meets the sky, one row of pixels is about 5 % darker than both. Bevy's sky looks at one sample of each pixel only, so edges in front of the sky are not smoothed fully. This was so before. With `antialiasing: 1` it was not seen.
- Seen into the sun, the upper side of the light grey jets is nearly white. It stands out better than before, because the sea behind it is darker.
- The haze knows one colour for all directions. It fits the horizon all around, but does not get warmer towards the sun. The blue of the air does.
- `sun_color` changes the sun, not the calculated shadows of the mountains. Another direction of the sun needs a change of the code, see the art direction.

### Open points

| Point | For |
|---|---|
| Clouds are still small and alike. Whatever is added needs the haze as in `puff.wesl` | 05.5 |
| Cheaper settings for slow graphics. `shadow_distance` is one more value for it, but saved nothing measurable on the 890M | 05.7 |
| Time of day, weather and moving sun | not planned |

## 05.5 Clouds, wind and environmental effects

The sky has clouds of three sizes with one common flat underside, a thin veil far above them, and one wind that moves all of it. Each cloud has its own shadow on land and sea, and gusts run over the water. Flight, camera, controls,
instruments, enemies and weapons are the same.

### What was there

| Subject | Found |
|---|---|
| Clouds | 84, small, ragged and all alike, undersides anywhere from 1050 to 1750 m. They jumped to the other side 16 km from the player, while still seen |
| Shadows of clouds | from a noise pattern of its own. They belonged to no cloud, and trees and houses had none |
| Sky above the clouds | empty |
| Water | waves, foam and surf move. Large patches of colour hardly did |
| Glow of the nozzles, flame and light of the burner, trails of engines and wing tips, red, green and white lights and strobes of the player | there since Sprints 02 and 03, driven by the flight itself |
| Shadow of the own aircraft, height above ground | a real shadow, and `GND` in the panel, amber below 60 m |

So the effects on the aircraft that the package asks for were there already. They were checked, not built a second time. One fault was found in them, see below.

### What was changed

| File | Change |
|---|---|
| `src/clouds.rs` | New: the field of clouds, its shadows, the veil and the wind. The old code for clouds in `environment.rs` is gone |
| `assets/shaders/wind.wesl` | New: wind and shadows of clouds for all shaders of the world |
| `assets/shaders/veil.wesl` | New: thin ice clouds at 7500 m |
| `assets/shaders/puff.wesl` | Clouds have a flat, darker underside and end softly in the distance. They open slowly in front of aircraft. Smoke and explosions look as before |
| `assets/shaders/water.wesl`, `terrain.wesl`, `tree.wesl` | Shadows of the real clouds, also on trees and houses. Gusts on the sea. All waves now fit into the hour after which the clock of the shaders begins again; before, the sea jumped once an hour |
| `src/effects.rs` | The end of a trail fades out at any frame rate, and a pause changes nothing of it |
| `src/config.rs`, `assets/config/tuning.ron` | New value `clouds` in `graphics`: 2 = all, 1 = half, 0 = none |
| `src/terrain.rs`, `src/landmarks.rs`, `src/textures.rs`, `src/main.rs` | Only what is needed to hand the shadows on |

No new dependency, asset or control. Nothing is a particle system: clouds are 152 objects that share eight meshes and one material, the veil is one square. All are made once at the start. What the world looks like now is in the
[art direction](environment/art-direction.md#clouds-and-wind).

**Why nothing can pile up.** Where a cloud is follows from the clock alone. Nothing is spawned or removed in flight, a pause holds the clock, and a restart does not touch the clouds.

**Nothing hides behind a cloud.** Clouds open around the line of sight to the player. In front of the three nearest other aircraft 22 % of them is left. The view from above leaves out all clouds above the player.

**The fault in the trails.** The distance between two points of a trail was measured from the wrong point. With many pictures per second a trail got up to twice as many points as planned, reached its limit of 150 and ended suddenly after
about two thirds of its life. Trails of missiles use the same code and profit as well.

**Tried and left out.** Spray on the water below a low aircraft, as one more sign of height. In the normal view it lies hidden behind the panel at the lower edge, so it showed nothing. The shadow does it better.

### New tests

| Test | What it guards |
|---|---|
| `the_shaders_know_the_same_wind` | wind, field and slant of the light are the same in Rust and in the shaders, and clouds change sides only where they are not drawn |
| `the_wind_carries_the_clouds_and_nothing_jumps` | movement by the wind only, also over the full hour and with the player anywhere. A pause holds them, the number of entities stays |
| `no_cloud_touches_the_mountains` | in 60 minutes of wind no land reaches the underside of a cloud |
| `every_cloud_has_its_shadow_and_the_land_stays_bright` | shadows lie where the sunlight through the cloud ends |
| `fewer_clouds_are_some_of_all_and_none_is_a_clear_sky` | the three levels |
| `clouds_open_in_front_of_the_player_and_the_nearest_others` | who is kept in sight, and that nobody is forgotten there |
| `the_trails_of_an_aircraft_have_a_limit_and_a_pause_holds_them` | at 20, 60 and 150 pictures per second: at most 150 points, none older than its life, no end cut off |
| `unusable_values_are_refused_by_name`, one new case | the limit of `clouds` |

### Frame times, old against new

1920x1080, VSync off, F-14, release build. Old is the commit before this package. Five legs of 3 seconds each, old and new by turns, five runs each on the 890M and two each on the RTX 5070. Median time of a frame, mean of the runs, in brackets the fastest and the slowest:

| Leg | 890M old | 890M new | RTX 5070 old | RTX 5070 new |
|---|---|---|---|---|
| `airfield` | 14.5 ms (14.0 to 15.1) | 14.4 ms (14.0 to 14.8) | 9.5 ms (7.4 to 11.6) | 8.2 ms (8.0 to 8.5) |
| `sun_sea`, low over the sea into the sun | 10.7 ms (10.1 to 12.1) | 10.5 ms (10.1 to 10.9) | 7.9 ms (6.2 to 9.6) | 7.3 ms (7.2 to 7.5) |
| `pass` | 15.1 ms (14.7 to 15.5) | 15.2 ms (14.8 to 15.6) | 7.2 ms (6.6 to 7.7) | 7.4 ms (7.2 to 7.6) |
| `high`, 2800 m | 12.3 ms (11.0 to 15.2) | 11.6 ms (10.8 to 12.1) | 7.6 ms (7.5 to 7.6) | 8.1 ms (7.8 to 8.4) |
| `cloud`, new: through the place of the largest cloud at 1600 m | 11.9 ms (10.7 to 13.2) | 11.2 ms (10.6 to 11.5) | 7.6 ms (7.5 to 7.7) | 7.9 ms (7.8 to 7.9) |

**No measurable difference on the 890M.** On the RTX 5070 `high` and `cloud` may cost 0.3 to 0.5 ms more, but two runs are too few to be sure. Other programs kept 4 to 9 cores busy all the time, and the laptop was in its power profile
`low-power`. Two earlier series were thrown away, because up to 20 other processes were at work and runs of the same program differed by up to a factor of two. The last change of `puff.wesl`, the soft opening of clouds, is in two of the five new
runs on the 890M and in none on the RTX 5070.

### Memory and entities

Old and new program at the same time, F-16, 195 seconds with an enemy, cannon, missiles, flares, three pauses, both cameras and four restarts:

| | Old | New |
|---|---|---|
| Memory after 45, 105, 150 and 195 s | 1548, 1585, 1586, 1584 MiB | 1615, 1649, 1650, 1650 MiB |
| Most entities at once, in 13 parts of the flight | 2385 to 2431 | 2463 to 2509 |

Both stop growing at the same time. The new one has 78 entities more in every part, and needs 64 MiB more. 69 of the 78 are clouds and
the veil, the others are made once at the start (Bevy keeps resources as entities too).

### Pictures

![Before and after](environment/clouds-before-after.jpg)

### QA report of 05.5

| | |
|---|---|
| Version | `53d4e4e` with the changes of this package |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop, hidden window |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings`, `cargo build --release` | PASS |
| `cargo test`: 358 tests, run in five parts at the same time | PASS, 349 passed, 0 failed, 9 ignored |
| The nine ignored ones, run on their own: eight hours of flight of enemies, three hours of fights with random input, whole fights, map, clouds and measurements | PASS, no enemy lost to a mountain, no rule broken |
| Pictures from the same 24 places before and after, in all directions, 135 to 3100 m high, both cameras | PASS after corrections. The first version had puffs that floated above their cloud, was one flat white from above, and let clouds cut into mountains |
| Low, middle and high flight, all directions, through the largest cloud | PASS, clouds dissolve in front of the camera |
| A target right behind a large cloud, 2 miles and 1000 m away, with and without the thinning | PASS. Without it the target is lost in white, with it the view is free |
| View from above: below, inside and above a cloud | PASS. The first version hid the jet below clouds |
| Smoke, fire, soot, pieces and explosions beside the old program | PASS, they look the same |
| Nozzle glow, flame, trails, lights and strobes of the player, shadow on water and land | PASS, there and driven by the flight |
| `clouds` 0, 1 and 2 from the same places | PASS, a clear sky, half and all |
| `tools/environment.txt` with F-14 and F-16, with a pause and two restarts | PASS, always 2429 and 2417 entities |
| Encounter A with the F-14, B with the F-16: won, lost, paused, restarted, crashed | PASS, 2476 and 2556 entities after every restart |
| Pause for two seconds | PASS, not one pixel differs |
| 195 seconds beside the old program | PASS, nothing grows |
| Flicker and jumps: 64 pictures, one every 0.1 s, in level flight and through the largest cloud, difference from each to the next | PASS after a correction. At first large puffs were gone from one picture to the next when they came close to the aircraft (difference 0.080, now at most 0.027) |
| The same as a moving picture, watched by a person | **NOT RUN** |
| Frame times on 890M and RTX 5070 | PASS as a comparison, see above |
| Radeon 780M, Windows, physical gamepad | **NOT RUN**, not available |
| Flight by a person | **NOT RUN**, up to Daniel |

**FAIL:** none open.

### Limits

- In front of a bright cloud the letters of the compass have a contrast of only about 2.4 : 1. They can be read, but not as well as in front of the sky. In front of snow it was 2.0 : 1 before already. The instruments were not part of this package.
- Clouds are soft discs that face the camera. Right inside a large one single discs can be made out for a moment.
- When an aircraft behind a cloud is destroyed, the cloud in front of it closes at once.
- Clouds do not hide anybody from enemies or from a lock, and do not shake the aircraft. They are only for the eye.
- Enemies have no lights and no trails of their own. The package asked for them on the aircraft of the player only as far as they were cheap and there.
- The game needs about half a second longer to start, for the height of the clouds above the mountains (measured in the test build).

### Open points

| Point | For |
|---|---|
| Lights or short trails for enemies, if fights in front of clouds need them | 05.6 |
| Darker ground behind the compass | 05.6 or whoever changes the instruments next |
| `clouds` as a part of cheaper settings for slow graphics | 05.7 |

## 05.6 Flight view integration and combat readability

Both cameras, the instruments and the world were flown through together, in normal flight, in fights and at the places where they get in each other's way. Six faults were found, five of them are corrected and one is an open decision.
Flight, controls, enemies, weapons, damage and all tuning values are the same, and so is the normal view behind the aircraft.

### What was found

| Fault | Where | Now |
|---|---|---|
| The view from above cut mountains open. The sky showed inside of them, slivers of rock floated in the picture, and the aircraft was hidden | beside every steep wall that is higher than the aircraft | corrected |
| For about a second after a change from the view from above to the normal one the aircraft hung behind the panel at the lower edge | everywhere | corrected |
| From above and towards the sun the whole sea was beige glare. The aircraft could not be seen | over water with a heading of about 240°, less of it from 220° to 260° | corrected |
| Surf more than 100 m wide, one white plain that looks like snow or concrete | end of the fjord, where the bottom hardly falls | corrected |
| Letters on the panels and the compass were washed out in front of clouds, snow, surf and sand | both views | corrected |
| The light grey aircraft hardly stands out in the view from above | over sunlit rock and over the wake of the carrier | **open**, see below |

Without a fault: the normal view is never hidden by land or a building, and the camera is never inside of one. Harbour, tower, arch, forest, low flight over the sea, dive, afterburner and loop are clear. The frame around a target, tracers,
missiles, flares and warnings can be made out in front of all ten backgrounds that were tried. So enemies got no lights or trails of their own.

### What was changed

| File | Change |
|---|---|
| `src/camera.rs` | The view from above goes back along its parallel rays until no land stands in its front plane, and looks down more steeply when a ridge is behind the aircraft. Another camera shows its finished view at once |
| `src/hud.rs` | The plate behind the instruments covers 84 % instead of 58 % |
| `assets/shaders/water.wesl` | Surf is as wide as on a usual beach where the bottom is flat. From above and towards the sun the sea is dark blue with a few sparks |
| `src/tests.rs`, `src/camera.rs`, `src/hud.rs` | Tests, see below |

No new dependency, asset, control or tuning value.

### The camera, before and after

The package allows changes of the camera only for a proven fault. This is what is different, and nothing else:

| | Before | After |
|---|---|---|
| View from above, distance | 550 m | 550 m, and more only where land would stand in the front plane. The picture stays the same, because the rays are parallel |
| View from above, angle | 46° | 46°, and steeper only if a ridge within 2000 m behind the aircraft hides it |
| Change of the camera in flight | swings over | there at once, as it already was in a pause |
| Normal view | | the same angle, distance, zoom and movement |

Measured with `look_at_the_view`: 300 restless flights for each line, about 71 minutes, many of them low and towards buildings.

| Share of the time | F-14 before | F-14 after | F-16 before | F-16 after |
|---|---|---|---|---|
| From above: mountain cut open | 0.80 % | 0.00 % | 0.71 % | 0.00 % |
| From above: aircraft hidden by land, in brackets the longest time | 0.02 % (0.92 s) | 0.02 % (0.58 s) | 0.02 % (0.93 s) | 0.02 % (0.60 s) |
| Camera changed every 2.5 s: aircraft too low in the picture | 12.75 % | 0.00 % | 16.73 % | 0.01 % |
| Normal view: aircraft hidden | 0.00 % | 0.00 % | 0.00 % | 0.00 % |
| Normal view: aircraft too low in the picture | 0.04 % | 0.04 % | 0.02 % | 0.02 % |

### Contrast of the instruments

Calculated as in WCAG 2 from colours that were measured in pictures. 4.5 is the usual limit for text, 3 for large or bold text.

| Behind the panel | White, before | White, after | Amber, before | Amber, after | Faint, before | Faint, after |
|---|---|---|---|---|---|---|
| Cloud in the sun | 2.3 | 5.0 | 1.5 | 3.3 | 1.8 | 3.5 |
| Snow | 2.2 | 4.7 | 1.5 | 3.2 | 1.7 | 3.3 |
| Surf | 2.5 | 5.3 | 1.7 | 3.6 | 1.9 | 3.7 |

### New tests

| Test | What it guards |
|---|---|
| `mountains_neither_hide_the_aircraft_nor_are_cut_open_in_the_overview` | six of the places where it happened |
| `the_overview_only_goes_back_for_mountains` | over the sea, the plain and high above the mountains the view from above is exactly the old one |
| `switching_the_camera_shows_the_finished_view_at_once` | in flight and in a pause, in both directions. Before, only the pause was tested |
| `instruments_can_be_read_in_front_of_clouds_and_snow` | the contrast above |
| `look_at_the_view`, ignored | prints the shares of time above |

### Frame times, old against new

1920x1080, VSync off, F-14, release build. Old is the commit before this package. Legs of 3 seconds in the order old, new, new, old. Median time of a frame, both runs of each program:

| Leg | 890M old | 890M new | RTX 5070 old | RTX 5070 new |
|---|---|---|---|---|
| `airfield` | 16.1 and 16.5 ms | 15.1 and 15.8 ms | 9.3 and 9.9 ms | 9.3 and 10.4 ms |
| `pass` | 15.8 and 16.0 ms | 15.4 and 16.6 ms | 8.9 and 9.4 ms | 8.8 and 9.6 ms |
| `cloud` | 13.1 and 13.3 ms | 12.7 and 13.2 ms | 9.2 and 9.7 ms | 9.0 and 10.0 ms |
| from above, sea towards the sun | 12.5 and 14.1 ms | 11.8 and 12.4 ms | 9.2 and 9.2 ms | 9.2 and 9.6 ms |
| from above, mountains | 13.6 and 15.6 ms | 14.4 and 14.5 ms | 8.8 and 9.2 ms | 9.0 and 9.4 ms |
| from above, airfield | 13.6 and 15.3 ms | 14.6 and 15.3 ms | 9.0 and 9.5 ms | 8.6 and 10.3 ms |
| `edge` | 12.0 and 15.0 ms | 9.9 and 12.1 ms | | |
| `high` | 11.9 and 14.9 ms | 10.6 and 11.9 ms | | |

**No measurable difference.** Two flights of the same program differ more than the two programs do. Four to six other processes were busy all the time, and the laptop was in its power profile `low-power`.
On the 890M the airfield and the pass stay at about 60 pictures per second without VSync, with about a third of the frames longer than 16.8 ms. That was so before this package.

### Pictures

![Before and after](environment/view-before-after.jpg)

### QA report of 05.6

| | |
|---|---|
| Version | `65f7b5f` with the changes of this package |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop, hidden window |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings`, `cargo build --release` | PASS |
| `cargo test`: 362 tests, run in five parts at the same time | PASS, 352 passed, 0 failed, 10 ignored |
| Eight of the ten ignored ones, run on their own: hours of flight of enemies, hours of fights with random input, whole fights, measurements, the view | PASS, no enemy lost to a mountain, no rule broken |
| The other two, which draw the map and measure the clouds | **NOT RUN**, land and clouds are unchanged |
| `tools/environment.txt` before and after, F-14 and F-16, with a pause and two restarts | PASS, 2429 and 2417 entities after each restart, as before |
| View from above at nine places beside mountains, before and after | PASS after corrections, no mountain is cut open |
| Fight in front of ten backgrounds, both views, before and after: sea, sun, clouds, snow, fjord, rock, forest, haze, town | PASS for the target, shots, warnings and instruments. Own aircraft from above over sunlit rock: **open**, see the limits |
| Encounter B as a hard fight of 48 seconds with full speed, sharp turns, roll, loop, dive, flares, both cameras, a pause and four restarts, F-14 and F-16 | PASS, 2568 and 2556 entities after every restart |
| Encounter A with the F-14, B with the F-16: won, lost, paused, restarted, crashed | PASS, 2476 and 2556 entities after every restart |
| Crash into sea, mountain, tower and silo in both views, each with a restart | PASS, the place of the crash is seen, 2429 entities after each of the eight |
| Low through the forest | PASS, trees are decoration and do not stop anybody |
| Edge of the map at four places with full speed | PASS, the autopilot brings the aircraft back. One of the flights was cut off twice by a time limit of the test itself while the computer was busy, and passed with more time |
| 5 seconds at top speed towards the mountains and 4 seconds from above, a picture every 0.1 s | PASS, land and horizon do not jump |
| Instruments at 1280x720, 1280x800, 1920x1080, 1024x768 and 2560x1080, the last two also with a list of damage, pause and defeat | PASS, nothing overlaps or leaves the picture |
| Return to a menu | not applicable, the game has none |
| Changing the size of the window while it runs | **NOT RUN**, a hidden window cannot |
| Radeon 780M, Windows, physical gamepad | **NOT RUN**, not available |
| Flight by a person | **NOT RUN**, up to Daniel |

**FAIL:** none open.

### Limits

- **The light grey aircraft hardly stands out from sunlit rock and from the wake of the carrier in the view from above.** Darker ground was tried and taken back: it made the whole land dull and helped little. What would help is a mark or an
  outline for the own aircraft, and that is a new part of the instruments, so it was not built. The normal view does not have this problem.
- In the view from above the aircraft can still be behind a very steep ridge for up to 0.6 s when it has just flown over it, 0.02 % of the time.
- The small lines of the pause screen have no plate. In front of light rock they are harder to read than the title above them.
- An enemy is only a few pixels large beyond about half a mile. There the frame around it leads the eye, not its shape.

### Open points

| Point | For |
|---|---|
| Mark the own aircraft in the view from above, yes or no | Daniel |
| Frame rates on the 890M | 05.7 |
| Feel of the immediate change of the camera and of the darker panels | the next flight by Daniel |
