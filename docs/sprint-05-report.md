# Sprint 05 report: 3D Environments & Atmospheric Effects

The packages of this sprint are 05.1 to 05.9. It ends with the internal mini-release `v0.0.5`, which is a package of its own (05.9).

Status: **05.1 built, checked and committed at Daniel's request on 2026-12-25.** Nobody has flown it by hand yet.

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
| The carrier circles slowly and is a model of somebody else (CC BY 4.0). The plan asks for an own one that stands still. To be decided by Daniel: keep it, or build an own one | 05.3 |
| 60 FPS on the Radeon 780M is not confirmed. The faster 890M does not hold it over the pass with default settings | 05.7 |
| Whether the warning at the edge is early enough in the mountains, felt by a person | 05.6 |
