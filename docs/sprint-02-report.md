# Sprint 02 report: Arcade Flight Physics & Dynamic Camera

Status: **02.1 to 02.5 done** (baseline, input, speed and turns, altitude and ground contact, drawn
attitude), plus rolls and loops at Daniel's request.
02.6: camera from close behind instead of the oblique bird's-eye view, at Daniel's request.
02.7 done (instruments, pause, restart), accepted by Daniel on 2026-12-23.
02.8 (tuning, playtest, QA) skipped: Daniel decided on 2026-12-23 that it is not needed. Its own checks
were not run; what is still open is marked NOT RUN in the sections below.
02.9: `v0.0.2` accepted by Daniel on 2026-12-23 and released internally.

Speeds and distances use the units of `assets/config/tuning.ron` (m/s, m). The HUD shows the same
values in knots and feet: 100 m/s = 194 kt, 100 m = 328 ft. All are game values.

## 02.1 Baseline and flight-tuning inventory

Baseline commit: `ddd65db`. Flight, camera and input behaviour were not changed in 02.1.

### What the repository contains

The prototype is further along than the Sprint 02 packages assume. `docs/sprint-01-report.md`,
`AGENTS.md` and `CLAUDE.md` do not exist; the code and README were used instead. No basic Sprint 01
function is missing.

| Topic | Implemented | Differs from the v1.1 plan |
|---|---|---|
| Versions | Bevy 0.20.1 (locked), Rust 1.97.1 or newer, built with 1.99.1 | no |
| Keyboard | A/D, W/S, Q/E, Shift, C, R, Esc; arrows and Page Up/Down as extras | no |
| Gamepad | left stick, LT/RT, RB, Y, Start | restart is on Select, not X; LB also fires the afterburner |
| Simulation step | `Update`, frame time split into sub-steps of at most 1/120 s, capped at 0.1 s | **no `FixedUpdate`** |
| Afterburner | hold, separate top speed and acceleration, smooth return | already there (planned for 02.3) |
| Crash and restart | terrain, sea and obstacles; one crash message, frozen flight, restart | already there, beyond the flat ground of 02.4 |
| Cameras | perspective and orthographic, immediate switch | already there (02.6), but **the view turns with the heading** and tilts in turns |
| HUD | speed, altitude, heading, throttle, afterburner, camera mode, warnings, FPS | already there (02.7) |
| Map | full coast with mountains, airfield and carrier | there is no flat "Flight Range Alpha" |

### Conventions

- Y is up, X is east, -Z is north. Heading 0 is north, clockwise positive. One unit is one metre.
- `FlightState` (`src/flight.rs`) is the only flight state. `step` integrates the position once per
  sub-step; the visible transform is copied from it in the same frame, without interpolation.
- Input is read in `PreUpdate`. `Update` then runs in a fixed chain: `game_flow`, camera switch,
  carrier, `fly`, environment, camera follow, effects, HUD. The code adds no frame of delay between
  input, aircraft and camera.
- States: `Loading`, `Flying`, `Paused`, `Crashed`. Pause stops virtual time. Restart works from all
  states except `Loading`, reloads the tuning file, resets flight state, camera rig and effects, and
  keeps the camera mode.
- Throttle is a lever: without input it stays where it is.
- Beyond 11,200 m from the centre the autopilot steers back and shows a warning. There is no reset.

### Where the tuning lives

`assets/config/tuning.ron` is the single source for flight and camera values, read at start and on
every restart. No value is defined twice, so nothing was moved.

| Flight | Value | Camera | Value |
|---|---|---|---|
| start / min / max speed | 190 / 105 / 285 | heading follow, max rate | 1.9, 62 deg/s |
| afterburner speed | 470 | look-ahead (share of view height) | 0.27 |
| acceleration / afterburner | 48 / 105 | horizon tilt in turns | 3 deg |
| deceleration / extra airbrake | 42 / 60 | perspective elevation, distance, FOV | 28 deg, 128 m, 52 deg |
| turn rate slow / fast | 64 / 25 deg/s | added at top speed | 62 m, 11 deg |
| max bank, roll response | 76 deg, 6.5 | added at the ceiling | 60 m |
| max climb / dive, response | 46 / 42 deg, 3.4 | orthographic elevation, height | 46 deg, 140 m |
| ceiling | 3200 | added fast / high | 70 / 90 m |

Secondary constants stay in the code next to their use:

- `flight.rs`: thrust fades within 45 m/s of the target speed, afterburner spool 7.0/s, speed floor
  0.8 x `min_speed`, climb fades 500 m below the ceiling
- `camera.rs`: smoothing for speed 1.6, altitude 1.2, yaw rate 5.0 and look-ahead 2.2 (1/s), climb
  effect on elevation 0.22
- `input.rs`: stick deadzone 0.12, soft response curve
- `effects.rs`: wing sweep between 180 and 330 m/s, vapour from 150 m/s. These do not follow
  `tuning.ron` and need a look if the speed range changes.

### Comparison procedure

**1. Flight model.** Deterministic, no window or GPU needed:

```sh
cargo test --locked flight_baseline -- --ignored --nocapture
```

**2. Behaviour in the game.** Three independent scripted flights, each under a minute. They may run
at the same time and write screenshots to `screenshots/`, which git ignores:

```sh
cargo run --release -- --size 1280x720 --script tools/baseline_speed.txt  --out screenshots/baseline
cargo run --release -- --size 1280x720 --script tools/baseline_turns.txt  --out screenshots/baseline
cargo run --release -- --size 1280x720 --script tools/baseline_states.txt --out screenshots/baseline
```

**3. Frame rate.** Run alone, with nothing else busy:

```sh
cargo run --release -- --size 1920x1080 --no-vsync --script tools/tour.txt --out screenshots
```

**4. By hand**, about five minutes, using existing landmarks:

1. From the start, fly straight to the carrier without input.
2. Over the sea: full throttle, then brake to minimum, then afterburner and release.
3. Next to the carrier: a 180 and a 360 degree turn each at minimum, medium and full speed.
4. Climb to about 3000 ft, level out, dive, level out.
5. Slalom: weave across the runway (heading 078), or follow the bends of the fjord.
6. Pause and resume in a turn. Restart in a turn, while paused and at the map edge.
7. Repeat the turns with the other camera (C).

