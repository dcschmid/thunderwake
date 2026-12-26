# The world of THUNDERWAKE: art direction and level

The base for all packages of Sprint 05 (written in 05.1, land and materials as of 05.2, landmarks and scenery as of 05.3, light and sky as of 05.4, clouds and wind as of 05.5): what the world is, how big it is, how it should look, and what is only there for now. The packages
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
| Land around it | to 24,576 m, one height every 24 m, with trees as far as they can be seen. Nobody gets there, except for the first 121 m | the same |
| Land at the horizon | to 34,560 m, one height every 384 m. At least 12 km away from everybody | the same |
| Flying area | a circle of 11,200 m. Beyond it the autopilot turns back | `play_radius` |
| Ceiling | 3200 m above the sea | `ceiling` |
| Highest land in the flying area | 2023 m at (-1464, -9924) | test `look_at_the_map` |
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
| From above, only an overview | 46° from above, 220 m of the world from top to bottom, up to 420 m | Shows only what is directly below. The ground needs shapes of 20 to 100 m, or nobody sees that the aircraft moves. Beside mountains it looks down more steeply and begins further back, so that no ridge hides the aircraft and no mountain is cut open |

At 285 m/s the ground passes at 285 m in a second. Whatever is smaller than about 5 m is not seen from a normal height and is not worth a model.

## Three zones, each with its own outline

| Zone | What it looks like | Landmarks |
|---|---|---|
| **The bay** in the south | Open water with eleven islands, wide sky. Room for fights | the carrier, the lighthouse on its small island, the **sea arch** in the west, the steep east island (540 m) |
| **The coastal plain** in the middle | Flat, forest, meadows and fields, a long beach | the runway with its lights, the tower, the town with its **harbour**, the **listening station** where the green valley opens |
| **Fjord and mountains** in the north | Water between walls, then rock and snow up to 2023 m. High groups stand around the fjord and the pass, lower and greener land lies in the west, north-east and east | the bends of the fjord, the side arm, the pass, the green valley behind it |

Who is lost finds the way by one rule: the sea is south, the mountains are north, and the airfield is between them.

### Landmarks

Each stands where a way begins or where nothing else helps to find the way, and each has an outline that no other has. All names and shapes are made up.

| Landmark | Place | Outline | Shows |
|---|---|---|---|
| Harbour | (3760, 150), on the coast of the town | three cranes, a block of silos, a freighter, two long breakwaters with a red and a green light | the east end of the plain, and the town from the sea |
| Sea arch | (-6350, 1650) | a gate of rock, 116 m from foot to foot, with six needles beside it | the mouth of the side arm in the west |
| Listening station | (4280, -2080) | three white dishes in a row, 46 m wide | the entrance of the green valley |
| Lighthouse | (900, 3300) | red and white tower, 48 m, on a small island. The wood around it is cleared | the middle of the bay |
| Airfield | (1500, -1000) | runway with lights, tower, round hangars | the middle of the plain |
| Carrier | circles around (-600, 4100) | flat deck with an island | the first thing after the start |

### Scenery between them

| What | Where | Rule |
|---|---|---|
| Woods of two kinds of trees | conifers everywhere, broadleaf trees in low land up to the coast | not in towns, on fields, roads and airfield, and not around a landmark |
| Rocks | below walls, on beaches and slopes, in groups | small, on the ground, never in a way |
| Fields with hedges | around the town, two villages and in the green valley | only on gentle land, painted by the shader of the ground |
| Roads | from the village along the coast to the town, on into the green valley, to the airfield, the station and the harbour | on dry land with less than 20 % of slope |
| Town and four villages | streets, houses with gardens, one church each | from 5 m above the sea on, on gentle ground |

Everything is placed by code with fixed seeds, so it is the same in every flight.

## Ways

| Way | On the map | Length | Narrowest place, 200 m above its floor |
|---|---|---|---|
| Start to the fjord | white | 3.8 km | open sea |
| Fjord, pass and the valley behind the airfield | yellow | 24.8 km | 670 m at (-1270, -8500) |
| Side arm to the west | light blue | 8.5 km | 610 m at (-4880, -3260) |

A full turn needs 470 to 490 m at the speed of the start, 860 to 930 m at full throttle and 1420 to 2150 m with afterburner. So at the speed of the
start both aircraft can turn around **anywhere** in the valleys, and nobody can be trapped. At full throttle the narrow places need a climb. No way
ends at a wall: both lead back to the sea or to the plain.

Rules for everything that is added:

