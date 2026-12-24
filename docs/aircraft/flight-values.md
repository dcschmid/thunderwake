# Flight values of the two aircraft

Since Sprint 03.5 each aircraft has its own complete set of flight values: `flight.f14` and `flight.f16` in
`assets/config/tuning.ron`. Daniel asked for this on 2026-12-23: the two should fly as differently as the real ones.

Both use the same arcade flight model (`FlightState::step` in `src/flight.rs`). It has no angle of attack, stall, weight or fuel, and
the jets turn far faster than real ones. So the values do not copy real numbers. They copy the **ratio** between the two aircraft.

- **The F-14 keeps the values Daniel approved after flying them.** Nothing about it has changed.
- **The F-16 is derived from the F-14** with the ratios below.
- The F-16 values are calculated and checked by scripts. **Nobody has judged by hand yet how they feel.**

## Real differences

| | F-14 | F-16 | Source |
|---|---|---|---|
| Top speed at altitude | Mach 2.34 | Mach 2.05 | [Wikipedia F-14][w14], [Wikipedia F-16][w16] |
| Load limit | 7.5 g (6.5 g in service) | 9 g | same |
| Thrust to weight, 50 % internal fuel | 1.02 | 1.24 | same |
| Roll rate | about 180 degrees/s | 308 degrees/s, highest rate the pilot can command | F-16: [NASA TP-1538][nasa]. F-14: [quick reference sheet][qrg], weak source |
| Better sustained turn | below about Mach 0.65 | above it | search summary of flight simulator forums, weak source, see below |
| Wing | swings from 20 to 68 degrees | fixed | [Wikipedia F-14][w14] |

Weak source means: no test report or manual was found for it, and better data may change the line. The roll rate sheet was only seen as
a search preview. The forum pages behind the Mach 0.65 could not be opened. What points in the same direction is the preview of a
[chart discussion][chart]: both turn at almost the same rate, about 14 degrees/s, and the F-16 does it at a higher speed.

[w14]: https://en.wikipedia.org/wiki/Grumman_F-14_Tomcat
[w16]: https://en.wikipedia.org/wiki/General_Dynamics_F-16_Fighting_Falcon
[nasa]: https://ntrs.nasa.gov/citations/19800005879
[qrg]: https://www.letsflyvfr.com/wp-content/uploads/2025/06/Grumman-F-14-Tomcat.pdf
[chart]: https://www.reddit.com/r/hoggit/comments/avuh86/a_chart_showing_at_what_speed_and_at_which_turn/

## What became of them

| Value | F-14 | F-16 | Reason |
|---|---|---|---|
| `afterburner_speed` | 470 m/s | 410 m/s | 2.05 / 2.34 |
| `min_speed` | 105 m/s | 115 m/s | no swing wing for slow flight; the size of the step is an estimate |
| `acceleration` | 48 | 58 | 1.24 / 1.02 |
| `afterburner_acceleration` | 105 | 128 | 1.24 / 1.02 |
| `turn_drag` | 20 | 16 | 1.02 / 1.24: more thrust left over in a turn |
| `turn_rate_slow` | 70 | 54 | both curves cross at Mach 0.65 (221 m/s) ... |
| `turn_rate_fast` | 25 | 33 | ... and the F-16 turns 9 / 7.5 as fast at its top speed |
| `pitch_response` | 3.4 | 4.1 | 9 / 7.5 |
| `loop_duration` | 3.2 s | 2.7 s | 7.5 / 9 |
| `loop_speed` | 257 m/s | 257 m/s | equal: 500 knots, a number to remember. Slower than that a full pull only climbs |
| `turn_response` | 8.5 | 13 | 1.5; the full ratio 1.7 was softened for keyboard control |
| `roll_duration` | 1.0 s | 0.65 s | the same |

Everything else is equal on purpose: start, speed without afterburner, climb and dive angles, brakes, ceiling, lean in the picture, crash
distance and map edge. They belong to the game or the camera, or no usable difference was found.

## Result

Measured with `cargo test --locked flight_baseline -- --ignored --nocapture`:

| | F-14 | F-16 |
|---|---|---|
| 190 to 285 m/s with afterburner | 0.99 s | 0.83 s |
| 190 to 400 m/s with afterburner | 2.08 s | 1.98 s |
| Half circle from the lowest speed | 2.81 s, 174 m wide | 3.48 s, 245 m wide |
| Half circle from 190 m/s | 3.91 s, 410 m wide | 4.12 s, 453 m wide |
| Half circle from 285 m/s | 5.16 s, 843 m wide | 4.83 s, 815 m wide |
| Half circle at top speed | 7.34 s, 2090 m wide | 5.58 s, 1396 m wide |
| Speed left after a full circle from 285 m/s | 266 m/s | 273 m/s |
| Stick to 90 % of the turn rate | 0.46 s | 0.30 s |
| Stick to 90 % of the climb angle | 1.15 s | 0.95 s |

In short: the F-14 is the fast, heavy one that turns tightly when slow and has to be flown ahead. The F-16 reacts at once, picks up speed
faster and holds it in turns, but is outrun at the top end and outturned at low speed.

`the_two_aircraft_differ_like_the_real_ones` in `src/flight.rs` keeps these differences in place.

## Changing them

Edit the set of the aircraft in `tuning.ron` and press R. A mistake in either set is refused and named with its aircraft.
