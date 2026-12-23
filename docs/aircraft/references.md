# Aircraft sources and references

All links opened on 2026-12-23. "Perspective" marks pictures that must not be measured.

## Downloaded models

Both files are visual references only (F-14 since 03.2, F-16 since 03.3). No part of them is in our meshes or
textures.

| | F-14 | F-16 |
|---|---|---|
| Title | Grumman F-14 Tomcat - 161159 | General Dynamics F-16C Fighting Falcon - 01-7052 |
| Author | [mgg8](https://sketchfab.com/mgg8), Aviation Gazetteer | same |
| Published | 2026-12-09 | 2026-12-09 |
| Licence | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | same |
| Licence stated at | [Sketchfab page](https://sketchfab.com/3d-models/none-03f4326745d048e6961390af1e1953be) | [Sketchfab page](https://sketchfab.com/3d-models/none-428df58bfd654a3190f6f620d2f7913f) |
| Downloaded from | [author's site](https://airmuseums.co.uk/hangar/grumman-f-14-tomcat) | [author's site](https://airmuseums.co.uk/hangar/general-dynamics-f-16-fighting-falcon) |
| File | `art/aircraft/f14/source/grumman-f-14-tomcat.glb` | `art/aircraft/f16/source/general-dynamics-f-16-fighting-falcon.glb` |
| Triangles | 165,095 | 109,952 |
| SHA-256 | `acb281098c8f204fda76652da2eaa9a6d4e0dfddb53d73b5825375e290e5d4eb` | `0fc7f49b57a5eb4040995954cbe86c95bad922d66046b390df0e6362d0a134e9` |

The Sketchfab description says: "Free download under CC0 1.0 (public domain). Commercial use is allowed
and attribution is optional." It also says that the models were "created in Blender with AI assistance" from
published dimensions, drawings and photographs.

**Limit of this proof:** the author's site offers the files but shows no licence text. We link them to the
CC0 statement because the site is named in it and the triangle counts are identical.
Before a public release, download both once from Sketchfab (needs a free account) and keep those files.

The files contain real markings (national insignia, NAVY, squadron emblems, serial numbers). They are
not shipped with the game.

### Other candidates

20 of the models found on Sketchfab under CC BY or CC0 were looked at more closely.

| Model | Why not |
|---|---|
| Ryan.Qin, F-14 TOMCAT, CC BY, 14k triangles | good look, but no information about its origin; gear and stores modelled in |
| DarshyBarshy, F-14, "CC BY" | description names FlightGear as source, which is GPL |
| ioai25312, F-14D, CC BY, 408k | description says it was assembled from parts of other places |
| andertan, F-16E/F, CC BY, 35k | good second choice for the F-16; other variant with extra tanks, stores modelled in |
| MirzaArrafiERV_45, F-14 and F-16D, CC BY | 252k and 62k triangles, 36 and 18 materials, origin not stated |
| dwsd, F-14, CC BY | the model in `v0.0.2`; real markings and missiles, no matching F-16 |

## Shape references

Used for measuring and checking the models. Copies are kept only locally in
`art/aircraft/references/`; the repository does not redistribute them.

### Drawings

| Source | Creator, date | Rights | Used for |
|---|---|---|---|
| [NASA CR-163098](https://ntrs.nasa.gov/citations/19800024842), fig. 4 | D. J. Lorincz, 1980-09 | NTRS: public use permitted | F-14 top, side and front; main reference |
| [NASA TM X-62244](https://ntrs.nasa.gov/citations/19730023208), table I, fig. 2 | W. T. Eckert, R. L. Maki, 1973-08 | public use permitted | F-14 dimensions, wing pivot |
| [NASA TM X-62306](https://ntrs.nasa.gov/citations/19740004601) | NASA, 1973-10 | public use permitted | related F-14 report, cross-check |
| [NASA TM-88287](https://ntrs.nasa.gov/citations/19870018230) | M. W. Kehoe, 1987-09 | public use permitted | F-14 oblique drawings (perspective) |
| [F-14 three-view](https://commons.wikimedia.org/wiki/File:Grumman_F-14_Tomcat.png) | US Army, author not named | public domain | F-14 swept position |
| [F-16A three-view](https://commons.wikimedia.org/wiki/File:Lockheed_F-16A_Fighting_Falcon_3-view_line_drawing.svg) | Marek Cel, 2019-11-28 | CC0 1.0 | F-16 top, side and front; main reference |
| [NASA TP-1538](https://ntrs.nasa.gov/citations/19800005879), table I, fig. 2 | L. T. Nguyen et al., 1979-12 | public use permitted | F-16 dimensions, centre of gravity |
| [F-16 three-view](https://commons.wikimedia.org/wiki/File:General_Dynamics_F-16_Fighting_Falcon_3-view_line_drawing.png) | US Army, author not named | public domain | F-16, second check |

No true rear drawing was found for either jet. The rear view uses the mirrored front outline and photos.
The F-14 drawing differs by 3 to 4 % between its axes; where they disagree, the table values count.
Its front view sits about 0.16 m lower than its side view. The side view counts.

## Origin of our F-14 (03.2)

| Part | Origin | Rights |
|---|---|---|
| Mesh, UVs, textures | own work, `tools/build_f14.py`, outlines measured in NASA CR-163098 | ours |
| Number "14" | B612 Mono Bold, `assets/fonts/` | OFL 1.1 |
| Panel lines | simplified from the same drawing | ours |

## Origin of our F-16 (03.3)

| Part | Origin | Rights |
|---|---|---|
| Mesh, UVs, textures | own work, `tools/build_f16.py`, outlines measured in the three-view by Marek Cel | ours; drawing CC0 1.0 |
| Number "16" | B612 Mono Bold, `assets/fonts/` | OFL 1.1 |
| Panel lines | simplified from the same drawing | ours |

### Photos (all perspective, for impression only)

| Source | Creator, date | Rights | Shows |
|---|---|---|---|
| NASA [EC87-0100-4](https://images.nasa.gov/details/EC87-0100-4), [ECN-33403-2](https://images.nasa.gov/details/ECN-33403-2) | NASA, 1987-04-22, 1986-04-11 | NASA media guidelines | F-14 side and 3/4 |
| NASA [EC95-42939-8](https://images.nasa.gov/details/EC95-42939-8), [EC97-44293-1](https://images.nasa.gov/details/EC97-44293-1) | NASA, 1995-02-02; Tony Landis, 1997-09-29 | NASA media guidelines | F-16 front 3/4 |
| Commons, `US_Navy_051130-N-7241L-003_...(VF-31),_begins_a_climb.jpg` | Nathan Laird, 2005-11-30 | public domain (US Navy) | F-14 from behind and above, like the chase view |
| Commons, `F-14A_VF-14_Overhead_View_Right_Bank.jpg` | CDR Twomey, 1999 | public domain (US Navy) | F-14 top, wings swept |
| Commons, `F-14A_VF-1_overhead_view.JPEG`, `F-14A_VF-111_Swept_Back_Wings_1983.JPEG` | US Navy, 1987-03-06; CDR Ringwood, 1983-05-01 | public domain | F-14 top and side |
| Commons, `US_Navy_030520-N-0295M-004_...`, `US_Navy_031114-N-6213R-070_...` | US Navy, 2003 | public domain | F-14 rear 3/4 with afterburner |
| Commons, `201212-F-CC297-0219.jpg`, `-0243.jpg` | Sean Carnes, 2020-12-11 | public domain (US Air Force) | F-16 front and top |
| Commons, `F-16_Fighting_Falcon_-_091119-F-7323C-289.jpg` | Michael Cowley, 2009-11-19 | public domain (US Air Force) | F-16 side 3/4 |
| Commons, `A_USAF_F-16_pilot_breaking_right_on_final_approach_over_northern_Las_Vegas.jpg` | author and date not recorded | public domain (US military) | F-16 rear, from below |
| Commons, `Lockheed_F-16C_USAF_92-3894_PACAF_F-16_Demo_Team_RJNK.jpg` | Cp9asngf, 2019-09-15 | **CC BY-SA 4.0: look only, do not trace or redistribute** | F-16 rear 3/4 and nozzle |

NASA images do not imply that NASA endorses the game, and NASA insignia are not used.

## Camouflage colours (03.5)

Only numbers and descriptions were used, no pictures were copied.

| Used for | Source | Note |
|---|---|---|
| Areas of the F-14 scheme | [Gmodel Art, US Navy tactical paint schemes](https://forum.gmodelart.com/u-s-navy-tactical-paint-schemescamouflage/) | FS 35237 above, 36320 sides and fins, 36375 below and around the intakes |
| Areas of the F-16 scheme | [Gmodel Art, Hill Gray](https://forum.gmodelart.com/hill-gray-camouflage/) | FS 36118, 36270 on forward fuselage and tail, 36375 below |
| Screen values of the FS numbers | [Pigmentum, FS 595](https://pigmentum.net/federal-standard-595-colors.html) | Calculated from the data of the standard. 35237, 36118 and 36320 read directly; 36270 and 36375 assigned by brightness and compared with the next source |
| Comparison | [W3Schools, FS 595](https://www.w3schools.com/colors/colors_fs595.asp) | Same order and brightness, slightly more violet |

Both descriptions come from a model-making shop, not from a military document. FS colours are defined by paint chips, so every screen value is an
approximation.
