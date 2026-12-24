# Sprint 04 report: Air Combat, Weapons & Enemy AI

Status: **04.1 done** (teams, health, damage) and **04.2 done** (cannon). Daniel flew 04.2 on 2026-12-24 and accepted it for now
("das passt erstmal"). There was no separate word on 04.1, which 04.2 builds on. **04.3 done** (choosing a target and locking on),
flown by Daniel on 2026-12-24 and accepted ("danke das passt"). **04.4 done** (guided missiles), flown
by Daniel on 2026-12-24 and accepted ("danke das passt"). **04.5 done** (enemies that fly), flown
by Daniel on 2026-12-24 against one enemy and accepted ("fühlt sich gut an"). **04.6 done** (enemies that attack) and **04.7 done**
(health display, effects and sound), flown together by Daniel on 2026-12-24 against one enemy, with sound, and accepted ("passt alles").
**04.8 done** (test encounters) together with the [loop without a button](#loops-by-pulling-instead-of-a-button), which Daniel asked for
after 04.8. Flown by Daniel on 2026-12-24 in encounter A with the F-14 and accepted ("passt alles"). Encounter B is **not flown by a person yet**.
**04.9 done** (integration, balancing, QA): three defects corrected, two values changed. The sprint is **CONDITIONAL**: encounter B and the last changes still have to be flown by a person, see
[04.9](#049-integration-balancing-and-sprint-qa), which also describes the sprint as a whole. After it Daniel asked for
[flares and chaff](#flares-and-chaff-and-missiles-of-enemies) for both sides, so enemies launch missiles now as well. Flown by Daniel on 2026-12-24 in encounter A with the F-16, won, and accepted ("danke passt").
What kept the sprint CONDITIONAL is encounter B, for which **no flight of a person is on record**. **04.10 done**: Daniel accepted
[`v0.0.4`](#0410-mini-release-v004) on 2026-12-24. Sprint 04 is finished.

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

## 04.4 Arcade guided missiles

Start: `main` at `1fa3db1`, working tree clean, 129 tests passing.

The player can launch four missiles per flight at a locked target. They fly there in a curve, with a glowing trail, and take 40 health per hit.
Enemies carry none. They are a game rule and no model of real ones.

### Try it by hand

    cargo run --release -- --script tools/target_practice.txt

**K** chooses a target, keep it in front of you until the bracket turns orange, then **L** or **V**, on the gamepad **D-pad right**.

### What was added

| File | Change |
|---|---|
| `src/missile.rs` | New: `Rack`, `Missile`, `Impact`, `launch`, `fly`, 20 tests |
| `src/combat.rs` | `combatant` includes the `Rack`: `missiles` for the player, none for enemies. Missiles fly between the shots and the damage. Crash and restart remove shots and missiles with one function, `clear_air` |
| `src/cannon.rs` | What stops a shot (ground, sea, solid buildings) is now `Scenery::contact`, and `entry` is public. Missiles use both, so there is no second calculation. The cannon behaves as before |
| `src/effects.rs` | Body, flame and trail of a missile, a flash where it ends, 2 tests. Uses the ribbons of the existing trails |
| `src/hud.rs` | Second line in the plate at the bottom, one line in the help panel, 1 test |
| `src/input.rs`, `src/flight.rs` | `Actions::launch` for L, V and D-pad right |
| `src/config.rs`, `assets/config/tuning.ron` | Nine values in the section `combat`, with limits |
| `src/capture.rs`, `tools/tour.txt` | Script: `launch`; `state` prints missiles left and in the air; launches, impacts and the end of a missile print a line |
| `src/main.rs`, `src/target.rs`, `src/tests.rs` | Wiring, test helpers made public. The test that locking changes neither flight nor picture now also launches |
| `tools/missiles.txt`, `tools/target_practice.txt` | New scripted check (29 s); comment for practice by hand |

No new dependency, no new asset. Flight, camera, cannon, lock and damage rules are unchanged.

### Controls

| Input | Why this one |
|---|---|
| L | beside K and J, for those who fly with W A S D |
| V | below F and G, for those who fly with the arrow keys |
| D-pad right | was free and is not pressed by accident. The left thumb leaves the stick for a moment, the aircraft then flies straight on |

A on the gamepad stays free of it: it confirms in the pause and after a crash. T lies beside R, which restarts the flight.

### Values

In the section `combat` of `assets/config/tuning.ron`, applied by a restart, the same for both jets.

| Value | Setting | Allowed | Reason |
|---|---|---|---|
| `missiles` | 4 | 0 to 99 | from the package |
| `missile_damage` | 40 | 0.1 to 100,000 | from the package |
| `missile_cooldown` | 1.5 s | 0 to 60 | from the package |
| `missile_speed` | 700 m/s | 100 to 5000 | **own estimate.** Clearly faster than both jets (up to 470 m/s), slow enough to watch |
| `missile_acceleration` | 350 m/s² | 1 to 100,000 | **own estimate.** It leaves at the speed of the aircraft, so it is seen moving away |
| `missile_turn_rate` | 120 degrees/s | 1 to 720 | **own estimate**, chosen together with the next one, see below |
| `missile_reach` | 12 m | 0 to 500 | **own estimate.** Added to `hit_radius`: it need not touch its target |
| `missile_lifetime` | 8 s | 0.1 to 30 | **own estimate.** Reaches a target at the full lock range of 3000 m after about 5 s |
| `missile_linger` | 0.5 s | 0 to 5 | **own estimate.** The remaining time after the target is lost |

The first setting, 75 degrees/s without `missile_reach`, missed targets that only flew straight on. Measured in the game with the present values: one missile
from 1200 m, 17 degrees off, target flying in 24 different directions.

| Target | Hits |
|---|---|
| 190 m/s, straight | 24 of 24 |
| 285 m/s, straight | 20 of 24 |
| 285 m/s, turning 52 degrees/s | 15 of 24 |

So a fast, hard turn helps, but is no guarantee. How enemies really fly comes with 04.5, the balancing with 04.9.

### Rules

- **A launch** needs the flight to be running, a missile, an elapsed cooldown and `Targeting::locked()`. Then exactly one is taken. Otherwise nothing changes, and the
  press is not kept for later.
- **One press, one missile.** Holding the button does nothing more. The cooldown counts in simulation ticks and stands still in a pause.
- **It steers** towards the place where its target is now, never faster than `missile_turn_rate`. It does not calculate ahead.
- **It can only hit its own target.** Friends, other enemies and its owner may be in the way, it flies past them. The damage goes through `DamageRequest`.
- **Target lost** means destroyed, removed, or already behind the missile. It then flies straight on, is removed after at most `missile_linger` and never takes another one.
- **Choosing another target** changes nothing for missiles in the air. Launch and change in the same frame: the missile goes to the old target.
- **Ground, sea and solid buildings** stop it. The islands and mountains are ground.
- **Crash and being shot down** remove all missiles, their trails fade away. **A restart** also removes trails and flashes and brings back four missiles
  without a cooldown.

| Status line | Meaning |
|---|---|
| `MISSILES 4  READY`, orange | the button launches one now. Launch and display ask the same function |
| `NO LOCK` | no locked target |
| `RELOADING` | cooldown |
| `EMPTY` | none left until the restart |

### Interfaces for the next packages

| Name | Use |
|---|---|
| `missile::Rack`, `left()`, `readiness(locked)` | on every aircraft in the fight. For instruments (04.7) and for enemies, if they ever get missiles |
| `missile::Impact { position }` | message where a missile hit something, also the ground. For effects and sound (04.7). A real hit is a `Hit` |
| `cannon::Scenery::contact(from, way)` | the share of a way at which something solid is in it |
| `effects::draw_missiles`, `effects::flash`, `hud::count_missiles` | placeholders, final look in 04.7 |

- **Order in a tick:** `cannon::fire`, `cannon::fly_shots`, `missile::fly`, `apply_damage`, `remove_destroyed`, `target::track`. `launch` runs in `Update` directly before
  `target::switch`.
- **Enemies that move (04.5):** a missile finds them by `combat::position`, that is their `Transform` unless they have a `FlightState`. Move them in `FixedUpdate` before
  `cannon::fire`.
- **Enemy missiles stay disabled.** `launch` is for the player only, because `Targeting` is the choice of the player. `fly` already treats both sides alike: a test throws
  one at the player. Whoever enables them must give a warning first, see the fairness rule of 04.6.
- **Inputs still free:** T, Tab, Ctrl and the mouse among others; D-pad left, the left stick pressed, Select.

### Deviations

- **`missile_reach` was not asked for.** Without it the simple steering misses too often at the end of its curve. Aiming ahead would hit almost always, but would be close to a real
  guidance method, which the package rules out. Side effect: a target whose centre is less than 20 m behind
  a wall can be hit through it (cannon: 8 m).
- **A target that is behind the missile counts as lost.** Otherwise it would circle around it until its lifetime ends.
- **The trail glows orange at its beginning.** White alone disappeared in front of haze and mountains after one second.
- The controls in `docs/release/README-player.md` are still those of `v0.0.3`. They are updated with the mini-release 04.10.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 152 passed, 1 ignored (prints measurements); before 129 |
| `cargo build --release --locked` | PASS |
| Do the tests notice faults? 26 rules broken one at a time in a copy | PASS after a correction. Five were missed at first: four tests were too weak and are stricter now, and one condition was not needed and was removed |
| `tools/missiles.txt`, hidden KWin window, 1280x720, log read and pictures viewed | PASS with the F-14 on Radeon 890M and the F-16 on RTX 5070: every state as noted in the script, health 100, 60, 20, destroyed. The number of entities is the same as at the start once missile and trail are gone, and after the restart. No errors in the log |
| `tools/target_lock.txt`, `tools/cannon.txt`, `tools/combat_damage.txt` | PASS, as before |
| Real key events in the running game, X11, RTX 5070 | PASS: L without a lock (nothing), L held for 2.8 s (one), V (one), V in the cooldown (nothing), L in the pause (nothing), R (four again) |
| Frame rate, 1920x1080, VSync off, Radeon 890M, over the sea, power-saving profile | 115.0 and 115.5 FPS without missiles, 114.8 and 113.4 FPS with three in the air |
| Flown by Daniel, target practice, F-14, RTX 5070, 2026-12-24 | About 75 s: four launches, four hits. The first target went from 100 to 60, 20 and destroyed, the next one was chosen at once, then changed by hand and hit once. No errors. Accepted, no remarks on single values. Changing the target while a missile is in the air and a restart did not occur in this flight |
| Physical gamepad | **NOT RUN**, none tried. D-pad right is covered by a test with simulated gamepad events |
| Radeon 780M, Windows | **NOT RUN**, not available |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/missiles.txt --out screenshots/missiles

### Acceptance of 04.4

| Point | Result |
|---|---|
| A valid launch makes exactly one missile and takes one | PASS, tests at 8 to 240 FPS, script, key events |
| Without a lock, in the cooldown, empty and in a pause nothing is lost | PASS, the same; also while locking, after losing the lock and after a crash |
| Tracking is bounded and independent of the frame rate | PASS, turn and speed checked in every tick; the way is identical in every tick at 8, 30, 60, 144 and 240 FPS |
| The target is damaged exactly once by a hit | PASS, at five frame rates |
| Own side and owner cannot be hit | PASS, tests with friends in the way and as target |
| Losing the target or a restart leaves no missiles or references | PASS, tests for removed, shot down and flown past; entities counted over 12 restarts from flight, pause and crash |
| Changing the target does not redirect a missile | PASS, on the way and in the same frame |
| By hand: visibility, lock, four launches, ammunition and hit display | PASS with the keyboard, Daniel's flight. Gamepad: **NOT RUN** with a device |

### Open points

1. Speed, turning and reach are estimates. Daniel had no objection after one short flight at motionless targets. Moving enemies come with 04.5.
2. Whether D-pad right is comfortable can only be said with a real gamepad in the hand.
3. A hit shows a flash, but not how much health is left. That display comes with 04.7.
4. The trail starts below the aircraft and passes under the camera for about a second, also behind the instruments. Final effects belong to 04.7.
5. There is no sound yet (04.7).

## 04.5 Enemy flight and dogfight movement

Start: `main` at `bdfac3d`, working tree clean, 152 tests passing.

Enemies fly now. They come, pass beside the player, swing from side to side in front and come back. They do not shoot. A normal flight still has none, test
scripts add them.

### Try it by hand

    cargo run --release -- --script tools/enemy.txt      # one
    cargo run --release -- --script tools/enemies.txt    # three

All controls as before. The terminal prints a line whenever an enemy begins with something else.

### What was added

| File | Change |
|---|---|
| `src/enemy.rs` | New: `Pilot`, `Phase`, `Stick`, `Squadron`, `think`, `fly`, `spawn`, `paint`, 13 tests and 2 more to run by hand after changes |
| `src/flight.rs` | New marker `Player`. Ground and obstacle contact is a function, `collision`, used by both sides. `show` draws every aircraft. `step` is **unchanged** |
| `src/aircraft.rs` | Each moving part knows its aircraft, so every aircraft moves its own surfaces. 1 test |
| `src/combat.rs` | Enemies move between `flight::fly` and `cannon::fire`; a restart brings them back. Test targets of the other side wear its colour as well |
| `src/config.rs`, `assets/config/tuning.ron` | New section `enemy` with 12 values and limits; `Tuning::enemy_flight` |
| `src/camera.rs`, `src/cannon.rs`, `src/effects.rs`, `src/environment.rs`, `src/hud.rs`, `src/loading.rs`, `src/main.rs`, `src/missile.rs`, `src/target.rs` | Only `With<Player>` where the aircraft of the player is meant |
| `src/capture.rs`, `tools/tour.txt` | Script command `enemy`, one line per change of phase. The lock prints a line per stage, no longer per place |
| `src/tests.rs` | 1 test: enemies change neither the flight nor the picture of the player |
| `tools/enemy.txt`, `tools/enemies.txt`, `tools/enemy_flight.txt` | One and three enemies by hand; scripted check with pictures (30 s) |

No new dependency, no new asset.

### How an enemy flies

An enemy has the same `FlightState` as the player and is moved by the same `FlightState::step`, with the values of the F-16. So speed, turning, climbing, ceiling, map
edge, bank, control surfaces and the end at a mountain are those of the player. A `Pilot` only decides where to push the stick.

| Phase | What it does | Ends |
|---|---|---|
| `Approach` | flies to a point beside the player, with afterburner from far away | within `engage_range`; or after `patience` without getting closer, then `Reposition` |
| `Engage` | flies at the player in a slight curve and passes `passing` metres beside. From behind it is `overtaking` faster | when it has passed, or after `engage_time` |
| `Reposition` | swings from side to side `station` metres in front of the player | after `reposition_time`, then `Approach` on the other side |
| `Recover` | climbs, and turns to the side where the ground is lower | when the way ahead is free and it is back inside the area |

- **Stable changes:** a phase lasts at least 1.5 s. Only `Recover` may interrupt at once.
- **No `Destroyed` phase:** a destroyed enemy is removed in the same tick, and its pilot with it. Nothing is left that could steer.
- **Several:** the first flies as high as the player, the second `level` metres above and the third below. Each has its own side and rhythm. Whoever comes closer than `separation`
  to anybody, now or in 0.8 s, turns away and goes towards its own altitude.
- **No player** (destroyed or gone): straight and level on. Enemies also fly on while the crash screen is shown.
- **Pause** stops them. **Restart** puts all back to their start, with full health.

### Values

In the section `enemy` of `assets/config/tuning.ron`, applied by a restart. All of them are **own estimates**, found by simulation.

| Value | Setting | Allowed |
|---|---|---|
| `agility` | 0.8 of the full stick in turns | 0.1 to 1 |
| `cruise_speed` | 200 m/s | 10 to 2000 |
| `engage_range` | 1500 m | 200 to 10,000 |
| `engage_time` | 12 s | 2 to 60 |
| `overtaking` | 110 m/s | 0 to 300 |
| `passing` | 110 m | 0 to 2000 |
| `station` | 450 m | 200 to 5000 |
| `reposition_time` | 9 s | 2 to 60 |
| `patience` | 8 s | 1 to 60 |
| `level` | 40 m | 0 to 500 |
| `clearance` | 120 m | 60 to 1000 |
| `separation` | 160 m | 20 to 1000 |

Simulated for 90 s over the real map. "In front" means within 35 degrees and 3000 m, "in reach" within 20 degrees and 1200 m, both as the average per enemy.

| Player | One: in front / in reach | Three: in front / in reach | Three: closest to each other |
|---|---|---|---|
| hunts the nearest one | 93 % / 64 % | 23 % / 12 % | 96 m |
| flies straight on | 11 % / 4 % | 15 % / 6 % | 99 m |
| weaves | 15 % / 1 % | 12 % / 2 % | 98 m |
| circles | 11 % / 6 % | 3 % / 1 % | 101 m |
| flies away with the afterburner | 3 % / 0 % | 3 % / 0 % | 111 m |

The hunter is a program with perfect reactions. A person will have an enemy in reach less often.

### Interfaces for 04.6

| Name | Use |
|---|---|
| `enemy::Stick(Controls)` | what an enemy does with its controls, written once per tick by `think`. **`fire` is always false.** This is the place for the attack |
| `Pilot::phase()` | attack only in `Engage`, the only phase in which it flies at the player. In `Reposition` it shows its back |
| `Pilot::number()` | different for each, for example so that they do not fire at the same time |
| `Cannon` | every enemy has one already, unused, with its own rate of fire |
| `flight::Player` | marks the aircraft of the player. A `Single` without it finds several aircraft, and the system silently stops |
| `enemy::Squadron` | start places for the encounter of 04.8. `combat::reset` creates them. Keep the space ahead free of mountains |

- `cannon::fire` still fires for the player only, from the resource `Controls`. It needs a second source, the `Stick`. Shots, sides and damage already treat both alike.
- **Order in a tick:** `flight::fly`, `enemy::think`, `enemy::fly`, `cannon::fire`, `cannon::fly_shots`, `missile::fly`, `apply_damage`, `remove_destroyed`, `target::track`.
- After the end of the flight `think` and `fly` still run, the weapons do not.

### Deviations

- **Side marking by colour:** dark desert brown instead of grey. It is a tint of our own model, without insignia. In front of a dark forest it is hard to see; the bracket helps there.
- **Enemies have no flame, lights or trails.** These effects follow the throttle of the player. They belong to 04.7.
- **Aircraft do not collide with each other**, as before.
- **An enemy that flies into something disappears without an explosion.** That did not happen in the search below, but can if a script starts one right in front of a cliff.
- Enemies fly neither loops nor rolls.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 167 passed, 3 ignored (two print measurements, one is the long search); before 152 |
| `cargo build --release --locked` | PASS |
| Search for losses: 160 places all over the map, three enemies each, 60 s, behind a player who flies low through mountains and valleys | PASS, none lost in 8 hours of enemy flight. `cargo test nobody_ever -- --ignored` |
| Do the tests notice faults? 24 rules broken one at a time in a copy | PASS after a correction. Five were missed at first, the tests are stricter now. One of them then found a real fault: the third enemy was pushed up instead of down |
| `tools/enemy_flight.txt`, hidden KWin window, 1280x720, log read and pictures viewed | PASS with the F-14 on Radeon 890M and the F-16 on RTX 5070: approach, passing, swinging, lock, pause, one destroyed, restart with the same number of entities. No errors in the log |
| `tools/missiles.txt`, `tools/target_lock.txt`, `tools/cannon.txt`, `tools/combat_damage.txt` | PASS, as before |
| Real key events with one flying enemy, X11, RTX 5070 | PASS: K, lock, L (one hit, health 60), J, Esc (everybody stands still), D, R |
| Frame rate, 1920x1080, VSync off, Radeon 890M, over the sea | 96 FPS alone, 99 FPS with three enemies, so no measurable difference |
| Longest frame at a restart after all enemies were destroyed | 115 ms at first, because the model was loaded again; 18 ms now. The very first time it still takes about 120 ms |
| Flown by Daniel, one enemy, F-14, RTX 5070, 2026-12-24 | About 3.5 minutes: the enemy went through approach, engage and reposition three times and mostly stayed 300 to 600 m away. Two missiles and three cannon hits destroyed it. No errors. Accepted, no remarks on single values. Three enemies, the F-16 and a restart did not occur in this flight |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/enemy_flight.txt --out screenshots/enemies

### Acceptance of 04.5

| Point | Result |
|---|---|
| One enemy flies, banks with the existing animation, changes its phases and stays in the area | PASS, tests, script and pictures |
| Two or three move differently, without permanent clipping, NaN or teleportation | PASS. Position, speed, turn rate and altitude are checked in every tick of every simulated flight, also with every tuning value at its limits. From the very same start place they separate and are closer than 40 m in less than 2 % of the time |
| Tests for phases, limits, destroyed, restart, pause, missing player | PASS |
| Flight and camera of the player are intact | PASS, identical in every frame of a 15 s flight with and without enemies |
| Enemies can be chosen and shot | PASS, test with key presses (missiles and cannon each destroy one), key events in the running game |
| Whether it is fun, readable and fair | One enemy: accepted by Daniel ("fühlt sich gut an"), no separate word on how well it can be seen. Several enemies: **open**, not flown by a person |

### Open points

1. All values are estimates. Daniel had no objection after one flight against one enemy. The balancing comes with 04.9.
2. At more than about 600 m an enemy is only a few pixels wide. Trails or lights (04.7) would help.
3. A player who flies away with the afterburner cannot be caught by an F-16, only by turning back.

## 04.6 Enemy attacks and difficulty

Start: `main` at `7b266e4`, working tree clean, 167 tests passing.

Enemies attack now, with the cannon of the player and always after a warning. An attack is short, a pause follows, and only one enemy attacks at a time. A
normal flight still has no enemies, test scripts add them.

### Try it by hand

    cargo run --release -- --script tools/enemy.txt      # one, attacks in its first approach
    cargo run --release -- --script tools/enemies.txt    # three

All controls as before, there are no new ones. The terminal prints every phase, every `aims` and `fires`, and every hit.

### What was added

| File | Change |
|---|---|
| `src/enemy.rs` | New: `Attack`, the warning, who may begin (`think`), aiming ahead with an error, `AimLight`. Changed movement, see below. 12 new tests and 1 more to run by hand |
| `src/cannon.rs` | `fire` works for every aircraft: the player with the real `Controls`, enemies with their `Stick`. Rate of fire, shots, sides and damage are **the same code** |
| `src/config.rs`, `assets/config/tuning.ron` | 10 values for attacks in the section `enemy`, with limits and refused cases |
| `src/hud.rs` | New line `ENEMY AIMING` / `UNDER FIRE` with the side (`warn_of_attack`). `PULL UP` keeps its own line, 20 px lower than before |
| `src/effects.rs` | Light at the nose of an enemy that attacks. Shots of enemies are pink, those of the player stay orange |
| `src/capture.rs` | Prints `aims` and `fires` |
| `src/combat.rs` | Only a comment |
| `src/main.rs`, `src/tests.rs` | The two new systems for the picture |
| `tools/enemy.txt`, `tools/enemy_attack.txt`, `README.md`, `AGENTS.md` | The enemy begins 1.5 km farther away, so that its first approach is an attack; new scripted check with pictures (27 s); documents |

No new dependency, no new asset.

### How an enemy attacks

| `Attack` | What happens | Next |
|---|---|---|
| `Rest` | nothing, for some seconds | `Watch` |
| `Watch` | waits for a chance and has to see it for `reaction_time` | `Aim`, if its turn has come |
| `Aim` | the warning: line at the top, growing light at its nose, no shot | `Fire`, not before `warning_time` and only with its nose within 4 degrees of its aim; or `Rest` if that does not succeed |
| `Fire` | holds the trigger for `burst_time`, at most 6 shots | `Rest` for `attack_pause` |

- **A chance** is: phase `Engage`, player nearer than `attack_range`, not more than `attack_angle` off its nose, no mountain in between, and enough time for warning and shots
  before the two are too close. If the chance is lost, the attack ends at once.
- **One rule for all:** at most `attackers` in `Aim` or `Fire`. Of those who are ready, the one that has waited longest begins. Whenever one begins or ends, all others wait at
  least `attack_gap`. So attacks cannot begin together or follow each other without a break.
- **It misses:** it aims at where the player will be if he flies on, with an error that wanders all the time, and shots go exactly where the aircraft flies. Whoever turns is not there
  any more. Nothing is ever hit without a shot that really flew there.
- **Destroyed enemies** are gone with their pilot. **Without a living player** nobody attacks. **Pause** holds everything. **Restart** begins with `attack_grace` again.
- **Enemy missiles do not exist yet.** Enemies have an empty `Rack`. The prompt allows them only after the warnings of 04.7 and the playtest of 04.9.

### Changed movement

The flight of 04.5 was accepted by Daniel, but almost never pointed the nose of an enemy at the player. So the pilot, not the aircraft, changed:

- While it hopes for an attack it flies at the player, not past.
- With the player behind it on the same course it brakes and lets the player come by, instead of flying ahead for ever. A very slow player cannot be let by.
- It starts `Engage` only when it faces the player, and leaves `Reposition` earlier when it may attack soon.
- For an attack it goes down to half of `clearance`, but never below 60 m above the ground.

"In front" and "in reach" as in 04.5, 90 s over the real map, now / 04.5:

| Player | One: in front | One: in reach | Three: in front | Three: in reach |
|---|---|---|---|---|
| hunts the nearest one | 54 / 93 % | 45 / 64 % | 30 / 23 % | 17 / 12 % |
| flies straight on | 16 / 11 % | 6 / 4 % | 17 / 15 % | 6 / 6 % |
| weaves | 6 / 15 % | 1 / 1 % | 8 / 12 % | 2 / 2 % |
| circles | 8 / 11 % | 4 / 6 % | 8 / 3 % | 3 / 1 % |

A single enemy is harder to keep in front than before. Three enemies come closer to each other: 52 m behind a player who flies straight on (before 99 m), 43 m at the
least with all simulated players.

### Values: the difficulty "Normal"

In the section `enemy` of `assets/config/tuning.ron`, applied by a restart. All of them are **own estimates**, found by simulation.

| Value | Setting | Allowed | Easier |
|---|---|---|---|
| `attackers` | 1 at once | 0 to 99 | 0 = nobody attacks |
| `attack_grace` | 6 s after the start | 0 to 600 | higher |
| `attack_range` | 1400 m | 100 to 10,000 | lower |
| `attack_angle` | 60 degrees off its nose | 5 to 90 | lower |
| `reaction_time` | 0.3 s | 0 to 10 | higher |
| `warning_time` | 1.0 s | 0.5 to 10, never without | higher |
| `burst_time` | 0.8 s | 0.1 to 5 | lower |
| `attack_pause` | 7 s, 6 to 8 s depending on its number | 1 to 600, never without | higher |
| `attack_gap` | 2.5 s | 0 to 60 | higher |
| `aim_error` | 10 m to each side | 0 to 500 | higher |

Damage, rate of fire and speed of the shots are those of the player, in the section `combat`. There are no presets for Easy and Hard: the file has one set of values, and choosing between several would
need a selection in the program or a menu. Whoever wants it easier or harder changes these values.

Simulated over the sea, six fights of 120 s for each line, the average per minute. A hit takes 8 of 100 health. All players see the warning 0.4 s late.

| Player | Enemies | Warnings | Attacks with shots | Hits | Shot down in 120 s |
|---|---|---|---|---|---|
| flies straight on | 1 / 2 / 3 | 2.2 / 3.8 / 4.2 | 2.1 / 3.6 / 3.8 | 4.2 / 5.9 / 5.8 | 0 / 3 / 4 of 6 |
| turns away | 1 / 2 / 3 | 3.0 / 4.6 / 5.5 | 2.3 / 3.2 / 4.8 | 0.2 / 0.7 / 0.3 | never |
| weaves all the time | 1 / 2 / 3 | 4.3 / 6.3 / 7.3 | 3.2 / 4.8 / 5.2 | 0.7 / 1.0 / 0.8 | never |
| circles | 1 / 2 / 3 | 4.3 / 6.5 / 8.4 | 3.8 / 5.3 / 6.9 | 2.0 / 4.0 / 3.0 | 0 / 1 / 0 of 6 |
| hunts the nearest one | 1 / 2 / 3 | 1.9 / 5.5 / 5.5 | 1.2 / 3.8 / 4.2 | 1.0 / 2.2 / 0.8 | never |
| flies on, 60 m above the sea | 1 / 2 / 3 | 2.5 / 4.2 / 5.0 | 2.1 / 3.5 / 3.3 | 6.1 / 7.5 / 6.7 | 2 / 4 / 3 of 6 |
| flies away with the afterburner | 1 / 2 / 3 | 1.4 / 1.7 / 1.7 | 1.4 / 1.6 / 1.6 | 0.2 / 0.2 / 0.2 | never |

The most damage within 5 seconds was 48 of 100, one attack in which every shot hits.

"Turns away" flies straight on and pulls into a hard turn when the warning appears.

### Interfaces for 04.7 and 04.8

| Name | Use |
|---|---|
| `Pilot::attack()` | `Attack::Aim` and `Attack::Fire`; `threat()` is true for both, `warning()` goes from 0 to 1. For sounds and better effects |
| `hud::warn_of_attack` | the line at the top. A warning of missiles can go the same way |
| `Hit` with `team == Team::Player` | the player was hit, `health_left` is what the health display needs |
| `Shot::team` | whose shot it is, for its look |
| `enemy::Squadron` | start places for the encounter. `attack_grace` counts from the moment an enemy appears |
| Health of 0 | ends the flight through `flight::crash`, as after a collision. **Nothing says yet that a fight is won.** All enemies gone means no entity with `Pilot`; the flow belongs to 04.8 |

### Deviations

- **The movement of 04.5 changed**, see above.
- **The health of the player is not shown.** 04.7 has the display. Until then the terminal prints it.
- **No sound**, as before (04.7). The warning can only be seen.
- **Buildings do not block the view of an enemy**, only mountains do. Its shots do hit buildings.
- **The warning is a line and a light.** Final effects belong to 04.7.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 179 passed, 4 ignored (three print measurements, one is the long search); before 167 and 3 |
| `cargo build --release --locked` | PASS |
| Two tests of 04.5 changed | An enemy with the player behind it no longer begins `Engage`. The swing in front of the player has to reach 50 m to each side instead of 60, because it comes back earlier |
| Search for losses, as in 04.5, 8 hours of enemy flight low over mountains | PASS, none lost. `cargo test nobody_ever -- --ignored` |
| Do the tests notice faults? 24 rules broken one at a time in a copy | PASS after a correction. One was missed at first (firing wherever the nose points), there is a check for it now |
| `tools/enemy_attack.txt`, hidden KWin window, 1280x720, log read and pictures viewed | PASS with the F-14 on Radeon 890M and the F-16 on RTX 5070: warning and shots from the front and from behind, one hit (health 92), pause with the same number of shots before and after, restart with health 100 and the same number of entities. No errors in the log |
| A fault found in these pictures | The new line covered the enemy that attacked from the front. It is higher now |
| Three enemies, view from above, same way | PASS: four attacks one after the other, never two at once; line and pink shots are easy to see |
| `tools/enemy_flight.txt`, `tools/missiles.txt`, `tools/target_lock.txt`, `tools/cannon.txt`, `tools/combat_damage.txt` | PASS, no errors in the log |
| Real key events during an attack, X11, RTX 5070 | PASS: Esc in the middle of the shots and on again, D, C twice, R |
| Frame rate, 1920x1080, VSync off, Radeon 890M, over the sea | 100 FPS alone, 103 FPS with three enemies that attack, so no measurable difference |
| Fairness, flown by a person | **NOT RUN** |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/enemy_attack.txt --out screenshots/attack

By hand: start `tools/enemy.txt`, fly straight on at the first warning and see the hits in the terminal; press R, turn hard at the first warning and see the shots miss; pause during `UNDER FIRE`;
then the same with `tools/enemies.txt`.

Repeat the measurements: `cargo test look_at_the_attacks -- --ignored --nocapture`.

### Acceptance of 04.6

| Point | Result |
|---|---|
| An enemy shows plausible phases of attack and recovery and can really hit the player; damage as in 04.1 | PASS, tests, script and log: 8 of 100 per hit, through the same `DamageRequest` |
| Fire is neither permanent nor synchronized; time without attacks at the start, pauses and limits are tested | PASS. Checked in every tick of simulated fights against one to three enemies |
| Room to evade with two or three enemies, no unreadable crossfire | PASS in the simulation: never more than one attack at once, 2.5 s between two, and turning away avoids about nine of ten hits. Whether a person sees it that way: **open** |
| Tests for a player who is destroyed or gone, destroyed enemies, pauses between attacks, protection of the own side, pause and restart | PASS |
| Conditions for winning and losing | PASS: the player can be shot down (`AIRCRAFT LOST`), enemies never hit each other, nobody who is destroyed fires. The flow of an encounter is 04.8 |
| Fairness judged by hand and written down | PASS for one enemy: flown by Daniel together with 04.7 on 2026-12-24 and accepted ("passt alles"), 3 hits in 7 attacks with shots. Three enemies: **open** |

### Open points

1. All values are estimates from simulated players. Whether "Normal" is fair and fun can only be decided by flying, and is decided in 04.9.
2. Whoever ignores all warnings takes four to seven hits a minute, and thirteen end the flight. With no health display that comes as a surprise.
3. A player who always stays behind a single enemy is attacked only about once a minute.
4. An enemy that attacks from far away is only a few pixels wide. The light helps, but against bright snow or clouds it is hard to see.
5. An attack from behind is only announced by the line at the top. A sound (04.7) would help.

## 04.7 Combat HUD, feedback, effects and audio

Start: `main` at `7892f14`, working tree clean, 179 tests passing.

The fight can now be followed without the terminal: health of the player and of the target, sparks and explosions, a short red edge after a hit, and
sound for the first time.

### Try it by hand

    cargo run --release -- --script tools/enemy.txt             # one enemy
    cargo run --release -- --script tools/enemies.txt           # three
    cargo run --release -- --script tools/target_practice.txt   # motionless targets

There are no new controls. To build the game, Linux now also needs `alsa-lib-devel` (Fedora) or `libasound2-dev` (Debian, Ubuntu).

### What was added

| File | Change |
|---|---|
| `src/sound.rs` | New: `Cue` (what can be heard), `play` (outcomes to cues), `Voice` (one sound that plays), `update` (end and pause), 9 tests |
| `tools/build_sounds.py`, `assets/sounds/*.wav` | New: ten own sounds, 580 KB together, and the script that calculates them |
| `src/hud.rs` | `HEALTH` with number, bar and the word `LOW`; bar of the chosen target; red edge after a hit (`show_health`), 1 test |
| `src/effects.rs` | Sparks for every hit, explosions for destroyed enemies, jolt and red edge for the player, 4 tests |
| `src/config.rs`, `assets/config/tuning.ron` | Section `sound` with `volume` |
| `src/main.rs`, `src/tests.rs`, `src/combat.rs` | The new systems; the test session now also runs effects and sound; `combat.rs` only got a helper for tests |
| `Cargo.toml`, `Cargo.lock` | Bevy features `bevy_audio` and `wav`. One new library: `hound` 3.5.1 (Apache-2.0), which reads WAV files. Agreed with Daniel before |
| `tools/combat_feedback.txt` | New: scripted check with 16 pictures (14 s) |
| `tools/package_linux.sh`, `README.md`, `AGENTS.md`, `assets/CREDITS.md` | Build package for sound, documents, origin of the sounds |

### What tells what

| Outcome | Seen | Heard |
|---|---|---|
| Own shot | orange tracer (04.2) | `cannon` |
| Shot of an enemy | pink tracer (04.6) | `enemy_cannon`, duller; quieter from far away, but never below half |
| Lock builds up, is complete, is lost | bracket closes, closed frame, words (04.3) | nothing, `locked` rising, `lock_lost` falling |
| Missile leaves, hits | flame and trail, flash (04.4) | `launch`, `impact` |
| Somebody else is hit | spark, bar of the target | `hit`, a tick |
| Somebody else is destroyed | explosion with debris and smoke, target gone | `explosion` |
| The player is hit | spark, jolt, red edge for 0.6 s, `HEALTH` | `damage` |
| The player is lost | explosion, `AIRCRAFT LOST` | `explosion` |
| An enemy aims | `ENEMY AIMING` with the side, light (04.6) | `warning`, low and rough |

- **Once per outcome.** Effects and sound read `Hit`, `Impact` and `Crashed` and never write anything of the fight. The last hit on an enemy is only an explosion, the end of the player
  is only a `Crashed`.
- **Everything ends.** Sparks 0.18 s, flashes 0.4 s, explosions at most 9 s. A sound ends after its own length, at most four of the same kind play at once, and
  two of the same kind in one frame are one.
- **Pause** holds effects and sounds in the middle, and they go on afterwards. **Restart** removes both.
- **Without a sound device** the game runs silently with one warning in the log. Voices end there too.
- **Not only colour:** `LOW`, the length of the bars, the words of lock and warning, the frame of the bracket.

### Values

| Value | Setting | Where |
|---|---|---|
| `volume` | 0.8, allowed 0 to 1; 0 is silent. Applied by a restart | `tuning.ron`, section `sound` |
| Loudness of each cue against the others | 0.28 to 1.0 | `Cue::sound` in `src/sound.rs` |
| Low health | 30 % | `LOW_HEALTH` in `src/hud.rs` |
| Red edge | 0.6 s, strongest in the corners | `RECOVERY` in `src/effects.rs`, `HURT_EDGE` in `src/hud.rs` |
| Jolt of the camera | 0.22 of that of a crash | `JOLT` in `src/effects.rs`; `shake` in the section `camera` scales it like every shake |

All of them are **own estimates**. No value of flight, camera, weapons or enemies was changed.

### Interfaces for 04.8

| Name | Use |
|---|---|
| `sound::Cue` | a new sound needs a cue, a line in `Cue::sound`, a file from `tools/build_sounds.py`, and a line in `play` that says when |
| `hud::show_health` | health of the player and of the target |
| `Hit::destroyed()` with `hit.target != player` | an enemy is destroyed, exactly once each. This is what the count of an encounter needs |
| `effects::reset` | also ends sparks, explosions and sounds. Whoever begins an encounter anew has to run it with `combat::reset`, as `game_flow` does |

### Deviations

- **No arrow at the edge of the picture** for a target out of sight. The line already says `LEFT`, `RIGHT`, `BEHIND` or `AHEAD`, also for attacks.
- **No warning of enemy missiles**, because enemies have none (04.6).
- **Effects are not scaled with a quality setting.** There is none in the game.
- **Only the fight can be heard.** Engine, wind and music are not part of this package.
- **Sound does not come from a side**, only its loudness depends on the distance. The side is in the line of the warning.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 193 passed, 4 ignored (three print measurements, one is the long search); before 179 and 4 |
| `cargo build --release --locked` | PASS |
| Search for losses, 8 hours of enemy flight low over mountains | PASS, none lost. `cargo test nobody_ever -- --ignored` |
| Do the tests notice faults? 30 rules broken one at a time in a copy | PASS after a correction. Two were missed at first (the bar of the player showing the target, trails behind the wreck), there are checks for both now |
| `tools/combat_feedback.txt`, hidden KWin window, log read and pictures viewed | PASS with the F-14 at 1280x720 on Radeon 890M and the F-16 at 1920x1080 on RTX 5070, in both views. Same number of entities during the pause and after each restart. No errors in the log |
| Faults found in these pictures and corrected | The red edge coloured almost the whole picture; sparks hid the target; on the RTX 5070 the edge was missing at the first hit, because the graphics card only then got ready for it. It is now prepared behind the title |
| What the game plays, recorded from a private output without speakers | PASS: every sound begins with its outcome, silence during the pause, the explosion goes on afterwards, silence after a restart. Peak 0.65 of 1, nothing clipped |
| A real attack of an enemy, same way (`tools/enemy_attack.txt`) | PASS: warning, then the shots. In the first version the warning was the loudest sound of all and the enemy cannon could hardly be found; corrected |
| No sound device at all | PASS: one warning in the log, same flight, same number of entities |
| `tools/missiles.txt`, `tools/target_lock.txt`, `tools/cannon.txt`, `tools/combat_damage.txt` | PASS, no errors in the log |
| Real key events, X11, RTX 5070, with recording | PASS: K, L, J held, Esc in the middle of the shots and on again, R in the middle of the explosion |
| Frame rate, 1920x1080, VSync off, Radeon 890M, over the sea, the same stretch twice each | PASS: 105 to 118 FPS without and 109 to 117 FPS with three explosions, slowest single frame 14 ms in both cases |
| Flown and listened to by Daniel, F-14 on RTX 5070, against one enemy (`tools/enemy.txt`), together with 04.6 | PASS, "passt alles". From the log: 8 attacks announced, 7 with shots, 3 hits on the player (76 of 100 health left), 2 missiles launched and both hit, enemy destroyed. No errors |
| Three enemies and the F-16, flown by a person | **NOT RUN** |
| `tools/package_linux.sh` with the new build package | **NOT RUN**, belongs to the release |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN** |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/combat_feedback.txt --out screenshots/feedback

By hand, with the sound on: start `tools/enemy.txt`, wait for the warning and find out from the sound alone when it aims and when it fires; let it hit you and look at `HEALTH`; press K, wait for the rising
sound, launch with L; pause during an explosion; press R during another one. Then set `volume: 0.0` in `tuning.ron`, press R, and nothing may be heard.

### Acceptance of 04.7

| Point | Result |
|---|---|
| Weapons, target, lock, hits, damage, warnings and kills can be understood without the debug console | PASS in pictures and recordings: each of them has a line, a shape or an effect, and a sound. Accepted by Daniel after the flight |
| Readable at 1080p and in a window, nothing covers the flight instruments, no faults off the screen | PASS in pictures at 1920x1080 and 1280x720. Targets outside the picture have no bracket and are named by side, as tested since 04.3 |
| Effects exactly once per outcome, with a limited life, gone after a restart, held by a pause | PASS, tests at 8, 60 and 240 FPS, script and log |
| Sounds checked separately, no piling up, no leak | PASS for events, limits and clean-up (tests, recording, run without a device). Accepted by Daniel by ear |
| Tests for invalid references and several outcomes at once | PASS: targets that are gone or never existed, six hits in one frame, a friend that is hit |

### Open points

1. The sounds are simple placeholders and their loudness is set by calculation. Daniel accepted them after one flight; how they are after an hour is not known.
2. Red edge, jolt and sparks are estimates too, accepted in the same flight.
3. A restart after **all** enemies are destroyed stops the picture once for about 0.11 s. *Corrected in 04.8: this was only so with the motionless targets of `target`. Enemies that fly never had it.*
4. Building the game on Linux needs one more system package. Without it the build stops with a message about `alsa`.

## 04.8 Combat test encounter and restart

Start: `main` at `dcfcaaf`, working tree clean, 193 tests passing.

The fight now has a beginning and an end. Two small test encounters, always the same, go from the start to victory or defeat and back to the start. They are test fights, no level.

### Start and restart, for 04.9

    cargo run --release -- --encounter a                    # profile A: one enemy
    cargo run --release -- --encounter b                    # profile B: three enemies
    cargo run --release -- --encounter b --aircraft f16     # with the other aircraft
    cargo run --release                                     # free flight as before, without any enemy

1. Press K, G or the right stick: the bracket shows where the first enemy is. At the start it is 3.5 to 5 km away and too small to be seen.
2. Destroy all enemies with the cannon (J, F, B) and missiles (L, V, D-pad right) to win. To lose, fly on through the attacks or into the sea.
3. Begin anew:

| From | Keys | What happens |
|---|---|---|
| Ready, active | R / X | a new start |
| Pause | R / X | a new start, without going on first |
| Pause | Esc, Start, Enter, A | the same fight goes on, also after a victory |
| Victory | R / X, Enter / A | a new start. Esc pauses |
| Defeat | R / X, Enter / A, Esc / Start | a new start, as after every crash |

With `--script FILE` as well, the terminal prints every change of the stage, hits, launches and what the enemies do. An empty file is enough for that, and keyboard and gamepad stay in charge.

### What was added

| File | Change |
|---|---|
| `src/encounter.rs` | New: `Profile` (A and B with the places of the enemies), `Stage`, `Encounter`, `judge` (who has won), 17 tests |
| `src/combat.rs` | `judge` is the last step of a tick; no hit counts after the result; `reset` also begins the encounter anew and keeps the model of the motionless targets |
| `src/main.rs` | Starts the encounter if asked for; Enter and A begin anew after a victory |
| `src/hud.rs` | Name, goal and count at the top right, `ENCOUNTER WON`, and the result on the crash screen (`show_encounter`, `update`) |
| `src/capture.rs` | `--encounter a\|b`; the stage in the terminal and in `state`; script command `confirm` |
| `src/tests.rs`, `src/enemy.rs` | Only for tests: the session runs the new instrument, some helpers can be used by other modules |
| `tools/encounter.txt` | New: scripted check for both profiles (24 s) |
| `README.md`, `AGENTS.md`, `tools/tour.txt` | Documents |

No new library, asset, key or tuning value.

### Rules

| Stage | Begins | Seen |
|---|---|---|
| `Ready` | at the start | `DESTROY THE ENEMY` or `DESTROY 3 ENEMIES`, and the keys to choose a target |
| `Active` | with the first hit on anybody, at the latest when the enemies may attack (`attack_grace`, 6 s) | `ENEMIES LEFT  2 OF 3` |
| `Won` | when no enemy is left and the player lives | `ENCOUNTER WON`, and the flight goes on |
| `Lost` | when the player is destroyed, shot down or flown into something | `ENCOUNTER LOST`, with the number of destroyed enemies |

- **Everybody destroyed in the same tick is a defeat**, in whatever order the hits came. The same goes for a crash in the tick in which the last enemy would have been hit.
- **One result.** The stage only goes forwards. Shots that are still in the air after a victory do no damage. Whoever flies into a mountain after a victory has lost the aircraft but not
  the encounter, and the screen says so.
- **An enemy that flies into something counts as destroyed.** Otherwise such an encounter could never be won. In 8 simulated hours it never happened (04.6).
- **Nothing depends on the frame rate.** The result is found in the tick, not in the picture.
- **The enemies are loaded behind the title.** Their first appearance no longer stops the picture.

### Interfaces for 04.9

| Name | Use |
|---|---|
| `encounter::Encounter` | `stage()`, `over()`, `left()`, `enemies()`, `profile`. The resource only exists with `--encounter` |
| `encounter::Profile::enemies` | the places where the enemies begin |
| `enemy` section of `tuning.ron` | difficulty, unchanged. Read again by every restart, so an encounter can be tuned while the game runs |
| `combat::reset` with `effects::reset` and `camera::reset` | the one way to begin anew, used by every restart |

### Deviations

- **No new game state.** Victory is a stage of the encounter and the game stays in `GameState::Flying`. So flight, camera, pause and crash work as before, and the player does not stop in mid-air.
- **No sound of its own for victory and defeat.** The last explosion is heard. Music and signals belong to a later sprint.
- **No choice in the game.** The profile is chosen on the command line, because the menu is not to be changed.
- `tools/enemy.txt` and `tools/enemies.txt` stay: the same enemies without an end.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 210 passed, 4 ignored; before 193 and 4 |
| `cargo build --release --locked` | PASS |
| Search for losses, 8 hours of enemy flight low over mountains | PASS, none lost. `cargo test nobody_ever -- --ignored` |
| Do the tests notice faults? 18 rules broken one at a time in a copy | PASS, all 18 noticed |
| Both profiles won and lost in the test session, without window | PASS: a simulated player who aims well wins A after 8 s and B after 25 s with cannon and missiles. One who flies straight on is shot down (with enemies that aim better than normal, to save time) |
| `tools/encounter.txt`, hidden window, log read and pictures viewed | PASS: A with the F-14 at 1280x720 on Radeon 890M, B with the F-16 at 1920x1080 on RTX 5070. Hits were given by the script here. No errors in the log |
| Entities in these runs | PASS: the same after each of the restarts looked at, 1689 in A and 1736 in B. Before the first restart it is two less |
| Real key events, X11, RTX 5070, profile A | PASS: K, three missiles with L, `Won`; Esc, Enter goes on; Enter begins anew; Esc, R begins anew; dive into the sea, `Lost`; Enter begins anew; C |
| Profile B against a player who only circles, normal enemies, Radeon 890M | PASS: shot down in the second minute by two of the three, `Lost` once, nothing changed afterwards |
| Faults found in the pictures and corrected | `ENCOUNTER WON` with "ENTER fly again" was still seen behind the pause, where Enter goes on; nothing said how to find an enemy that is too far away to be seen |
| Restart after all motionless targets are gone, Radeon 890M | PASS: longest frame 14 ms, before 0.11 s |
| Free flight and older scripts: `baseline_states.txt`, `enemy_attack.txt`, `combat_damage.txt` | PASS: no enemy and no encounter without the option, no errors in the log |
| Flown by a person, A | PASS: by Daniel on 2026-12-24 with the F-14, one restart, the enemy down to 20 of 100 health. Ended before a victory or a defeat |
| Flown by a person, B | **NOT RUN** |
| Physical gamepad, Radeon 780M, Windows, long measurement of the frame rate | **NOT RUN** |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --encounter a --script tools/encounter.txt --out screenshots/encounter_a
    cargo run --release -- --size 1280x720 --encounter b --script tools/encounter.txt --out screenshots/encounter_b

### Acceptance of 04.8

| Point | Result |
|---|---|
| Profile A can really be won and lost | PASS with simulated input: won with missiles by real key events, lost in the sea. Flown by Daniel, but not to its end: a victory or defeat by a person is **open** |
| Profile B works with several targets at once | PASS: all three chosen and destroyed in the test session; two different enemies hit the player in the running game. By a person: **open** |
| State tests without a window | PASS, 17 tests |
| No second result; everybody destroyed at once is decided the same way every time | PASS at 8, 30, 60 and 240 FPS, in both orders of the hits |
| At least five restarts without anything left or growing | PASS: 24 restarts per profile out of 8 situations in the tests, and five in a row in the running game. Shots, sounds, targets, missiles and enemies are new |
| A pause stops the fight and allows a restart | PASS |
| Free flight still there | PASS |

### Open points

1. Nobody has flown encounter B yet. Whether three enemies are fair is not known, the values are those that Daniel accepted against one.
2. A player who aims perfectly wins A in the first approach, before the enemy has attacked once. If this also happens to people, 04.9 can let the enemy begin further away or turn off earlier.
3. An enemy that flies into something disappears without an explosion. This is not new and has not been seen in the simulated hours.

## Loops by pulling instead of a button

Not a package. Daniel asked for it on 2026-12-24, after 04.8: no extra button for the loop, it should come from pulling back far enough with
enough speed.

### What changed

- **A loop begins out of a climb** when four things come together: the stick is back all the way (95 % or more) for one second, the nose is as high
  as a climb gets, the aircraft flies straight, and it is at least `loop_speed` fast. This is a new value, 257 m/s (500 knots) for both aircraft.
  The flight starts at 190 m/s, so a full pull there climbs as before.
- **No kink:** the climb fades out on the way round while the loop turns, and the turn rate at its start is the one the pull already had.
- **It ends level and higher than where the pull began**, 5 to 30 % of its length higher. The old loop ended at its own altitude.
- **One loop per pull.** Whoever holds on climbs on after it. To fly another one, let go and pull again.
- **No loop without room.** Before it begins, the loop and two seconds of climbing out of it are flown in thought, with the same collision check
  as the real flight. If the ground, a building or the ceiling is in the way, the aircraft climbs on instead. This replaces the old
  estimate, which knew the ceiling only.
- **Space and LB only roll.** Without a turn they do nothing.
- **Enemies never loop**, as before: they use `FlightState::step`, the player `step_by_hand`.
- **Camera:** a looping aircraft rises a little less in the picture (`LOOP_LIFT` 0.27, before 0.33), because the climb before it now lifts it too.
  With 0.33 its nose was in the compass. The camera is otherwise the same, and so are all other flight values.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 213 passed, 4 ignored; before 210 and 4 |
| `cargo build --release --locked` | PASS |
| Path of the loop at four speeds, both aircraft | PASS: once around, always the same way, no jump in the turn rate, level at the end, never below the start of the pull |
| 1500 pulls per aircraft, low over random places of the real terrain | PASS: no loop ended in a mountain |
| Do the tests notice faults? 14 rules broken one at a time in a copy | PASS, all 14 noticed. Three only after their tests had been made stricter: a kink at the start, a loop against the autopilot, a roll that follows later |
| `tools/baseline_stunts.txt`, hidden window, log read and pictures viewed | PASS: F-14 on RTX 5070, F-16 on Radeon 890M, both at 1280x720. No errors in the log |
| `tools/cannon.txt`, firing during a loop | PASS |
| Real key events, X11, RTX 5070, F-14 | PASS: S when slow climbs; E, then S held flies one loop and climbs on; Space alone does nothing; D and Space roll; Shift, S and D climb in a turn |
| Flown by a person | PASS: by Daniel on 2026-12-24 with the F-14, accepted ("passt alles"). The F-16: **NOT RUN** |
| Physical gamepad | **NOT RUN**. Whether a worn stick reaches 95 % when pulled straight back is not known |

Repeat in the running game:

    cargo run --release -- --size 1280x720 --script tools/baseline_stunts.txt --out screenshots/stunts

### Open points

1. 500 knots, one second and 95 % began as estimates. Daniel accepted them with the F-14 and the keyboard. The speed is in `tuning.ron`, the other two in `src/flight.rs`.
2. In a fight a long, straight pull at high speed now ends in a loop, also when only a climb was wanted. A little less stick or a little turn avoids it.
3. `docs/release/README-player.md` belongs to the archive of 0.0.3 and still names Space for the loop. It has to be updated with the next release.

## 04.9 Integration, balancing and sprint QA

Start: `main` at `1673778`, working tree clean. No new feature. Three defects were found and corrected, two values changed, and the tests now also fly
whole fights. The sprint as a whole is described here, so that nobody has to read the eight sections above.

**This section is the state before [flares and chaff](#flares-and-chaff-and-missiles-of-enemies).** What has changed since then is in that section: eight missiles instead of four, missiles of enemies,
the times of the fights and the frame rates.

### Sprint 04 in short

Start a fight with `cargo run --release -- --encounter a` (one enemy) or `b` (three), `--aircraft f16` for the other jet. Without `--encounter` nobody attacks. Practice at motionless targets:
`--script tools/target_practice.txt`.

| Action | Keyboard | Gamepad |
|---|---|---|
| Fire the cannon | hold J or F | hold B |
| Choose a target, next target | K or G | press the right stick |
| Launch a missile at the locked target | L or V | D-pad right |
| Begin anew | R at any time, Enter after the end | X at any time, A after the end |

All other controls are those of the Sprints 02 and 03, except the loop: it is flown by pulling, no longer with Space or LB. The full table is in the [README](../README.md#controls).

| Value (`combat`) | Setting | Value (`enemy`) | Setting |
|---|---|---|---|
| health of the player and of enemies | 100 | attackers at once | 1 |
| `hit_radius` | **10 m**, before 8 m | first attack | after 6 s |
| cannon damage, rate | 8, 7 per second | warning before the first shot | 1.0 s |
| shot speed, lifetime | 900 m/s, 1.4 s | burst | 0.8 s |
| missiles, damage | 4, 40 | pause of the same enemy | 7 s |
| lock: time, grace | 0.8 s, 0.25 s | pause of everybody | 2.5 s |
| lock: distance, angle | 3000 m, 20 degrees | `aim_error` | **12 m**, before 10 m |
| between two launches | 1.5 s | | |

All proposals of the sprint specification are in use unchanged. All values are in `assets/config/tuning.ron`; R applies a change.

**Works:** cannon, choosing a target, lock, guided missiles, enemies that fly and attack with a warning, health, victory, defeat, restart, pause, effects and sounds.
**Not included:** missiles of enemies (added afterwards, together with a warning and an answer to them), presets for Easy and Hard, friends that fly along, engine sound and music,
missions. **Assets:** nothing from others was added in this sprint. The ten sounds come from `tools/build_sounds.py`, enemies are the own F-16 in another colour, see
[credits](../assets/CREDITS.md).

### Defects found and corrected

| Defect | When | Correction |
|---|---|---|
| The next enemy could begin to aim in the very tick in which the attack of another one ended. The pause of 2.5 s was missing, `UNDER FIRE` turned into `ENEMY AIMING` at once | two or three enemies, when the attacker had to turn far and another one was waiting already: about 1 of 20 attacks against a circling player | nobody begins in the tick in which an attack ends (`enemy::think`) |
| The same after the attacker was shot down: the next warning came after 0.4 to 1.8 s | two or three enemies | whoever is gone has ended its attack as well |
| Whoever changed to another window while the game was loading found the aircraft flying alone and, in an encounter, under fire | leaving the window behind the title | the lost focus is remembered, and the flight begins with a pause. Scripted flights still go on in the background |

Every attack still had its full warning, so nobody was ever hit without one. The check for fair attacks skipped the first case because it looked for a pause longer than zero. An independent review of
the whole sprint found all three; it found no crash, no double damage, no wrong result and nothing left after a restart.

### Balancing

`cargo test look_at_whole_fights -- --ignored --nocapture` flies whole encounters with three simulated persons. They see everything 0.2 to 0.45 s late, only have keys, and their hand is unsteady by
2 to 7 degrees. The better two turn away from two of three attacks.

Six fights for each line, with the values of now. Time to the victory: shortest, median, longest; a fight is stopped after 300 s.

| Encounter | Person | F-14 | F-16 | Health left | Missiles used |
|---|---|---|---|---|---|
| A | beginner | won 6 of 6, 15 / 20 / 20 s | won 6 of 6, 16 / 18 / 21 s | 100 | 2.7 |
| A | average | won 6 of 6, 8 / 16 / 16 s | won 6 of 6, 8 / 17 / 17 s | 100 | 3.4 |
| A | practised | won 6 of 6, 8 / 14 / 16 s | won 6 of 6, 12 / 17 / 17 s | 100 | 3.5 |
| B | beginner | won 6 of 6, 113 / 187 / 264 s | won 3 of 6, 217 / 300 / 300 s | 97, 83 | 4 |
| B | average | won 6 of 6, 117 / 179 / 230 s | won 6 of 6, 80 / 143 / 247 s | 87, 89 | 4 |
| B | practised | won 6 of 6, 41 / 59 / 74 s | won 6 of 6, 40 / 62 / 74 s | 99, 96 | 4 |

Nobody lost. With `hit_radius` 8 and `aim_error` 10 the F-14 needed 237 s (beginner), 248 s (average) and 78 s (practised) for B.

- **A is easy** for the simulated persons, who always know where the enemy is. A real one has to find it again after each pass: Daniel needed longer, was not hit, and accepted it.
- **B was long and not dangerous.** Four missiles are enough for one enemy and a third of the next. The rest is left to the cannon, and only 3 % of its shots hit (average person).
- **`hit_radius` 10 instead of 8 m** gives the cannon more hits. 10 m is half the length of an F-14. The value was a calculated start from 04.1.
- **`aim_error` 12 instead of 10 m** makes up for it, because the larger radius counts for the player too. Whoever flies straight on takes 4.7 instead of 4.2 hits a minute from one enemy,
  and 6.5 instead of 5.8 from three. With `hit_radius` alone it would be 6.5 and 9.1.
- Tried and not taken: six missiles, faster shots (both a smaller gain than the radius, and they leave the specification), enemies that swing closer (no gain).
- **Prepared, not taken:** `enemy_health: 80.0`. Two missiles then bring an enemy down, and B takes 90, 65 and 42 s instead of 187, 179 and 59 s. The 100 come from the specification and were
  accepted by flying, so this is for Daniel to decide after flying B.

These are calculated persons. Whether B is fun is for a real one to say.

### How it was tested

- **By a program that plays with real key events** (X11, RTX 5070): it reads what the game prints and presses the keys. So the whole way from the key to the picture is real, but the player is not a person.
- **By simulated players without a window**: the whole game with its fixed ticks, the real weapons and enemies, over a flat sea.
- **By scripted flights** in a hidden window, with pictures that were looked at.
- **By Daniel**: 04.2 to 04.8 with the F-14 and the keyboard, always against motionless targets or one enemy. Nobody has flown the state of 04.9 yet.

### QA checklist of Sprint 04

| ID | Result | Evidence |
|---|---|---|
| B01 to B04 build, tests, conventions | PASS | the commands at the end of this section; Bevy stays 0.20.1, no new dependency |
| C01 to C03 health, sides, one result per hit | PASS | `combat::tests`, `sound::tests::every_outcome_is_heard_once`, random fights (below) |
| C04 to C06 cannon | PASS | `cannon::tests`, among them the same hits at 30, 60, 144 and 240 FPS; `tools/cannon.txt` |
| C07, C08 choosing and locking | PASS | `target::tests`; `tools/target_lock.txt`; K with three enemies by key events |
| C09 to C12 missiles | PASS | `missile::tests`; `tools/missiles.txt` |
| A01 to A04 flight and attacks of enemies | PASS | `enemy::tests`; `tools/enemy_flight.txt`, `tools/enemy_attack.txt` |
| A05 pauses and warnings | PASS after two corrections | see the defects; `nobody_begins_in_the_moment_another_one_ends`, `who_shoots_down_an_attacker_has_a_pause_as_well` |
| A06 difficulty "Normal" | A: PASS, accepted by Daniel. B: **NOT RUN** by a person | table above |
| A07 missiles of enemies | not there in 04.9, PASS since flares and chaff | see the next section |
| E01 encounter A: victory, defeat, pause, restart | PASS by key events; by a person flown, but never to its end | three victories (7 to 8 s, 92 to 100 health), once shot down after 66 s of flying on, once a crash after the victory, pause, Enter, five times R |
| E02 encounter B: several enemies, change of target, end, restart | PASS by key events. By a person: **NOT RUN** | won after 170 s with 68 health (F-14), shot down after 160 s of flying on (F-16), change of target with K, pause, Enter, five times R. The first version of the program kept changing its target and had shot down one of three after 200 s |
| E03, E04 one result, nothing after it | PASS | `encounter::tests`; crash after a victory by key events, it stays a victory |
| E05 restarts | PASS | five in a row by key events in A and in B; at least ten in each long flight. Always the same number of entities |
| E06 pause | PASS | by key events: position, target, health, shots and missiles the same after 1.5 s |
| P01 to P03 instruments and effects | PASS | `hud::tests`, `effects::tests`; pictures at 1280x720, 1600x900 and 1920x1080 |
| P04 sound | PASS | heard and accepted by Daniel (04.7, 04.8); at most four voices of a kind, `sound::tests` |
| P05 keyboard | PASS | key events; Daniel |
| P06 gamepad | **NOT RUN** with a device, there is none here | simulated events only, `input::tests::gamepad_follows_the_documented_layout`. A virtual pad was not used, because the desktop turns the buttons of a pad into clicks and keys |
| P07, P08 flight, camera, free flight | PASS | all tests of the Sprints 02 and 03; all nine scripts from before the combat (`tour`, `baseline_*`) and eight of Sprint 04 run through on Radeon 890M without an error in the log |
| S01, S02 long fights | PASS | see below |
| S03 frame rate | PASS on Radeon 890M and RTX 5070; Radeon 780M **NOT RUN**, not available | see below |
| S04 assets and licences | PASS | nothing from others added, `assets/CREDITS.md` complete |
| S05 documentation | PASS | this section and the README |
| S06 nothing beyond the sprint, nothing published | PASS | |
| S07 checks repeated after the last change | PASS | the commands at the end of this section |

**Random fights:** `the_rules_hold_whatever_the_player_does` presses everything at random at 8 to 240 FPS, with pauses and restarts, and checks after every frame: everything finite, health and missiles only go
down, limited shots and voices, no shots of enemies in the first six seconds, one result that never changes, no hit after the end, nobody destroyed twice, everything new after a restart. The long version
(`-- --ignored the_rules_hold_for_hours`) flew three hours with 622 flights: no rule broken. Six rules of the game were broken on purpose in a copy: it noticed five, the sixth (shots after a victory still hurt) has a test of its own.

**Long flights:** 11 minutes each of encounter B, always firing, with a pause and at least one restart a minute. F-14 at 1920x1080 on Radeon 890M and F-16 at 1600x900 on RTX 5070: at most 1769 entities and 16 shots, exactly
1749 and 1740 entities after each restart. No error, warning or NaN in the log. Memory 1055 to 1094 MB and 1257 to 1294 MB; it grew when the script saved a picture and stayed level in between.

**Frame rate:** encounter B with three enemies, cannon and missiles firing, release build, VSync off, 57 s, 2x MSAA, Fedora 45, hidden KWin window, Ryzen AI 9 HX 370, power profile `low-power`.

| GPU, size | Fight | Second fight | View from above |
|---|---|---|---|
| Radeon 890M, 1920x1080 | 118 FPS, 99 % of the frames below 11.7 ms | 94 FPS, 16.7 ms | 95 FPS, 47 ms |
| Radeon 890M, 1280x720 | 125 FPS, 20.9 ms | 125 FPS, 13.2 ms | 131 FPS, 21.1 ms |
| RTX 5070 Laptop, 1920x1080 | 128 FPS, 19.3 ms | 140 FPS, 12.4 ms | 144 FPS, 11.8 ms |

Another program loaded the computer during these runs, and single frames took up to 113 ms. The same flight was therefore repeated twice at 1920x1080 on the Radeon 890M: 116 FPS with a longest frame of 45 ms, and 113 FPS with a longest frame
of 20 ms. So the slow frames do not belong to the game. **The Radeon 780M is slower than the 890M and was not measured.** The mountains are the most expensive scene, see the README; the fight takes place over the sea.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 217 passed, 6 ignored (four print measurements, two are long searches); before 213 and 4 |
| `cargo test nobody_ever -- --ignored`, 8 hours of enemy flight low over mountains | PASS, none lost |
| `cargo build --release --locked` | PASS |
| The three corrections | each has a test that failed before and passes now |
| Flown by a person after the changes of 04.9 | **NOT RUN** |
| Physical gamepad, Radeon 780M, Windows | **NOT RUN**, not available |

Repeat by hand: start encounter A, press K, launch with L at `LOCKED`, win, press Enter; then fly straight on until you are shot down; press Enter; pause with Esc in the middle of a fight. The same with encounter B, and
shoot down the one that is attacking: at least 2.5 s have to pass until the next warning.

### Recommendation: CONDITIONAL

- Build and automation: **PASS**
- Keyboard: **PASS** by key events; by a person up to 04.8 against one enemy
- Gamepad: **NOT RUN**
- Presentation and sound: **PASS**
- Frame rate: **PASS** on the hardware at hand, Radeon 780M **NOT RUN**
- Known defects that block: none

It becomes READY when Daniel has flown encounter B, and A to its end, with the values of now. The gamepad, the Radeon 780M and Windows stay open and belong in the release record.

Remaining risks:

1. B may still be too long or too tame for a real player. `enemy_health: 80.0` is measured and ready as an answer. (Much shorter since [flares and chaff](#flares-and-chaff-and-missiles-of-enemies).)
2. An enemy is only a few pixels wide at more than about 600 m, and the small text of the instruments gets pale in front of sunlight on the water. Both can wait for the instruments of Sprint 08.
3. A long straight pull above 500 knots ends in a loop, also in a fight. No simulated person ever got into one by accident, but they turn all the time.
4. An enemy that flies into something disappears without an explosion. Not seen in eight simulated hours.

### Handoff to 04.10

- The version is still 0.0.3 in `Cargo.toml`. The release needs 0.0.4, a new `docs/release/README-player.md` (it still names Space for the loop, and no weapons) and a release record.
- `tools/package_linux.sh` has not been run since the game needs `alsa-lib-devel` to build.
- Later packages find the fight behind `combat::plugin` and `encounter::plugin`; the interfaces are named in the sections 04.1 to 04.8 and did not change.

## Flares and chaff, and missiles of enemies

Daniel asked for this after 04.9: flares and chaff as countermeasures "for me and the enemies". Without missiles of enemies the player would have had nothing to use them against, so enemies launch some now.
While it was being built, Daniel added three things: the missiles of the player should still hit, whoever releases flares at the last moment should still take damage if the explosion is
near enough, and the whole should stay arcade, only half realistic.

### Try it by hand

`cargo run --release -- --encounter a`. The enemy comes from the front. At `MISSILE LOCK` it aims, at `MISSILE` its missile is on the way: press M or B (D-pad left). Then shoot back:
press K, wait for `LOCKED`, press L. Do it once from far away and once from close by.

### What was added

| File | Change |
|---|---|
| `src/decoy.rs` | New: `Dispenser` (what is left), `Decoy` (a burst in the air), `release` for the button, `enemies_release`, `drift`, 10 tests |
| `src/missile.rs` | Missiles of enemies (`enemies_launch`), a missile can be fooled and explodes at the burst, damage around that explosion |
| `src/enemy.rs` | A pilot chooses between cannon and missile (`Weapon`), with the same warning, pauses and limit of attackers as before; 2 new tests |
| `src/encounter.rs` | Enemies start further away, or there would be no time for a missile in the first approach. After the victory missiles let go of the player |
| `src/input.rs`, `src/hud.rs` | M, B, D-pad left; line `FLARES`, warnings `MISSILE LOCK` and `MISSILE`, help panel |
| `src/effects.rs`, `src/sound.rs`, `tools/build_sounds.py` | Six flares with smoke and 14 strips of chaff per burst, pink flame at missiles of enemies; two own sounds, `flares` and `incoming` |
| `src/capture.rs`, `tools/countermeasures.txt`, `tools/enemy.txt`, `tools/enemies.txt` | Script command `flares`, a scripted check (31 s), new start places |
| `src/config.rs`, `assets/config/tuning.ron` | 14 values, each with a limit and a test for refused values |

### Rules

- **One button releases both**, flares and chaff. There is no difference between heat and radar in this game, and so no second button.
- **One burst fools one missile**, if that is after its owner, nearer than 900 m, and the burst still burns (2 s). The missile then flies to the burst and never comes back.
- **It explodes there, and that hurts whoever is close:** full damage in the middle, none from 100 m on, evenly less in between. Only the owner of the burst can be hurt.
- **Enemies have one burst each.** They need 1.5 s to notice a missile and then wait until it is near enough.
- **An enemy aims visibly for 1.5 s before it launches**, and only launches if the missile needs at least 1.5 s to the player. Each carries two. As long as one is on its way nobody else attacks.
- A missile of an enemy is slower (480 m/s) and turns wider (45 degrees/s) than one of the player: a hard turn in time or the afterburner away from it helps as well.

What a missile of the player costs an enemy that flies on and has its flares, by the distance at the launch. The second missile always finds an enemy without flares.

| Launched from | 500 m | 700 m | 900 m | 1100 m | 1300 m | 1500 m | 1800 m | 2200 m and more |
|---|---|---|---|---|---|---|---|---|
| behind | 40 | 27 | 19 | 12 | 5 | 1 | 0 | 0 |
| the side | 40 | 40 | 34 | 29 | 19 | 7 | 0 | 0 |
| the front | 40 | 40 | 40 | 40 | 35 | 22 | 5 | 0 |

### Values

| Value (`combat`) | Setting | Value (`enemy`) | Setting |
|---|---|---|---|
| `missiles` | **8**, before 4 | `launch_warning` | 1.5 s |
| `enemy_missiles` | 2 | `launch_time` | 1.5 s |
| `decoys`, `enemy_decoys` | 6, 1 | `launch_range` | 2800 m |
| `decoy_time` | 2 s | `launch_speed` | 480 m/s |
| `decoy_range` | 900 m | `launch_turn_rate` | 45 degrees/s |
| `decoy_cooldown` | 2 s | `launch_damage` | 30 |
| `missile_blast` | 100 m | `decoy_delay` | 1.5 s |

All are own estimates, chosen by measuring. **Eight missiles instead of four** make up for those that flares take away. The four came from the specification.

### What is like the real thing, and what is not

| In reality | In the game |
|---|---|
| Flares burn hotter than the engine for [less than 10 seconds](https://www.globalsecurity.org/military/systems/aircraft/systems/flares.htm) and draw a heat-seeking missile away. The aircraft [turns away hard and takes back its engine](https://en.wikipedia.org/wiki/Flare_(countermeasure)) | they burn 2 s, turning away helps, the heat of the engine does not count |
| Chaff is a cloud of thin strips that shows up on radar. It [slows down at once](https://en.wikipedia.org/wiki/Chaff_(countermeasure)), so modern radars can tell it from an aircraft | released together with the flares, only for the eye |
| Flares are often released [before a missile is launched](https://en.wikipedia.org/wiki/Flare_(countermeasure)) | too early is useless, because the moment is the game |
| The dispenser ALE-39 holds [up to 60 cartridges](https://man.fas.org/dod-101/sys/ac/equip/an-ale-39.htm) | six bursts, so that each one counts |
| A missile need not touch: a [proximity fuze](https://en.wikipedia.org/wiki/AIM-9_Sidewinder) sets it off, and early Sidewinders killed within [about 9 m](https://www.designation-systems.net/dusrm/m-9.html) | the same idea, but 100 m with less and less damage, because everything here is larger and faster to read |
| In the Gulf War of 1991 [30 of 44 Sparrows hit](https://en.wikipedia.org/wiki/AIM-7_Sparrow), that is 68 % | in encounter B 65 % hit fully, 24 % are fooled but still hurt a little or more, 10 % miss |

These are public descriptions, used for the feeling only. Nothing here is a model of a real weapon or sensor.

### Balancing

Whole encounters flown by the three simulated persons of 04.9, now 24 fights for each line. They launch from up to 3000, 1500 and 900 m and think of their flares in 60, 85 and 100 % of the cases.
The times are the medians of four groups of six fights.

| Encounter | Person | F-14 | F-16 | Health left | Hit by a missile per fight |
|---|---|---|---|---|---|
| A | beginner | 20 s | 20 to 21 s | 90 | 0.3 |
| A | average | 19 to 22 s | 20 to 22 s | 96 | 0.2 |
| A | practised | 19 to 22 s | 20 to 22 s | 100 | 0 |
| B | beginner | 107 to 142 s | 99 to 141 s | 72, 76 | 0.9, 0.8 |
| B | average | 61 to 86 s | 49 to 82 s | 88, 89 | 0.3, 0.2 |
| B | practised | 43 to 50 s | 37 to 40 s | 96 | 0 |

All 288 fights were won.

- **B is no longer long.** With the values of 04.9, measured in the same way, the beginner with the F-14 needed 230 to 300 s and won only 17 of 24 within five minutes. So `enemy_health: 80.0`, prepared in 04.9, is not needed for the length any more.
- **It is a little more dangerous:** a beginner ends B with 72 instead of 91 health.
- With six missiles instead of eight the same beginner needed 239 to 271 s, because those launched from far away are lured off and the rest is left to the cannon.
- First tried: enemies need 1.2 s to notice a missile, and release flares at once. Then flares were burnt out before a missile from far away arrived.
- An enemy with missiles comes with 285 m/s instead of the afterburner as long as the player flies towards it. Otherwise the two are too close for a fair missile before it may attack at all.

### Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --release --locked` | PASS |
| `cargo test --locked` | PASS, 233 passed, 7 ignored (five print measurements, two are long searches); before 217 and 6 |
| Three hours of random fights, now also with flares and missiles of enemies; eight hours of enemy flight over mountains | PASS, no rule broken, no enemy lost |
| Fair attacks | PASS: every missile was announced for 1.5 s, needed at least 1.35 s to hit, none in the first six seconds, never two attacks at once (`every_missile_is_announced_and_leaves_time_for_an_answer`) |
| Button, supply, pause, crash, restart, 8 to 240 FPS | PASS, `decoy::tests`. Found and corrected: pressed together with the restart, a burst left in the new flight |
| `tools/countermeasures.txt`, hidden window, F-14 at 1280x720 on Radeon 890M, F-16 at 1920x1080 on RTX 5070 | PASS, log read and pictures viewed: player saved with 100 health, enemy from far away unhurt, from close by 70 health left |
| `tools/enemy_attack.txt` (new times), `missiles`, `encounter`, `combat_feedback`, `enemy_flight`, `target_lock`, `cannon`, `combat_damage`, `baseline_states` | PASS, no error in the log. One run stopped because four games at once and another program had filled the 8 GB of the RTX 5070; repeated alone without an error |
| Real key events (X11, RTX 5070), flares with M about a second after `MISSILE` | PASS: A won twice after 15 s with 100 health, B after 136 s with 92 health; pause, Enter and R as before |
| Frame rate in encounter B at 1920x1080 with flares every 2.5 s, VSync off | 90 to 103 FPS on Radeon 890M, 119 to 132 FPS on RTX 5070, while other programs loaded the computer. Not comparable with the table of 04.9 |
| Sound of flares and of a missile on its way | played without an error in the flight of Daniel, no separate word on it |
| Flown by a person, A | PASS: by Daniel on 2026-12-24 with the F-16, keyboard, RTX 5070, accepted ("danke passt"). From the log: the first victory by a person. Three missiles launched, three full hits (100, 60, 20, destroyed). One missile of the enemy hit (70 health left), before any flares were released. The enemy released none |
| Flown by a person, B | **NOT RUN** |
| Physical gamepad (D-pad left), Radeon 780M, Windows | **NOT RUN**, not available |

### Open points

- Encounter B has to be flown by a person.
- In the only flight so far no flares were released before the hit, only after the victory. Whether the time was too short or the button not found in time is not known. If it is the time: `launch_warning` higher or `launch_speed` lower.
- Flares of an enemy were not released in that flight either.
- With two enemies left and no missiles, only the cannon remains, as before.
- For 04.10: `docs/release/README-player.md` has to name flares and chaff as well.

## 04.10 Mini-release v0.0.4

Start: `main` at `73adb9b`, working tree clean. No code, value or asset was changed; only the version number, the README of the archive and the documents of the release.

- Build, archive, hashes, all checks and open points: [release record](release/0.0.4.md). Draft for the devlog: [0.0.4-devlog.md](release/0.0.4-devlog.md).
- `docs/release/README-player.md` now names the weapons, flares and chaff, the encounters and the loop without a button. The open points of 04.1 to 04.9 about it are settled.
- `tools/package_linux.sh` ran for the first time since the game has sound, without a change.

**Status: released internally.** Everything that can be checked here without a person is PASS, and Daniel accepted rc.1 on 2026-12-24. There was no separate word on encounter B, so how it plays for a person
stays an open point for the balancing in Sprint 11.
