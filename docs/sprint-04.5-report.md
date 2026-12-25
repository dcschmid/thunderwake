# Sprint 04.5 report: Advanced Damage Model & Authentic Aircraft Armament

Inserted between Sprint 04 (`v0.0.4`) and Sprint 05 at Daniel's request. Not to be confused with package 04.5 of Sprint 04, the enemies that fly. The packages of
this sprint are 04.5.1 to 04.5.9, their versions 0.0.5-dev.45.1 to 0.0.5-dev.45.9. Sprint 05 stays `v0.0.5`.

Status: **04.5.1 and 04.5.2 done** (aircraft and weapon profiles, slots and loadout). Daniel approved 04.5.2 on 2026-12-25; no playtest by a person is on record for either.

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
