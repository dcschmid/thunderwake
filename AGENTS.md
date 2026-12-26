# Working on THUNDERWAKE

Notes for coding agents and new contributors. What the game is and how to play it is in the [README](README.md).
`CLAUDE.md` only points here, so there is one file to keep up to date.

THUNDERWAKE is a 2.5D arcade flight game in Rust with Bevy 0.20.1. It is one program, not an engine. It grows in sprints that are
split into small packages (04.1, 04.2, ...). Results, values and open points of each sprint are in `docs/sprint-XX-report.md`.

## How we work

- **One package at a time.** Build only the package that was handed over, then stop. Do not start the next one and do not pull later
  features forward. If something later is needed, name it in the report.
- **The current instruction wins**, then the text of the package, then older documents and example values.
- **Commit, tag, push and publish only when asked.** The repository is public: no private paths, names of machines or personal data.
- **Never reset, stash or overwrite changes you did not make.** Look at `git status` first.
- **Report honestly.** Every check is PASS, FAIL or NOT RUN. A test without window and GPU says nothing about frame rates, and a simulated
  gamepad is not a gamepad. Never invent measurements, screenshots or playtests.
- **No new dependency, engine, framework or large refactoring** without asking. No reformatting of files you do not work on.
- In-game text, code, comments and documents are in English. Use short, plain sentences.

## Commands

```sh
cargo run --release                                             # play
cargo run --release -- --script tools/target_practice.txt       # play with something to shoot at
cargo run --release -- --encounter a                            # fight against one enemy, with victory and defeat; b is three
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked                                             # whole game without window and GPU, about a minute
cargo test look_at_whole_fights -- --ignored --nocapture        # how whole encounters end, after changing values of the fight
cargo test look_at_the_view -- --ignored --nocapture            # how often land or panels hide the aircraft, after changing camera or land
```

All three checks have to pass before a package is done. For everything visible, also run the game and look at the pictures:

```sh
cargo run --release -- --size 1280x720 --script tools/cannon.txt --out screenshots/cannon
```

Scripts replay timed commands, save pictures and print the state of the flight. The format is explained in `tools/tour.txt`. `screenshots/`
is not part of the repository.

## Where things are

| File | Task |
|---|---|
| `src/main.rs` | plugins, order of the systems in a frame, game states, pause and restart |
| `src/flight.rs` | `FlightState`, the one truth about the flight, and the crash |
| `src/input.rs` | keyboard and gamepad to `Controls` (held) and `Actions` (pressed) |
| `src/profile.rs` | what each aircraft is and carries, its slots, and the values of every weapon; checks them when the file is read |
| `src/combat.rs` | teams, damage, destruction, reset; order of the fight within a tick |
| `src/damage.rs` | `DamageState`: how intact each part of an aircraft is, what it still does, and which part a hit strikes |
| `src/handling.rs` | `Handling`: what damage leaves of the flight values; `Status` of a whole aircraft, and leaking fuel |
| `src/cannon.rs` | rate of fire, shots, hits |
| `src/target.rs` | choosing a target, the lock of the selected missile and what is in its way; `Targeting::locked` for guided weapons |
| `src/enemy.rs` | enemies: the pilot, its phases, its attacks and its `Stick`, their start places and colour |
| `src/encounter.rs` | the test encounter: its two profiles, its stages, and who has won |
| `src/ending.rs` | the ways out that are no crash: the seat (`eject`), and a damaged aircraft back above the runway (`recover`) |
| `src/missile.rs` | missiles left on an aircraft (`Rack`) slot by slot, the selected kind, launch, flight, hits, for both sides |
| `src/stores.rs` | missiles and pylons that are seen on an aircraft, and the shape of each kind |
| `src/wear.rs` | what damage looks like: soot, smoke, fire, sparks, pieces, and the limits for all of them |
| `src/decoy.rs` | flares and chaff left on an aircraft (`Dispenser`), a burst in the air (`Decoy`), for both sides |
| `src/alert.rs` | what the aircraft tells its pilot about damage: the list of its systems, the warnings by urgency (`Alert`), radio cues (`RadioCue`) |
| `src/camera.rs`, `src/hud.rs`, `src/effects.rs` | what is seen; they only read the simulation |
| `src/sound.rs`, `tools/build_sounds.py` | what is heard: outcomes become a `Cue`, a cue becomes a `Voice`; and where the files come from |
| `src/aircraft.rs` | the F-14 and F-16 models and their moving parts |
| `src/terrain.rs`, `src/environment.rs`, `src/landmarks.rs`, `src/scenery.rs` | the world; its map, ways, limits and look are in `docs/environment/art-direction.md`. `scenery.rs` holds harbour, sea arch and listening station, `landmarks.rs` the rest that is built |
| `src/clouds.rs`, `assets/shaders/wind.wesl` | clouds, their shadows, the thin veil above them, and the wind that moves them |
| `src/config.rs`, `assets/config/tuning.ron` | all tuning values, with limits |
| `src/capture.rs`, `tools/*.txt` | command line and scripted flights |
| `src/tests.rs` | `Session`: the whole game driven by key presses; `combat::tests::Fight` adds targets |

