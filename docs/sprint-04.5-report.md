# Sprint 04.5 report: Advanced Damage Model & Authentic Aircraft Armament

Inserted between Sprint 04 (`v0.0.4`) and Sprint 05 at Daniel's request. Not to be confused with package 04.5 of Sprint 04, the enemies that fly. The packages of
this sprint are 04.5.1 to 04.5.9, their versions 0.0.5-dev.45.1 to 0.0.5-dev.45.9. Sprint 05 stays `v0.0.5`.

Status: **04.5.1 done** (aircraft and weapon profiles), not yet flown by a person.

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
| Entities after 30 restarts | PASS, 1661 with the F-14 and 1652 with the F-16, as in `v0.0.4` |
| Playtest by a person, keyboard and camera by hand | **NOT RUN** |
| Physical gamepad | **NOT RUN**, none here; simulated events in the tests only |
| Frame rate | **NOT RUN**. Nothing that is drawn has changed |
| Windows, Radeon 780M | **NOT RUN**, not available |

**One run crashed and was repeated.** With nine games at the same time, five of them on the RTX 5070 with its 8 GB, one ended with `Out of Memory` of the graphics card and then a
segmentation fault. That the game ends when the graphics memory is full is a known limitation of `v0.0.4`. The same script passed twice afterwards with four and six games at a time.

In the flare script the number of missiles that explode is 2 or 3. `v0.0.4` does the same: 3, 2 and 2 in three runs, always with the same hits.

### Open points

- Daniel: are F-14A and F-16C the right variants?
- Daniel: is it fine that both start with the AIM-9 only, until 04.5.2 brings the choice?
- The names of the weapons are not legally cleared, like those of the aircraft. Required before the public alpha.

**Next:** 04.5.2, when Daniel hands it over.
