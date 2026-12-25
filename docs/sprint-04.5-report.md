# Sprint 04.5 report: Advanced Damage Model & Authentic Aircraft Armament

Inserted between Sprint 04 (`v0.0.4`) and Sprint 05 at Daniel's request. Not to be confused with package 04.5 of Sprint 04, the enemies that fly. The packages of
this sprint are 04.5.1 to 04.5.9, their versions 0.0.5-dev.45.1 to 0.0.5-dev.45.9. The sprint was released as `v0.0.4.5`. Sprint 05 stays `v0.0.5`.

Status: **04.5.1 to 04.5.9 built and checked, released internally as [`v0.0.4.5`](release/0.0.4.5.md) on 2026-12-25 at Daniel's request.** It has aircraft and weapon profiles, slots and loadout, roles of the missiles with lock and flares, parts that can be damaged, what damage does to
flight, weapons and lock, what damage looks like, warnings with a list of the systems, a way back above the runway, a seat, and one end for each flight. All nine are committed at Daniel's request. Daniel approved
04.5.2, 04.5.3 and 04.5.4 on 2026-12-25 and flew the F-14 of 04.5.9 in free flight on the same day: everything still fits. **No flight of a person in a fight, with damage or with the F-16 is on record**, so these stay open points. The whole matrix, the risks and the final acceptance are in the [last section](#0459-balancing-performance-and-final-check-of-the-sprint).

## Kickoff: what is there

Checked on 2026-12-24 at `main`, `a99138e`, working tree clean, before any change.

| Precondition | Result | Evidence |
|---|---|---|
| F-14 and F-16 are in the game and can be flown separately | met | `--aircraft f14` and `f16`, own models, moving parts and flight values since 03.5; accepted with `v0.0.3` |
| Flight approved by Daniel | met | 2026-12-23, with `v0.0.2`, see its [release record](release/0.0.2.md) |
| Combat baseline | met | `v0.0.4`, accepted 2026-12-24: cannon, lock, missiles, flares and chaff, enemies, encounters, crash and restart |
| Tests of the baseline | met | 233 passed, 7 ignored, run before the first change |
| Known variants of the two aircraft | **none on record** | see [variants](#variants) |
| Versions and tags | free | tags `v0.0.2`, `v0.0.3`, `v0.0.4`; no `v0.0.5*` |

### Where the next packages connect

| Subject | Place today | Gap |
|---|---|---|
| Aircraft | `src/aircraft.rs`: `Aircraft`, models, node names, moving parts | nodes for nozzles, wing tips and lamps, **none for weapons**; the models have no pylons (04.5.2) |
| Flight | `src/flight.rs`: `FlightState`, `step` for everybody; values in `Tuning::flight` and `enemy_flight` | nothing scales the values yet (04.5.5) |
| Fight | `src/combat.rs`: `combatant`, `DamageRequest`, `Hit`, `Health` | one health value, no zones; a hit is a sphere around the centre and does not say where (04.5.4) |
| Weapons | `src/cannon.rs`, `src/missile.rs` (`Rack`), `src/target.rs` (lock), `src/decoy.rs` | one kind of missile per aircraft, no button to choose another (04.5.2), all kinds alike (04.5.3) |
| Enemies | `src/enemy.rs`: `AIRCRAFT` is the F-16 for all of them; `launch_speed`, `launch_turn_rate` and `launch_damage` replace the values of their missile | with different missiles these should become factors (04.5.3) |
| Instruments, warnings | `src/hud.rs` | shows a number of missiles, not their name (04.5.3, 04.5.7) |
| Effects, sound | `src/effects.rs`, `src/sound.rs` | one shape and one sound for all missiles; no smoke or fire on a damaged aircraft (04.5.6) |
| Crash, restart | `flight::crash`, `combat::reset`, `effects::reset`, `main::game_flow` | one end, no ejection (04.5.8) |
| Radio | nothing | texts only from 04.5.7 on |
| Tests | `Session` in `src/tests.rs`, `Fight` in `src/combat.rs`, `Air` in `src/enemy.rs`, scripts in `tools` | - |

## 04.5.1 Aircraft-specific weapon profiles

A flight looks and plays as in `v0.0.4`. What changed is where the game knows from what an aircraft is and carries.

### What was added

| File | Change |
|---|---|
| `src/profile.rs` | New: guns, missiles and aircraft as profiles, their check when the file is read, 5 tests |
| `assets/config/tuning.ron` | New section `profiles`. The values of the cannon and of the missile **moved** there from the section `combat`, so there is only one place for them |
| `src/config.rs` | Reads and checks the section; `Tuning::profile` and `Tuning::gun` for an aircraft |
| `src/combat.rs` | `combatant` gets the profile and equips everybody from it: player, enemies, test targets |
| `src/cannon.rs`, `src/missile.rs` | Every cannon, rack, shot and missile knows its weapon and asks its profile |
| `src/enemy.rs` | Pilots aim with the speed of the gun of their aircraft |
| `src/aircraft.rs` | One line in the log at the start: aircraft, variant, engines, carrier, weapons |
| `src/capture.rs` | The line for a launch names the weapon |

No new dependency, no new control, no new asset.

### The profiles

| Aircraft | Variant | Engines | Carrier | May carry | Starts with |
|---|---|---|---|---|---|
| `f14` F-14 Tomcat | F-14A, provisional | 2 | yes | `m61a1`, `aim9`, `aim7`, `aim54` | `m61a1`, 8 x `aim9` |
| `f16` F-16 Fighting Falcon | F-16C, provisional | 1 | no | `m61a1`, `aim9`, `aim120` | `m61a1`, 8 x `aim9`; as an enemy 2 (`enemy_missiles`) |

| Weapon | Name | Class of the game | Values |
|---|---|---|---|
| `m61a1` | M61A1 Vulcan | gun | those of the cannon in `v0.0.4` |
| `aim9` | AIM-9 Sidewinder | Short | those of the missile in `v0.0.4` |
| `aim7`, `aim120` | AIM-7 Sparrow, AIM-120 AMRAAM | Medium | the same for now, 04.5.3 tells them apart |
| `aim54` | AIM-54 Phoenix | Long | the same for now |

- **Taken over without a change:** 7 shots per second, 8 damage, 900 m/s, 1.4 s; missile 40 damage, 1.5 s between launches, 700 m/s, 350 m/s², 120 degrees per second, 12 m reach, 8 s; 8 missiles, 2 for enemies.
  They are the made-up values of Sprint 04. No value comes from a source about a real weapon.
- **Why both start with the AIM-9:** the missile of the game is locked within 3 km and gone after 8 s. That is the short class. An aircraft has one kind of missile at a time until 04.5.2 brings slots and a
  way to choose. So AIM-7, AIM-54 and AIM-120 are known and checked, but **not flown yet**.
- **Shared rules stay in `combat`:** health, lock, flares, what a missile does without a target. The section `enemy` still replaces speed, turn rate and damage of a missile of an enemy. That is
  the difficulty that Daniel accepted, not another weapon.
- **Carrier:** only a fact in the profile. Nothing in the game asks for it yet.

### What is refused

The whole file is refused and the values in use stay, with the reason on the screen and in the log, as for every other value:

- an id twice, an empty or odd id, an empty name or variant
- an unknown weapon, a weapon the aircraft may not carry, a missile in place of the gun and the other way round
- a class or a shape (`visual`) that does not exist or does not fit
- a number outside of its limits, NaN and infinity
- engines that do not match the nozzles of the model, an aircraft without a profile, a profile for an aircraft the game does not have
- a field that is missing or unknown

There is no replacement weapon. A `tuning.ron` of `v0.0.4` is refused as well, because its values were at another place.

### Variants

Nothing in the repository ties a model to a variant. The outline of the F-14 was measured in a NASA drawing, that of the F-16 in a three-view of the **F-16A**
([references](aircraft/references.md)). F-14A and F-16C are the proposal of the sprint design and only a text in the file. **Daniel decides**; a change is one word in `tuning.ron`.

Which families belong to which aircraft comes from the reference notes of the sprint package (US Navy history pages for the F-14A, US Air Force fact sheet for the F-16). Those pages were not
opened again for this package. That the F-14 has no AIM-120 and the F-16 no AIM-54 is a rule of this game and not a complete history.

### Interfaces for 04.5.2

| Name | Use |
|---|---|
| `tuning.profile(Aircraft)` | profile of an aircraft the game has; `profiles.aircraft("id")` for any |
| `AircraftProfile::loadout` | `gun`, `missile`, `missiles`. Slots take its place |
| `AircraftFile::weapons` | list of what it may carry, asked only when the file is read. A choice in the game needs it in `AircraftProfile` |
| `Rack::new(MissileId, count)`, `Missile::weapon()` | which missile, for its shape and its name |
| `Role`, `Visual` | class for slots; a second shape needs a new `Visual` and a mesh in `effects` |
| `AircraftProfile::engine_count` | number of engines for the damage in 04.5.4 |

### QA report of 04.5.1

| | |
|---|---|
| Version | 0.0.5-dev.45.1, tag `v0.0.5-dev.45.1`; object IDs of the source in the [release record](release/0.0.5-dev.45.1.md) |
| Date | 2026-12-24 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.4`, `a99138e` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| P01 | F-14 and F-16 load their own profile | test `both_aircraft_have_a_profile_of_their_own`; log line `flying ...` of the real game with both | PASS |
| P02 | A bad profile gives a clear error, no crash, no broken state | test `unusable_profiles_are_refused_by_name`; real game: started with a forbidden weapon, repaired and broken again during the run | PASS |
| P03 | A third aircraft, only in the tests, fights without a new branch in the code of the fight | tests `the_player_can_fight_with_a_third_aircraft`, `an_enemy_can_fight_with_a_third_aircraft` | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 245 tests, run in four parts at the same time | PASS, 238 passed, 7 ignored (five print measurements, two are long searches) |
| The five tests that print whole fights, attacks, missiles and flight values, with the source of `v0.0.4` and with this one | PASS, 162 lines, all identical |
| Scripts in the real game against `v0.0.4`: missiles, cannon, flares, enemy attacks, encounter A | PASS, the same number of launches, hits, flares and aircraft shot down. Positions and order differ by some frames, because these scripts run by the clock |
| Training area in the real game: both jets with missiles, flares, enemy attacks and many restarts; cannon and encounter B with the F-16, encounter A with the F-14 | PASS by the logs, no error in them; ten of the pictures looked at |
| Entities after each of 24 restarts | PASS, 1661 with the F-14 and 1652 with the F-16, as in `v0.0.4` |
| Playtest by a person, keyboard and camera by hand | **NOT RUN** |
| Physical gamepad | **NOT RUN**, none here; simulated events in the tests only |
| Frame rate | **NOT RUN**. Nothing that is drawn has changed |
| Windows, Radeon 780M | **NOT RUN**, not available |

**One run crashed and was repeated.** With nine games at the same time, five of them on the RTX 5070 with its 8 GB, one ended with `Out of Memory` of the graphics card and then a
segmentation fault. That the game ends when the graphics memory is full is a known limitation of `v0.0.4`. The same script passed twice afterwards with four and six games at a time.

In the flare script the number of missiles that explode is 2 or 3. `v0.0.4` does the same: 3, 2 and 2 in three runs, always with the same hits.

### Open points

- Daniel: are F-14A and F-16C the right variants?
- Daniel: is it fine that both start with the AIM-9 only, until 04.5.2 brings the choice? *(No longer a question since 04.5.2.)*
- The names of the weapons are not legally cleared, like those of the aircraft. Required before the public alpha.

## 04.5.2 Hardpoints and loadout

Missiles hang on the aircraft, each launch takes one away, and the player chooses between the kinds that are left. Their values are still all alike. The first version kept the
eight missiles of 04.5.1; after a question of Daniel the loadouts follow loads that were really flown, and both aircraft have fewer.

### What was checked first

- The two GLB files have nodes for nozzles, wing tips and lamps, but **none for weapons, and no pylons**. They stay untouched. The slots are places in `tuning.ron`, and simple shapes
  are hung there as children of the loaded scene.
- The places were measured on **our** meshes and chosen for the looks. They are no plan of a real aircraft.
- Nothing on the F-14 is fixed to the swinging wing. Its missiles hang at a pylon below the fixed part in front of it, and between the engines.
- There was no way to choose a weapon, so one new input was needed. N and Back (Select) were free on keyboard and gamepad.

### What was added

| File | Change |
|---|---|
| `src/profile.rs`, `tuning.ron` | `slots` (id, classes it takes, place, way to the aircraft) and a `loadout` that says what hangs in which slot. Checked when the file is read |
| `src/missile.rs` | `Rack` holds the slots, not a number any more. `Rack::launch` empties the first slot with the selected kind, and nothing else ever does |
| `src/stores.rs` | New: shows missiles and pylons. Compares in every frame what the rack says with what hangs there, and changes the difference. The shapes of the four missiles, made in code, each below 250 triangles |
| `src/effects.rs` | A missile in flight has the shape of its kind and is seen leaving its slot. It still starts 2.5 m below the aircraft; the rest is only for the eye and gone after 0.4 s |
| `src/input.rs`, `src/hud.rs` | N or Back chooses the next kind that is left. The line of the missiles names it: `SPARROW 2  READY` |
| `src/capture.rs`, `tools/loadout.txt` | Command `next_weapon`, the selected missile in every state line, a scripted flight for this package |

No new dependency, no new file from others.

### The loadouts

| Slot | F-14 | Takes | | Slot | F-16 | Takes |
|---|---|---|---|---|---|---|
| `shoulder_l`, `shoulder_r` | AIM-9 | Short | | `tip_l`, `tip_r` | AIM-9 | Short, Medium |
| `pylon_l`, `pylon_r` | AIM-7 | all | | `outer_l`, `outer_r` | AIM-120 | Short, Medium |
| `rear` | AIM-7 | Medium | | `middle_l`, `middle_r` | AIM-120 | Short, Medium |
| `belly_l`, `belly_r` | AIM-54 | Medium, Long | | | | |

- **F-14: 2 AIM-9, 3 AIM-7, 2 AIM-54.** Named as the most common load of the Cold War. Each side has one large pylon with one rail for a Sidewinder outside, so two Sidewinders and a Phoenix at the
  same pylon, as in the first version, were not possible.
- **F-16: 2 AIM-9, 4 AIM-120.** Six is the most it carries. The AIM-9 at the wing tips are how it flew for more than its first 15 years; US aircraft mostly have the AIM-120 there now. The slots allow both.
- **Enemies** have the first two of the F-16, the AIM-9 at the wing tips. Their other pylons are empty. `enemy_missiles` may not be higher than what their aircraft starts with.
- **When the last one of a kind is gone**, the first kind that is left is selected by itself. A kind that is used up cannot be selected. The time between two launches counts for all kinds together.
- **N and L in the same frame:** the missile that was announced leaves, then the next kind is selected.

Where this comes from, read on 2026-12-25:

| Fact | Source | How sure |
|---|---|---|
| F-16: up to six AIM-9 or AIM-120 | [Air & Space Forces Magazine](https://www.airandspaceforces.com/weapons/f-16/) | good; the fact sheet of the US Air Force says six as well, but was only seen as a search result |
| F-16: which missile at the wing tips | [The War Zone](https://www.twz.com/40382/the-definitive-answer-on-why-f-16s-carry-aim-120-amraams-on-their-wingtip-rails), with an answer of the manufacturer | good |
| F-14: loads, one rail at each pylon | [F-14](https://en.wikipedia.org/wiki/Grumman_F-14_Tomcat) and [AIM-54](https://en.wikipedia.org/wiki/AIM-54_Phoenix) in Wikipedia | fair, partly without a reference there |
| F-14: Phoenix in front, Sparrow behind them | [forum of FineScale Modeler](https://forum.finescale.com/t/f-14a-gulf-of-sidra-shootdown-weapons-loadout/227746) about two aircraft in 1981 | weak |

Only the mix and the rough places are taken from there. The exact places fit our models, and all values of the weapons stay made up.

### What is refused

In addition to 04.5.1, always with the name of aircraft and slot: a missile of a class that the slot does not take, an unknown slot, a slot used twice, two slots with the same id, a slot without a
class, a weapon that fits into no slot, more than 16 slots, places outside of the aircraft, NaN and infinity, too many missiles for enemies. A slot without a missile is allowed and stays empty.
**A `tuning.ron` of 04.5.1 is refused**, because `loadout` looks different.

### Left out on purpose

- **Weight and drag of the missiles:** moved to 04.5.5. The flight values were approved by playing, and nothing in the flight can scale them yet. 04.5.5 builds that for damage, and missiles can use the same way.
- **Different values of the missiles** (reach, speed, damage, lock): 04.5.3.
- **A screen to choose the loadout:** not part of this sprint. It can be changed in `tuning.ron`.

### QA report of 04.5.2

| | |
|---|---|
| Version | 0.0.5-dev.45.2, tag `v0.0.5-dev.45.2`; object IDs of the source in the [release record](release/0.0.5-dev.45.2.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.1`, `e091ab0` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| L01 | Both loadouts and what is seen agree with the count | tests `both_aircraft_start_with_missiles_of_their_own_families`, `enemies_show_their_own_missiles_and_take_them_along`; real game with both jets, pictures and state lines | PASS |
| L02 | One launch uses exactly one missile, a refused one none | tests `the_selected_kind_leaves_from_the_first_slot_that_has_it`, `a_launch_takes_one_missile_from_its_slot_and_a_restart_brings_all_back`, `unusable_slots_are_refused_by_name`; real game: 7 launches with each jet, in two flights | PASS |
| L03 | Empty, switching, start and restart leave nothing twice and nothing old | tests `choosing_works_only_in_flight_and_a_restart_begins_with_the_first_kind`, `other_slots_in_the_file_replace_the_old_ones`; real game: 24 restarts with each jet, crashes, and a file with fewer weapons, a broken one and the good one again during the flight | PASS |
| L04 | Both cameras, moving wings, nothing floats or cuts into the aircraft | test `nothing_floats_and_nothing_touches_the_aircraft` with the real models in six positions of wings and surfaces, with these loadouts and two others each that the slots allow: at least 6 cm of room; pictures from behind, from above, rolling, turning, wings swept | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 256 tests, run in four parts at the same time | PASS, 249 passed, 7 ignored (five print measurements, two are long searches) |
| Flight, attacks and missiles of enemies as simulated by four tests that print them, with the source of 04.5.1 and with this one | PASS, 150 lines, all identical. In one of them enemies had 20 missiles; both sides ran it with 6, the most that is possible now |
| Whole encounters with a simulated player, 04.5.1 against this one | Encounter A identical. **Encounter B takes longer**, see below |
| Real game from the archive: loadout script and 24 restarts with both jets, missiles and enemy attacks with the F-14, encounter A with the F-16 | PASS by the logs, no error in them |
| Pictures looked at | 16 pictures of the final program, enlarged: both jets full, with swept wings, rolling, turning and after four launches, and an enemy. The help panel, the overview and the line of the missiles were looked at in a build of the same day with the first loadouts |
| Entities after each of 24 restarts | PASS, always 1675 with the F-14 and 1664 with the F-16: 14 and 12 more than before, one for each missile and one for what it hangs on |
| Encounter B with three enemies | PASS by the log: victory, defeat, pause and restarts by script. Not fought to the end by launching missiles |
| Playtest by a person, keyboard and camera by hand | **NOT RUN** |
| Physical gamepad | **NOT RUN**, none here; simulated events in the tests only |
| Frame rate | **NOT RUN**. Each aircraft has up to 14 small meshes more to draw |
| Windows, Radeon 780M | **NOT RUN**, not available |

**What fewer missiles do to encounter B.** Six simulated flights each, time until the middle one was over, with 04.5.1 and now. Nobody was shot down in any of them.

| Simulated player | F-14, 8 to 7 missiles | F-16, 8 to 6 missiles |
|---|---|---|
| beginner | 125 s to 151 s | 95 s to 173 s, **2 of 6 not finished after 300 s** |
| average | 68 s to 96 s | 60 s to 92 s |
| practised | 68 s to 68 s | 40 s to 48 s |

Three enemies need nine full hits of missiles, and flares take some away, so the cannon counts more now. No value was changed because of this: 04.5.3 gives the missiles values of their own.

### Open points

- Daniel: is encounter B still fun with six missiles in the F-16?
- Daniel: do the missiles look right, and is N the right key?
- From the normal view behind the F-14 the two AIM-54 cannot be seen, only in a roll. The third AIM-7 can be seen below the tail.
- Still open from 04.5.1: the variants F-14A and F-16C, and the names of the weapons before the public alpha.

### For 04.5.3

| Name | Use |
|---|---|
| `MissileProfile` | every kind has its own values already, all still equal |
| `Rack::selected()` | the kind that leaves next, for a lock that depends on it |
| `launch_speed`, `launch_turn_rate`, `launch_damage` in `enemy` | still replace the values of the missile of an enemy |
| `MissileProfile::label()` | name for the instruments, the last word of `name` |

**Next:** 04.5.3, when Daniel hands it over.

## 04.5.3 Missile behavior, target lock and countermeasures

The four missiles are no longer the same thing with four names: each has a role. The lock belongs to the chosen missile, and the game says why there is none. All values are made up for
this game and tuned with simulated flights; nothing here describes a real sensor, missile or procedure.

### What was there and what was missing

| Subject | There since Sprint 04 | Missing |
|---|---|---|
| Lock | stages, time, grace, loss, terrain, one target after the other | the same for all missiles, and no reason when it did not work |
| Missiles | one path for both sides, lifetime, own target only, one `DamageRequest` | four kinds with the same values; values of enemies **replaced** those of their missile; the end of a miss could not be seen |
| Flares and chaff | burst with a time window, one missile per burst, cooldown, reset, for both sides | one number for both aircraft, in the section `combat` |

So nothing was built anew. No new system runs in a tick, and there is no new dependency, asset or control.

### What was changed

| File | Change |
|---|---|
| `tuning.ron`, `src/profile.rs` | Every missile has `lock_range`, `lock_angle`, `lock_time` and `smoke` of its own, every aircraft its number of `decoys`. All with limits; `lock_range` may not be above `target_range` |
| `src/target.rs` | The lock asks the profile of the chosen missile. `Aim` says what is in the way: too far aside, too far away or behind a mountain. Another kind begins without a lock, in the very same frame |
| `src/missile.rs` | Enemies get shares of the profile. A missile that has lost its target or whose time is up explodes where it is, without damage; before, it just vanished |
| `src/enemy.rs`, `src/config.rs` | `launch_speed`, `launch_turn_rate` and `launch_damage` are shares from 0 to 1. `launch_range` is gone: an enemy is bound to the `lock_range` of its missile, like the player |
| `src/hud.rs` | The line of the missiles says what is missing: `NOT AHEAD`, `TOO FAR`, `NO SIGHT`, `LOCKING` |
| `src/effects.rs` | Size of flame and smoke depend on the kind |
| `src/capture.rs`, `tools/weapon_roles.txt` | The reason in every line about the lock; a scripted flight for this package. Four older scripts got other times |

### The roles

| | AIM-9 | AIM-7 | AIM-120 | AIM-54 | all, until 04.5.2 |
|---|---|---|---|---|---|
| Role | Short | Medium | Medium | Long | - |
| Locks up to | 2800 m | 4000 m | 4000 m | 5500 m | 3000 m |
| Within | 30 degrees | 18 | 20 | 14 | 20 |
| Time to lock | 0.6 s | 1.1 s | 0.9 s | 1.6 s | 0.8 s |
| Damage of 100 | 40 | 60 | 50 | 80 | 40 |
| Until the next one | 1.0 s | 2.0 s | 1.5 s | 3.0 s | 1.5 s |
| Speed | 640 m/s | 780 | 800 | 950 | 700 |
| Turning | 150 degrees/s | 85 | 100 | 50 | 120 |
| Smoke | thin | thicker | thicker | thick and long | thin |

- **Never sure:** no hit is enough alone, flares fool every kind, and all of them miss sometimes. Against a target 1200 m away that flies fast curves the AIM-9 hit in 20 of 24 directions, the AIM-7 in
  12 and the AIM-54 in 10.
- **Medium twice:** the AIM-7 of the F-14 hits harder, so one of them and one AIM-9 destroy an enemy. The AIM-120 of the F-16 is quicker in everything, but takes two hits or more.
- **Flares:** 8 bursts in the F-14, which turns less hard, 6 in the F-16. Enemies still have one.

### The lock

| State in the code | Bracket and line above | Line of the missiles |
|---|---|---|
| no target | none, `NO TARGET` | `NO LOCK` |
| `Selected` | open, `TARGET` | the reason: `NOT AHEAD`, `TOO FAR` or `NO SIGHT` |
| `Acquiring` | closes in, `LOCKING` | `LOCKING` |
| `Locked` | orange with a frame, `LOCKED`, a tone | `READY` or `RELOADING` |
| `Lost`, after 0.25 s outside | open again, `LOCK LOST`, a tone | the reason |

- N takes the lock away, because the next kind has another range, angle and time. The same happens when the last one of a kind has left.
- An enemy does not build up a lock like that. Its warning of 1.5 seconds takes that part, so that the player always has time for an answer. Rack, missile, flares, damage and reach are the same.

### What stayed as it was

Enemies, their missiles and the flight. With the shares (0.75 of the speed, 0.3 of the turning, 0.75 of the damage) the AIM-9 of an enemy has exactly the values that Daniel accepted
with `v0.0.4`: 480 m/s, 45 degrees per second, 30 damage. Four simulations that print flight, attacks, missiles of enemies and flight values are identical to 04.5.2.

### What is refused

New in addition to the earlier packages: a missile that locks on further away than a target can be chosen, angles, times and sizes that make no sense, more flares for enemies than their aircraft
has, and shares above 1, which would make the weapon better in the hands of an enemy. **A `tuning.ron` of 04.5.2 or older is refused** because values have moved; the game says so and keeps its own.

### Left out on purpose

- **A simulation of radar or seekers, jamming, real procedures:** not wanted, and not needed for the roles.
- **Missiles that flares fool more or less easily:** one rule for all is easier to learn. The kinds are different enough without it.
- **A word for a hit or a miss, warnings, a new layout:** 04.5.7 and Sprint 08. A hit can be seen in the health of the target, a miss explodes without one.
- **Missiles as a reason to fly differently** (weight, drag): 04.5.5, as noted in 04.5.2.

### QA report of 04.5.3

| | |
|---|---|
| Version | 0.0.5-dev.45.3, tag `v0.0.5-dev.45.3`; object IDs of the source in the [release record](release/0.0.5-dev.45.3.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.2`, `fb31fe3` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| C01 | Valid, invalid and lost lock, destroyed target, timeout and empty rack give a clear result | tests `only_what_is_in_front_and_near_enough_for_this_missile_can_be_locked`, `another_missile_begins_without_a_lock`, `the_line_says_why_there_is_no_lock`, `nothing_is_lost_when_no_missile_can_leave`, `without_its_target_it_flies_straight_on_and_disappears`, `it_disappears_after_its_lifetime`; real game: every state in the log and in pictures, except `NO SIGHT`, which only a test has shown | PASS |
| C02 | Roles are different; flares, their cooldown and the reset work | tests `each_class_of_missiles_has_a_role_of_its_own`, `each_missile_takes_its_own_time_to_lock_on_at_every_frame_rate`, `every_kind_takes_its_own_time_until_the_next_one_leaves`, `a_target_that_flies_straight_is_hit_from_every_side_and_a_hard_turn_may_help`, `one_burst_for_each_press_and_none_too_many`; real game with both jets. **Whether they feel different, only a person can say** | PASS by measurement, feel NOT RUN |
| C03 | Same fight for both sides, no hits on oneself or friends | tests `a_missile_is_the_same_for_both_sides`, `neither_the_owner_nor_its_side_can_be_a_target`, `only_its_own_target_is_hit_and_only_once`, `the_rules_hold_whatever_the_player_does` | PASS |
| C04 | Pause, missing target and hits at the same moment leave nothing in the air | tests `several_at_the_same_moment_destroy_a_target_once`, `a_pause_holds_missiles_in_the_air`, `a_restart_and_a_crash_leave_nothing`; real game: 24 restarts with each jet | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 261 tests, run in four parts at the same time | PASS, 254 passed, 7 ignored (five print measurements, two are long searches) |
| Flight, attacks, missiles of enemies and flight values, printed by four simulations with the source of 04.5.2 and with this one | PASS, all lines identical |
| Whole encounters with a simulated player, 04.5.2 against this one | All 72 flights won. Encounter A nearly the same, encounter B mostly shorter, see below |
| Real game from the archive, 12 scripted flights: roles, missiles (F-14), lock (F-16), loadout, flares and 24 restarts (both), encounter A (F-16) and B (F-14), exchanged values (F-14) | PASS by the logs, no error in them |
| Values exchanged during a flight: the file of 04.5.2, a changed one, one with a lock beyond the target range, the good one again | PASS: the first and the third refused with the name of the value, the others used after the restart |
| Entities after each of 24 restarts | PASS, always 1675 with the F-14 and 1664 with the F-16, as in 04.5.2 |
| Pictures looked at | 6 of the final program and 12 of a build of the same day that only had a longer glow behind the missiles |
| Playtest by a person, keyboard and camera by hand | **NOT RUN** |
| Physical gamepad | **NOT RUN**, none here; simulated events in the tests only |
| Frame rate | **NOT RUN** |
| Windows, Radeon 780M | **NOT RUN**, not available |

**Encounter B in simulations.** Six flights each, time until the middle one was over, with 04.5.2 and now. Nobody was shot down in any of them.

| Simulated player | F-14 | F-16 |
|---|---|---|
| beginner | 151 s to 123 s | 173 s to 112 s; before, 2 of 6 were not finished after 300 s, now all are |
| average | 96 s to 46 s | 92 s to 70 s |
| practised | 68 s to 60 s | 48 s to 43 s |

The simulated player never chooses a missile. It uses them in the order in which they leave, so somebody who does choose may be faster.

### Open points

- Daniel: do the roles feel different, and is the Phoenix too strong or too slow? Every number is one line in `tuning.ron`.
- Daniel: is it right that N starts the lock anew? It keeps the kinds apart, but costs up to 1.6 seconds in a fight.
- Still open: the variants F-14A and F-16C, and the names of the weapons before the public alpha.

### For 04.5.4

| Name | Use |
|---|---|
| `DamageRequest` | still the one way to do damage; it does not know yet where or by which weapon something was hit |
| `Missile::weapon()`, `Shot` | know the profile of what has hit |
| `Aim`, `Targeting::locked()` | the place for a lock that broken avionics refuse (04.5.5) |

**Next:** 04.5.4, when Daniel hands it over.

## 04.5.4 Component-based damage model

Every aircraft now has parts that can be damaged. The game keeps count of them, but nothing in a normal flight shows it yet: the flight stays as it is until 04.5.5, smoke and fire come with
04.5.6, warnings with 04.5.7.

### What was there

| Subject | Before | Now |
|---|---|---|
| Health | component `Health` with one number | gone; `DamageState::health()` is read from the hull |
| Way of a hit | `DamageRequest`, `combat::apply_damage`, `Hit` | the same, and each of them also knows the part and what kind of weapon it was |
| Where something was hit | not known, a sphere around the centre | the same sphere, and the side of it that the weapon touched |
| End of an aircraft | `Hit::destroyed`, for the player `flight::crash` and `Crashed` | the same |
| Encounter | asks whether the player is alive and how many enemies are left | the same |

### The parts

`src/damage.rs` holds the `DamageState`, one for each aircraft, the player and enemies alike: `Hull`, `Engine` 1 and 2, `Wing` left and right, `ControlSurfaces`, `FuelSystem`, `Avionics` and
`WeaponSystem`. The number of engines comes from the profile, so the F-14 has nine parts and the F-16 eight. Each one has an integrity from 0 to 1.

| Left | Condition |
|---|---|
| above 0.70 | Healthy |
| above 0.35, up to 0.70 | Damaged |
| above 0, up to 0.35 | Critical |
| 0 | Failed |

**What a hit strikes** depends only on the side from which it arrives, seen along the flight path. The regions are coarse and made up, they are no map of a real aircraft. The drawn lean and
rolls do not count, as everywhere in the fight.

| Side | Part |
|---|---|
| behind | the engine on that side, the only one of the F-16; from a little above the control surfaces |
| ahead | avionics, from below the weapon system |
| left, right | the wing |
| below | fuel system |
| above, and whatever makes no sense | the hull alone |

**What it costs.** The hull takes the damage of the weapon, exactly as before, and the part takes `part_damage` times as much, which is twice. So a fight takes as long as in 04.5.3, and a part
that is struck again and again fails before the aircraft is lost. Without its hull an aircraft is lost, without any other part it flies on.

**What is told.** A part in another condition is one `ConditionChanged` with the old and the new one. Nothing is said while the condition stays the same, and nothing about an aircraft that is
lost, because its end already says everything.

New values in the section `combat` of `tuning.ron`: `part_damage`, `damaged_at`, `critical_at`. A file without them is refused, so **a changed `tuning.ron` of 04.5.3 does not work any more**.

### For tests only

The command `damage` of the scripts takes a part as its last word: `damage enemy player 40 engine1`. It hurts this part and nothing else. A part that the aircraft does not have is reported and
nothing happens. There is no key and no button for it. `tools/component_damage.txt` goes through all of it with either jet.

### Left out on purpose

- **Consequences for flight, lock and weapons:** 04.5.5. A test holds that a flight with every part failed is the same as an undamaged one.
- **Anything on the screen:** 04.5.6 and 04.5.7. They can read `DamageState::parts()` and `ConditionChanged`.
- **An own number for each hit:** a shot or missile ends with its hit, and a message is read once. That already makes it count once.

### QA report of 04.5.4

| | |
|---|---|
| Version | 0.0.5-dev.45.4, tag `v0.0.5-dev.45.4`; object IDs of the source in the [release record](release/0.0.5-dev.45.4.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.3`, `12964be` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| D01 | A test hit on hull, engine, wing, controls, fuel, avionics or weapons changes this part | tests `every_part_can_be_hurt_alone_on_both_sides`, `each_side_has_its_parts`, `weapons_strike_what_is_on_their_side`, `a_hit_costs_the_hull_what_the_weapon_does_and_its_part_more`; real game with both jets | PASS |
| D02 | 0 to 1, limits of the conditions, no hit counted twice, one end | tests `nothing_leaves_the_range_from_0_to_1`, `many_small_hits_add_up_to_what_they_should`, `the_condition_changes_at_its_limits_and_only_then`, `hits_at_the_same_moment_do_the_same_in_any_order`, `an_aircraft_that_is_lost_has_one_end_and_no_other_news`, and the older ones in `combat.rs`; real game | PASS |
| D03 | Two engines in the F-14, one in the F-16, a wrong number is refused, a restart repairs everything | tests `an_aircraft_has_the_engines_of_its_profile`, `a_part_that_an_aircraft_does_not_have_cannot_be_hit`, `a_new_flight_begins_with_every_part_as_new`; real game with both jets | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 275 tests, run in four parts at the same time | PASS, 268 passed, 7 ignored (five print measurements, two are long searches) |
| Whole encounters, flight, attacks, missiles of enemies and flight values, printed by five simulations with the source of 04.5.3 and with this one | PASS, all lines identical |
| Real game from the archive, 9 scripted flights: parts and 24 restarts (both jets), damage, encounter B and exchanged values (F-14), flares and encounter A (F-16) | PASS by the logs, no error in them |
| Values exchanged during a flight: the file of 04.5.3, a changed one, one with `critical_at` above `damaged_at`, the good one again | PASS: the first and the third refused with the name of the value, the others used after the restart |
| Entities after each of 24 restarts | PASS, always the same: 1692 with the F-14 and 1681 with the F-16, 17 of them gamepads |
| Pictures looked at | 6 of the final program, both jets and both views |
| Playtest by a person, keyboard and camera by hand | **NOT RUN** |
| Physical gamepad | **NOT RUN**, simulated events in the tests only |
| Frame rate | **NOT RUN** |
| Windows, Radeon 780M | **NOT RUN**, not available |

**About the number of entities.** Every gamepad that the system has reported during a run is one entity and stays one, and another program on this machine was adding virtual ones. Without them the
F-14 has 1675, one more than the 1674 of 04.5.3 counted in the same way at the same time. That one is the new message.

**What is struck in whole fights.** Counted in the 72 simulated encounters, `look_at_whole_fights` prints it. Enemies were hit 799 times: engine 471, wings 178, control surfaces 68, hull 32,
fuel system 27, weapon system 18, avionics 5. The player shoots from behind most of the time, so the engine leads. The player was hit 26 times in all of them together, and no part
got worse than `Damaged`.

### Open points

- **Decided by Daniel on 2026-12-25, for 04.5.5:** with so few hits on the player, damage would hardly ever be felt in a normal fight. So hits will cost the parts of the player more, and enemies
  will not hit more often: the fights stay as hard as they are. Done in 04.5.5 with `player_part_damage`.
- **Idea of Daniel for later: levels of difficulty**, from beginners to experts. They are in none of the sprint packages. Agreed on for Sprint 08 with the main menu, because they need a
  selection. Most of the values are already there: the section `enemy` and what a hit costs the hull and the parts of the player.
- The open points of 04.5.3 remain: roles and Phoenix, N and the lock, the variants, the names of the weapons.

### For 04.5.5

| Name | Use |
|---|---|
| `DamageState::parts()` | how intact each part is; the values of the flight can be scaled from it in every tick, always from the undamaged ones |
| `Condition::of` | the step a part is in, with the limits of `tuning.ron` |
| `FlightState::step` | the one place where everybody flies; it gets its values from outside |
| `damage FROM TO AMOUNT PART` | hurts one part in a script |

**Next:** 04.5.5, when Daniel hands it over.

## 04.5.5 Flight degradation and subsystem effects

Damage can now be felt. A damaged aircraft is slower, turns less hard, locks on later or cannot fire, depending on what was hit. An undamaged one flies exactly as approved. All of this is a rule of
the game with made-up values, no model of real failures.

### What was there

| Subject | Before | Now |
|---|---|---|
| Flight values | `FlightState::step` gets a `FlightTuning` from outside | the same, and it carries `Handling`: shares that are all 1 for an aircraft as new |
| Damage | counted, without consequences | `DamageState::output` says how much a part still does |
| Lock, launch, cannon | ask for a target, a missile, a cooldown | also ask what the avionics and the weapon system still do |
| Enemies | fly with the values of the F-16 | the same way as the player, damaged as well |

### How it works

`src/handling.rs` works out a few shares from the `DamageState` in every tick and hands them to `FlightState::step`. They are stored nowhere and never multiplied with themselves, so nothing can
add up, and a restart brings back the approved flight to the last digit. The shares change what the aircraft moves towards and how fast, never its position, speed or angles, so nothing jumps when
something breaks.

A part works in four steps, the conditions of 04.5.4, because a step can be felt and named: Healthy 100 %, Damaged 80 %, Critical 50 %, Failed 0 %.

| Part | What it does |
|---|---|
| Engines | thrust: top speed, acceleration and afterburner, the mean of all engines. Less thrust also means less climb and weaker turns |
| Wings | a damaged wing weakens the turn to its own side, at most by half |
| Control surfaces | turns to both sides, at most by half, and the aircraft follows the stick later |
| Fuel system | from Critical on a leak: 60 seconds with a warning, then the engines stop. A simple timer, there is no fuel otherwise. `leak_time: 0` switches it off |
| Avionics | the lock takes longer: 0.6 s become 0.75 s and 1.2 s for the Sidewinder. Failed: no lock, and one that was there is lost |
| Weapon system | the cannon fires more slowly. Failed: neither cannon nor missiles. Trying costs nothing, choosing still works, and flares always do |

**The two aircraft.** Level speed in m/s after a minute at full throttle, without and with the afterburner:

| Engines | F-14 | F-16 |
|---|---|---|
| as new | 285 / 470 | 285 / 410 |
| one critical | 240 / 412 | 200 / 305 |
| one failed | 195 / 332, Severe | 115 / 115, Emergency |
| both failed | 105 / 105, Emergency | - |

Without any engine there is no afterburner. The aircraft slows down to its lowest speed, can fly level, turns half as hard and gains a few metres of height per second at most. It never falls out
of the sky: how such a flight can end is up to 04.5.8.

**What is told.** `Status` of an aircraft is `Normal`, `Severe` (something is critical or has failed) or `Emergency` (no thrust any more). Each change is one `StatusChanged`, for 04.5.7 and 04.5.8.

**On the screen** only what is needed to understand a refused action: `NO THRUST` and `NO FUEL` instead of the throttle, a blinking `FUEL LEAK 42 S`, and in the line of the missile `UNAVAILABLE` or
`AVIONICS OFFLINE`. The rest comes with 04.5.7.

**Enemies** follow the same rules. One without weapons does not warn of an attack any more, one without avionics only uses its cannon.

### Values, all in the section `combat`

| Value | | Meaning |
|---|---|---|
| `player_part_damage` | 3.0 | what a hit costs the part of the player, decided by Daniel; `part_damage` stays 2.0 and is for enemies now. One missile of an enemy makes a part critical, a second one ends it; two hits of the cannon damage it |
| `damaged_output`, `critical_output` | 0.8, 0.5 | the steps above |
| `least_control` | 0.5 | what is always left of turning and of the answer to the stick |
| `least_climb` | 0.05 | share of the steepest climb without any engine |
| `leak_time` | 60 | seconds, 0 = never |
| `missile_drag` | **0.0** | the loadout modifier from 04.5.2: share of the thrust that each missile costs, at most half in all. It works, but is off, because Daniel approved the flight without it |

A file without them is refused, so **a changed `tuning.ron` of 04.5.4 does not work any more**.

### Found on the way

The first values let an enemy without an engine climb from 470 to 1870 m, and it turned tighter than a healthy one, because slow aircraft do. Two of 72 simulated fights did not end within five
minutes. So thrust now also limits climb and turns, for both sides. After that all 72 fights end again.

### Left out on purpose

- **Smoke, fire and dark nozzles:** 04.5.6. Until then the nozzles of a dead engine still glow.
- **A line for each engine, warnings for every part, sounds:** 04.5.7.
- **Landing, ejection, giving up:** 04.5.8. Until then a flight without thrust only ends with R or in the ground.
- **Repair during a flight:** not planned.

### QA report of 04.5.5

| | |
|---|---|
| Version | 0.0.5-dev.45.5, tag `v0.0.5-dev.45.5`; object IDs of the source in the [release record](release/0.0.5-dev.45.5.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.4`, `c0bcb1f` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| F01 | Damaged flight against undamaged, bounded and repeatable | tests `an_aircraft_as_new_flies_exactly_as_approved`, `nothing_adds_up_however_long_it_flies`, `a_restart_brings_back_the_approved_flight`; real game with both jets | PASS |
| F02 | One engine of the F-14 and the only one of the F-16 are different failures | tests `engines_decide_how_fast_it_is`, `without_an_engine_it_hardly_climbs_and_stays_level`; real game: 195 against 115 m/s | PASS |
| F03 | Wings, controls, avionics, weapons, afterburner, leak | tests `wings_and_controls_weaken_turns_but_never_stop_them`, `avionics_decide_how_quickly_it_locks_on`, `failed_weapons_do_nothing_and_cost_nothing`, `worn_weapons_fire_more_slowly`, `leaking_fuel_warns_and_then_stops_the_engines`, `a_damaged_enemy_only_warns_of_what_it_can_still_do`; real game with both jets | PASS |
| F04 | No drift, NaN, jump, stuck control or influence of the frame rate | tests `nothing_jumps_when_something_breaks`, `whatever_breaks_the_flight_stays_sound_and_can_be_steered`, `the_frame_rate_does_not_change_a_damaged_flight` (8 to 240 per second) | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 293 tests, run in four parts at the same time | PASS, 286 passed, 7 ignored (five print measurements, two are long searches) |
| Undamaged flight against 04.5.4: flight, attacks, missiles of enemies and flight values, printed by four simulations | PASS, all lines identical |
| Whole encounters with both values of the damage to parts at 0, against 04.5.4 | PASS, all lines identical: whatever is different comes from the damage |
| Real game from the archive, 10 scripted flights: damage to the flight, one attacking enemy (both jets), parts, 24 restarts, encounter B, exchanged values (F-14), flares, encounter A (F-16) | PASS by the logs, no error in them |
| Values exchanged during a flight: the file of 04.5.4, a leak of 2 seconds, `critical_output` above `damaged_output`, the good one again | PASS: the first and the third refused with the name of the value, the others used after the restart |
| Entities after each of 24 restarts, F-14 | PASS, always 1677, one of them a gamepad. Without it one more than in 04.5.4, the new message |
| Pictures looked at | 6 of the final program, both jets and both views, and 14 of the build before it |
| Playtest by a person: is it felt, is it fair | **NOT RUN**, up to Daniel |
| Physical gamepad | **NOT RUN**, simulated events in the tests only |
| Frame rate | **NOT RUN** |
| Windows, Radeon 780M | **NOT RUN**, not available |

**Whole fights.** 72 simulated encounters, as in 04.5.4: all won, before and now. The player was hit 26 times in both. The struck parts of the player were at most `Damaged` before; now 19 are `Critical` and
one is `Damaged` at the end. The median time of a fight against three enemies was 43 to 123 s before and is 48 to 147 s now.

**What it is like to ignore every warning.** An enemy fired two missiles at an aircraft that flew straight on. The first one made the avionics critical, the second one an engine. With the same throttle the F-14
then flew 169 instead of 190 m/s and the F-16 153.

### Open points

- **To be tried by Daniel:** whether damage is felt enough and stays fair. The first values to change are `player_part_damage` and the two outputs.
- **To be decided by Daniel:** whether missiles should make the aircraft slower (`missile_drag`). With 0.02 a full F-14 would lose 14 % of its thrust.
- A player whose weapons have failed cannot win any more and has to begin anew. 04.5.8 brings other ways out.
- After a victory a leak goes on, because the damage is still there.
- `tools/enemy_attack.txt` was timed for undamaged aircraft. The attack with the cannon now comes later, so its last pictures show the warning instead of the shots.
- The open points of 04.5.3 and the levels of difficulty remain.

### For 04.5.6 to 04.5.8

| Name | Use |
|---|---|
| `DamageState::output(part)`, `power()` | whether an engine still burns, for its nozzle |
| `ConditionChanged`, `StatusChanged` | one message for each change of a part and of the whole aircraft |
| `Status` | component of every aircraft; `Emergency` is where 04.5.8 begins |
| `DamageState::fuel_time()` | seconds left if fuel is leaking |

**Next:** 04.5.6, when Daniel hands it over.

## 04.5.6 Visible damage, smoke, fire and debris

Damage can now be seen, on the own aircraft and on every other one. All of it only follows from the `DamageState` and changes nothing in the fight.

### What was there

| Subject | Before | Now |
|---|---|---|
| Damage | counted and felt | also seen, in the same four steps |
| Nozzles | one material for the whole aircraft, a dead engine glowed on | one for each engine: a failed one is dark, without flame, vapour trail and light |
| Puffs, explosions | one mesh for a trail, `Blast` for everything that flies off | both are used again for smoke and pieces |

### What is seen

| Condition | On the surface | In the air |
|---|---|---|
| Healthy | nothing | nothing |
| Damaged | holes and light soot | nothing |
| Critical | dark soot, 3 pieces once | grey smoke; from the fuel system a pale trail as long as it leaks |
| Failed | the same, 7 pieces once. A failed wing loses its flap (F-16) or spoiler (F-14) | engine and wing: fire and black smoke. Controls, avionics, weapons: sparks and grey smoke |

An aircraft that is lost gives off nothing more, it explodes as before. The hull itself has no smoke: its state is the health.

**Places.** Each part has made-up places on our two models, 10 on the F-14 and 9 on the F-16 (`places` in `src/wear.rs`). They were chosen for the picture and are no plan of a real aircraft. Soot is cut out
of the real triangles there, so it lies on the surface and moves with wings and tails. It is there from the beginning and only shown or hidden.

**Smoke.** One plume is one mesh of up to 32 puffs that stay in the air behind the aircraft. It looks the same at any frame rate, stands still in a pause and ends about a second after its reason.

### Limits

| | `damage_effects: 2` | `damage_effects: 1` |
|---|---|---|
| Plumes of one aircraft, of all | 4, 12 | 2, 6 |
| Puffs in one plume, of all | 32, 384 | 14, 84 |
| Pieces of all | 28 | 10 |

If there is more damage than room, fire counts most, and the player comes first. What is just fading away counts as well. The value is in the section `graphics` of `tuning.ron` and is used after a restart. A file
without it is refused, so **a changed `tuning.ron` of 04.5.5 does not work any more**.

**Nobody hides behind smoke.** Before it is drawn, the game counts how many puffs lie behind each other as seen from the camera, and makes them so thin that one plume never covers more than 80 % of what is behind it.
The instruments are drawn above everything.

### Found on the way

- Smoke was too dense three times when seen from straight behind. Estimates were not enough, only counting the overlaps was.
- Between two bursts of sparks, the last picture stayed in the air. Now a test compares what is drawn with what is there.

### Left out on purpose

- **Lines and warnings for each part, sounds:** 04.5.7. Fire and smoke are silent.
- **Broken-off wings or tails:** the models are not made for it. Only flap or spoiler are lost.
- **Light from the fire, burning ground, weather in the smoke:** Sprint 05, if at all.

### QA report of 04.5.6

| | |
|---|---|
| Version | 0.0.5-dev.45.6, tag `v0.0.5-dev.45.6`; object IDs of the source in the [release record](release/0.0.5-dev.45.6.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.5`, `d6519dc` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| V01 | Smoke, fire and pieces follow the real damage and end with reset and despawn | tests `every_condition_has_its_own_sign`, `each_step_of_an_engine_is_seen_and_a_restart_clears_it`, `whoever_is_gone_leaves_no_smoke_behind`, `pieces_only_come_from_what_has_just_broken`, `a_failed_engine_is_dark_and_the_other_one_burns_on`; real game with both jets: 0 plumes, puffs and pieces after restart, crash and the end of an enemy | PASS |
| V02 | Both projections, zoom, day scene, target still readable, stress | tests `nobody_is_hidden_behind_smoke`, `smoke_of_a_distant_aircraft_is_still_seen`, `the_worst_that_can_happen_stays_within_the_limits`; pictures of both views, from slow flight to the afterburner, over sea, coast and forest; an enemy burning straight ahead stays readable | PASS |

There is no zoom by hand. The camera zooms with the speed, and it is closer behind the F-16. Pictures were taken between 105 and 331 m/s. Snow and rock close behind the smoke were not looked at.

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 309 tests, run in four parts at the same time | PASS, 302 passed, 7 ignored (five print measurements, two are long searches) |
| The fight against 04.5.5: flight, attacks, missiles of enemies, flight values and 72 whole encounters | PASS, all lines identical |
| Real game from the archive, 11 scripted flights: visible damage and one attacking enemy (both jets), 24 restarts, parts, encounter A (F-16), damage to the flight, encounter B, flares, exchanged values (F-14) | PASS by the logs, no error in them |
| Stress in the real game, F-14 and six others with everything broken | PASS: 12 plumes, 384 puffs, 28 pieces and never more; with `damage_effects: 1` 6, 84 and 10. After the restart 1959 entities as before |
| Entities after each of 24 restarts, F-16 | PASS, always 1677 |
| Values exchanged during a flight: the file of 04.5.5, level 1, level 3, the good one again | PASS: the first and the third refused with the name of the value, the others used after the restart |
| Other aircraft | PASS: test `damage_of_one_aircraft_is_not_seen_on_another_of_the_same_type`, no material is changed or copied |
| Pictures looked at | 16 of the final program, both jets and both views, and more of the builds before it |
| Playtest by a person: is it clear, does it look good | **NOT RUN**, up to Daniel |
| Physical gamepad | **NOT RUN** |
| 60 FPS at 1920x1080 on a Radeon 780M | **NOT RUN**, not available |
| Windows | **NOT RUN**, not available |

**What it costs, on the Radeon 890M only.** `tools/damage_stress.txt` at 1920x1080 without VSync, hidden sessions, F-14 above the sea, four flights of 31 s one after the other. Median of the frame times in ms:

| Flight | As new | Everything burning | As new again |
|---|---|---|---|
| Level 2 | 10.67 | 10.92 | 11.11 |
| Level 2, no pictures saved | 8.54 | 9.39 | 11.94 |
| Level 1 | 8.92 | 9.01 | 9.19 |
| Level 1, no pictures saved | 10.44 | 10.50 | 10.56 |

The computer became slower by itself during the flights, by up to 3.4 ms, which is more than any difference made by the effects. So they cost little here, but how much cannot be said, nor whether level 1 is faster. Without
saved pictures no frame after the start took longer than 20 ms, also not when the first smoke appeared. This says nothing about the 780M.

### Open points

- **To be tried by Daniel:** whether damage is recognised at a glance, and whether black smoke above dark water is strong enough. It is thin on purpose.
- With the afterburner the puffs are further apart and can be seen one by one.
- An enemy far away shows fire and a little smoke, but not which part was hit. The instruments could say it in 04.5.7.
- The open points of 04.5.5 and the levels of difficulty remain.

### For 04.5.7 and 04.5.8

| Name | Use |
|---|---|
| `DamageState::condition(part)` | the condition of one part, for a line of the instruments |
| `DamageState::engine(number)` | what one engine still does, 0 without fuel |
| `ConditionChanged` | the same message that makes the pieces fly can start a sound or a warning |

**Next:** 04.5.7, when Daniel hands it over.

## 04.5.7 Warnings, damage telemetry and radio cues

The instruments now say what works, what has failed and why nothing leaves when a button is pressed. Everything comes from the `DamageState`, the `Status` and the flight, and changes nothing in the fight.

### What was there

| Subject | Before | Now |
|---|---|---|
| Missile, lock, flares, target | real values, two lines at the bottom | the same, only easier to read when something is wrong |
| Engines | one word below the throttle, `NO THRUST` or `NO FUEL` | also one line for each engine: two in the F-14, one without a number in the F-16 |
| Other parts | only what the missile line said | one line each, as long as it is not healthy |
| Warnings | one line: `PULL UP`, `LEAVING AREA`, `FUEL LEAK` | two lines at most, sorted by urgency |
| Radio | nothing | eight cues with a fixed ID, as text only |

### Warnings, the most urgent first

| Warning | Stays |
|---|---|
| `PULL UP` | as long as it is true, blinks |
| `EMERGENCY  NO THRUST`, `EMERGENCY  NO FUEL` | as long as it is true |
| `HEALTH LOW` | 4 s, then `LOW` beside the health |
| `FUEL LEAK  n S` | until the tank is empty, blinks. Not shown in an emergency |
| `ENGINE 1 FAILED`, `LEFT WING FAILED`, `CONTROL DEGRADED`, `AVIONICS OFFLINE`, `WEAPON UNAVAILABLE` | 4 s, then the list keeps it |
| `ENGINE 1 CRITICAL` and so on | 4 s, then the list keeps it |
| `LEAVING AREA - TURNING BACK` | as long as it is true, blinks |

- **Attacks** keep their own line above these. A crash clears everything, its screen says it all. A pause shows only the list.
- **Why nothing leaves:** launching or holding the cannon with failed weapons, or launching with failed avionics, brings the reason back for as long as the trigger is held and 4 s more.
- **No spam:** a warning begins with a `ConditionChanged`, which comes once. A part that is only damaged is in the list and has no warning.

### Radio cues

| ID | Text | When |
|---|---|---|
| `emergency` | Emergency. No thrust. | no engine works any more |
| `heavy_damage` | Heavy damage. | hull critical |
| `engine_out` | Engine out. | an engine has failed and another one still works |
| `losing_fuel` | Losing fuel. | fuel system critical |
| `control_degraded` | Controls are sluggish. | a wing or the controls have failed |
| `avionics_offline` | Avionics offline. | the avionics have failed |
| `weapons_offline` | Weapons offline. | the weapon system has failed |
| `systems_damaged` | Systems damaged. | anything else that gets worse |

Several at once are one, the most urgent. A cue is shown for 3 s, and only an emergency interrupts it. For 8 s only something more urgent follows. There is no voice and no sound: each cue is one `RadioCue` message, and the
voices of Sprint 09/10 can answer to it.

### Found on the way

- Red letters could hardly be read in front of the sky, also those of `MISSILE` and `UNDER FIRE` since Sprint 04: by calculation the contrast was about 1. Now every warning is light on red and every caution orange on black. Measured in pictures
  above sky, snow and mountains it is at least 5.0, in the list 10.
- `LOW` beside the health came at 30 %, but the hull is critical at 35 % (`critical_at`). Both use 35 % now, so that the line and the warning agree.
- With the first attack of a flight the warnings below moved down by one line. The line of the attack now always keeps its place.

### Left out on purpose

- **Sounds and voices:** Sprint 09/10. The documents of 04.5.6 had announced sounds of fire and smoke for this package, but its text leaves all production of sound to later.
- **Damaged parts of the target:** not part of this package. They can only be seen on the aircraft itself.
- **A new layout of the instruments, a menu, icons:** the words already say it without the colour.

### QA report of 04.5.7

| | |
|---|---|
| Version | 0.0.5-dev.45.7, tag `v0.0.5-dev.45.7`; object IDs of the source in the [release record](release/0.0.5-dev.45.7.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.6`, `2ae2ef2` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| H01 | The instruments show the real missiles, lock, flares, systems, engines, fuel and warnings | tests `every_aircraft_shows_the_engines_it_has`, `the_list_says_what_the_damage_state_says`, `whoever_tries_a_weapon_that_has_failed_is_told_why`, `damage_of_others_is_not_our_problem`; real game with both jets: two lines of engines in the F-14, one in the F-16, where `engine2` does not exist | PASS |
| H02 | Readable without colour, English, by urgency, no spam, cleared by a restart | tests `the_most_urgent_warning_comes_first`, `a_warning_is_news_for_a_moment_and_the_list_keeps_it`, `an_emergency_stays_until_the_restart_and_nothing_after_it`, `the_radio_says_each_thing_once_and_the_most_urgent_first`, `radio_cues_have_their_own_name_and_are_short`, `whatever_happens_the_warnings_are_true_and_do_not_flicker`; pictures of both views, contrast measured | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 318 tests, run in five parts at the same time | PASS, 311 passed, 7 ignored (five print measurements, two are long searches) |
| The fight against 04.5.6: flight, attacks, missiles of enemies, flight values and 72 whole encounters | PASS, all lines identical |
| Real game from the archive, 10 scripted flights: warnings (both jets), everything broken at 1280x720, damage to the flight, encounter A (F-16), one attacking enemy, 24 restarts, encounter B, flares, visible damage (F-14) | PASS by the logs, no error in them |
| Entities after each of 24 restarts, F-14 | PASS, always 1702 |
| Pause, crash and restart | PASS: a pause keeps the list, a crash and a restart leave no warning and no radio |
| Pictures looked at | 12 of the final program at 1920x1080 with both jets and both views, and more of the builds before it, also at 1280x720 with the help panel |
| Playtest by a person: is it clear at a glance, is it too much | **NOT RUN**, up to Daniel |
| Keyboard and physical gamepad in the hands of a person | **NOT RUN**; controls were not changed |
| Frame times, 60 FPS at 1920x1080 on a Radeon 780M | **NOT RUN** |
| Windows | **NOT RUN**, not available |

### Open points

- **To be tried by Daniel:** whether four seconds are long enough for a warning, whether the list is too long when much is broken (eight lines at most in the F-14), and whether the radio line helps as mere text.
- Without thrust the radio can still say `Losing fuel.`, although it does not matter any more. The warning at the top is left out then.
- The open points of 04.5.6 and the levels of difficulty remain.

### For 04.5.8

| Name | Use |
|---|---|
| `Alert`, in the order of urgency | a place for the warning to leave the aircraft |
| `RadioCue::Emergency` | the message that comes once when no engine works any more |
| `Status::Emergency` | the state behind both, until the restart |

**Next:** 04.5.8, when Daniel hands it over.

## 04.5.8 Emergency, runway, seat and crash

A flight with a badly damaged aircraft now has an end that the player can choose: back over the runway, or out of the aircraft. Every flight ends exactly once.

### What was there

| Subject | Before | Now |
|---|---|---|
| End of a flight | `GameState::Crashed`, the only one, always through `flight::crash` | also `Ejected` and `Recovered`, in the same enum. No second state machine, no component for it |
| Result of an encounter | `Won` or `Lost` | also `Aborted`, for whoever leaves before it is decided. `encounter::judge` stays the only one that decides |
| Emergency | `Status::Emergency` and its warning, but no way on except R or the ground | the same status, plus the two ways out in the instruments |
| Airfield | runway, tower and hangars in the training area, touching them is a crash | the place to bring a damaged aircraft back to. Touching it is still a crash |
| Restart | everything as new | the same, also after the new ends |
| Enemies without an engine | flew on slowly and fought for ever | give up after 8 s, go down and are gone |

### Emergency

- From `Status::Severe` on (anything critical or failed) two lines above the altitude name the ways out: `RUNWAY  2.5 NM  AHEAD` and `EJECT   BACKSPACE / LS x2`. The warnings of 04.5.7 stay as they are.
- The player keeps the controls that the damage leaves. Nothing steers for them.

### Runway

| Rule | Value |
|---|---|
| Open for | an aircraft in `Severe` or `Emergency`. An intact one flies over the runway as it likes |
| Place | above the runway: 2400 m long, 90 m wide, up to 270 ft on the altimeter. Two green gates at its ends show it and are only lit while it is open |
| Direction | along the runway within 25 degrees, both ways, no roll and no loop |
| Speed | at most 160 m/s, 311 knots (`recovery_speed`) |
| Time | 1.5 s without a break (`recovery_time`) |

- Near the runway one line says what is still missing, one thing at a time: `NOT IN LINE`, `TOO HIGH`, `TOO FAST`, `FLY THROUGH THE GATE`, `HOLD  1.1 S`.
- The flight ends as `RECOVERED` where the aircraft is. No teleport, no landing, no wheels. All numbers are made up for the game.
- The carrier is no way back. `carrier_capable` stays a value of the profile (F-14 yes, F-16 no) for a later mission, and nothing asks for it yet.

### Seat

Backspace, or a press of the left stick, asks `EJECT?` for three seconds; the second press ends the flight as `EJECTED`. It works in every flight, also with an intact aircraft. The press of the left stick was the last free input
of the gamepad. No pilot, no parachute, no fall: the picture stands still and says that the pilot is safe.

### One end

- Whoever ends a flight first looks whether `NextState` is unchanged. In the same frame a crash comes first, then pause and restart, then the seat. In the same tick a hit that ends the aircraft comes before the runway.
- After `Ejected` and `Recovered` virtual time stands still. Shots, missiles and flares are removed, the lock is cleared, warnings, radio and the ways out are gone. Nothing that is pressed does anything until the restart.
- In an encounter a defeat counts more than a victory, and a victory more than leaving. Who ejects after a victory has still won.

### Enemies

The same `Status` as for the player. Eight seconds without any engine (`gives_up`), then `Phase::Down`: no attack any more and the stick forward, and the ground ends it by the same rule as always. It counts once and cannot be hit
afterwards. An enemy that flies into something now has an explosion and its sound; before, it was simply gone.

### Found on the way

- The first real flight showed `MISSILE LOCK` in the picture after `EJECTED`, because the enemies stand still while they aim. The warning is hidden after every end now, with a test for it.
- `TOO HIGH` first named the height above the runway, which is not what the altimeter shows. It names the number on the altimeter now.
- The gates first were as bright as the lamps of the runway: white from close by and with a shadow. They are green now and cast none.
- East of the runway a hill rises 48 m above it, almost as high as the gate. The way in from the sea in the west is free, and the runway is long enough to go down above it.

### Left out on purpose

- **A landing, wheels, an approach with instruments, the carrier:** no simulation of a landing, says the package.
- **Pilot, parachute, rescue, rewards, missions:** there are none yet.
- **Voices and new sounds:** Sprint 09/10. The new explosion uses the sound that was there.

### QA report of 04.5.8

| | |
|---|---|
| Version | 0.0.5-dev.45.8, tag `v0.0.5-dev.45.8`; object IDs of the source in the [release record](release/0.0.5-dev.45.8.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.7`, `3dd4bad` |

| ID | Expected | Evidence | Result |
|---|---|---|---|
| E01 | One emergency that can be recovered and one crash that cannot, each once, with either jet | tests `a_damaged_aircraft_is_brought_back_once_and_stays_where_it_is` (both jets, four frame rates), `without_an_engine_both_jets_reach_the_runway_over_the_real_terrain`, `a_flight_ends_in_one_way_only`; real game with both jets, `tools/emergency.txt`: one line `flight over` for each flight | PASS |
| E02 | Seat, crash, abort, pause and restart cannot decide anything twice or bring inputs back | tests `the_seat_asks_before_it_does_anything`, `after_every_end_a_restart_is_a_fresh_flight` (54 restarts), `leaving_the_aircraft_aborts_the_encounter_once`, `an_enemy_without_an_engine_gives_up_and_counts_once`, `nobody_is_warned_of_an_attack_after_the_end_of_the_flight`, `the_rules_hold_whatever_the_player_does` with the seat; real game: fire, missile, flares, seat and a hit after `RECOVERED` change nothing | PASS |
| E03 | The runway: no teleport, no simulation of a landing, clear when it is not available | the way per frame is never longer than the speed allows; `an_intact_aircraft_flies_over_the_runway_as_it_likes`, `what_is_missing_at_the_runway_is_named_one_after_the_other`, `the_gates_are_lit_for_a_damaged_aircraft_only` | PASS. The carrier as a way back: deferred, not part of this package |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 333 tests, run in five parts at the same time | PASS, 326 passed, 7 ignored (five print measurements, two are long searches) |
| Way back without an engine over the real terrain, flown by a program | PASS: 59 to 69 s from the start of a flight and from a place far in the east, with either jet, without touching anything |
| The fight against 04.5.7: flight, attacks, missiles of enemies and flight values | PASS, all lines identical |
| The same, 72 whole encounters | Different on purpose: the same winner in every group, but in three of the twelve groups, all with three enemies, fights end earlier. The largest change: a beginner in the F-16, median 125 s instead of 147 s, longest 146 s instead of 172 s |
| Real game from the archive, 12 scripted flights: `tools/emergency.txt` (both jets), an aborted encounter B (F-14) and a won encounter A with the seat afterwards (F-16), encounters A and B, one attacking enemy, 24 restarts, flares, damage to the flight, visible damage, everything broken at 1280x720 | PASS by the logs, no error in them |
| Entities after each of 24 restarts, F-14 | PASS, always 1709 (1702 before: the gates and the new lines) |
| Pause, crash and restart, both views | PASS: the seat forgets nothing and decides nothing in a pause, every restart is a fresh flight, the camera can be changed after every end |
| Pictures looked at | both jets, both views, 1920x1080 and 1280x720 with the help panel: emergency, gates from afar and close by, every hint, all ends, an aborted and a won encounter, an enemy that goes down |
| Playtest by a person: is the runway fair, is the seat safe from accidents | **NOT RUN**, up to Daniel |
| Keyboard and physical gamepad in the hands of a person | **NOT RUN**; the new inputs are only tested by simulated presses |
| Frame times, 60 FPS at 1920x1080 on a Radeon 780M | **NOT RUN** |
| Windows | **NOT RUN**, not available |

### Open points

- **To be tried by Daniel:** whether the runway is easy enough to find and hold, whether three seconds and two presses are right for the seat, and whether a press of the left stick happens by accident in a hard fight. It takes
  two within three seconds, but no person with a gamepad has tried it.
- Whether 8 seconds until an enemy gives up are right. Fights against three enemies end a little earlier than in 04.5.7, see above.
- The open points of 04.5.7 and the levels of difficulty remain.

### For 04.5.9

| Name | Use |
|---|---|
| `GameState::over` | asks for every end at once |
| `tools/emergency.txt` | all three ends with either jet, for the final check |
| `gives_up`, `recovery_speed`, `recovery_time` | the values to balance |

## 04.5.9 Balancing, performance and final check of the sprint

No new feature. This package looks at 04.5.1 to 04.5.8 as one thing: whether it holds together, what it costs, and what is still open.

### Audit

- `git diff v0.0.4..v0.0.5-dev.45.8 -- src`: 26 files, 8383 lines added, 619 removed. No `TODO` or `FIXME` in `src` and `tools`. The tag `v0.0.5-dev.45.9` was free.
- The reports of all eight packages have PASS for every ID of the QA matrix. Four things were NOT RUN in every one of them: a playtest by a person, a physical gamepad, the Radeon 780M and Windows. Only the first has begun since.
- The whole difference to `v0.0.4` was reviewed once more, separately from the work on it. It found nothing serious: no crash, no leak, no event counted twice, no state that survives a restart. Three of its smaller findings were real and are
  fixed below, and two tests that checked less than they seemed to now check it.

### Found and fixed

The first four were first shown by a test that failed, the fifth by a real run.

| What was wrong | Now |
|---|---|
| Past the end of the runway and flying away from it, the line at the top still said `FLY THROUGH THE GATE` | nothing is said there; the corner still shows distance and side |
| For a quarter of a second after the avionics had failed a missile could still be launched, while the instruments said `AVIONICS OFFLINE` | the lock is gone at once, as for an enemy |
| Without any engine but still fast, pulling back went over into a loop, although such an aircraft hardly climbs | no loop without thrust. Everything else about loops is as before |
| The radio said `Losing fuel.` without any thrust, when it does not matter any more (open since 04.5.7) | it says nothing |
| **The sound device goes away during the game**, for example because the sound server ends (since 04.7): the library tried again at once and for ever. It wrote about 40 MB of the same error every second and kept a processor core busy. In one of the checks this helped to fill the temporary folder of the computer | five lines at most, and the library waits between its tries. The game goes on silently until the next start (`sound::log`, test `a_lost_sound_device_neither_floods_the_log_nor_keeps_a_core_busy`, and in the real game by ending its sound server) |
| `tools/enemy_attack.txt` showed the warning instead of the shots (open since 04.5.5) | timed anew |
| `tuning.ron` and the README said that all of `graphics` is read at start-up only | `damage_effects` also applies after a restart, and they say so |

**New for tests:** the script command `stats` also prints 95 %, the slowest hundredth (`1% low`), how many frames missed 60 FPS, and the most entities, smoke, pieces, shots and missiles at once. `tools/final_stress.txt` is the
stress test below, `tools/final_scenes.txt` flies over the places that are hardest to draw. The new test `whole_flights_with_every_end_leave_nothing_behind` flies 12 fights with each jet, with smoke, pieces, shots, a missile, flares and sounds in the air, and leaves them in all six ways: restart, pause, crash,
seat, victory and runway. `no_key_and_no_button_does_two_things` presses every key and every button once.

### Balance

**No value of the game was changed.** Before and after are the same in every line of `tuning.ron`. Values should follow from a playtest, and no fight was flown by a person on record since 04.5.1. What programs say is below. It shows nothing
broken that would have to be changed before a person has flown it.

240 whole encounters, 20 for each line, flown by the three simulated players of `look_at_whole_fights`. Time until the middle one was over, health at the end on average, and in how many something was critical or worse:

| Encounter, player | F-14 | F-16 |
|---|---|---|
| A, beginner | 21 s, health 88, 8 of 20 | 20 s, health 88, 8 of 20 |
| A, average | 19 s, health 97, 2 of 20 | 20 s, health 97, 2 of 20 |
| A, practised | 17 s, health 100, none | 19 s, health 100, none |
| B, beginner | 79 s, health 76, 10 of 20 | 114 s, health 84, 9 of 20 |
| B, average | 50 s, health 88, 5 of 20 | 62 s, health 92, 3 of 20 |
| B, practised | 43 s, health 95, 1 of 20 | 41 s, health 97, none |

- **Neither jet is better at everything.** Against one enemy they are equal. Against three the F-14 with its seven missiles is faster for a beginner, and the F-16 comes home with less damage.
- **The missiles last.** 2.4 to 3.5 for one enemy, about 6 for three. Nobody has to win with the cannon alone.
- **All 240 were won, and there was no emergency without thrust in any of them.** So a test encounter hardly ever leads to the runway or the seat by itself. Either the simulated players are too good, or the fights are too easy. Only a
  person can tell. If they are too easy: `aim_error` down from 12, or `attackers` up from 1. If damage is felt too little or too much: `player_part_damage`, now 3.

### Stress and frame times

All numbers come from the program of the archive in a hidden window (KWin, Wayland), flown by a script. A person at a real screen may see others.

| | |
|---|---|
| Computer | Framework laptop, Ryzen AI 9 HX 370, Fedora 45, kernel 7.3.8 |
| Graphics | Radeon 890M with Mesa RADV 26.2.8; RTX 5070 Laptop with driver 620.85.02; Vulkan |
| Picture | 1920x1080, no VSync, no limit. "Default" is `antialiasing: 2`, `damage_effects: 2`; "slow graphics" is `antialiasing: 1`, `damage_effects: 1` |
| Not quiet | the power profile was `low-power`, and other programs were busy on 1 to 15 cores, estimated, not under control of this test. So the figures are rather too low, and differences below about 1 ms mean nothing |

**Stress test, `tools/final_stress.txt`.** Four flights of 12 s above the sea from the same place, with the same four enemies, two targets and fixed random numbers: as new, damaged, damaged, as new. Times in ms, "slow" is the share of frames
that missed 60 FPS (over 16.8 ms).

| Graphics, aircraft | Flight | FPS | Average | Median | 95 % | 99 % | Longest | 1 % low, FPS | Slow |
|---|---|---|---|---|---|---|---|---|---|
| 890M, F-14, default | as new | 94.4 | 10.59 | 10.28 | 13.18 | 14.91 | 18.14 | 61.6 | 0.2 % |
| | damaged | 90.4 | 11.06 | 10.77 | 13.73 | 15.50 | 20.81 | 60.5 | 0.2 % |
| | damaged | 95.9 | 10.43 | 10.30 | 12.60 | 14.37 | 15.44 | 67.2 | 0.0 % |
| | as new | 100.9 | 9.92 | 9.75 | 11.61 | 12.68 | 16.29 | 74.8 | 0.0 % |
| 890M, F-16, default | as new | 98.0 | 10.21 | 9.85 | 12.71 | 15.58 | 47.90 | 44.9 | 0.8 % |
| | damaged | 102.3 | 9.77 | 9.53 | 11.71 | 13.25 | 22.51 | 68.7 | 0.1 % |
| | damaged | 98.9 | 10.11 | 9.80 | 12.28 | 13.73 | 18.35 | 67.8 | 0.2 % |
| | as new | 104.6 | 9.56 | 9.40 | 11.25 | 12.90 | 13.98 | 74.8 | 0.0 % |
| 890M, F-14, slow graphics | as new | 104.6 | 9.56 | 8.45 | 16.14 | 35.10 | 50.29 | 24.7 | 4.8 % |
| | damaged | 117.2 | 8.53 | 8.47 | 9.63 | 10.53 | 13.67 | 86.8 | 0.0 % |
| | damaged, other programs busy | 86.7 | 11.54 | 11.12 | 15.50 | 18.18 | 31.28 | 47.8 | 2.4 % |
| | as new, other programs busy | 82.5 | 12.12 | 11.70 | 15.46 | 19.56 | 23.59 | 45.6 | 2.8 % |
| RTX 5070, F-14, default | as new | 134.4 | 7.44 | 7.38 | 8.46 | 9.53 | 17.94 | 77.4 | 0.2 % |
| | damaged | 125.2 | 7.99 | 7.96 | 9.28 | 10.00 | 12.37 | 92.4 | 0.0 % |
| | damaged | 130.5 | 7.66 | 7.61 | 8.90 | 9.76 | 11.79 | 95.3 | 0.0 % |
| | as new | 128.9 | 7.76 | 7.72 | 8.92 | 9.69 | 11.52 | 96.4 | 0.0 % |

- **Damage costs at most half a millisecond** in the median, which is hardly more than the noise.
- **The limits hold.** At most 2059 entities, 12 plumes, 384 puffs, 28 pieces, 10 shots and 1 missile at once; with `damage_effects: 1` 6 plumes, 84 puffs and 10 pieces.
- **Nothing remains.** After each of the four restarts there were 1978 entities with the F-14 and 1966 with the F-16, and no smoke, piece, shot or missile.

**The hardest places, `tools/final_scenes.txt`.** Low above the forest, the town and the mountains, 3 s each, F-14, 890M. That is only about 200 frames each, so 95 % is rough.

| Place | Default: FPS, median, 95 %, slow | Default, damaged | Slow graphics | Slow graphics, damaged |
|---|---|---|---|---|
| Forest | 64.3, 15.15, 21.04, 27 % | 56.3, 16.59, 26.28, 49 % | 65.9, 13.23, 19.58, 9 % | 74.4, 13.16, 16.90, 6 % |
| Town | 57.9, 16.32, 24.74, 45 % | 59.7, 15.21, 22.34, 33 % | 77.5, 12.53, 16.60, 4 % | 76.7, 12.54, 16.71, 5 % |
| Mountains | 64.2, 15.14, 21.99, 26 % | 63.5, 14.86, 20.82, 29 % | 76.5, 12.84, 16.78, 5 % | 74.7, 12.93, 17.71, 9 % |

- **Low above land the 890M does not hold a stable 60 FPS with the default settings** under these conditions. With the settings for slow graphics it nearly does.
- **This is not new.** The same places without damage, 0.0.4 and this version twice in turn, with a load that was a little higher for 0.0.4 in the first round: 0.0.4 had medians of 14.7 to 18.4 ms, this version 13.7 to 19.4 ms. The sprint has not made them slower as far as this can tell.
- **For the 780M this is a warning.** It is slower than the 890M. The target of 60 FPS has to be measured there, with the settings for slow graphics, and may be missed low above land.
- Single frames of 50 to 200 ms appeared, in 0.0.4 as well, mostly while other programs were busy. Whether the game has a part in them is open. It needs a measurement on a quiet computer.

### QA report of 04.5.9

| | |
|---|---|
| Version | 0.0.5-dev.45.9; object IDs of the source in the [release record](release/0.0.5-dev.45.9.md) |
| Date | 2026-12-25 |
| Platform | Fedora 45, Ryzen AI 9 HX 370, Radeon 890M and RTX 5070 Laptop; program of the archive (release build) |
| Baseline | `v0.0.5-dev.45.8`, `f136ef7` |

The whole matrix. "Tests" are automated and run without window and GPU; they prove rules, not pictures. "Real game" is the program of the archive with a real graphics card in a hidden window, flown by a script. Neither is a person.

| ID | Expected | Tests | Real game | Result |
|---|---|---|---|---|
| P01 | Both jets have a valid profile of their own | `both_aircraft_have_a_profile_of_their_own`, `an_aircraft_has_the_engines_of_its_profile` | both start and fight | PASS |
| P02 | Bad profiles are refused by name | `unusable_profiles_are_refused_by_name`, `unusable_slots_are_refused_by_name`, `unusable_values_are_refused_by_name` | broken files in 04.5.1 to 04.5.6 | PASS |
| P03 | A third aircraft needs no new code of the fight | `the_player_can_fight_with_a_third_aircraft`, `an_enemy_can_fight_with_a_third_aircraft` | - | PASS |
| L01 | Loadout, picture and count agree | `both_aircraft_start_with_missiles_of_their_own_families`, `enemies_show_their_own_missiles_and_take_them_along` | `tools/loadout.txt` with both jets, 7 launches each in two flights | PASS |
| L02 | One launch takes one, a refused one none | `a_launch_takes_exactly_one_missile_off_the_rack`, `nothing_is_lost_when_no_missile_can_leave` | `tools/loadout.txt` with both jets, 7 launches each in two flights | PASS |
| L03 | Nothing twice, nothing old after switching and restart | `a_launch_takes_one_missile_from_its_slot_and_a_restart_brings_all_back`, `other_slots_in_the_file_replace_the_old_ones` | `tools/loadout.txt` with both jets, 7 launches each in two flights | PASS |
| L04 | Both cameras, moving wings, nothing floats | `nothing_floats_and_nothing_touches_the_aircraft` with the real models | pictures of both jets and both views | PASS |
| C01 | Lock: valid, invalid, lost, timeout, empty | `only_what_is_in_front_and_near_enough_for_this_missile_can_be_locked`, `the_line_says_why_there_is_no_lock`, `avionics_decide_how_quickly_it_locks_on` (now also the launch right after the failure) | `tools/countermeasures.txt` with both jets, `tools/weapon_roles.txt` | PASS |
| C02 | Roles differ; flares, cooldown, reset | `each_class_of_missiles_has_a_role_of_its_own`, `one_burst_for_each_press_and_none_too_many` | `tools/countermeasures.txt` with both jets, `tools/weapon_roles.txt` | PASS. **Whether they feel different: NOT RUN** |
| C03 | Same rules for both sides, no friendly hits | `a_missile_is_the_same_for_both_sides`, `enemies_never_hit_each_other`, `the_rules_hold_whatever_the_player_does`, `the_rules_hold_for_hours` | encounters A and B | PASS |
| C04 | Pause, lost targets, hits at once leave nothing | `a_pause_holds_missiles_in_the_air`, `several_at_the_same_moment_destroy_a_target_once`, `a_restart_and_a_crash_leave_nothing` | `tools/enemy_attack.txt` with two pauses | PASS |
| D01 | A test hit changes the intended part | `every_part_can_be_hurt_alone_on_both_sides`, `weapons_strike_what_is_on_their_side` | `tools/component_damage.txt` | PASS |
| D02 | Limits, no hit twice, one end | `nothing_leaves_the_range_from_0_to_1`, `hits_at_the_same_moment_do_the_same_in_any_order`, `an_aircraft_that_is_lost_has_one_end_and_no_other_news` | one `flight over` for each flight | PASS |
| D03 | Two engines or one, wrong numbers, reset | `a_part_that_an_aircraft_does_not_have_cannot_be_hit`, `a_new_flight_begins_with_every_part_as_new` | `engine2` is refused in the F-16 | PASS |
| F01 | Damaged flight is bounded and repeatable | `an_aircraft_as_new_flies_exactly_as_approved`, `a_restart_brings_back_the_approved_flight` | `tools/flight_damage.txt` | PASS |
| F02 | One engine of two is not the only one | `engines_decide_how_fast_it_is`, `without_an_engine_no_loop_begins_however_fast_it_still_is` | `tools/flight_damage.txt` | PASS |
| F03 | Wings, controls, avionics, weapons, afterburner, leak | `wings_and_controls_weaken_turns_but_never_stop_them`, `failed_weapons_do_nothing_and_cost_nothing`, `leaking_fuel_warns_and_then_stops_the_engines` | `tools/flight_damage.txt` | PASS |
| F04 | No drift, NaN, jump, stuck control, frame rate | `nothing_jumps_when_something_breaks`, `whatever_breaks_the_flight_stays_sound_and_can_be_steered`, `the_frame_rate_does_not_change_a_damaged_flight` | - | PASS |
| V01 | Smoke, fire and pieces follow the damage and end | `every_condition_has_its_own_sign`, `whole_flights_with_every_end_leave_nothing_behind` | no smoke and no piece after any restart | PASS |
| V02 | Both views, zoom, day, targets readable, stress | `nobody_is_hidden_behind_smoke`, `the_worst_that_can_happen_stays_within_the_limits` | `tools/visible_damage.txt`, `tools/final_stress.txt`. There is no zoom by hand | PASS |
| H01 | The instruments show what is true | `the_list_says_what_the_damage_state_says`, `every_aircraft_shows_the_engines_it_has`, `what_is_missing_at_the_runway_is_named_one_after_the_other` | `tools/warnings.txt` | PASS |
| H02 | Without colour, English, urgent first, no spam, cleared | `the_most_urgent_warning_comes_first`, `the_radio_says_each_thing_once_and_the_most_urgent_first`, `an_emergency_stays_until_the_restart_and_nothing_after_it` | `tools/warnings.txt` | PASS |
| E01 | One emergency with a way back, one crash, each once | `a_damaged_aircraft_is_brought_back_once_and_stays_where_it_is`, `a_flight_ends_in_one_way_only` | `tools/emergency.txt` with both jets | PASS |
| E02 | No end counts twice, no input comes back | `after_every_end_a_restart_is_a_fresh_flight`, `leaving_the_aircraft_aborts_the_encounter_once` (now in both encounters) | `tools/emergency.txt` | PASS |
| E03 | No teleport, no landing, clear when not available | `an_intact_aircraft_flies_over_the_runway_as_it_likes`, `the_corner_shows_the_ways_out_only_while_they_are_needed` | `tools/emergency.txt` | PASS |
| R01 | Release build starts | - | 24 scripted flights of the program from the unpacked archive, F-14 and F-16, on a Radeon 890M and an RTX 5070, with the repository hidden | **Linux PASS, Windows NOT RUN** |
| R02 | Keyboard, gamepad, both views; one meaning for each input | `keyboard_follows_the_documented_layout`, `gamepad_follows_the_documented_layout`, `no_key_and_no_button_does_two_things` | both views | Rules PASS. **Keyboard and gamepad in the hands of a person: NOT RUN** |
| R03 | Many restarts, no leak | `whole_flights_with_every_end_leave_nothing_behind`, `many_restarts_leave_nothing_behind`, `a_restart_leaves_nothing_behind_from_any_stage` | 24 restarts with each jet, always 1708 entities with the F-14 and 1696 with the F-16; four restarts of `tools/final_stress.txt`, always 1978 and 1966, with no smoke, piece, shot or missile left | PASS |
| R04 | Frame times, normal against stress | - | see above | Damage costs hardly anything, nothing leaks: PASS on the 890M and the 5070. 60 FPS: PASS in the fight above the sea on both, **not stable low above land on the 890M with default settings**. **Radeon 780M: NOT RUN** |
| R05 | Archive: contents, licences, checksum, no publishing | - | checksum, 30 files of `assets` equal to the repository, credits and licences of 13294 lines inside, no user name, host or home folder in the program. Nothing was uploaded | PASS |

| Check | Result |
|---|---|
| `cargo fmt`, `cargo check`, `cargo clippy` with `-D warnings` | PASS |
| `cargo test`: 338 tests, run in five parts at the same time | PASS, 331 passed, 0 failed, 7 ignored (five print measurements, two are the long searches below) |
| The two long searches, run once for this package | PASS, both: three hours of fights with random input, and eight hours of flight without one enemy lost to a mountain |
| The fight against 04.5.8, printed by five simulations | PASS, all lines identical, with 72 whole encounters: the corrections of this package change nothing in a usual fight |
| Real game from the archive | PASS: 24 scripted flights, twelve with each jet: ends of a flight, loadout, roles, flares, parts, damage to the flight, visible damage, warnings, one attacking enemy, encounter A and B with victory and defeat, 24 restarts. All ended normally, no error of the game in the logs |
| Pictures looked at | 46, both jets and both views. 18 of them come from the final archive, the others from builds of this package before the sound device was corrected, which draws nothing |
| Playtest by a person | **PARTLY.** Free flight with the F-14 from the archive on the RTX 5070, by Daniel on 2026-12-25: everything still fits. Fights, damage, warnings, runway, seat and the F-16: **NOT RUN**, up to Daniel |
| Physical gamepad | **NOT RUN**, none here; simulated events in the tests only |
| 60 FPS at 1920x1080 on a Radeon 780M | **NOT RUN**, not available |
| Windows | **NOT RUN**, not available |

**FAIL:** none open.

### Open risks

| Risk | What it means |
|---|---|
| Nobody has flown a fight, damage or the F-16 of 04.5.1 to 04.5.9 with feedback on record | how damage feels, difficulty, readability and fun are unknown. This is the largest gap |
| No physical gamepad | the seat on a press of the left stick may happen by accident; it needs two presses within three seconds |
| Radeon 780M not measured | the target of 60 FPS is not confirmed, and low above land already the faster 890M does not hold it with default settings. `antialiasing: 1` and `damage_effects: 1` are the settings for slow graphics |
| Windows never built or started | unknown |
| Graphics memory | the game ends when it is full. It needs about 1.1 GB at 1920x1080 |
| Names of weapons and aircraft, variants F-14A and F-16C | not reviewed for a public release, to be decided before Sprint 12 |

Smaller open points, all up to Daniel: whether black smoke above dark water is strong enough, whether N should start the lock anew, whether missiles should cost speed (`missile_drag`, now 0), whether eight seconds until an enemy gives up are
right, and that a leak goes on after a victory.

### For the later sprints

| Sprint | What it finds here |
|---|---|
| 05 Environments | smoke is lit by one colour of the day and has fixed limits (`wear::Budget`); new light, clouds or rain have to be checked against `nobody_is_hidden_behind_smoke`. Measure again with `tools/final_stress.txt` |
| 06 and 07 Missions | `GameState::over`, `Stage`, `Status` and `ConditionChanged` say how a flight and an encounter end. `carrier_capable` is only a value so far, and nothing asks for it |
| 08 HUD, menu, selection | `Alerts` and `alert::systems` are what the instruments draw. Aircraft and encounter are still options of the command line. Levels of difficulty: section `enemy` and `player_part_damage` |
| 09 Radio | `RadioCue` has a fixed `id` for each line and no voice |
| 10 Sound | fire, smoke, warnings, the seat and the runway are silent; `Cue` and `Voice` are the way to add sounds |
| 11 Balance and performance | `look_at_whole_fights`, `tools/final_stress.txt` and the tables above as a baseline; the Radeon 780M |
| 12 Alpha | names, variants, Windows |

### Final acceptance by Daniel

Sprint 04.5 is only accepted when Daniel says so. About 20 minutes, from the unpacked archive:

| | What to do | What to look for |
|---|---|---|
| 1, done on 2026-12-25: fits | `./thunderwake --aircraft f14`, two minutes of free flight, both cameras (C) | does it still fly as approved? Are the missiles on the aircraft right? |
| 2 | `./thunderwake --aircraft f14 --encounter a`, then `b` | N through all three missiles: do they feel different? Flares: is there time? Too easy or too hard? |
| 3 | the same with `--aircraft f16` | is it another aircraft, and is neither simply better? |
| 4 | in one of the fights fly straight on and take two hits | is damage felt, and is it fair? Smoke, soot, list and warnings: clear at a glance, or too much? |
| 5 | then follow `RUNWAY` home | is it found? Are the gates seen? Is 1.5 s right? |
| 6 | Backspace twice; also a crash and R | clear ends, a clean new flight |
| 7 | all of it once with a gamepad | does the seat happen by accident on the left stick? |
| 8 | F3 during encounter B | frame rate on the own screen |

### Recommendation

Written before Daniel's first flight. That flight answers the first line of the acceptance, the others are open.

- **GO for Daniel's playtest** of 0.0.5-dev.45.9. No critical fault is open, the matrix is PASS wherever a program can tell, the archive starts and flies with both jets, and nothing remains after a restart.
- **NO-GO for the approval of Sprint 04.5 and for Sprint 05 until that playtest.** Feel, difficulty, readability and a gamepad cannot be proven by a program, and all nine packages were built without one flight with feedback.
- The Radeon 780M and Windows do not block the internal approval if Daniel accepts them as open. They block the alpha in Sprint 12.

**Next:** the rest of Daniel's playtest and the decision. Sprint 05 only after that.

## Mini-release v0.0.4.5

Start: `main` at `66e3f8b`, the commit of 0.0.5-dev.45.9, working tree clean. Daniel asked for the release on 2026-12-25, after the free flight with the F-14 and without a separate word on the lines 2 to 8 of the acceptance above.
The number is 0.0.4.5, as the sprint is called, and `v0.0.5` stays free for Sprint 05. No rule, value or asset of the game was changed, only how the version is written: Cargo allows three numbers, so `Cargo.toml` says `0.0.4+5`, and the
window title, the loading screen and the archive make 0.0.4.5 of it. Build, archive, hashes, checks and open points: [release record](release/0.0.4.5.md).

**Status: released internally.** How damage, warnings, the runway, the seat, the encounters and the F-16 play for a person stays open.
