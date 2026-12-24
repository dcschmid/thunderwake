# Sprint 04 report: Air Combat, Weapons & Enemy AI

Status: **04.1 done** (teams, health, damage) and **04.2 done** (cannon). Daniel flew 04.2 on 2026-12-24 and accepted it for now
("das passt erstmal"). There was no separate word on 04.1, which 04.2 builds on.

## 04.1 Combat foundation, teams and damage

Start: `main` at `f0d981b` (`v0.0.3`), working tree clean. Precondition met: Daniel approved flight feel, afterburner, crash and
both views on 2026-12-23, see M15 in the [release record of 0.0.2](release/0.0.2.md).

A normal flight looks and plays as before. There are no weapons, no enemies and no health display yet. Everything new can be
seen in a scripted flight with a motionless test target.

### What was added

| File | Change |
|---|---|
| `src/combat.rs` | New: teams, health, hit size, damage, destruction, reset, 12 tests |
| `src/flight.rs` | The end of a flight is now one function, `crash`, used by ground contact and by damage. Flying itself is unchanged |
| `src/main.rs`, `src/aircraft.rs` | The player is part of the fight; a restart also resets the fight |
| `src/config.rs`, `assets/config/tuning.ron` | New section `combat` with limits |
| `src/capture.rs` | Script commands `target` and `damage`, health in the `state` line, one line per hit |
| `src/tests.rs`, tests in `src/flight.rs` | Test worlds include combat |
| `tools/combat_damage.txt` | New: scripted check in the running game, 15 s |
| `tools/tour.txt` | Describes the two new commands |

### Values

All in the section `combat` of `assets/config/tuning.ron`, applied by a restart, the same for both jets.

| Value | Setting | Reason |
|---|---|---|
| `player_health` | 100 | proposal of the sprint specification |
| `enemy_health` | 100 | the same |
| `hit_radius` | 8 m | between half the length of the F-16 (7.5 m) and of the F-14 (9.4 m). **Not tried in play**, because nothing can be aimed yet |

### Rules

- A request does damage only if the target exists, is alive, is on the other side, is not the attacker, and the amount is a
  positive finite number. Everything else is ignored without a message.
- Several requests in one tick count one after the other. The one that takes the last health destroys the target; the rest do nothing.
- Without health an aircraft is no target. There is no separate flag for this.
- An enemy without health is removed in the same tick. The player goes through the existing crash: explosion, `AIRCRAFT LOST`, restart.
- Flying into the ground also leaves the player without health. It writes no `Hit`, because nobody attacked.
- When the flight has ended, nothing counts any more, not even in the remaining ticks of the same frame.
- If the player and an enemy lose their last health in the same tick, both are destroyed. Package 04.8 decides what that means for the result.
- In a pause, requests wait. After resuming they count once; a restart discards them.

### Interfaces for 04.2

| Name in `src/combat.rs` | Use |
|---|---|
| `Team::{Player, Enemy}` | side, on every aircraft in the fight |
| `Health`, `left()`, `alive()` | read only from outside. Only who is `alive()` may be selected or hit |
| `HitRadius(f32)` | sphere around the aircraft centre, metres |
| `combatant(team, &tuning.combat)` | all three components as new, for spawning |
| `DamageRequest { attacker, team, target, amount }` | the only way to do damage. `team` is the side of the attacker when it fired, so shots still count when the attacker is gone |
| `Hit { attacker, target, team, health_left, position, velocity }` | damage that was done, for effects, sound and HUD. `team` is the side of the target. `destroyed()` is true once per aircraft. Position and velocity stay valid after the target is gone |
| `TestTarget(Option<Transform>)`, `reset` | place of the test target; everything as at the start of a flight |