### Baseline: flight model

Measured with procedure 1 at 120 steps per second.

| Straight and level | Result |
|---|---|
| 10 s without input at 105, 190 and 285 m/s | no change in speed, altitude or heading |

| Speed change, level flight | Time to reach (distance flown) |
|---|---|
| Accelerate from 105 m/s | 150 in 1.12 s, 200 in 2.17 s, 250 in 3.23 s, 280 in 5.05 s (1053 m) |
| Brake from 285 m/s | 250 in 1.02 s, 200 in 1.69 s, 150 in 2.18 s, 110 in 2.67 s (577 m) |
| Afterburner from 190 m/s | 285 in 0.91 s, 340 in 1.43 s, 400 in 2.00 s, 460 in 2.88 s (978 m) |
| Afterburner released at 470 m/s | back at 195 in 7.94 s |

| Full turn, throttle untouched | After 1 / 2 / 3 s | 180 deg | 360 deg | Width of the 180 | Speed after 360 |
|---|---|---|---|---|---|
| 105 m/s | 49 / 113 / 177 deg | 3.06 s | 5.87 s | 166 m | 86 m/s |
| 190 m/s | 35 / 82 / 129 deg | 4.09 s | 7.89 s | 430 m | 171 m/s |
| 285 m/s | 28 / 66 / 104 deg | 5.01 s | 9.73 s | 818 m | 266 m/s |
| 470 m/s, afterburner | 19 / 45 / 70 deg | 7.33 s | 14.39 s | 2082 m | 461 m/s |

| Altitude | 3 s full climb | Then released | 3 s full dive | Then released |
|---|---|---|---|---|
| 105 m/s | +182 m | level after 1.69 s, +45 m | -176 m | level after 1.66 s, -44 m |
| 190 m/s | +332 m | level after 1.69 s, +82 m | -315 m | level after 1.66 s, -78 m |
| 285 m/s | +500 m | level after 1.69 s, +124 m | -471 m | level after 1.66 s, -117 m |

Holding climb for 90 s settles at the 3200 m ceiling without overshoot.

| Response at 190 m/s, full deflection | Time |
|---|---|
| Bank reaches 50 % / 90 % | 0.26 s / 0.60 s |
| Full right to full left (90 %) | 0.73 s |
| Released, wings level within 1 deg | 0.98 s |
| Climb angle reaches 90 % | 1.15 s |

| Map edge, flying straight out | Overshoot | Control back after |
|---|---|---|
| 285 m/s | 500 m | 5.5 s |
| 470 m/s, afterburner | 1209 m | 8.0 s |

| Same 12 s of input at | Position compared with 240 FPS |
|---|---|
| 30, 60 and 120 FPS | 0.43 m off |
| 144 FPS | 0.67 m off |

### Baseline: in the game

Procedure 2, release build, screenshots checked by eye.

| Check | Result |
|---|---|
| Flight values against the model table | match, e.g. 177 deg after 3 s at 105 m/s |
| Pause in a turn | position, heading and speed identical 2 s later, resumes smoothly |
| Restart in a turn, while paused, at the map edge, after a crash | back at the start position each time |
| Map edge | warning shown, turned back, flies on towards the centre |
| Dive into the sea | crash, flight stays frozen, restart works |
| Aircraft in view, both cameras | in all 16 screenshots except after the crash; near the middle, 55 to 72 % down from the top edge |
| View ahead, perspective | horizon and next landmark visible in level flight |
| View ahead, orthographic at 400 m over the sea | no landmark in view, speed and height hard to judge |

### Baseline: frame rate

Procedure 3, three runs, 1920x1080, VSync off, default graphics (2x MSAA, shadows, motion blur).
Framework Laptop 16, Ryzen AI 9 HX 370, **Radeon 890M**, Mesa 26.2.8 (RADV, Vulkan), Fedora 45,
kernel 7.3.8, on mains power with the system power profile set to **low-power**, in a hidden KWin
session. Each scene is measured for 2.2 to 3 s.

| Scene | Average FPS, runs 1 / 2 / 3 | Median frame time | 99 % frame time |
|---|---|---|---|
| Sea and carrier | 91 / 98 / 118 | 10.5 / 9.8 / 8.2 ms | 18.5 / 14.9 / 11.4 ms |
| Fjord | 77 / 81 / 96 | 12.4 / 12.1 / 10.0 ms | 18.1 / 18.7 / 14.0 ms |
| Forest and airfield | 65 / 69 / 64 | 15.1 / 14.2 / 15.0 ms | 21.0 / 22.6 / 21.8 ms |
| Town | 69 / 72 / 69 | 14.2 / 13.5 / 14.3 ms | 19.7 / 20.7 / 18.4 ms |
| High altitude | 90 / 77 / 91 | 10.9 / 10.7 / 10.7 ms | 14.4 / 59.1 / 14.2 ms |
| Mountains with afterburner | 62 / 48 / 65 | 15.5 / 16.4 / 15.2 ms | 22.5 / 89.0 / 17.2 ms |
| Orthographic camera | 69 / 84 / 86 | 14.3 / 11.6 / 11.6 ms | 20.6 / 15.6 / 15.0 ms |

**These figures are provisional.** Another game was running on the same machine during runs 2 and 3
and used a full CPU core; its share of the GPU is unknown. The hitches of run 2 (up to 120 ms) did
not appear in runs 1 and 3. Repeat on an idle machine before judging a later change by frame rate.

The README lists higher values for the same scenes (69 to 119 FPS), without naming a power profile.
Compare only runs with the same profile. None of this says anything certain about the Radeon 780M.

### Known weaknesses

