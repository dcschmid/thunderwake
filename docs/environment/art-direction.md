# The world of THUNDERWAKE: art direction and level

The base for all packages of Sprint 05: what the world is, how big it is, how it should look, and what is only there for now. The packages
that follow change how the world looks. They do not move the places, ways and limits of this page without a reason in their report.

**Decision:** the coast that is there since Sprint 02 stays, and there is one map. It already has everything the sprint asks for: open sea,
islands, a coast, mountains, valleys, an airfield, buildings and a carrier. Flight, camera, fights and the way back to the runway were tested
and approved on it. The place is made up. It copies no real coast and no level of another game.

![The map with its ways and limits](map.jpg)

North is up. The picture shows 24.6 x 24.6 km, one pixel is 24 m. It is drawn from the height function of the game by `tools/draw_map.sh`.

## Axes, scale and limits

| | Value | Where |
|---|---|---|
| Axes | x to the east, y up, z to the **south**. Heading 0 is north, 90 east | `src/flight.rs` |
| Unit | 1 unit is 1 m. 100 m/s are shown as 194 kt | |
| Detailed map | 12,288 m from the middle to each side, one height every 12 m | `src/terrain.rs` |
| Flying area | a circle of 11,200 m. Beyond it the autopilot turns back | `play_radius` |
| Ceiling | 3200 m above the sea | `ceiling` |
| Highest land in the flying area | 1986 m at (2412, -10932) | test `look_at_the_map` |
| Land and sea in the flying area | 51 % and 49 % | the same |
| Start | (-1385, 5700), 135 m, 190 m/s, heading 0 | `START_POSITION` |
| Enemies of the encounters | A: (-1385, 450, -100), coming south. B: two more within 1200 m of it | `src/encounter.rs` |
| Speed | F-14 105 to 285 m/s, afterburner 470. F-16 115 to 285, afterburner 410 | `tuning.ron` |

At 190 m/s it takes 9 s from the start to the middle of the circle of the carrier, 28 s to the mouth of the fjord, 38 s to the airfield and
79 s in a straight line to the pass.

## The camera decides what counts

| View | Values | What follows |
|---|---|---|
| Behind the aircraft, the normal one | 12° from above, 46 m behind the F-14, opening angle 60° (70° with afterburner) | The horizon is always seen. Outlines of mountains, coast and landmarks count more than small things on the ground |
| From above, only an overview | 46° from above, 220 m of the world from top to bottom, up to 420 m | Shows only what is directly below. The ground needs shapes of 20 to 100 m, or nobody sees that the aircraft moves |

At 285 m/s the ground passes at 285 m in a second. Whatever is smaller than about 5 m is not seen from a normal height and is not worth a model.

## Three zones, each with its own outline

| Zone | What it looks like | Landmarks |
|---|---|---|
| **The bay** in the south | Open water with ten islands, wide sky. Room for fights | the carrier, the lighthouse on its small island, the steep east island (540 m) |
| **The coastal plain** in the middle | Flat, forest and meadows, a long beach | the runway with its lights, the tower, three places with houses |
| **Fjord and mountains** in the north | Water between walls, then rock and snow up to 1986 m | the bends of the fjord, the side arm, the pass, the green valley behind it |

Who is lost finds the way by one rule: the sea is south, the mountains are north, and the airfield is between them.

## Ways

| Way | On the map | Length | Narrowest place, 200 m above its floor |
|---|---|---|---|
| Start to the fjord | white | 3.8 km | open sea |
| Fjord, pass and the valley behind the airfield | yellow | 24.8 km | 670 m at (-1270, -8500) |
| Side arm to the west | light blue | 8.5 km | 620 m at (-4740, -3380) |

A full turn needs 470 to 490 m at the speed of the start, 860 to 930 m at full throttle and 1420 to 2150 m with afterburner. So at the speed of the
start both aircraft can turn around **anywhere** in the valleys, and nobody can be trapped. At full throttle the narrow places need a climb. No way
ends at a wall: both lead back to the sea or to the plain.

Rules for everything that is added:

- Nothing solid in the ways, over the bay in front of the start, around the enemies' start places or in the lane above the runway.
- Two tests guard this for the land: `the_valleys_are_open_and_wide_enough_to_turn_around` and
  `the_start_is_free_and_the_mountains_stay_below_the_ceiling`.
- Mountains stay at least 1000 m below the ceiling, so there is always a way over them.

### The edge

The autopilot only turns. **Climbing stays with the pilot**, and the line `LEAVING AREA - TURNING BACK` says what happens. Over the sea and the plain this is
harmless. In the north the circle runs through high mountains, and whoever crosses it low has to pull up, as anywhere else in the mountains.

The F-14 at full throttle, 1800 flights over the edge in all directions, lost to the ground within six seconds:

| Height above the ground | Straight on, no autopilot | Autopilot, hands off | Autopilot, stick back at the warning |
|---|---|---|---|
| 100 m | 694 | 739 | 385 |
| 300 m | 499 | 525 | 140 |
| 600 m | 295 | 296 | 21 |

So the autopilot is hardly more dangerous than flying on, and pulling up saves most flights. Nearly all that are lost with the stick back hit within two seconds, because the
mountain was right in front of them already.