- **Order:** weapons run in `FixedUpdate`, `.after(flight::fly)` and `.before(apply_damage)`, only in `GameState::Flying`.
- **Position:** for an aircraft with a `FlightState` use `FlightState::position`. Its `Transform` is blended for the picture and lags behind.
- **Direction:** `FlightState::forward()`. Not the drawn attitude, whose bank and pitch are only for the eye.
- **Fast shots:** `first_contact` in `src/flight.rs` checks every metre of a way. For a sphere a direct calculation is simpler.
- **Restart:** projectiles must be removed in `combat::reset`. It already removes every aircraft except the player.
- **Inputs that are taken** (`src/input.rs`): W A S D, arrows, Q, E, Page Up, Page Down, Shift, Space, C, R, H, Esc, Enter, F1, F3, F10; left stick,
  both triggers, LB, RB, X, Y, A, Start, D-pad up and down. Still free are, among others, F, Ctrl and the mouse; B, the right stick,
  D-pad left and right.
- **Flying a fight by hand:** a script without `input` lines leaves keyboard and gamepad in charge, so one `target` line is enough to
  practise against the target. Not tried by hand yet.

### Deviations

- **Hit size is a sphere, not the existing `Obstacle` box.** `Obstacle` ends the flight of whoever touches it, so the player would crash
  into its own box. A box would also turn with the drawn bank, which must not decide hits.
- **No `Targetable` marker.** It could contradict the health. `Health::alive()` answers the question.
- **Not only tests but also script commands** drive damage. They exist only with `--script`; no key is used.
- The player's defeat already uses the crash screen, so 04.8 only has to add the result of the fight.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 96 passed, 1 ignored (prints measurements); before 84 |
| `cargo build --release --locked` | PASS |
| Do the tests notice faults? Nine rules switched off one at a time in a copy | PASS, each fault fails at least one test |
| `tools/combat_damage.txt`, F-14 on Radeon 890M, F-16 on RTX 5070, 1280x720, hidden KWin window, log read and pictures viewed | PASS, all health values as noted in the script |
| `tools/baseline_states.txt` with `v0.0.3` and with this version, side by side | PASS, positions within 7 m, headings within 1 degree, speeds equal; the script clock follows the frames, so two runs never match exactly |
| Entities across restarts | PASS, constant; five more than in `v0.0.3` for the bookkeeping of the new module |
| Errors in the log of the game | none; one known warning about an unknown gamepad |
| Flown by hand, physical gamepad | **NOT RUN**, no person at the controls |
| Radeon 780M, Windows | **NOT RUN**, not available |
| Frame rate | **NOT RUN**, not measured; two small systems per tick were added |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/combat_damage.txt --out screenshots/combat

### Acceptance of 04.1

| Point | Result |
|---|---|
| Damage counts once; 100, 92, 0 repeatable with artificial requests | PASS, test and running game |
| Own side, oneself, invalid values and damage after destruction are ignored | PASS, test; own side, negative and NaN also in the running game |
| Several hits at once destroy exactly once, no longer a target, never below zero | PASS, tests at 8, 60 and 240 FPS |
| Restart restores the starting values; flight and cameras work | PASS, 20 restarts in the test, 3 in the scripted fight; both views shown |
| Interfaces, hit shapes and team rules documented for 04.2 | PASS, above |

### Open points

1. `hit_radius` is a calculated starting value. 04.2 has to try it with real shots. (Done, see 04.2.)
2. Several systems expect exactly one `FlightState` (`Single` in flight, camera, effects, HUD, scripts). Enemies that fly with the same model
   need a marker for the player there. This belongs to 04.5.
3. An enemy disappears without an effect. The explosion belongs to 04.7; `Hit` carries what it needs.
4. `v0.0.3` cannot read the new `tuning.ron` and the new version cannot read the old one. Each keeps its built-in values and names the
   reason on the screen (read from the code, not run). This only matters when files of two versions are mixed.
5. On the RTX 5070 the edges of the target look slightly yellow in front of the distant land. This resembles the faint yellow line
   already noted in the [Sprint 03 report](sprint-03-report.md). Not examined.

## 04.2 Arcade cannon and projectile hits

Start: `main` at `2d17396`, working tree clean, 96 tests passing.

The player can fire. A normal flight still has no enemy; `tools/target_practice.txt` puts a motionless one in front of the start.

### Try it by hand

    cargo run --release -- --script tools/target_practice.txt

