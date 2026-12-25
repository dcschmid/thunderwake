# THUNDERWAKE 0.0.5-dev.45.9

Internal development build, not a public release. You fly an F-14 Tomcat or an F-16 Fighting Falcon over a mountainous coast, alone or against
enemies that shoot back. There are no missions, no menu and no music yet.

## Start

Unpack the whole archive and run the program in its folder. The `assets` folder has to stay next to it.

```sh
./thunderwake                    # free flight without enemies
./thunderwake --encounter a      # fight against one enemy
./thunderwake --encounter b      # fight against three
```

- Linux, 64 bit, from about 2022 on (glibc 2.35: Ubuntu 22.04, Debian 12, Fedora 36), Wayland or X11
- a graphics card with a current Vulkan driver
- the ALSA library (`libasound2` or `alsa-lib`), part of every usual desktop. Without a sound device the game runs silently

| Option | Effect |
|---|---|
| `--aircraft f16` | fly the F-16; without it you fly the F-14 |
| `--encounter a`, `--encounter b` | one enemy or three |
| `--windowed`, `--size 1600x900` | window instead of full screen |
| `--no-vsync` | uncapped frame rate |

With two graphics cards, `WGPU_ADAPTER_NAME=<part of the name> ./thunderwake` selects one. Under X11 choose only the
card that draws the desktop; with the other one the game stops at the start. Wayland has no such limit.

## Controls

| Action | Keyboard | Gamepad |
|---|---|---|
| Turn | A / D or arrows | left stick |
| Climb / dive | S / W or arrow down / up | left stick back / forward |
| Faster / slower | E / Q | RT / LT |
| Afterburner | hold Shift | hold RB |
| Loop | faster than 500 knots, hold S for a good second | the same, left stick all the way back |
| Roll | A / D + Space | left stick + LB |
| Cannon | hold J or F | hold B |
| Choose a target, next target | K or G | press the right stick |
| Missile at the locked target | L or V | D-pad right |
| Another kind of missile | N | Back (Select) |
| Flares and chaff | M or B | D-pad left |
| Eject | Backspace twice within three seconds | press the left stick twice |
| Switch camera | C | Y |
| Pause | Esc | Start |
| Restart | R | X |
| After the end of a flight or a victory: again | R or Enter | X or A |
| Help, FPS display | H, F3 | D-pad down, up |
| Quit | F10 | - |

Touching the ground, the sea or a large building ends the flight. Keys still held during a restart do nothing until you release them. The
game pauses when its window loses the focus.

## Fighting

Shoot down every enemy to win. If you are shot down or fly into something before that, the encounter is lost. If you leave it before, it is aborted.

1. **Find:** the enemies are too far away to be seen at first. K shows where the nearest one is.
2. **Lock:** keep it ahead of you and in range for about a second, until `LOCKED` appears. Until then the line below says what is missing: `NOT AHEAD`,
   `TOO FAR`, `NO SIGHT` (a mountain is in the way) or `LOCKING`.
3. **Shoot:** L launches a missile. You have seven in the F-14 and six in the F-16, and the cannon never runs out. From far away an enemy lures the
   first missile off with flares; from close by that does not help it.
4. **Choose:** N takes the next kind. Each kind has to lock on anew. An enemy has 100 health.

| Missile | Locks up to | Damage | Good for |
|---|---|---|---|
| Sidewinder | 1.5 NM | 40 | close by: locks quickly and far off the nose, turns hard |
| Sparrow (F-14) | 2.2 NM | 60 | a hard hit at medium range |
| AMRAAM (F-16) | 2.2 NM | 50 | medium range, locks and reloads faster than the Sparrow |
| Phoenix (F-14) | 3.0 NM | 80 | an opening from far away; slow to lock, and a hard turn escapes it |

These numbers are made up for the game.

Enemies always warn before they attack:

