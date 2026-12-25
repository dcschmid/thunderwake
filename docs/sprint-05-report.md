# Sprint 05 report: 3D Environments & Atmospheric Effects

The packages of this sprint are 05.1 to 05.9. It ends with the internal mini-release `v0.0.5`, which is a package of its own (05.9).

Status: **05.1 and 05.2 built, checked and committed at Daniel's request on 2026-12-25.** Daniel flew the F-14 of 05.2 in free flight on the same day and approved it. The F-16 and a fight over the new land have not been flown by a person.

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