- Nothing solid in the ways, over the bay in front of the start, around the enemies' start places or in the lane above the runway.
- Two tests guard this for the land: `the_valleys_are_open_and_wide_enough_to_turn_around` and
  `the_start_is_free_and_the_mountains_stay_below_the_ceiling`. A third one, `nothing_solid_stands_in_the_way`, does it for everything that is built.
- Nothing solid is higher than 54 m above ground or sea. Enemies only know the land and stay 60 m above it when they attack.
- Mountains stay at least 1000 m below the ceiling, so there is always a way over them.

### The edge

The autopilot only turns. **Climbing stays with the pilot**, and the line `LEAVING AREA - TURNING BACK` says what happens. Over the sea and the plain this is
harmless. In the north the circle runs through high mountains, and whoever crosses it low has to pull up, as anywhere else in the mountains.

The F-14 at full throttle, 1800 flights over the edge in all directions, lost to the ground within six seconds:

| Height above the ground | Straight on, no autopilot | Autopilot, hands off | Autopilot, stick back at the warning |
|---|---|---|---|
| 100 m | 670 | 716 | 264 |
| 300 m | 424 | 405 | 47 |
| 600 m | 157 | 133 | 1 |

So the autopilot is hardly more dangerous than flying on, and pulling up saves most flights. Nearly all that are lost with the stick back hit within two seconds, because the
mountain was right in front of them already.

This is why the limits stay as they are. The numbers come from `cargo test look_at_the_map -- --ignored --nocapture`.

## Solid and not solid

| Solid: touching it is the end | Not solid: one flies through |
|---|---|
| ground and sea, at every place, also beyond the map: exactly the triangles that are drawn close up | trees |
| tower and hangars of the airfield | houses and church towers, barracks, fuel tanks, radar dome, vehicles |
| lighthouse | parked aircraft |
| hull and island of the carrier | gates above the runway, clouds, smoke |
| harbour: quay, halls, silos, cranes, freighter, breakwaters | harbour: containers on the quay, jetty with its boats, the lights on the breakwaters |
| listening station: the three dishes | the house of the station |
| sea arch: both feet, the span and the six needles. **The opening is free** | small rocks, fields, hedges, roads |

So no decoration ends a flight by surprise. All of it stands on ground that is solid. The list in the code is `landmarks::solids`. Each box in it is a little smaller than
what is seen, which the test `what_is_solid_is_also_seen` checks.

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

### Surfaces

`assets/shaders/terrain.wesl` mixes five textures by height, slope and noise. Nothing is painted by hand.

| Surface | Where | Size of the pattern |
|---|---|---|
| Sand | up to about 8 m above the sea, dark and shiny where it is wet | 23 m |
| Meadow and forest floor | flat land, paler from 350 m up | 34 m close up, 171 m far away |
| Rock | from a slope of about 30° on | 74 m close up. Far away 0.3 and 0.9 km, stretched down the walls and pushed about by noise, so that nobody sees the same stones again and again |
| Snow | from about 860 m up, give or take 300 m, not on walls | 140 m |

The sea is flat at height 0. It is turquoise where it is shallow, has surf along every coast, also beyond the map, and moves only by its light. Surf is about
as wide as on a usual beach everywhere, also where the bottom hardly falls. Seen from above towards the sun the sea is dark blue with a few sparks: all rays are parallel there, so the path of the sun would fill
the whole picture and the light grey aircraft would be lost in it.

### Light

- One sun from the west-south-west (bearing 240°), 34° high. It gives side light on the way north, which is where the flight begins, and long shadows in the valleys. It never moves: the shadows of the mountains are
  calculated from `environment::SUN_DIRECTION` when the game starts.
- Sunlight is warm, the shade is lit by the blue sky. Valleys in the shade stay readable.
- Shadows of the mountains are calculated once, and each cloud has its own shadow that drifts over land and sea with it. Jets, trees and buildings throw real ones up to 2200 m in front of the camera.
- The view into the sun is bright over the water, but never white. It must not hide a target or an instrument.

Everything else about light is one preset, the section `light` of `assets/config/tuning.ron`. A restart (R) applies it while the game runs.

| Value | Now | What it does |
|---|---|---|
| `sun_color` | 1.0, 0.93, 0.80 | colour of the sunlight. Less blue is a later afternoon |
| `exposure` | 12.7 | brightness of the whole picture, one more is half as bright. It never changes by itself, so nothing pumps |
| `shade` | 2.8 | light of the sky: the shade, and what the sea reflects |
| `air` | 1.1 | blue of the sky and of the distance. Not above 1.5, or a line of wrong colour shows at the horizon |
| `dust` | 1.8 | brightness around the sun and at the horizon |
| `haze_distance` | 24 km | here haze has taken half of the contrast. It grows with the square of the distance: 1 % at 3 km, 4 % at 6 km, 24 % at 15 km, 77 % at 35 km |
| `haze_color` | 1.4, 1.65, 1.9 | has to fit the sky at the horizon. After changes of the other values look from 2800 m to the south: sea and sky must meet without a step |
| `glitter` | 0.18 | brightness of the sea below the sun |
| `shadow_distance`, in `graphics` | 2200 m | how far real shadows reach |