- `ENEMY AIMING`, then `UNDER FIRE`: the cannon. Turn hard at once.
- `MISSILE LOCK`, then a red `MISSILE` and a beep: a missile is on its way. Press M a moment **after** `MISSILE` appears, not before: flares
  burn only two seconds. You have eight in the F-14 and six in the F-16.

`HEALTH` above the speed shows what is left.

Each hit also damages what is on its side, on your aircraft and on that of an enemy:

| Damaged | Effect |
|---|---|
| Engine | slower, less climb. Without any engine (`NO THRUST`) you can only fly slowly and level: the F-14 has two, the F-16 one |
| Wing, controls | weaker turns, for a wing only to its side; with damaged controls it also reacts later |
| Fuel | `FUEL LEAK` counts down 60 seconds, then the engines stop (`NO FUEL`) |
| Avionics | locks take longer, at last none (`AVIONICS OFFLINE`); the cannon still works |
| Weapons | the cannon fires more slowly, at last nothing leaves (`UNAVAILABLE`); flares always work |

The list below `HEALTH` has a line for each engine and for every damaged part. At the top the game warns of what has just become worse, the most urgent first: `PULL UP`, then
`EMERGENCY` (no thrust any more), then what has failed. `WEAPON UNAVAILABLE` or `AVIONICS OFFLINE` after pressing a button is the reason why nothing leaves. `RADIO` says the
most important thing in a few words, so far only in writing.

You can see it from outside: soot on what is damaged, smoke from what is badly damaged, fire or sparks where something has failed, and a pale trail of leaking fuel.

## With a damaged aircraft

As soon as something is critical or has failed, two lines above the altitude say what you can still do. R repairs everything and starts again at any time.

- **`RUNWAY`** shows how far the airfield is and on which side. Two green gates stand there now. Fly through one of them: along the runway, not higher than the beam (270 ft on the altimeter) and not faster than 311 knots,
  and hold that for a second and a half. The line at the top says what is still missing. Come in from the sea in the west, there are hills in the east. The flight ends as `RECOVERED`; you do not have to land.
- **`EJECT`**: press Backspace (left stick) and once more within three seconds. This works at any time and ends the flight.
- An enemy without an engine gives up after a few seconds and goes down. It counts as destroyed.

## The two aircraft

- **F-14:** faster with the afterburner (Mach 1.38), turns tighter when slow, reacts more heavily. Its wings sweep back with speed.
- **F-16:** Mach 1.21, picks up speed faster, turns tighter when fast, rolls and loops more quickly.

Both have an M61A1 Vulcan and missiles that can be seen on the aircraft: the F-14 two AIM-9 Sidewinders, three AIM-7 Sparrows and two AIM-54 Phoenix, the
F-16 two AIM-9 Sidewinders and four AIM-120 AMRAAM. All values are in `assets/config/tuning.ron`, those of weapons and what
each aircraft carries in the section `profiles`. A `tuning.ron` of an older version does not fit any more. Edit the file while the game runs and press R to apply them; `volume` sets
the loudness, 0.0 is silent.

## Known limitations

- Played on Fedora 45 only. No Windows version yet.
- Not tested: physical gamepads, Radeon 780M.
- If the frame rate is too low, set `antialiasing: 1` and then `damage_effects: 1` in `assets/config/tuning.ron` and start again.
- The game ends when the graphics memory is full. It needs about 1.1 GB at 1920x1080.
- The aircraft and the encounter are chosen with an option only. There is no menu yet.
- Only the fight can be heard: no engine, no wind, no music, no voices. Warnings about damage are silent.
- If the sound device goes away during the game, it goes on silently until the next start.
- Enemies are hard to see from more than about 600 m. The bracket of the target shows where they are.
- The parked F-14s on the airfield and the carrier are still an older model with other colours.
- Trees and town houses have no collision. You cannot land, touching the runway is a crash.
- From above, a dark rectangle can show at the end of the carrier's wake.
- A thin, faint yellow line can show in front of the distant mountains.

## Licences

Models, textures, sounds and fonts: `assets/CREDITS.md`. Rust libraries: `THIRD_PARTY_LICENSES.txt`.