## Rules of the code

- **Simulation runs in `FixedUpdate`, 120 ticks per second.** Timers and hits count ticks, never frames. A frame may hold no tick or many.
  Anything pressed once is therefore handled in `Update`.
- **`FlightState` is the truth.** `position`, `forward()` and `velocity()` decide. The `Transform` of the player is blended for the picture, and the
  drawn lean and pitch are only for the eye. Neither they nor the camera may decide what is hit.
- **Enemies fly like the player.** They have a `FlightState` too and only move their `Stick`; `FlightState::step` does the rest. A system for the
  aircraft of the player therefore asks for `With<Player>`. A `Single` without it finds several aircraft and silently stops running.
- **No attack without a warning.** An enemy goes through `Attack::Aim` before `Attack::Fire`, and `think` decides who may begin. New enemy
  weapons use the same way, so that the limit of attackers and the pauses count for them too. A missile on its way to the player counts as an attack
  until it is over, and is only launched if the player has `launch_time` left for an answer.
- **A missile is dangerous as long as it `chases`.** Warnings, sounds and pilots ask `Missile::chases(entity)`. A burst of flares takes that away from one
  missile for good, and `missile::fly` alone decides what the explosion beside the burst still costs.
- **One way to do damage:** write a `DamageRequest`. `Hit` is the answer. Effects, sound and instruments read `Hit` and never change health.
- **The `DamageState` is the truth about damage**, the same for the player and for enemies. Health is what is left of its hull and is stored nowhere else. A hit costs the hull the
  damage of the weapon, and the part on that side `part_damage` times as much, for the player `player_part_damage` times. Only the hull ends an aircraft. A part in a new condition is one `ConditionChanged`, but never for an
  aircraft that is lost: that is `Hit::destroyed` or `Crashed`. Ask for parts with `parts()`, because the F-16 has one engine and the F-14 two.
- **Damage never changes a flight value.** `Handling::of` works out shares from the `DamageState` in every tick, `FlightTuning::with` hands them to `FlightState::step`, and nobody stores them.
  An aircraft as new has exactly 1 everywhere, so its flight stays the approved one. The shares change what the aircraft moves towards, never position, speed or angles themselves, or it jumps.
  Weapons and lock ask `DamageState::output`. Whatever is blocked costs nothing, and the instruments say why.
- **One outcome, one effect, one sound.** The last `Hit` of an enemy is its explosion; the end of the player is always `Crashed`, never a `Hit`. Ask for
  `hit.target`, not for the team, to know whether it was the player.
- **Every sound ends by itself.** A `Voice` counts its own time and there are at most four of a kind, because without a sound device Bevy plays and
  removes nothing. Keep the length in `Cue::sound` and in the file the same. A device that goes away during the game must not flood the log: `sound::log`.
- **A flight ends once.** `GameState` alone says how: `Crashed` (always through `flight::crash`), `Ejected` or `Recovered` (both in `ending.rs`). Ask `GameState::over`, not for one of them. Whoever ends a flight
  first looks whether `NextState` is `Unchanged`, so the first one counts. After it nothing counts any more, not even in the rest of the frame, and only a restart leads out. A wreck falls on, but after the other two the picture
  stands still: no pilot, no fall, no landing.
- **The lane above the runway is one constant,** `landmarks::LANE`, for the rule and for the gates that are seen. It is open from `Status::Severe` on. Nothing moves the aircraft there. The carrier is no way back, and
  `carrier_capable` stays a mere value of the profile until a mission asks for it.
- **No endless enemy.** Without any engine a pilot gives up after `gives_up` seconds: `Phase::Down`, no attack, stick forward, until the ground ends it as it always does. Its explosion is `Fallen`, never a `Hit`.
- **An encounter has one result.** Only `encounter::judge` changes the stage, last in the tick and never back. A defeat counts more than a victory in the same tick.
  Who leaves before it is decided has `Aborted` it, which is neither. After any of them no hit counts any more. A flight without `--encounter` has no `Encounter` resource, so ask for `Option<Res<Encounter>>`.
- **A pause stops virtual time**, and the fight with it. Use `Time`, not `Time<Real>`.
- **A restart leaves nothing behind.** Whatever a feature creates is removed in `combat::reset` or `effects::reset`. A test counts the entities.
- **Weapons come from profiles.** What an aircraft carries is in the section `profiles` of `tuning.ron`. Everything that is fired knows its
  weapon by a `GunId` or `MissileId`, and no code of the fight asks which aircraft it came from. All values are made up; only names of weapon families are real.
- **A lock belongs to a kind of missile.** Range, angle and time are values of its profile. Whoever changes the selected kind calls `Targeting::begin_again`.
- **An enemy has the same missile as the player**, only weaker: `launch_speed`, `launch_turn_rate` and `launch_damage` are shares of its profile, never values of their own.
- **The `Rack` is the truth about missiles, what hangs there only follows.** Only `Rack::launch` takes one away. `stores::hang` compares both in every frame, so never add or remove
  a `Store` anywhere else. Slots are places on our models in `tuning.ron`, not on the swinging wings of the F-14. A test with the real models checks that nothing floats or touches.
