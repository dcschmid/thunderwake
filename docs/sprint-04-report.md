# Sprint 04 report: Air Combat, Weapons & Enemy AI

Status: **04.1 done** (teams, health, damage), not yet accepted by Daniel.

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

1. `hit_radius` is a calculated starting value. 04.2 has to try it with real shots.
2. Several systems expect exactly one `FlightState` (`Single` in flight, camera, effects, HUD, scripts). Enemies that fly with the same model
   need a marker for the player there. This belongs to 04.5.
3. An enemy disappears without an effect. The explosion belongs to 04.7; `Hit` carries what it needs.
4. `v0.0.3` cannot read the new `tuning.ron` and the new version cannot read the old one. Each keeps its built-in values and names the
   reason on the screen (read from the code, not run). This only matters when files of two versions are mixed.
5. On the RTX 5070 the edges of the target look slightly yellow in front of the distant land. This resembles the faint yellow line
   already noted in the [Sprint 03 report](sprint-03-report.md). Not examined.
