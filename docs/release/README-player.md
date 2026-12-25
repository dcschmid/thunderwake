# THUNDERWAKE 0.0.5-dev.45.2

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
| Switch camera | C | Y |
| Pause | Esc | Start |
| Restart | R | X |
| After a victory or defeat: again | R or Enter | X or A |
| Help, FPS display | H, F3 | D-pad down, up |
| Quit | F10 | - |

Touching the ground, the sea or a large building ends the flight. Keys still held during a restart do nothing until you release them. The
game pauses when its window loses the focus.

## Fighting

Shoot down every enemy to win. If you are shot down or fly into something before that, the encounter is lost.

1. **Find:** the enemies are too far away to be seen at first. K shows where the nearest one is.
2. **Lock:** keep it ahead of you and closer than 3000 m (1.6 NM) for a second, until `LOCKED` appears.
3. **Shoot:** L launches a missile. Three full hits bring an enemy down. You have seven in the F-14 and six in the F-16, and the cannon never runs out. From far away an enemy lures the
   first missile off with flares; from close by that does not help it.

Enemies always warn before they attack:

- `ENEMY AIMING`, then `UNDER FIRE`: the cannon. Turn hard at once.
- `MISSILE LOCK`, then a red `MISSILE` and a beep: a missile is on its way. Press M a moment **after** `MISSILE` appears, not before: flares
  burn only two seconds. You have six.

`HEALTH` above the speed shows what is left.

## The two aircraft

- **F-14:** faster with the afterburner (Mach 1.38), turns tighter when slow, reacts more heavily. Its wings sweep back with speed.
- **F-16:** Mach 1.21, picks up speed faster, turns tighter when fast, rolls and loops more quickly.

Both have an M61A1 Vulcan and missiles that can be seen on the aircraft: the F-14 two AIM-9 Sidewinders, three AIM-7 Sparrows and two AIM-54 Phoenix, the
F-16 two AIM-9 Sidewinders and four AIM-120 AMRAAM. All kinds still fly and hit alike. All values are in `assets/config/tuning.ron`, those of weapons and what
each aircraft carries in the section `profiles`. A `tuning.ron` of an older version does not fit any more. Edit the file while the game runs and press R to apply them; `volume` sets
the loudness, 0.0 is silent.

## Known limitations

- Played on Fedora 45 only. No Windows version yet.
- Not tested: physical gamepads, Radeon 780M.
- If the frame rate is too low, set `antialiasing: 1` in `assets/config/tuning.ron` and start again.
- The game ends when the graphics memory is full. It needs about 1.1 GB at 1920x1080.
- The aircraft and the encounter are chosen with an option only. There is no menu yet.
- Only the fight can be heard: no engine, no wind, no music.
- Enemies are hard to see from more than about 600 m. The bracket of the target shows where they are.
- The parked F-14s on the airfield and the carrier are still an older model with other colours.
- Trees and town houses have no collision. You cannot land.
- From above, a dark rectangle can show at the end of the carrier's wake.
- A thin, faint yellow line can show in front of the distant mountains.

## Licences

Models, textures, sounds and fonts: `assets/CREDITS.md`. Rust libraries: `THIRD_PARTY_LICENSES.txt`.