Hold **J** or **F**, on the gamepad **B**. R brings the target back. `--aircraft f16` flies the other jet.

### What was added

| File | Change |
|---|---|
| `src/cannon.rs` | New: `Cannon` (rate of fire), `Shot`, `fire`, `fly_shots`, `clear`, 15 tests |
| `src/combat.rs` | Runs the cannon in its fixed place in the tick; `combatant` includes a `Cannon`; shots are removed after a crash and on a restart |
| `src/input.rs` | `Controls::fire` for J, F and B, 1 test |
| `src/effects.rs` | `draw_shots`: orange tracers, 1 test |
| `src/config.rs`, `assets/config/tuning.ron` | Four values in the section `combat`, with limits |
| `src/hud.rs` | One line in the help panel |
| `src/capture.rs`, `tools/tour.txt` | Script: the sixth number of `input` is the trigger; `state` prints the number of shots |
| `src/flight.rs` | `first_contact` is public. Flying itself is unchanged |
| `src/tests.rs` | 1 test: firing changes neither flight nor camera nor instruments |
| `tools/cannon.txt`, `tools/target_practice.txt` | New: scripted check (20 s) and practice by hand |

No new dependency, no new asset. The tracer is a stretched sphere made by the code.

### Controls

| Input | Why this one |
|---|---|
| J | the right hand is free while the left one flies with W A S D, Q, E, Shift and Space |
| F | the same for the left hand when flying with the arrow keys |
| B | the only face button without a meaning in flight, pause or crash screen. A would restart from the crash screen |

The mouse was left out on purpose: a click beside the window would take its focus and pause the game.

### Values

In the section `combat` of `assets/config/tuning.ron`, applied by a restart, the same for both jets.

| Value | Setting | Allowed | Reason |
|---|---|---|---|
| `fire_rate` | 7 per second | 0.1 to 60 | proposal of the sprint specification |
| `shot_damage` | 8 | 0.1 to 100,000 | the same; 13 hits for 100 health |
| `shot_speed` | 900 m/s | 100 to 5000 | **own estimate.** Added to the speed of the aircraft, so shots leave the nose equally fast at any speed |
| `shot_lifetime` | 1.4 s | 0.1 to 5 | **own estimate.** Reach about 1500 m at 190 m/s and 1900 m at full afterburner |

### Rules

- **Rate:** the cannon counts simulation ticks (120 per second), never frames. Seven shots per second do not divide evenly into ticks, so pauses are
  17 or 18 ticks long and the average is exact. Tapping is not faster than holding.
- **Direction:** along the flight path (`FlightState::forward()`). The drawn aircraft shows only part of a climb or dive, so in a steep climb
  shots leave above the drawn nose. They go where the aircraft goes.
- **Start:** 11 m ahead of the aircraft centre. The models have no anchor for a gun; the longer nose ends at 10.95 m.
- **Hits:** every shot checks its whole way since the last tick against the spheres of all living enemies. The first one on the way
  gets one `DamageRequest`, and the shot is gone. The own side is passed through, including the shooter.
- **Ground, sea and solid buildings** stop shots, so nobody is hit behind a mountain. Trees and town houses do not, as for the aircraft.
- **Number:** at most `fire_rate` x `shot_lifetime`, rounded up, plus one: 11 with these values, 301 with the highest allowed ones.
- **Pause** holds shots and cooldown. A trigger still held afterwards goes on in the same rhythm.
- **Crash or shot down:** no more shots, not even in the remaining ticks of the frame, and those in the air are removed.
- **Restart:** no shots, no cooldown. A trigger still held has to be released first, like the other controls.

### Interfaces for the next packages

| Name | Use |
|---|---|
| `cannon::Shot { position, velocity, age }` | a shot in the air, read only |
| `cannon::Cannon` | on every aircraft in the fight, also on enemies, where nothing uses it yet |
| `cannon::fire` | fires for the player from `Controls::fire`. **04.6:** ask the same `Cannon::shoots` for enemies, with the intent of the AI as trigger |
| `cannon::clear` | removes all shots |
| `Hit` (04.1) | unchanged; one per shot that did damage, for the effects of 04.7 |