| # | Observation | Package |
|---|---|---|
| 1 | Flight runs in `Update` with sub-steps that depend on the frame time. Results are close at all tested rates, but not identical. Hitches above 0.1 s slow the game down. 02.3 expects an existing `FixedUpdate` path. Moving there makes render interpolation necessary (02.5). | fixed in 02.3 |
| 2 | The camera turns with the heading, tilts the horizon by up to 3 deg, and zooms with distance and FOV together. v1.1 asks for a fixed world orientation, no roll and one zoom mechanism. **Needs Daniel's decision**: it changes the look of the game, and the README notes positive feedback on the current feel. | decided on 2026-12-23, see 02.6 |
| 3 | Gamepad restart is on Select instead of X; LB also fires the afterburner. | fixed in 02.2 |
| 4 | A held turn at minimum speed drops to 86 m/s, below `min_speed` (105). | fixed in 02.3 |
| 5 | The turn rate comes from the bank angle, which is also what the player sees. Bank limits cannot be tuned for looks alone. | fixed in 02.3 |
| 6 | Orthographic view over open sea has no reference for speed and height. | eased in 02.6 by a wider view |
| 7 | In a full dive the perspective camera sees the aircraft edge-on, as a thin line. | fixed in 02.5 |
| 8 | Controls held during a restart act at once. After a crash the HUD keeps showing the last speed and "DES". | fixed in 02.7 |
| 9 | Tuning values are not validated, for example a maximum speed below the minimum. | fixed in 02.4 |
| 10 | Flying low over the end of the carrier's wake shows it as a faint dark rectangle on the water. Found in 02.3, not caused by it. Clearer to see from the top of a loop next to the carrier. | Sprint 05 |
| 11 | A refused tuning file is only reported in the log, which is out of sight in full screen. | fixed in 02.7 |

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --all-targets --locked` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 13 passed, 1 ignored (the measurement) |
| `cargo build --release --locked` | PASS |
| Scripted flights in the game | PASS |
| Flying by hand (procedure 4), judging the feel | NOT RUN, needs Daniel |
| Real keyboard input | NOT RUN in 02.1, scripts bypass the key mapping |
| Physical gamepad | NOT RUN, none connected |
| Frame rate on the Radeon 890M | measured, provisional (other load on the machine) |
| Frame rate on a Radeon 780M | NOT RUN, not available |
| Frame rate on the RTX 5070 | NOT RUN |
| Windows | NOT RUN |

### Files changed in 02.1

- `src/flight.rs`: ignored test `flight_baseline` that prints the model figures
- `tools/baseline_speed.txt`, `tools/baseline_turns.txt`, `tools/baseline_states.txt`: comparison flights
- `docs/sprint-02-report.md`: this report

## 02.2 Input and control response

Flight and camera values are unchanged; `flight_baseline` prints the same figures as in 02.1.

### Layout

| Action | Keyboard | Gamepad | Kind |
|---|---|---|---|
| Turn | A / D, arrows | left stick | held |
| Climb / descend | W / S, arrows (swapped after 02.6) | left stick | held |
| Accelerate / brake | E / Q, Page Up / Down | RT / LT | held |
| Afterburner | Shift | RB | held |
| Switch camera | C | Y | once per press |
| Restart | R | X | once per press |
| Pause / resume | Esc | Start | once per press |

Changed on the gamepad: restart moved from Select to X, and LB no longer fires the afterburner.
Select and LB are free (LB: loops and rolls since the addition after 02.5). Afterburner and camera switch already worked, so the help and pause texts
were updated at once.

### Path from device to aircraft

1. Bevy collects the device events (`PreUpdate`).
2. `read_input` rebuilds `Controls` and `Actions` from the device state in every frame. Nothing is
   carried over from the frame before.
3. `FlightState::step` eases bank and climb towards these targets with an explicit time step. This
   is the only smoothing. A second filter on the input would only add delay.

### Response

`input` section of `assets/config/tuning.ron`, applied on restart:

| Value | Before | Now | Reason |
|---|---|---|---|
| `deadzone` | 0.12, round, sticks only | 0.15, per axis, sticks and triggers | see below |
| `full_deflection` | 0.95 | 0.95 | worn sticks do not reach 1.0 |
| Curve | soft | linear | no gamepad test that would justify a curve |

- **Per axis:** with a round deadzone, a slightly slanted stick in a full turn also commanded a
  climb or dive. Turning now stays level until the stick moves 15 % up or down.
- **Triggers:** Bevy passes trigger values on unfiltered. Throttle is a lever, so a trigger resting
  at 0.04 would have moved it from idle to full in about 33 s.

### When inputs conflict

- A pressed key wins over the gamepad for its action. Opposite keys cancel out, and the gamepad
  then has control.
- Between several gamepads the larger deflection counts. Values are never added.
- Both triggers together cancel out.
- An unplugged gamepad is neutral in the same frame; the keyboard keeps working.
- When the window loses focus all keys count as released. A gamepad keeps working in the background.

The keyboard module of the Framework Laptop 16 is listed as a gamepad without mapping (the warning
at start-up). It stays idle and has no effect under these rules.

### Checks

| Check | Result |
|---|---|
| fmt, check, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 22 passed, 1 ignored |
| Deadzone, end points, linearity, broken tuning values | PASS, automated |
| Layout of all keys and buttons above, except the extra keys | PASS, automated through Bevy's input systems |
| Conflicts, two gamepads, unplugging and plugging in again, focus loss | PASS, automated the same way |
| Actions fire once while held for several frames | PASS, automated |
| Reversing a turn: smooth, no overshoot, no unwanted climb | PASS, automated |
| Real key events in the running game: turn, climb, throttle, afterburner, camera, pause, restart | PASS, X11, hidden session, RTX 5070 |
| C and Esc held for one second act once; D pressed during pause has no effect afterwards | PASS, same run |
| Focus taken by a second window while D is held | PASS, turn ends, keys typed there are ignored |
| Physical gamepad: layout, precision, plugging in while playing | **NOT RUN**, none connected |
| Virtual gamepad in the running game | **NOT RUN**, other games on this machine would have received its input |
| Judging the feel by hand | **NOT RUN**, needs Daniel |
| Windows | NOT RUN |

### Open points

- A gamepad that the mapping database does not know may have X and Y swapped, so that Y restarts.
  Known Xbox controllers are mapped correctly. Check this first with a real gamepad.
- With a round stick gate, a full diagonal gives about 70 % turn and climb; the keyboard gives 100 %
  of both. Judge this with a real gamepad before changing it.
- Without window focus the aircraft flies on (since 02.7 the game pauses).
- In a hidden X11 session the game did not start on the Radeon 890M ("Invalid surface"), only on the
  RTX 5070. Wayland works on the 890M. A normal X11 desktop was not tested; check before a release.

### Files changed in 02.2

- `src/input.rs`: layout, response, conflict rules, tests
- `src/config.rs`, `assets/config/tuning.ron`: `input` section
- `src/hud.rs`: help, pause and crash texts
- `src/flight.rs`: one test
- `README.md`: controls, tuning, test results

## 02.3 Speed, throttle and turn dynamics

### Fixed simulation step

The flight now runs in `FixedUpdate` at 120 ticks per second, which replaces the frame-dependent
sub-steps described in 02.1. `FlightState` stays the only flight state, and `step` moves the
position once per tick.

At 60 FPS and more, a picture rarely falls exactly on a tick. `show` therefore blends the last two
ticks into `Shown` once per frame. Camera, effects and HUD read only that. The picture is at most
one tick (8 ms) behind the simulation. Placing the aircraft anew (start, restart) leaves nothing to
blend, so it never slides across the map. This is the minimum that keeps the picture smooth; 02.5
still has to judge it by eye.

### Rules

- **Neutral input:** the throttle stays where it is, and the aircraft keeps that speed, heading and
  altitude. A hard turn costs up to 19 m/s, which comes back afterwards.
- **One target speed:** throttle and afterburner set it, and engine or brakes pull towards it. They
  ease off over the last 45 m/s, so the speed never overshoots.
- **Limits:** the speed always stays between 105 and 470 m/s, in dives and turns too. The aircraft
  cannot stop, stall or fly backwards.
- **Brake against accelerate:** both at once cancel out. Braking puts out the afterburner; when the
  brake is released with the afterburner still held, it lights again.
- **Afterburner:** one value from 0 to 1 drives thrust, top speed, flames, nozzle glow and the HUD
  text. It fades within about half a second; the speed then falls smoothly to the throttle speed.
- **Turning:** the turn follows the stick in proportion, equally to both sides. The bank angle is
  derived from it for the eye and no longer moves the aircraft.

### Values

| `tuning.ron` | Before | Now | Reason |
|---|---|---|---|
| min / start / max / afterburner speed | 105 / 190 / 285 / 470 | same | the README notes positive feedback; no playtest asks for a change |
| `acceleration`, `afterburner_acceleration`, `deceleration` | 48, 105, 42 | same | as above |
| `airbrake` | 60, only at throttle 0 | 60, whenever braking | brakes answer at once |
| `turn_rate_slow` | 64 | 70 | keeps slow turns tight, now that they stay at 105 m/s |
| `turn_rate_fast` | 25 | same | |
| `roll_response` | 6.5, for the bank angle | `turn_response` 8.5, for the turn | same reaction time as before |
| `max_bank` | 76, part of the turn | 76, looks only | |
| `afterburner_response`, `speed_ease` | 7.0 and 45, in the code | same, in the file | all flight tuning in one place |

The starting values suggested in the package (75/135/240 u/s, 95/75/48 deg/s) were not used. They
are meant for a prototype without tested values.

The turn rate now follows a power curve between the two ends. The old curve had a kink at minimum
speed.

| Speed (m/s) | 105 | 150 | 190 | 240 | 285 | 340 | 400 | 470 |
|---|---|---|---|---|---|---|---|---|
| Before (deg/s) | 64.0 | 50.3 | 45.2 | 40.3 | 36.6 | 32.7 | 28.9 | 25.0 |
| Now (deg/s) | 70.0 | 54.8 | 46.6 | 39.7 | 35.3 | 31.2 | 27.9 | 25.0 |

### Compared with the baseline

| Measurement | 02.1 | 02.3 |
|---|---|---|
| Accelerate 105 to 280 m/s | 5.05 s | 5.05 s |
| Afterburner 190 to 460 m/s | 2.88 s | 2.96 s |
| Afterburner released, 470 to 195 m/s | 7.94 s | 7.95 s |
| Brake 285 to 200 m/s | 1.69 s, 430 m | 1.08 s, 268 m |
| Brake 285 to 110 m/s | 2.67 s, 577 m | 2.53 s, 471 m |
| Brake 470 to 200 m/s | not measured | 2.65 s, 886 m |
| 180 deg at 105 m/s | 3.06 s, 166 m wide | 2.81 s, 174 m wide |
| 180 deg at 190 m/s | 4.09 s, 430 m | 3.91 s, 410 m |
| 180 deg at 285 m/s | 5.01 s, 818 m | 5.16 s, 843 m |
| 180 deg at 470 m/s, afterburner | 7.33 s, 2082 m | 7.34 s, 2090 m |
| Speed after a full circle at 105 m/s | 86 m/s | 105 m/s |
| Turn rate reaches 90 % | 0.47 s (calculated) | 0.46 s |
| Released, wings within 1 deg of level | 0.98 s | 0.71 s |
| Same input at different frame rates | up to 0.67 m apart | identical |

Climb and dive figures are unchanged. What a player should notice: brakes bite sooner, turns stop
more precisely, and slow turns hold their speed.

### Checks

| Check | Result |
|---|---|
| fmt, check, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 35 passed, 1 ignored |
| Five minutes of random input: speed within its limits, all values finite, distance flown matches the speed | PASS, automated |
| No jumps or overshoot when accelerating, braking, boosting | PASS, automated |
| Turn rate smooth and falling; slow, medium, fast and afterburner turns clearly wider | PASS, automated |
| Left and right mirrored, heading through south in both directions | PASS, automated |
| Bank limit has no influence on the path | PASS, automated |
| Identical ticks at 20, 30, 60, 75, 120, 144, 240 FPS and with uneven frames | PASS, automated through the app schedules |
| Even picture movement at 50 to 240 FPS | PASS, automated |
| Pause with afterburner, restart from flight and pause, one crash per impact | PASS, automated |
| Unplugged gamepad ends the afterburner | PASS, automated (02.2) |
| Comparison flights in the game | PASS, match the model |
| Afterburner, brake, pause, restart with real key events in the game | PASS, X11, hidden session, RTX 5070 |
| Frame rate on the Radeon 890M | no slowdown visible, 64 to 91 FPS in the scenes of 02.1; provisional, other programs were using the processor |
| Flying by hand, judging the feel | PASS, Daniel on 2026-12-23: "flies well" |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

### Playtest

Daniel flew this version on 2026-12-23 on the Framework Laptop 16 (RTX 5070, release build, full
screen) and said it flies well. The game ran without errors and was closed normally. The values stay
as they are.

This was a general impression. The points below were not answered one by one, the input device was
not noted, and it is not yet the approval of the whole sprint (02.8).

### Points for later playtests

1. Fly straight, brake with Q before a turn, turn, accelerate out. Do the brakes help or interrupt?
2. Compare a turn at 105, 285 and 470 m/s. Is the difference clear, is the fast one still fun?
3. Hold Shift, let go, hold it again. Is the return to normal speed (about 8 s) too slow?
4. Weave along the runway. Do direction changes feel direct?

Every value can be changed in `assets/config/tuning.ron` while the game runs; R applies it.

### Files changed in 02.3

- `src/flight.rs`: fixed step, blending, speed and turn rules, tests
- `src/config.rs`, `assets/config/tuning.ron`: values above
- `src/main.rs`, `src/loading.rs`: schedule
- `src/camera.rs`, `src/effects.rs`, `src/environment.rs`, `src/hud.rs`: read `Shown`
- `src/terrain.rs`: flat terrain for tests
- `README.md`: throttle and afterburner, test count

## 02.4 Altitude, flight envelope and ground contact

### Rules

- **Climb and descend:** the stick asks for a flight path angle and with it for a climb or sink rate.
  The aircraft follows smoothly, and faster flight climbs faster. Half the stick gives half the angle.
- **Neutral stick:** the climb fades to zero within about 1.7 s. The altitude then stays put.
- **Upper limit:** climbs fade out below the 3,200 m ceiling. The aircraft arrives gently, never
  passes it, and dives away from it as readily as from any other altitude.
- **Lower limit:** there is none. Touching the ground, the sea or an obstacle is a crash.
- **Crash:** the way between two ticks is checked at every metre, so speed cannot carry the aircraft
  through a surface. It stops where it touched, crashes exactly once and waits for the restart.
- **Order in each tick:** engine, speed, heading, climb, position, then the contact check. The shown
  bank and nose angles have no part in it.
- **Map edge:** unchanged, a warning and the autopilot turning back. There is still no reset there.

The repository has no separate flat range. The sea is the flat test surface; the terrain and
obstacles of the prototype follow the same rule.

### Values

| `tuning.ron` | Before | Now |
|---|---|---|
| `start_altitude` | 135, in the code | 135, in the file |
| `max_climb_angle`, `max_dive_angle`, `pitch_response` | 46, 42, 3.4 | same |
| `max_vertical_speed` | no limit | 340 m/s, just above the fastest climb of 338 m/s |
| `ceiling` | 3200, passed by 13.5 m with afterburner | 3200, never passed |

**Different from the package:** it names 100 u as spawn altitude and 65 u/s as vertical limit. Both
exist as tuning values, but keep the numbers flown so far, because Daniel approved that feel on
2026-12-23. A limit of 65 would cut the climb at start speed to about half and with afterburner to a
fifth, on a map with mountains. To try it, set `max_vertical_speed: 65.0` and press R.

### Tuning file

Flight and gamepad values are checked when the file is read, at start and on every restart. Limits
are wide: they keep the flight state sound and do not judge the feel. A file with an impossible value
is refused as a whole, the values in use stay, and the log names the value and its allowed range.
Before, a typing error brought back all built-in values, and impossible numbers were accepted. Camera and graphics values are not
checked.

### Measured

| Altitude, from 1000 m | 105 m/s | 190 m/s | 285 m/s | 470 m/s, afterburner |
|---|---|---|---|---|
| Stick pulled for 0.1 s | +8 m | +15 m | +23 m | +37 m |
| Stick pulled for 0.25 s | +21 m | +38 m | +57 m | +92 m |
| Climb held until 10 m below the ceiling | 31.3 s | 19.2 s | 14.1 s | 10.4 s |
| Highest point, climb held on for a minute | 3199.99 m | 3199.99 m | 3199.99 m | 3199.99 m (02.3: 3213.5 m) |

Climbs and dives of 3 s and levelling out give the same figures as in 02.1 and 02.3.

### Errors found and fixed

| Error | Effect |
|---|---|
| Ceiling passed at afterburner speed | 13.5 m too high, then sinking back |
| Pause pressed in the very frame of a crash | the game paused, and resuming crashed a second time |
| Restart pressed in the very frame of a crash | the explosion of the old flight hit the new one |

In both button cases the crash now wins. The button works again from the next frame on.

### Checks

| Check | Result |
|---|---|
| fmt, check, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 46 passed, 1 ignored |
| Released stick levels out without swinging, then 60 s without drift | PASS, automated |
| Ceiling at four speeds: never passed, no sinking back, no jerk, immediate dive | PASS, automated |
| Climb and dive with turns both ways, throttle, brake and afterburner | PASS, automated |
| Ground contact at 105, 285 and 470 m/s, down to 8 FPS: one crash, then frozen | PASS, automated through the app schedules |
| Five crashes and restarts in a row with the dive still held | PASS, automated |
| Pause or restart in the frame of the crash | PASS, automated |
| Climb, ceiling, dive and crash identical at 12, 30, 60, 75, 144 and 240 FPS | PASS, automated |
| Thin wall at up to 250 m per tick | PASS, automated |
| Start position: 20 s without input stay more than 60 m above the terrain | PASS, automated |
| Every accepted tuning value at both ends of its range, random input | PASS, automated, all values finite |
| New comparison flight `tools/baseline_altitude.txt`, and the three from 02.1 | PASS in the game |
| Tuning file edited while the game runs: good edit applied, bad edit refused | PASS in the game |
| Frame rate on the Radeon 890M | 67 to 93 FPS in the scenes of 02.1; provisional, other programs were using the processor |
| Flying by hand, judging climb and dive | PASS, Daniel on 2026-12-23, see 02.5 |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

### Points for the playtest

1. Tap W and S briefly over the sea. Can you set the altitude you want?
2. Climb into the ceiling with afterburner, hold it, then push over.
3. Fly low over the sea and pull up late. Does a crash always feel deserved?

### Files changed in 02.4

- `src/flight.rs`: climb limits, contact check, start altitude, tests
- `src/config.rs`, `assets/config/tuning.ron`: new values, checks when reading
- `src/main.rs`: a crash wins over buttons in the same frame
- `tools/baseline_altitude.txt`: comparison flight
- `README.md`: tuning note, test count

## 02.5 Banking, pitch and render interpolation

### Flight and looks are separate

`FlightState` holds only what the aircraft does: position, heading, flight path angle, turn, speed.
It no longer has a bank angle. Lean and nose angle are calculated from it when the picture is drawn,
in one place (`FlightState::rotation`), and the simulation never reads them.

| Drawn angle | Follows | Limit | Before |
|---|---|---|---|
| Bank | the turn actually flown, in proportion | `max_bank` 45 deg | 76 deg |
| Pitch | the flight path angle actually flown, in proportion | `max_pitch` 20 deg | the full path angle, up to 46 deg |
| Heading | the flight direction, exactly | none | nose up to about 9 deg into the turn |

- Both follow values that the simulation already eases with critically damped springs. There is no
  second smoothing, so the model neither lags behind the flight nor swings after it.
- The extra nose-up angle in turns is gone: the nose now points where the aircraft flies.
- The model needs no axis correction. Its nose is -Z and its right wing +X.
- The horizon tilt of the camera follows the turn instead of the drawn bank, so it did not change.

**Why 45 and 20 degrees:** screenshots of the same moments with several values, in both cameras.
With 45 degrees both wings stay visible in every turn; at 60 and 76 the aircraft gets narrow. For the
nose the package suggests to start at 14 degrees. There a dive looks almost like level flight. At 20
climb, level and dive are easy to tell apart, and the dive no longer shows a thin line.

### Render strategy

The approach from 02.3 was kept and extended to the lean. `FlightState` remembers position, heading,
path angle and turn of the last tick. Once per frame, `show` blends them with the current ones into
`Shown`, heading along the shorter way round. Model, camera, trails and HUD use this one state, so
they share the same position. Nothing is integrated twice.

- **Restart, spawn, crash:** last and current tick are the same, so nothing old is blended in.
- **Pause:** ticks and frame time stand still, and with them the model, trails and lights.
- **Fixed:** after a restart from supersonic flight the wings were still swept and eased open, and a
  vapour cone could remain. Both now start fresh.

### Checks

| Check | Result |
|---|---|
| fmt, check, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 51 passed, 1 ignored |
| Lean and nose in the right direction, nose on course, all combinations of turn and climb | PASS, automated |
| Limits and smoothness with random full key changes, four times a second | PASS, automated |
| Return to level without swinging | PASS, automated |
| Drawn angles have no effect on the flight path | PASS, automated |
| Even rotation through south, both directions, 30, 60, 75, 120, 144 and 240 FPS | PASS, automated |
| Even movement, now also at 30 and 120 FPS | PASS, automated |
| Pause while rolling in: model stands perfectly still | PASS, automated |
| Restart: position and attitude fresh in the same frame; wings, vapour and trails reset | PASS, automated |
| Tests against three deliberate mistakes (wrong lean, wrong blending, heading the long way) | all three caught |
| Flight figures of `flight_baseline` | identical to 02.4; wings within 1 deg of level after 0.68 s (0.71 s) |
| Five comparison flights, new: `tools/baseline_attitude.txt` | PASS in the game, screenshots checked |
| Entities after three crashes and restarts | 1594 each time, as before the first one |
| Smoothness judged by eye at 30, 60 and 120 FPS | **NOT RUN**, needs a person at the screen |
| Flying by hand with the new angles | PASS, Daniel on 2026-12-23: "fine as it is" |
| Radeon 780M, Windows | **NOT RUN** |

Frame rate on the Radeon 890M, procedure 3, one run, low-power profile, for the first time without
other programs using the processor:

| Scene | Average FPS | Median | 99 % |
|---|---|---|---|
| Sea and carrier | 126 | 7.8 ms | 10.8 ms |
| Fjord | 107 | 9.2 ms | 11.7 ms |
| Forest and airfield | 85 | 11.7 ms | 15.1 ms |
| Town | 89 | 11.1 ms | 13.4 ms |
| High altitude | 119 | 8.3 ms | 10.9 ms |
| Mountains with afterburner | 80 | 12.3 ms | 16.1 ms |
| Orthographic camera | 109 | 9.1 ms | 10.9 ms |

The earlier runs shared the machine with other programs. That most likely explains the difference;
nothing in 02.5 makes drawing cheaper.

### Known limits

- In a steep climb or dive the nose shows less than half of the real path angle. This is intended.
- The stabilators use the values of the current tick without blending. The difference is too small
  to see.

### Playtest

Daniel flew this version on 2026-12-23 on the Framework Laptop 16 (RTX 5070, release build, full
screen) after being asked about lean, climb and dive, low flight and the camera. The answer covered
all of it in one: fine as it is, but rolls and loops would be great. The angles therefore stay. This is
not yet the approval of the whole sprint (02.8).

### Points for later playtests

1. Does 45 degrees of lean look lively enough? For the old look set `max_bank: 76.0` and press R.
2. Can you tell climb, level flight and dive apart without looking at the altitude?
3. Weave quickly left and right. Does the roll feel connected to the keys?

### Files changed in 02.5

- `src/flight.rs`: drawn attitude, blending of the turn, tests
- `src/effects.rs`: wings and vapour reset on restart, test
- `src/config.rs`, `assets/config/tuning.ron`: `max_bank`, new `max_pitch`
- `src/camera.rs`: horizon tilt follows the turn
- `src/capture.rs`: scripted flights print the number of entities
- `tools/baseline_attitude.txt`: comparison flight
- `README.md`: test count

## Addition after 02.5: rolls and loops

Requested by Daniel after the playtest on 2026-12-23. Not part of any package; the master design does
not mention stunts. Without the new button everything flies exactly as before.

### Controls

| Action | Keyboard | Gamepad |
|---|---|---|
| Loop | Space | LB |
| Roll | A or D + Space | left stick + LB |

One press flies one stunt. Holding the button or pressing it during a stunt does nothing more, and a
button still held after a restart starts nothing. Space no longer confirms in menus, so it has only
one meaning; Enter, Esc and A still do. For the weapons of Sprint 04 the mouse buttons, most keys and A,
B, Select and the D-pad sides are free.

### Rules

- **Loop:** a real part of the flight path, in the same `FlightState` and the same tick. The angle
  depends on the distance flown, so the loop closes at any change of speed and ends at the altitude
  where it began. Turn and climb input rest until it is over; throttle, brake and afterburner work.
- **Out of a dive or climb:** the loop starts from there and ends level, a little lower or higher.
- **No loop** when it would pass the ceiling, and while the autopilot turns the aircraft back.
- **Roll:** only for the eye. The path is the same as without it, and steering keeps working.
- **Crash:** ground and obstacles count as always. The "PULL UP" warning for the way ahead rests in a
  loop, which comes back up by itself.
- **Camera:** it climbs less than the aircraft, so the loop is seen to rise and come back. Its direction
  does not change.
- Wing-tip trails and vapour show both stunts.

### Values

| `tuning.ron` | Value | Meaning |
|---|---|---|
| `roll_duration` | 1.0 s | one full roll |
| `loop_duration` | 3.2 s | at constant speed; also sets the size |

| Speed at the start | Height of the loop |
|---|---|
| 105 m/s | 89 m |
| 190 m/s | 161 m |
| 285 m/s | 241 m |
| 470 m/s | 397 m |

`max_vertical_speed` does not apply inside a loop.

### Checks

| Check | Result |
|---|---|
| fmt, check, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 59 passed, 1 ignored |
| Loop at 105 to 470 m/s, also while accelerating or braking: back within 3 m of its altitude | PASS, automated |
| Roll: once around, right direction, same path as without | PASS, automated |
| One stunt per press; none through the ceiling or against the autopilot | PASS, automated |
| Random flights over all accepted tuning values, now with stunts | PASS, automated |
| Same flight at 12 to 240 FPS, drawn without jumps at 30 to 240 FPS | PASS, automated |
| Pause, restart and crash in a loop | PASS, automated |
| New comparison flight `tools/baseline_stunts.txt`; four of the earlier ones repeated | PASS in the game, screenshots checked |
| Loop, roll and Space during pause with real key events | PASS, X11, hidden session, RTX 5070 |
| Flying by hand | **NOT RUN**, needs Daniel |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

### Files changed

- `src/flight.rs`: stunts, tests
- `src/input.rs`, `src/hud.rs`: button, help text, warning
- `src/camera.rs`: loop rises in the picture
- `src/config.rs`, `assets/config/tuning.ron`: durations
- `src/capture.rs`, `tools/tour.txt`, `tools/baseline_stunts.txt`: scripted flights can fly stunts
- `README.md`: controls, test count

## 02.6 Camera

Daniel first stopped this package, then asked on 2026-12-23 for a camera closer to the aircraft, more
from behind than from above, like the one in the racing game. This outranks v1.2, which rules out a
classical rear chase camera. Intended differences from v1.2, not defects:

- the main view is a chase camera and turns with the aircraft, north is not kept at the top
- the horizon tilts by up to 3 degrees in turns
- distance and field of view both change with speed

### Two views, switched with C or Y

| | Perspective (default) | Orthographic |
|---|---|---|
| Purpose | flying, from close behind | overview from above |
| View angle below the horizon | 12 degrees (was 28) | 46 degrees |
| Distance or size | 46 m behind the aircraft, up to 6 m more at the ceiling and 4 m more at full speed | 220 m visible from top to bottom (was 140), up to 110 m more at full speed |
| Field of view | 60 degrees, up to 70 at full speed | none |
| Look-ahead | aims 34 m ahead of the aircraft | 27 % of the visible height, more with speed |
| Climb and dive | view follows 40 % of the angle | 22 % |

All values are in `tuning.ron`. The proportions come from the chase camera of the racing game, scaled to
the size of the aircraft. The aircraft is drawn about twice as large as before.

### Behaviour

- **Turns:** the view follows a new heading faster (`yaw_response` 2.8 instead of 1.9, at most 80
  instead of 62 degrees per second). The old limit was below the fastest turn rate of 70, so the
  aircraft would have been seen from the side in long turns.
- **Distance and look-ahead are separate.** Tied together, as before, the camera came so close at full
  speed that it cut off the aircraft.
- **Loop:** the aircraft rises in the picture and stays below the compass.
- **Restart:** the first picture already has the final angle and look-ahead.
- **Ridges** between camera and aircraft still raise the view. Only the perspective view does this.

### Checks

| Check | Result |
|---|---|
| fmt, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 62 passed, 1 ignored |
| Aircraft stays in the picture: 105 to 470 m/s, level, turn, climb, dive, loop, roll and the reverse, for windows from 5:4 | PASS, automated, perspective view |
| No jumps in the picture, same view after a restart | PASS, automated, at 60 FPS |
| Three deliberate mistakes in the camera | all found by the new tests |
| 17 scenes in the game: sea, low flight, valley, ceiling, stunts, crash, overview | PASS, screenshots at 1280x720 |
| Picture at 30 and 120 FPS, other window sizes on screen | **NOT RUN** |
| Flying by hand | PASS, Daniel on 2026-12-23, RTX 5070, release build: "I really like it like this" (translated). General impression, single manoeuvres not named |

Frame rate at 1920x1080 on the Radeon 890M. Both runs had other programs in the background, so only
the rough comparison counts:

| Scene | Old camera | New camera |
|---|---|---|
| Sea and carrier | 82 | 93 |
| Fjord | 69 | 65 |
| Forest and airfield | 58 | 68 |
| Town | 62 | 72 |
| High altitude | 75 | 98 |
| Mountains with afterburner | 57 | 71 |
| Orthographic, already 220 m in both | 71 | 85 |

For Sprint 04: from behind, enemies beside or behind the aircraft are out of sight. The overview, or a
marker in the HUD, has to cover that.

### Files changed

- `src/camera.rs`: chase view, tests
- `src/config.rs`, `assets/config/tuning.ron`: values per view
- `README.md`: views, test count

## Addition after 02.6: climb and dive swapped

Requested by Daniel on 2026-12-23: as in a real aircraft, pulling the stick back climbs. This outranks
the layout in v1.2 (W climbs, S descends).

| Action | Keyboard | Gamepad |
|---|---|---|
| Climb | S or arrow down | left stick down (towards you) |
| Dive | W or arrow up | left stick up (away from you) |

Only the assignment in `src/input.rs` changed; help text and README follow it.

| Check | Result |
|---|---|
| fmt, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 62 passed, 1 ignored; keys, arrows and stick direction are covered |
| S, W and both arrows with real key events in the game | PASS, X11, hidden session, RTX 5070: S and down 135 to 347 m and 216 to 424 m, W and up go down again |
| Physical gamepad, flying by hand with the new layout | **NOT RUN** |

## 02.7 Instruments, pause, restart

### Game states

| From | Trigger | To |
|---|---|---|
| Loading | everything loaded | Flying, at the start position |
| Flying | Esc, Start, or the window loses the focus | Paused |
| Paused | Esc, Start, Enter, A | Flying, from the same place |
| Flying | contact with ground, sea or obstacle | Crashed |
| Flying, Paused, Crashed | R, X; after a crash also Enter, A, Esc, Start | Flying, at the start position |

- **A new state counts at once.** Buttons are handled first in each frame, then the state changes,
  then aircraft, camera and HUD are drawn. Before, the state followed one frame later.
- **Pause** stops the simulation, the camera, effects and lights. The HUD, C, H and F3 keep working.
- **Restart** has one path for all states (`game_flow`). It resets position, heading, speed, throttle,
  climb, turn, stunts, afterburner, warnings, the drawn pose, camera, trails, vapour and explosions, and
  reads the tuning file. It keeps the camera mode, the help and the FPS display. Carrier and clouds move
  on.
- **Held controls:** what is still held during a restart is ignored until it is let go, or until a stick
  is moved to the other side. Each control is freed on its own.
- **Resume** uses what is held at that moment. A stunt button pressed during the pause starts nothing.
- **Gamepad unplugged:** neutral at once, the aircraft flies on straight. The game does not pause.

### Errors found and fixed

| Error | Effect |
|---|---|
| State changed one frame late | the picture slid by up to 1.6 m back or 3.3 m ahead after pausing with the afterburner at 75 to 165 FPS |
| Same cause, restart after a crash | the camera began 34 m too far back and moved in for about a second |
| Camera switched during a pause | overview at the flat angle of the other camera, aircraft off centre |
| HUD after a crash | last speed, "AFTERBURNER" and "DES" remained; now 0 kt, "THR 0 %", "LVL" (weakness 8) |
| Controls held during a restart | the dive before a crash steered the new flight (weakness 8) |
| Refused tuning file | the reason is now shown at the bottom of the screen until the file is usable (weakness 11) |
| Restart from a pause | old trails could stay for one frame |
| Help and compass | overlapped in windows narrower than about 1200 |

The crash now sets speed, throttle and afterburner to 0 in `FlightState` itself, so camera, dust and HUD
need no special case.

### HUD

- Speed, altitude, heading, throttle and afterburner come from `Shown`, the same state that places the
  aircraft. Knots, feet and compass degrees (000 to 359) as defined at the top of this report.
- New: `CAMERA: PERSPECTIVE` or `CAMERA: ORTHOGRAPHIC`, and the notice about the tuning file.
- **Window size:** unchanged between 1280x720 and 1920x1080. Smaller windows shrink the HUD, larger
  ones enlarge it.
- Texts are only written when they change.

### Checks

| Check | Result |
|---|---|
| fmt, clippy with `-D warnings`, release build | PASS |
| `cargo test --locked` | PASS, 74 passed, 1 ignored; 12 new |
| New tests in `src/tests.rs` run from key press to camera and HUD | 11, all failed before the changes |
| Restart from a turn, loop, pause, crash and the map edge: same first picture, HUD and state | PASS, automated |
| 40 restarts in a row: same number of entities | PASS, automated |
| Pause at 30 to 240 FPS: picture stands still, no jump afterwards; 40 quick pauses | PASS, automated |
| C and Y once per press, mode survives pause, crash and restart | PASS, automated |
| HUD against the flight state in turns, rolls, both cameras, afterburner, braking, crash | PASS, automated |
| Gamepad held through a restart, unplugged, plugged in again | PASS, automated with simulated events |
| New flight `tools/baseline_resets.txt`: 24 restarts in the game | PASS, start values and 1597 entities each time |
| `tools/baseline_states.txt` | PASS |
| Real key events: dive and Shift held through crash and restart, Space during a pause, C and Esc held | PASS, X11, hidden session, RTX 5070 |
| Another window takes the focus | PASS, paused; two screenshots 2 s apart are identical |
| Screenshots at 1024x768, 1280x720, 1920x1080, 2560x1440; window resized in flight to 900x600, 1500x640, 1900x1040 | PASS |
| Broken tuning file | PASS, notice shown, old values kept |
| Frame rate on the Radeon 890M, one run each before and after | no slowdown visible (68 to 102 before, 72 to 100 FPS after); other programs were running |
| Daniel's verdict | accepted on 2026-12-23: "that's fine" (translated); no single points named |
| 20 restarts by hand | **NOT RUN** |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

### Points for the playtest

1. Crash with the stick still pulled and press R. Is it right that the keys must be pressed again?
2. Switch to another window and back. Is the automatic pause welcome?
3. Is the HUD large enough on your screen?

### Files changed

- `src/main.rs`: order of buttons, state and picture; pause without focus
- `src/tests.rs`: new, tests of the whole flow
- `src/input.rs`: controls held through a restart
- `src/flight.rs`: aircraft stands still after a crash, stunt button after a pause
- `src/camera.rs`: switch during a pause, start of a flight
- `src/hud.rs`: camera text, notice, window size
- `src/config.rs`, `src/effects.rs`, `src/capture.rs`: reason of a refused file, trails, scripted flights
- `tools/baseline_resets.txt`: 24 restarts
- `README.md`: restart, focus, notice, test results

## 02.9 Mini-release v0.0.2

Accepted by Daniel on 2026-12-23. Build, archive, tests and open points are in the
[release record](release/0.0.2.md).

The displayed name, the package and the program are now THUNDERWAKE / `thunderwake` instead of
"THUNDERWAKE ACES". The version went from 0.1.0, which was never tagged or released, to 0.0.2. Flight,
camera and controls did not change in this package.