This is why the limits stay as they are. The numbers come from `cargo test look_at_the_map -- --ignored --nocapture`.

## Solid and not solid

| Solid: touching it is the end | Not solid: one flies through |
|---|---|
| ground and sea, at every place | trees |
| tower and hangars of the airfield | houses and church towers, barracks, fuel tanks, radar dome, vehicles |
| lighthouse | parked aircraft |
| hull and island of the carrier | gates above the runway, clouds, smoke |

So no decoration ends a flight by surprise. All of it stands on ground that is solid.

## How it should look

**Believable and a little idealised, like a film shot on a clear late afternoon.** Real proportions and materials, calm colours, strong depth. Not low-poly on purpose,
and not a photograph: shapes are clear enough to be read at 285 m/s.

### Colours

The average of each surface before light, as the shader has it today. New surfaces and models are chosen to fit between them.

| | | | |
|---|---|---|---|
| meadow `#45562b` | dry grass `#6c673f` | high meadow `#676348` | forest `#2d3b22` |
| rock `#716c66` to `#5f5e5e` | sand `#ad9d80` | snow `#dadfe7` | cleared land `#545e37` |
| deep water `#0d2938` to `#123442` | shallow water `#3f7c77` | foam `#ced7da` | |

- Nature is muted. **Strong colours belong to the game:** the marks of targets, warnings, tracers, fire and afterburner. No red, orange or bright green on large
  surfaces.
- The aircraft are grey. The ground below them is darker or clearly more coloured, never the same grey over a wide area.

### Light

- One sun from the west-south-west (bearing 240°), 34° high. It gives side light on the way north, which is where the flight begins, and long shadows in the valleys.
- Shadows of the mountains are calculated once, shadows of clouds drift over land and sea. Valleys in the shade stay readable.
- The view into the sun is bright over the water. It must not hide a target or an instrument.

### Depth

| Layer | Distance | What it does |
|---|---|---|
| Near | to 2 km | shows speed: trees, waves, texture of the ground |
| Middle | 2 to 8 km | shows the way: coast, valleys, landmarks, targets (they can be chosen up to 6 km) |
| Far | 8 to 40 km | shows direction: rows of mountains, each paler and bluer than the one in front |
| Sky | behind it | bright at the horizon, darker above, small clouds between 1050 and 1750 m |

The horizon is always a clear line or a clear ridge. Haze separates the layers and never swallows a target within 6 km.

## Only there for now

| What | What is wrong with it | Replaced or decided in |
|---|---|---|
| Land beyond the detailed map | one height every 384 m: angular beaches, a straight coast, no trees behind a straight line, and in the north smooth white domes instead of rock | 05.2 |
| The same land when somebody hits it | the crash asks the exact height, the picture shows the coarse one. Only the F-14 with afterburner gets there, for about 100 m, before the autopilot has turned it | 05.2 |
| Thin yellow line in front of distant mountains | sand of the coarse land, seen from the side | 05.2 |
| Trees | one kind, cones with five sides | 05.3 |
| Houses, barracks, tower, hangars | plain boxes with roofs | 05.3 |
| Aircraft parked on carrier and airfield | an older F-14 with another paint than ours | 05.3 |
| Carrier | a model of somebody else (CC BY 4.0, listed in `assets/CREDITS.md`) that circles slowly. The plan of the sprint asks for an own one that does not move | 05.3 |
| End of the wake of the carrier | a dark rectangle in some views | 05.3 |
| Sky, haze, the bright water in the south-west | a first setting | 05.4 |
| Clouds | one simple kind | 05.5 |

## The test flight

`tools/environment.txt` is the one test flight of the sprint. It is flown again unchanged in 05.6, 05.7 and 05.8, so that pictures and numbers can be compared.

```sh
cargo run --release -- --size 1920x1080 --no-vsync --aircraft f14 --script tools/environment.txt --out screenshots/environment
```

| Seconds | Leg | What is flown | What to look at |
|---|---|---|---|
| 0 | `bay` | from the start straight north, 190 m/s, 135 m high | carrier, horizon, water |
| 6.5 | `airfield` | low above the forest to the runway | trees, buildings, speed near the ground |
| 12.5 | `town` | inland along the edge of the town, 260 m high | forest, plain, rows of mountains |
| 18.5 | `fjord` | through the first two bends, 285 m/s | walls, shade, coast, turns |
| 29.5 | `pass` | from the end of the fjord to the pass, full throttle | narrowest place, rock, shadows |
| 38 | `mountains` | climb with afterburner to 1900 m | peaks, snow, wide opening angle |
| 44 | `islands` | the tightest turn at full throttle, 45° of lean | horizon and islands from every side |
| 52.5 | `edge` | out over the edge in the east until the autopilot has turned back | land beyond the map, view into the sun |
| 62 | `high` | over the coast at 2800 m | clouds, distant land, haze |
| 68 | `above_airfield`, `above_pass` | the view from above | ground from above |
| 77 | `paused`, `restarted` | turn with afterburner, pause, two restarts | the same number of entities after both restarts |

Each leg starts at a fixed place, so a leg is the same however fast the computer is. The first second of a leg is not measured. The numbers of the first run are in the
[report of the sprint](../sprint-05-report.md#baseline).