### Depth

| Layer | Distance | What it does |
|---|---|---|
| Near | to 2 km | shows speed: trees, waves, texture of the ground |
| Middle | 2 to 8 km | shows the way: coast, valleys, landmarks, targets (they can be chosen up to 6 km) |
| Far | 8 to 40 km | shows direction: rows of mountains, each paler than the one in front, until they melt into the horizon |
| Sky | behind it | almost white at the horizon, blue above, clouds with flat undersides at 1350 m, a thin veil at 7500 m |

The horizon is a clear line or a clear ridge from low down, and soft from high above. Haze separates the layers and never swallows a target within 6 km. It is in the materials of what is drawn in the
world, so instruments and the marks of targets have none.

Two parts of Bevy make the depth together: its `Atmosphere` the sky and the blue of the air, its `DistanceFog` the haze. Clouds and smoke are drawn after the sky, so `puff.wesl` adds both itself.

### Clouds and wind

A fair day with a steady wind. Everything that moves in the air and on the water moves with it, slowly. Nothing of it changes the flight.

| What | Where | What it is for |
|---|---|---|
| Clouds in three sizes, 0.4 to 2 km long, in loose rows along the wind | undersides at 1300 to 1400 m, tops up to 2340 m. Over the mountains they rise and stay above every peak | the same underside for all shows the own height and leads the eye to the horizon |
| Shadows of these clouds | on land, trees, houses and sea, where the sunlight puts them. At least 42 % of the sunlight is left | movement on the ground, and depth in wide plains |
| Thin veil of ice clouds | 7500 m, never reached. Almost clear, drawn out into fibres | an empty sky gets a direction, and a layer that hardly moves behind one that does |
| Gusts on the sea | dark rough lanes and smooth light ones, a few hundred metres wide | movement on open water, where nothing else shows speed |

- The wind blows from the west-north-west to the east-south-east with 12 m/s. It is one constant, `WIND` in `src/clouds.rs`.
- Clouds are white with a blue-grey underside. They are never dark, and nothing rises in a column. That is the smoke of a damaged aircraft.
- No cloud is a wall. It opens around the line of sight to the player, gets thin in front of the three nearest other aircraft, and dissolves right in front of the camera. The view from above shows only clouds
  below the player.
- Clouds, shadows and veil exist once. `clouds` in the section `graphics` leaves all (2), half of them (1) or none (0), and is read at the start.

## Only there for now

| What | What is wrong with it | Replaced or decided in |
|---|---|---|
| Houses, barracks, halls | plain shapes without windows, meant to be seen from 100 m and more | stays, unless a mission leads closer |
| Containers, boats, vehicles | simple boxes | the same |
| The full number of trees, rocks and houses is always there within its distance | no levels of detail but the distance | 05.7 |

The carrier is not one of them. It is a model of somebody else (CC BY 4.0, listed in `assets/CREDITS.md`) and circles slowly. The plan of the sprint asked for an own one that does not move, but Daniel decided on 2026-12-25 that it stays as it is.

Replaced in 05.6: the wide white plain of surf at the end of the fjord, and the beige glare of the sea in the view from above.

Replaced in 05.5: small ragged clouds that were all alike, and shadows that belonged to none of them.

Replaced in 05.4: the pale sky, the weak haze, and the white water below the sun.

Replaced in 05.3: trees of only one kind, houses in a loose crowd without streets, the parked F-14 of somebody else, and the straight wake of the carrier with its dark end.

Replaced in 05.2: the coarse land right behind the edge of the map, where beach, surf, trees and rock stopped at a straight line, and the pavement of huge stones on the walls.

## The test flight

`tools/environment.txt` is the one test flight of the sprint. It is flown again unchanged in 05.6, 05.7 and 05.8, so that pictures and numbers can be compared.

```sh
cargo run --release -- --size 1920x1080 --no-vsync --aircraft f14 --script tools/environment.txt --out screenshots/environment
```

| Seconds | Leg | What is flown | What to look at |
|---|---|---|---|
| 0 | `bay` | from the start straight north, 190 m/s, 135 m high | carrier and its wake, horizon, water |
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