- **Order in a tick:** `flight::fly`, `cannon::fire`, `cannon::fly_shots`, `apply_damage`, `remove_destroyed`, chained in `combat::plugin`. Missiles
  (04.4) fit beside `fly_shots`; `entry` is the sweep against a sphere.
- **Shots at the player** already work and use its true position, not the drawn one (test). Nobody fires them yet.
- **Inputs still free:** K, L, Tab, Ctrl and the mouse among others; right stick, D-pad left and right, Select.
- **Scripts:** `input` replaces the devices completely. A scripted trigger therefore fires on after a restart, a held key does not.

### Deviations

- **No hit effect.** A tracer ends at the target and the terminal prints the hit in scripted flights. Hit flash and explosion belong to 04.7.
- **No aiming aid.** The tracers show the direction. The target marker belongs to 04.3.
- **Shots are removed when the player is lost** instead of flying on: the fight is over, and frozen ones would hang in the picture.
- The controls in `docs/release/README-player.md` are those of `v0.0.3`. They are updated with the mini-release 04.10.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 114 passed, 1 ignored (prints measurements); before 96 |
| `cargo build --release --locked` | PASS |
| Do the tests notice faults? 15 rules broken one at a time in a copy | PASS, each fault fails at least one test. Four were missed at first; their tests were made stricter |
| `tools/cannon.txt`, F-14 on Radeon 890M, F-16 on RTX 5070, 1280x720, hidden KWin window, log read and pictures viewed | PASS, 13 hits from 92 to 0, no shots after pause, restart and crash where none may be |
| Real key events in the running game, X11, RTX 5070: J, F, Esc, D + Shift + J, C, R with J held | PASS, one second of J: 7 shots, 7 hits; pause holds 4 shots; after R nothing until J is pressed again |
| `tools/combat_damage.txt` from 04.1 | PASS, all values as before |
| `tools/target_practice.txt` | PASS, starts and flies; shooting at the same kind of target was checked with the key events above |
| Frame rate, 1920x1080, VSync off, Radeon 890M, fjord, three times each in turn | quiet 82.0, 82.8, 83.7 FPS; firing 83.1, 82.6, 83.0 FPS: no difference |
| Errors in the log of the game | none |
| Flown by Daniel, target practice, RTX 5070, 2026-12-24 | F-14, about 100 s: no hit logged, not known whether shots were fired. F-16, about 110 s: 12 hits on one target, 4 health left. No errors. Accepted for now, no remarks on single values |
| Physical gamepad | **NOT RUN**, none tried. B is covered by a test with simulated gamepad events |
| Radeon 780M, Windows | **NOT RUN**, not available |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/cannon.txt --out screenshots/cannon

### Acceptance of 04.2

| Point | Result |
|---|---|
| Holding fires evenly; letting go, pause and a destroyed player stop it | PASS, tests at up to seven frame rates, key events |
| Same rate at different frame rates within one tick | PASS, 8 to 240 FPS, and 30 s without drift |
| A hit counts once; nothing is passed through at high speed; own side safe; misses disappear | PASS, tests up to 5000 m/s against a target 2 m across |
| Number of shots limited, none after a restart | PASS |
| Camera and flight do not depend on firing | PASS, identical flight, camera and instruments in every frame |
| Keyboard by hand | key events PASS; hits in Daniel's F-16 flight, the key used was not noted |
| Gamepad | **NOT RUN** with a device |
| Direction straight ahead, in turns and leaning | PASS, tests for eight manoeuvres in both views, pictures of both jets |

### Open points

1. `hit_radius`, `shot_speed` and `shot_lifetime` are starting values. Daniel had no objection after two short flights at a motionless target.
   Moving targets come with 04.5, the balancing with 04.9.
2. In a steep climb or dive, shots leave visibly above or below the drawn nose, see the rules. If that disturbs, 04.7 can add a muzzle flash there.
3. From directly behind, distant tracers are small orange dots. That is geometry, not a fault.