- **What damage looks like only follows from the `DamageState`.** `wear::show` and `wear::smoke` compare in every frame, only pieces answer to a `ConditionChanged`. Soot belongs to the model from the
  beginning and is only shown or hidden. `wear::Budget` limits plumes, puffs and pieces for each aircraft and for all, also in the worst case, and `COVER` how much one plume may hide. All aircraft share
  the materials, so never change one for a single aircraft. `damage_effects` changes the picture and never the fight.
- **Warnings only say what is true.** `alert::update` works them out in every frame from the `DamageState`, the `Status` and the flight, `hud::show_lines` draws them. A new one is an `Alert` in the order of urgency, never a text
  written anywhere else. What stays is in the list, what is new is a warning for a moment, and at most two are shown at once. Names of parts come from `alert::name`, so an only engine has no number. Words must say it without the
  colour, and red letters are not readable in front of the sky: use `look`.
- **Radio cues have no voice yet.** Each is one `RadioCue` message with a fixed `id`. Voices of a later sprint answer to it; until then it can only be read.
- **New tuning values** need a field in `config.rs` (of weapons in `profile.rs`), a limit, a commented line in `tuning.ron` and a case in the test for refused values. Both
  aircraft share the values in the section `combat`; flight values and profiles exist once per aircraft.
- **New controls** use only free inputs, for keyboard and gamepad. Add them to the help panel, the README and the tests. Y and C always
  switch the camera, RB and Shift are the afterburner, X and R restart.

## The world

[docs/environment/art-direction.md](docs/environment/art-direction.md) says where everything is and how it should look. Keep the ways, the start and the lane above the runway free of anything solid. After changes of the land
run `tools/draw_map.sh`. `tools/environment.txt` is the test flight of Sprint 05. Do not change it, or its numbers cannot be compared.

Light is one preset, the section `light` of `tuning.ron`, and only `environment::light` applies it, also after a restart. The sun is `SUN_DIRECTION` and stands still, because the shadows of the mountains are
calculated from it. The air is 60 km high and `air` at most 1.5, or the tables of Bevy's atmosphere run out of numbers and a line shows at the horizon. Every new shader for something in the world ends with
`main_pass_post_lighting_processing` or reads `fog` as `puff.wesl` does, or it stands out of the haze. The haze must leave targets within 6 km alone, a test checks it.

**Clouds follow from the clock.** They are one field that the wind carries along and that repeats, so nothing is spawned or removed in flight, a pause holds them and a restart does not touch them. Their
shadows are the same field seen from the sun, in one texture. Wind and field are in `clouds.rs` and in `wind.wesl`, a test compares them. Everything that moves in a shader has to fit into one hour a whole
number of times, because then `globals.time` begins again. Clouds never hide an aircraft (`focus` in `puff.wesl`) and rise over the mountains (`Relief`). Their light is one S-curve more than that of smoke
(`shade.w`), so changes for clouds must not change the smoke of a fight. Nothing in the world is a sign of damage: no dark smoke, no plume that rises.

**The land never hides the player.** Both views rise over a ridge behind the aircraft (`line_of_sight_elevation`). The overview has parallel rays, so going back along them changes nothing in the picture:
`overview_retreat` does that until no land is in its front plane, or mountains are cut open. A switched camera shows its finished view at once. Instruments stand on `hud::PLATE`; a test checks their contrast in front of clouds and snow.

`terrain::shape` is the truth about the land. It is sampled every 12 m for the map and every 24 m for the land around it. **What is seen is what is hit:** `Terrain::height` uses the same triangles as
`chunk_mesh`, so change both together. Nothing is drawn differently at the edge of the map, and chunks nobody can come close to have no fine levels (`REACH`).

`landmarks::solids` is the one list of what is solid besides the land and the carrier. A new box belongs there, is a little smaller than what is seen, stays out of the ways and is lower than 54 m, because enemies
only know the land and come down to 60 m (`enemy::BUILDINGS`). Everything else is decoration: no `Obstacle`, no system, placed by code with a fixed seed, and created once in `setup`, so a restart does not touch it.

## Decisions to keep

These look different from older plans on purpose:

- S and stick back climb, W and stick forward dive, as in an aircraft.
- The normal view is close behind the aircraft. The view from above is only an overview.
- Rolls and loops stay. A loop has no button: pulling back all the way, straight, fast enough and with an engine that works, goes over into one (`FlightState::step_by_hand`). Space and LB only
  roll. Enemies use `step` and never loop.
- Speeds, turning, altitude, lean and camera distance were approved by playing. Do not change them along the way.
- The F-14 and the F-16 fly differently, and both wear realistic military greys.

## Assets

The two flying jets are our own models, built by `tools/build_f14.py` and `tools/build_f16.py`; `tools/check_aircraft.py` checks them against
`docs/aircraft/asset-contract.md`. `tools/build_parked.py` makes the parked ones from them. Everything from others is listed with author and licence in `assets/CREDITS.md`. Add an entry before
using anything new, and only with a licence that allows commercial use.
