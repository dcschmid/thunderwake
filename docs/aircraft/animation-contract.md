# Aircraft animation contract

Applies from Sprint 03.4. It says which parts move, how far and in which direction. The formulas are the same as in
`angle()` in `tools/aircraft_kit.py`; `tools/check_aircraft.py` tests both files against them. Files, axes, pivots and
anchors are in [asset-contract.md](asset-contract.md).

![All poses](animation-poses.jpg)

The same as a film of 22 seconds: [animation-preview.mp4](animation-preview.mp4). Both were made in Blender. The game uses the
same formulas since 03.5 (`Part::rotation` in `src/aircraft.rs`).

## Mechanism

- **All parts are moved by the game**, with a local rotation per node, by `animate` in `src/aircraft.rs`.
  The GLB files contain no animation clips, so nothing can work against the game.
- The `.blend` files contain one clip each, `f14_preview` and `f16_preview` (24 frames per second, starts and ends neutral, a
  marker names every pose). They are only for looking at the movement and are not exported.
- Only the nodes below move, and they only rotate. The spoilers are children of the wings and sweep with them. `body`, the anchors and the aircraft entity are never animated: no root
  motion, no scaling, no effect on flight or collision.

## Parameters

| Parameter | Range | Meaning | Neutral |
|---|---|---|---|
| `sweep` | 0 to 1 | F-14 only: 0 = wings at 20 degrees (front), 1 = 68 degrees (rear) | 0 |
| `pitch` | -1 to 1 | +1 = nose up | 0 |
| `roll` | -1 to 1 | +1 = roll to the right | 0 |
| `yaw` | -1 to 1 | +1 = nose to the right | 0 |

They are visual values for an arcade game, not flight data. Clamp them to their range before use.

## Nodes

`side` is +1 for `_r` and -1 for `_l`. Angles are in radians, axes are local glTF axes, which are the same in Bevy.

| Asset | Node | Axis | Angle | Largest angle |
|---|---|---|---|---|
| `f14` | `wing_l`, `wing_r` | Y | `-side * 0.8378 * sweep` | 48 degrees |
| `f14` | `stab_l`, `stab_r` | X | `-(0.25 * pitch + side * 0.15 * roll) * (1 - 0.5 * sweep)` | ±0.40, ±0.20 with swept wings |
| `f14` | `rudder_l`, `rudder_r` | Y | `0.35 * yaw` | ±0.35 |
| `f14` | `spoiler_l`, `spoiler_r` | X | `-0.8 * max(side * roll, 0) * (1 - sweep)` | 0.8 upwards, closed with swept wings |
| `f16` | `stab_l`, `stab_r` | X | `-(0.25 * pitch + side * 0.15 * roll)` | ±0.40 |
| `f16` | `flaperon_l`, `flaperon_r` | X | `-side * 0.35 * roll` | ±0.35 |
| `f16` | `slat_l`, `slat_r` | X | `-0.44 * max(pitch, 0)` | 0.44, leading edge down |
| `f16` | `rudder` | Y | `0.35 * yaw` | ±0.35 |

What must be visible: nose up = both rear edges of the stabilators rise. Roll to the right = rear edges rise on the
right and sink on the left, and the spoiler opens on the right wing only. Nose to the right = rear edges of the rudders go right.
Nose up = the leading edges of the F-16 wing sink. They never rise.

The factors 0.25, 0.15 and 0.35 may be tuned. The clearance was checked up to the largest angles in the table.
**Keep the factor `(1 - 0.5 * sweep)`**: without it the F-14 stabilators come within 4 cm of the swept wings, with it the
distance is 33 cm.

## Neutral pose

`rotation = rest * rotation_about_axis(angle)`. `rest` is the rotation the node has after loading. Store it once and always
start from it. Never turn the current rotation further, that would drift.

| Node | `rest` (x, y, z, w) |
|---|---|
| `f14` `rudder_l` / `rudder_r` | (0.2508, ±0.0109, ±0.0422, 0.9671), + for left |
| `f16` `rudder` | (0.2970, 0, 0, 0.9549) |
| `f16` `flaperon_l` / `flaperon_r` | (0.0002, ±0.0850, ±0.0028, 0.9964), + for left |
| `f14` `spoiler_l` / `spoiler_r` | (0.0005, ±0.0873, ±0.0063, 0.9962), + for left |
| `f16` `slat_l` / `slat_r` | (0.0007, ±0.3002, ±0.0022, 0.9539), + for left |
| all others | no rotation |

## Smoothing and reset

- Ease every parameter towards its target: `value += (target - value) * (1 - exp(-rate * dt))`. Rates: `sweep` 2.2 per
  second, the others 10 per second. An interrupted movement then simply continues from where it is.
- Without input `pitch`, `roll` and `yaw` return to 0.
- On restart set `pitch`, `roll` and `yaw` to 0 and `sweep` to the value for the start speed **at once**, without easing.
  `reset` in `src/effects.rs` does this.

## What drives the parameters

Implemented in `Pose::wanted` in `src/aircraft.rs`. All values are clamped to their range and then eased. The simulation never reads
them.

| Parameter | Source |
|---|---|
| `sweep` | F-14: speed, 0 at 180 m/s, 1 at 330 m/s. F-16: always 0 |
| `pitch` | `1.4 * climb_velocity + 0.64 * abs(turn)`; 1 during a loop |
| `roll` | `0.32 * turn_velocity`; during a roll its direction, 1 or -1 |
| `yaw` | `0.3 * turn` |

A pause stops the movement, because game time stands still. A crash hides the whole aircraft until the restart.

`v0.0.2` lowered the right rear edge when the jet rolled right. That was wrong and is corrected since 03.5.

To look at a single pose, use a script (format in `tools/tour.txt`): `pose` sets the speed and with it the sweep, `input` moves the
controls, `shot` saves a picture.

## Not animated

Slats and flaps of the F-14, air brakes of the F-16, nozzle petals, landing gear, canopy. They are painted or fixed.
The spoilers of the F-14 and the leading-edge flaps of the F-16 move since the polish in 03.7.

## Check

    blender -b --factory-startup -P tools/check_aircraft.py -- art/aircraft/f14/f14.glb
    blender -b --factory-startup -P tools/check_aircraft.py -- art/aircraft/f16/f16.glb

It takes about 10 seconds per aircraft and ends with an error code if something is wrong. It covers names, parents, rest pose,
the preview clip, mirrored sides, directions, clearance, holes and overlapping faces in all end poses.
