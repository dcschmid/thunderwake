# Sprint 04 report: Air Combat, Weapons & Enemy AI

Status: **04.1 done** (teams, health, damage) and **04.2 done** (cannon). Daniel flew 04.2 on 2026-12-24 and accepted it for now
("das passt erstmal"). There was no separate word on 04.1, which 04.2 builds on. **04.3 done** (choosing a target and locking on),
flown by Daniel on 2026-12-24 and accepted ("danke das passt").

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
- **Inputs still free:** L, Tab, Ctrl and the mouse among others; D-pad left and right, Select. (K, G and the right stick are used by 04.3.)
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

## 04.3 Target selection and lock-on

Start: `main` at `ffcd4da`, working tree clean, 114 tests passing. `AGENTS.md` and `CLAUDE.md` did not exist; both were added on Daniel's
request in the same session.

The player can choose an enemy and lock on. The lock has no effect yet, the missiles of 04.4 will ask for it. The cannon works as before,
with or without a target.

### Try it by hand

    cargo run --release -- --script tools/target_practice.txt

Press **K** or **G**, on the gamepad the **right stick**. There are three enemies and one friend now. The terminal prints every stage of the lock.

### What was added

| File | Change |
|---|---|
| `src/target.rs` | New: `Targeting`, `Lock`, `switch`, `track`, 10 tests |
| `src/hud.rs` | Bracket around the target, status line at the bottom, one line in the help panel, 4 tests |
| `src/combat.rs` | Runs the lock last in every tick, a restart empties it; `position` for the true place of an aircraft; several test targets instead of one, also friends. Only the player itself ends the flight when destroyed, not everybody on its side |
| `src/input.rs` | `Actions::next_target` for K, G and the right stick |
| `src/config.rs`, `assets/config/tuning.ron` | Five values in the section `combat`, with limits |
| `src/capture.rs`, `tools/tour.txt` | Script: `next_target`, `target ... friend`; `state` prints the lock, and every new stage prints a line |
| `src/main.rs`, `src/cannon.rs`, `src/flight.rs`, `src/tests.rs` | Wiring and test helpers. 1 test: locking changes neither flight nor camera nor instruments |
| `tools/target_lock.txt`, `tools/target_practice.txt` | New scripted check (18 s); more targets for practice by hand |

No new dependency, no new asset. Flight, camera and damage rules are unchanged.

### Controls

| Input | Why this one |
|---|---|
| K | beside J, the trigger for those who fly with W A S D |
| G | beside F, the trigger for those who fly with the arrow keys |
| Right stick, pressed | the right thumb is there already, and the left one can go on steering |

T would be the obvious key, but it lies beside R, and that restarts the flight. Alt+Tab would press Tab by accident.

### Values

In the section `combat` of `assets/config/tuning.ron`, applied by a restart, the same for both jets.

| Value | Setting | Allowed | Reason |
|---|---|---|---|
| `lock_time` | 0.8 s | 0.01 to 10 | proposal of the sprint specification |
| `lock_grace` | 0.25 s | 0 to 5 | the same |
| `target_range` | 6000 m | 100 to 30,000 | **own estimate.** About half the way from the centre of the map to its edge |
| `lock_range` | 3000 m | 100 to `target_range` | **own estimate.** Twice the reach of the cannon |
| `lock_angle` | 20 degrees | 1 to 90 | **own estimate**, to each side of the flight path. The normal view shows about 45 |

### Rules

- **Who can be chosen:** everybody on the other side who is alive and within `target_range`. Mountains do not matter for this.
- **Order:** first those within 45 degrees of the flight path, then the rest; in both groups near before far; at the same distance always the same order.
- **Switching:** every press takes the best one who has not had a turn in this round. So each round has everybody once, even if they change
  places all the time. The lock begins anew. If there is only one enemy, it stays chosen and keeps its lock.
- **Nobody is chosen by itself** at the start of a flight.
- **A target that is gone** (destroyed, removed or out of range) is replaced once, in the same tick, by the best one left. If there is none, there is
  no target until the button is pressed again.
- **The lock builds up** in simulation ticks while the target is within `lock_range` and `lock_angle` and no mountain is in between.
- **Out of the aim**, a complete lock still counts for `lock_grace`, and a building one waits. After that both are gone and begin at zero.
- **Pause** holds everything, and the button does nothing. **Crash, being shot down and restart** leave no target.

| Asked for | Here | Status line |
|---|---|---|
| No Target | `Targeting::state()` is `None` | `NO TARGET` |
| Selected | `Lock::Selected` | `TARGET  1.1 NM  LEFT` |
| Acquiring | `Lock::Acquiring(share)` | `LOCKING  0.7 NM`, the bracket closes in |
| Locked | `Lock::Locked` | `LOCKED  0.7 NM`, orange, closed frame |
| Lost | `Lock::Lost`: there was a lock, and the grace is over | `LOCK LOST  0.6 NM  LEFT` |

