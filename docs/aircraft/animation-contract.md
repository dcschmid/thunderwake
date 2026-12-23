# Aircraft animation contract

Applies from Sprint 03.4. It says which parts move, how far and in which direction. The formulas are the same as in
`angle()` in `tools/aircraft_kit.py`; `tools/check_aircraft.py` tests both files against them. Files, axes, pivots and
anchors are in [asset-contract.md](asset-contract.md).

![All poses](animation-poses.jpg)

The same as a film of 22 seconds: [animation-preview.mp4](animation-preview.mp4). Both were made in Blender. **The game does
not use these files and formulas yet**, that is part of 03.5.

## Mechanism

- **All parts are moved by the game**, with a local rotation per node, as `animate_aircraft` in `src/effects.rs` does today.
  The GLB files contain no animation clips, so nothing can work against the game.
- The `.blend` files contain one clip each, `f14_preview` and `f16_preview` (24 frames per second, starts and ends neutral, a
  marker names every pose). They are only for looking at the movement and are not exported.
- Only the nodes below move, and they only rotate. `body`, the anchors and the aircraft entity are never animated: no root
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
| `f16` | `stab_l`, `stab_r` | X | `-(0.25 * pitch + side * 0.15 * roll)` | ±0.40 |
| `f16` | `flaperon_l`, `flaperon_r` | X | `-side * 0.35 * roll` | ±0.35 |
| `f16` | `rudder` | Y | `0.35 * yaw` | ±0.35 |

What must be visible: nose up = both rear edges of the stabilators rise. Roll to the right = rear edges rise on the
right and sink on the left. Nose to the right = rear edges of the rudders go right.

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
| all others | no rotation |

## Smoothing and reset

- Ease every parameter towards its target: `value += (target - value) * (1 - exp(-rate * dt))`. Proposed rates: `sweep` 2.2 per
  second (as today), the others 10 per second. An interrupted movement then simply continues from where it is.
- Without input `pitch`, `roll` and `yaw` return to 0.
- On restart set `pitch`, `roll` and `yaw` to 0 and `sweep` to the value for the start speed **at once**, without easing.
  `reset` in `src/effects.rs` already does this for the wings.

## Proposal for 03.5

| Parameter | Existing source in the game |
|---|---|
| `sweep` | `wing_sweep(speed)`: 0 at 180 m/s, 1 at 330 m/s |
| `pitch` | `climb_velocity` and `load()`, as today; loops +1 |
| `roll` | `turn_velocity`; during a roll its direction |
| `yaw` | a small share of `turn` |

**Two things in `animate_aircraft` do not fit the new files:**

1. **The stabilators roll the wrong way today.** `roll - pitch` lowers the right rear edge when the jet rolls right. It must
   rise. The formula above has the correct sign.
2. The current model stores its wings at 68 degrees, the new one at 20 degrees. `WING_TRAVEL * (1 - sweep)` has to be replaced.

## Not animated

Slats, flaps and spoilers of the F-14; leading-edge flaps and air brakes of the F-16; nozzle petals, landing gear, canopy.
They are painted or fixed. The spoilers would be the real roll control of the F-14, here the stabilators do that alone.

## Check

    blender -b --factory-startup -P tools/check_aircraft.py -- art/aircraft/f14/f14.glb
    blender -b --factory-startup -P tools/check_aircraft.py -- art/aircraft/f16/f16.glb

It takes about 10 seconds per aircraft and ends with an error code if something is wrong. It covers names, parents, rest pose,
the preview clip, mirrored sides, directions, clearance, holes and overlapping faces in all end poses.
