# THUNDERWAKE 0.0.2

Internal pre-alpha, not a public release. You fly an F-14 Tomcat over a mountainous coast. There are
no enemies, weapons, missions or sound yet.

## Start

Unpack the whole archive and run `./thunderwake` in its folder. The `assets` folder has to stay next to
the program.

- Linux, 64 bit, from about 2022 on (glibc 2.35: Ubuntu 22.04, Debian 12, Fedora 36), Wayland or X11
- a graphics card with a current Vulkan driver

| Option | Effect |
|---|---|
| `--windowed`, `--size 1600x900` | window instead of full screen |
| `--no-vsync` | uncapped frame rate |

With two graphics cards, `WGPU_ADAPTER_NAME=<part of the name> ./thunderwake` selects one.

## Controls

| Action | Keyboard | Gamepad |
|---|---|---|
| Turn | A / D or arrows | left stick |
| Climb / dive | S / W or arrow down / up | left stick back / forward |
| Faster / slower | E / Q | RT / LT |
| Afterburner | hold Shift | hold RB |
| Loop | Space | LB |
| Roll | A / D + Space | left stick + LB |
| Switch camera | C | Y |
| Pause | Esc | Start |
| Restart | R | X |
| Help, FPS display | H, F3 | D-pad down, up |
| Quit | F10 | - |

Touching the ground, the sea or a large building ends the flight; R starts a new one. Keys still held
during a restart do nothing until you release them. The game pauses when its window loses the focus.

## Known limitations

- Played on Fedora 45 only.
- No Windows version yet.
- Not tested: physical gamepads, Radeon 780M, flights longer than a few minutes.
- If the frame rate is too low, set `antialiasing: 1` in `assets/config/tuning.ron` and start again.
- Trees and town houses have no collision. You cannot land.
- From above, a dark rectangle can show at the end of the carrier's wake.

## Licences

Models, textures and fonts: `assets/CREDITS.md`. Rust libraries: `THIRD_PARTY_LICENSES.txt`.