The bracket is only shown where the target really is in the picture. Beside the picture and behind the camera there is none, and the status line
says `AHEAD`, `LEFT`, `RIGHT` or `BEHIND` instead.

### Interfaces for the next packages

| Name in `src/target.rs` | Use |
|---|---|
| `Targeting::locked() -> Option<Entity>` | **04.4:** the one question before a launch. A living enemy with a complete lock, or nobody. Remove the `expect(dead_code)` there |
| `Targeting::state() -> Option<(Entity, Lock)>` | for instruments, effects and sound (04.7) |
| `hud::mark_target` | bracket and status line; the final look belongs to 04.7 |

- **Order in a tick:** `track` runs last, after `remove_destroyed`. A launch system beside `cannon::fire` therefore sees a lock whose target was
  alive at the end of the tick before.
- **A missile should remember the entity** it was launched at. `Targeting` may name somebody else a moment later.
- **Enemies that fly (04.5)** need nothing here: `combat::position` uses the true place of whoever has a `FlightState`. Many systems expect exactly
  one `FlightState`, that of the player, so enemies need a component of their own or those systems a marker for the player.
- **Inputs still free:** L, V, Tab, Ctrl and the mouse among others; D-pad left and right, the left stick pressed, Select.

### Deviations

- **A mountain in between prevents the lock.** This was not asked for. It fits the cannon, whose shots stop there as well.
- **Distances are in nautical miles**, like the knots and feet of the other instruments.
- **`tools/target_practice.txt` has more targets** than in 04.2. The first one hangs where it was.
- The controls in `docs/release/README-player.md` are still those of `v0.0.3`. They are updated with the mini-release 04.10.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 129 passed, 1 ignored (prints measurements); before 114 |
| `cargo build --release --locked` | PASS |
| Do the tests notice faults? 24 rules broken one at a time in a copy | PASS, each fault fails at least one test. One was missed at first, because the broken condition was not needed; it was removed |
| `tools/target_lock.txt`, hidden KWin window, 1280x720, log read and pictures viewed | PASS with the F-14 on Radeon 890M and the F-16 on RTX 5070: order of the targets, lock, pause, loss, replacement, restart and crash as noted in the script. No errors in the log |
| `tools/cannon.txt` and `tools/combat_damage.txt` of 04.1 and 04.2 | PASS, 13 hits from 92 to 0 and all health values as before |
| Real key events in the running game, X11 | PASS on RTX 5070: K, G (held 0.6 s: one change), K in the pause (nothing), K together with D, Shift and J, R, C |
| Frame rate, 1920x1080, VSync off | Radeon 890M, fjord, three runs of each version in turn, two values per run: version before 63.4 to 67.8 FPS, this one 66.0 to 70.4 FPS. With four more aircraft in the scene 58.8 to 60.0 FPS without and 59.6 to 60.0 FPS with a lock. The computer was in its power-saving profile, so these values cannot be compared with the 83 FPS noted for 04.2 |
| Flown by Daniel, target practice, F-14, RTX 5070, 2026-12-24 | About 70 s: four locks on the first target, lost each time when turning away and built up again on the next approach; 12 hits, 4 health left. No errors. Accepted, no remarks on single values. Changing to another target and the replacement after a kill did not occur in this flight |
| Physical gamepad | **NOT RUN**, none tried. The right stick is covered by a test with simulated gamepad events |
| Radeon 780M, Windows | **NOT RUN**, not available |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/target_lock.txt --out screenshots/target

### Acceptance of 04.3

| Point | Result |
|---|---|
| Choosing among at least three test targets, with friends and others who cannot be chosen, is reproducible | PASS, test with six aircraft and a wreck over five restarts, script with four |
| Switching has no conflict with other controls | PASS, tests for every input, key events |
| The lock builds up with a valid target | PASS, 0.8 s within one tick at 8 to 240 FPS |
| It is lost when the target is out of the aim, removed or destroyed | PASS, tests at five frame rates, script |
| Switching begins anew, the grace works, a pause stops the time | PASS |
| In the picture, beside it and at changing angles the display is right | PASS, tests in both views, through turns, climbs and a loop, pictures viewed |
| The camera is unchanged | PASS, identical flight, camera and instruments in every frame |
| Nothing left after a restart | PASS |
| The cannon works without a lock | PASS, all tests and the script of 04.2 run without a target |
| By hand | lock, loss and cannon: Daniel's flight. Changing the target: key events only. Gamepad: **NOT RUN** with a device |

### Open points

1. Daniel had no objection to 20 degrees and 3000 m after one short flight at a motionless target. Changing between targets has not been tried by
   hand, and moving enemies come with 04.5.
2. A friend looks like an enemy, both are the same grey F-16. Only the bracket tells them apart. This matters as soon as friends fly along.
3. The bracket has a fixed size. Closer than about 300 m the target is larger than it. The final look belongs to 04.7.
4. In two flights by hand the target was left with 4 health after 12 hits, and nothing in the picture says so. The display comes with 04.7, the
   balancing with 04.9.
