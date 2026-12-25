# THUNDERWAKE

A cinematic 2.5D arcade flight prototype. You fly an F-14 Tomcat or an F-16 Fighting Falcon over a mountainous coast: sea,
islands, a winding fjord, an airfield, a harbour town, villages and an aircraft carrier.

This is **phase 1**. It covers flight feel, camera and one environment. Air combat is being added
[step by step](docs/sprint-04-report.md): cannon, target lock, guided missiles, flares and chaff, enemies that attack, aircraft that are [damaged part by part](docs/sprint-04.5-report.md) and a [test encounter](#test-encounters) with victory and defeat work. A normal flight has neither enemies nor missions
yet. To shoot at something without a fight, see [target practice](#target-practice). This is 0.0.4.5, an internal pre-alpha. Its [release record](docs/release/0.0.4.5.md)
lists the build, the tests and what is still open.

![The F-14 flying into the fjord, and the F-16 turning over the islands](docs/screenshot.jpg)

## Requirements

- Linux (Wayland or X11) or Windows 10/11, 64 bit
- A GPU with an up-to-date Vulkan driver (Windows can also use DirectX 12)
- For sound on Linux: ALSA (`alsa-lib` or `libasound2`, part of every usual desktop). Without a sound device the game runs silently
- To build: Rust 1.97.1 or newer; a full build needs several GB of disk space

Linux build packages:

```sh
# Fedora (verified in a clean Fedora 45 container, before alsa-lib-devel was needed)
sudo dnf install gcc pkgconf-pkg-config systemd-devel wayland-devel libxkbcommon-devel alsa-lib-devel

# Debian / Ubuntu (not verified)
sudo apt install gcc pkg-config libudev-dev libwayland-dev libxkbcommon-dev libasound2-dev
```

Windows needs the Visual Studio Build Tools with the "Desktop development with C++" workload.

## Run

```sh
cargo run --release
```

The first build takes a few minutes.

To pass the game on, run `tools/package_linux.sh OUTPUT_FOLDER`. It needs Podman, builds in an Ubuntu 22.04
container and writes a ZIP that runs on Linux systems with glibc 2.35 or newer. A program built directly with
`cargo build` needs at least the glibc version of the machine it was built on.

| Option | Effect |
|---|---|
| `--windowed`, `--size 1600x900` | window instead of borderless fullscreen |
| `--no-vsync` | uncapped frame rate |
| `--aircraft f16` | fly the F-16 instead of the F-14 |
| `--encounter a`, `--encounter b` | fight against one enemy or three, see [test encounters](#test-encounters) |
| `--script FILE --out DIR` | replay a test flight, see `tools/tour.txt`; `tools/combat_damage.txt` checks health and damage, `tools/component_damage.txt` the parts of an aircraft, `tools/flight_damage.txt` what follows from their damage, `tools/visible_damage.txt` what it looks like, `tools/damage_stress.txt` the limits of smoke and fire, `tools/warnings.txt` what the instruments say about it, `tools/emergency.txt` the ways out of a flight, `tools/cannon.txt` the cannon, `tools/target_lock.txt` the target lock, `tools/missiles.txt` the missiles, `tools/weapon_roles.txt` how they differ, `tools/loadout.txt` what hangs on the aircraft, `tools/countermeasures.txt` flares and chaff, `tools/enemy_flight.txt` how enemies fly, `tools/enemy_attack.txt` how they attack, `tools/combat_feedback.txt` what is seen and heard of a fight, `tools/encounter.txt` the test encounters, `tools/environment.txt` the whole world with frame times |

On machines with two GPUs, `WGPU_ADAPTER_NAME=<part of the name>` selects one. Under X11 this only works with the GPU that
draws the desktop; with the other one the game stops at the start. Wayland has no such limit.

## Controls

| Action | Keyboard | Gamepad |
|---|---|---|
| Turn | A / D or arrows | left stick |
| Climb / dive (pull / push) | S / W or arrow down / up | left stick down / up |
| Faster / slower | E / Q | right / left trigger |
| Afterburner | Shift | RB |
| Loop | faster than 500 knots, hold S for a good second | the same, left stick all the way back |
| Roll left / right | A / D + Space | left stick + LB |
| Fire the cannon | hold J or F | hold B |
| Choose a target, next target | K or G | press the right stick |
| Launch a missile at the locked target | L or V | D-pad right |
| Choose another kind of missile | N | Back (Select) |
| Release flares and chaff | M or B | D-pad left |
| Eject | Backspace twice within three seconds | press the left stick twice |
| Switch camera | C | Y |
| Pause | Esc | Start |
| Restart | R | X |
| Help, FPS display | H, F3 | D-pad down, up |
| Quit | F10 | - |

The throttle stays where you leave it. The afterburner burns while you hold it, and braking puts it
out. C switches between the view from behind and an overview from above, and a restart keeps the
chosen view. Keys and sticks still held during a restart do nothing until you release them. The game
pauses when its window loses the focus. Flying into the ground, the sea, the carrier, the lighthouse,
the airfield tower and hangars, the harbour, the dishes of the listening station or the sea arch destroys the aircraft. At the edge of the map the autopilot turns
you back.

A loop has no button. Fly straight and faster than 500 knots, that is about 85 % throttle, and pull
back all the way for a good second: the climb goes over into a loop. The aircraft flies the rest by
itself and ends level, a little higher than where you began to pull. When it is slower, in a turn,
or with the stick not quite at its end, it only climbs. One pull is one loop: hold on, and it climbs
on afterwards. If a mountain or the maximum altitude is in the way, it climbs instead.

Each press of Space in a turn flies one roll, which does not change the flight path.

### Target practice

```sh
cargo run --release -- --script tools/target_practice.txt
```

Three motionless enemies hang ahead of the start, the nearest one 1500 m away, and a friend who cannot be hit. The cannon reaches about 1500 m at cruising speed and never runs out of
ammunition. Shots go exactly where the aircraft flies, not where its nose seems to point in a climb or turn. Thirteen hits bring a
target down, R brings everybody back. Every hit sparks and ticks, and an aircraft that is destroyed explodes. The bar under the name of the
target shows how much health it has left.

K or G chooses a target, those ahead first and the nearest of them before the others. Each further press moves on to the next one. Keep
the target ahead of you and in range of the chosen missile, and the bracket closes in on it. When it is locked, the
bracket turns orange and gets a closed frame. If you turn away for longer than a quarter of a second, the lock is lost. The line at the
bottom always says whether there is a target, how far away it is and, if you cannot see it, on which side. The cannon does not
need a lock.

L or V launches a guided missile, but only at a locked target. You have seven of them in the F-14 and six in the F-16. Each
press launches one, and a press that cannot launch anything costs nothing. A missile stays with the target it was launched at, even if you
choose another one. If it loses its target or finds nobody, it explodes by itself and does no harm. R brings all of them back.

The kinds have different roles. All numbers are made up for this game and say nothing about real weapons:

| Missile | Role | Locks up to | Within | After | Damage | Next one after | In flight |
|---|---|---|---|---|---|---|---|
| AIM-9 Sidewinder | short | 2800 m (1.5 NM) | 30 degrees | 0.6 s | 40 | 1.0 s | slowest, turns hard |
| AIM-7 Sparrow (F-14) | medium | 4000 m (2.2 NM) | 18 degrees | 1.1 s | 60 | 2.0 s | faster, wider curves |
| AIM-120 AMRAAM (F-16) | medium | 4000 m (2.2 NM) | 20 degrees | 0.9 s | 50 | 1.5 s | faster, wider curves |
| AIM-54 Phoenix (F-14) | long | 5500 m (3.0 NM) | 14 degrees | 1.6 s | 80 | 3.0 s | fastest, very wide curves, thick smoke |

An enemy has 100 health. A Phoenix is a good opening from far away, but a hard turn close by escapes it. A Sidewinder hits what turns in front of you.

The line at the bottom names the chosen missile, how many of it are left and what is missing for a launch:

| Word | Meaning |
|---|---|
| `NO LOCK` | nobody is chosen, press K |
| `NOT AHEAD` | turn towards the target |
| `TOO FAR` | get closer, or choose a missile that reaches further |
| `NO SIGHT` | a mountain is in the way |
| `LOCKING` | keep it there |
| `RELOADING` | wait a moment |
| `READY` | L or V launches one now |
| `EMPTY` | all missiles are gone |

The missiles hang on the aircraft, and each launch takes one away. The F-14 has two AIM-9 Sidewinders, three AIM-7 Sparrows and two AIM-54 Phoenix,
the F-16 has two AIM-9 Sidewinders and four AIM-120 AMRAAM. N chooses the next kind that is left. When the last one of a kind is gone, the
next kind follows by itself. Each kind has to lock on anew.

### Test encounters

```sh
cargo run --release -- --encounter a    # one enemy
cargo run --release -- --encounter b    # three
```

These are small fights to test the game, not missions. The corner at the top right names the goal and counts the enemies that are left. Destroy all of them to win:
the game says `ENCOUNTER WON`, nothing can hurt you any more except the ground, and you fly on until you press R or Enter (X or A). If you are shot
down or fly into something before that, the encounter is lost. That also counts if the last enemy goes down in the same moment. An enemy that flies into something counts
as destroyed. The start is the same every time. The enemies are too far away to be seen at first: press K and the bracket shows where the first one is.

R (X) begins anew at any time, also out of a pause. After a victory or a defeat Enter (A) does the same. In a pause Enter goes on.

Enemies fly the F-16 in dark desert brown, with the same flight model and limits as you. An enemy comes towards you, passes beside you, swings
from side to side in front of you for a few seconds and comes back. It stays above the ground and inside the map.

Enemies attack with the cannon and with missiles, but always with a warning. Their cannon is the same as yours. `ENEMY AIMING` at the top says from where, and a light grows at the
nose of the enemy. About a second later it says `UNDER FIRE`, and pink shots come for less than a second. Turn hard as soon as you see the warning, and
nearly all of them miss. Only one enemy attacks at a time, there is a pause after every attack, and none in the first six seconds. Each hit takes 8 of
your 100 health, so the thirteenth ends the flight. `HEALTH` above the speed shows what is left and turns red at 35 % or less. After a hit the edge of the
picture is red for half a second. The warning, the shots and every hit can also be heard.

Every hit also damages the part of the aircraft on the side it comes from, yours as well as that of an enemy, and a damaged part does its work less well. Nothing breaks
the controls completely, and R (X) repairs everything.

- **Engines:** less speed and climb. The F-14 flies on with one of its two engines. Without any engine, which for the F-16 is its only one, there is no afterburner, the aircraft slows down to
  its lowest speed, turns less hard and hardly climbs. The instruments say `NO THRUST` then.
- **Wings and controls:** a damaged wing weakens turns to its own side. Damaged controls weaken all of them, and the aircraft follows the stick more slowly.
- **Fuel:** once the fuel system is badly damaged, `FUEL LEAK` counts down 60 seconds. Then the engines stop: `NO FUEL`.
- **Avionics:** a lock takes longer. Without them there is none, and the line of the missile says `AVIONICS OFFLINE`.
- **Weapons:** the cannon fires more slowly. When they have failed, neither cannon nor missiles leave: `UNAVAILABLE`. Nothing is used up by trying, and flares always work.

You can see it on every aircraft: a damaged part has holes and soot, a badly damaged one smokes, and a failed one burns or sparks. Leaking fuel is a pale trail. The nozzle of a failed engine is
dark, a failed wing loses its flap, and pieces fly off when something breaks. A smoking enemy is therefore slower or fights less well.

The instruments say it as well:

- **The list below `HEALTH`** has a line for each engine, two in the F-14 and one in the F-16, and one more for every other part that is `DAMAGED`, `CRITICAL` or `FAILED`.
- **Warnings at the top** name what has just become worse, such as `ENGINE 1 FAILED`, `CONTROL DEGRADED`, `AVIONICS OFFLINE` or `WEAPON UNAVAILABLE`, the most urgent one first. After four seconds only
  the list keeps it. `PULL UP`, `FUEL LEAK` and `EMERGENCY` (no thrust any more) stay as long as they are true. Firing with weapons that have failed shows the reason again.
- **`RADIO`** above the line of the target says the most important thing in a few words. It can only be read so far, there are no voices.

White letters on red are a warning, orange ones on black a caution.

As soon as something is critical or has failed, two lines above the altitude say what you can still do:

- **`RUNWAY`** with its distance and direction. Bring the aircraft back to the airfield: two green gates stand at the ends of the runway then. Fly through one of them, not higher than its beam (270 ft on the altimeter), not faster than
  311 knots and along the runway, and hold that for a second and a half. Near the runway the line at the top says what is still missing: `NOT IN LINE`, `TOO HIGH`, `TOO FAST`, then `HOLD`. The way in from the sea in the west is
  free, in the east there are hills. The flight ends as `RECOVERED`, right where you are: there is no landing, and wheels do not matter. You can get there without an engine, too.
- **`EJECT`** ends the flight at any time, also with an intact aircraft. The first press only asks, and the question goes away after three seconds.

Both abort a test encounter that is not decided yet, which is neither a victory nor a defeat. An encounter that was won stays won. An enemy without an engine gives up after eight seconds and goes down; it counts as destroyed.

All of this is a rule of the game with made-up values, in the sections `combat` and `enemy` of `assets/config/tuning.ron`.

`MISSILE LOCK` means that an enemy aims a missile at you. A second and a half later it launches, the line turns into a red `MISSILE`, and a beep goes on
until the missile is gone. Press M or B (D-pad left) then: one press releases flares and chaff, and the missile flies to them instead of you. The line `FLARES` at the bottom
counts them. The F-14 has eight, the F-16 has six, and the next ones are ready after two seconds.

- They burn for two seconds and only lure a missile that is nearer than 900 m. So do not press at `MISSILE LOCK`, but a moment after `MISSILE` appears.
- A burst fools one missile, and it explodes there. If you press at the last moment, you are still close to that explosion and take a part of the damage.
- A hard turn in time or the afterburner away from it may be enough as well. A full hit takes 30 of 100 health.

Enemies do the same with your missiles, but each has only one burst, and needs a second and a half to notice a missile. Launched from far away, a missile is
lured off completely. From less than about 1000 m, or 1500 m head-on, the enemy is still near the explosion and loses a part of its health, and from very
close by the missile arrives before the flares. The second missile finds an enemy without any. Each enemy carries two Sidewinders, at its wing tips.
They are the same as yours, but in the hands of an enemy they are slower, turn wider and take less health, so that you can escape them.

Choosing, locking, cannon and missiles work as in target practice. How hard they are to fight is set by the attack values in the section `enemy` of `assets/config/tuning.ron`.

`--script tools/enemy.txt` and `--script tools/enemies.txt` bring the same enemies without victory and defeat, and the terminal prints a line whenever
one of them begins with something else.

## The two aircraft

| | F-14 (default) | F-16 |
|---|---|---|
| Top speed with afterburner | Mach 1.38 | Mach 1.21 |
| Acceleration | slower | about a fifth faster |
| Turning | tighter when slow, wings spread | tighter when fast |
| Rolls, loops, response | heavier | quicker, smaller loops |

They have separate flight values, taken from the differences between the real aircraft and scaled to the arcade
flight model: [docs/aircraft/flight-values.md](docs/aircraft/flight-values.md).

## Tuning

All flight, weapon, combat, gamepad, camera, light, graphics and sound values are in `assets/config/tuning.ron`, with comments. The flight
values exist twice, as `f14` and `f16`. The section `profiles` lists the guns and missiles, and for each aircraft its engines, whether it may start from a carrier,
its flares, the weapons it may carry, the slots for its missiles and what hangs in them at the start. A slot takes only missiles of its classes. Names of weapons are real, all values are made up.
Edit the file while the game runs and press R to apply everything except the `graphics` section,
which is read at start-up (only `damage_effects` applies after R as well). If the file contains an impossible value, the game keeps the values in use
and names the reason on the screen and in the terminal. For slower GPUs, set `antialiasing: 1` first. `damage_effects: 1` shows less smoke and fire, the damage itself stays the same. `clouds: 1` leaves half of the clouds, `clouds: 0` a clear sky. `volume` in the section `sound` sets
the loudness of everything, 0.0 is silent.

## Assets and licences

| Asset | Author | Licence |
|---|---|---|
| F-14 and F-16, flying and parked | made for this project | - |
| Gerald Ford aircraft carrier (rescaled) | [Uxman](https://sketchfab.com/Usman1684) | CC BY 4.0 |
| Ground textures | [Poly Haven](https://polyhaven.com) | CC0 |
| B612 Mono font | The B612 Project Authors | SIL OFL 1.1 |
| Sounds | made for this project by `tools/build_sounds.py` | - |

All of these allow commercial use. CC BY requires the attribution in
[`assets/CREDITS.md`](assets/CREDITS.md), which lists sources, links and changes. Everything else
is generated by the code.

## Test results

Tested on 2026-12-23 on Fedora 45 (Ryzen AI 9 HX 370) with scripted flights and simulated input.

Average frame rate at 1920x1080, release build, VSync off, **Radeon 890M** (measured with the
earlier, steeper camera; newer figures are in the [release record](docs/release/0.0.3.md)):

| Scene | Default (2x MSAA) | `antialiasing: 1` |
|---|---|---|
| Sea and carrier | 119 FPS | 133 FPS |
| Fjord | 99 FPS | 119 FPS |
| Forest and airfield | 78 FPS | 97 FPS |
| Town | 83 FPS | 99 FPS |
| High altitude | 108 FPS | 130 FPS |
| Mountains with afterburner | 69 FPS | 89 FPS |
| Orthographic camera | 97 FPS | 122 FPS |

| Check | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --all-targets` | clean |
| `cargo test` | 341 passed (2026-12-25) |
| Three hours of simulated fights with random input, pauses and restarts | no rule of the fight broken |
| Encounter A and B, played by a program with real key events | won, lost, paused and restarted, always the same number of entities after a restart |
| Encounter B at 1920x1080, everybody firing, with flares, VSync off, other programs running | 90 to 103 FPS on Radeon 890M, 119 to 132 FPS on RTX 5070 Laptop |
| Keyboard: every control in the running game | 12 of 12 passed; the cannon keys J and F, the target keys K and G, the missile keys L and V and M for the flares on 2026-12-24 |
| Gamepad: virtual Xbox 360 pad, plugged in and removed while playing | 12 of 12 passed, before restart moved to X; since then only automated tests |
| 24 scripted flights with both jets from the packed archive: loadout, parts, damage, warnings, runway, seat, encounters | no error, no flight ended twice |
| Collision with terrain, sea, carrier and tower, then restart | works |
| 24 restarts from turns, crashes, pauses and the map edge | same start and same number of entities each time |
| Fullscreen with VSync under Wayland (hidden KWin session) | steady 60 FPS |
| One minute of random input, camera switches and restarts | no errors, longest frame 16 ms, memory steady at about 850 MiB |
| NVIDIA RTX 5070 Laptop | runs, uses about 1.3 GB of graphics memory at 1920x1080 |
| Windows | code type-checks for Windows, **never built or started there** |

## Known limitations

- **The Radeon 780M was not available.** It is slower than the 890M used here, and on a busy laptop even that one does not hold a
  steady 60 FPS low above forest, town and mountains with the default settings ([figures](docs/sprint-04.5-report.md#stress-and-frame-times)).
  For slow graphics set `antialiasing: 1` and `damage_effects: 1`.
- Only one person has flown the game so far, in short sessions on the RTX 5070. The flight values of the F-16 are
  calculated from data of the real aircraft; no detailed feedback on them yet. No physical gamepad was tested.
- Only the fight can be heard. There is no engine sound, no wind and no music.
- Trees and town houses have no collision.
- You cannot land; touching the runway or the carrier deck counts as a crash. A damaged aircraft is brought back above the runway, not on it.
- Aircraft names, markings and trademarks were not legally reviewed for a commercial release.
