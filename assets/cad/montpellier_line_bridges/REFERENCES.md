# Bridges, viaducts and water towers around Montpellier: references

Everything of the open line between Baillargues and Vic-Mireval, 52 models from three scripts. No photo is stored in the project. Object numbers are those of `docs/survey/baillargues-vic-mireval.md`.

- `overbridges.py`: road bridges, motorways and footbridges over the line, the high-speed flyover and the covered cut of Montels. The road bridges come from one table.
- `underbridges.py`: bridges under the line. The small ones use the shape of `assets/cad/rail_bridges`, the three viaducts share another one.
- `surroundings.py`: two water towers, and the retaining wall between the Citadelle and Antigone.

The train passes them at 90 to 160 km/h: right outline, thickness and colours, plain railings, 120 to 6,200 triangles.

## Placing the models

- **Origin**: on track **V2** (the right-hand one), at the top of the rail, at the KP of the table. The models of `road_bridges` and `rail_bridges` have theirs on V1.
- **+X** follows the track towards Sète, **+Z** points to its right.
- Bridges of one KP share one origin: the two motorways at 67.748, the road and the footbridge at 68.241, the footbridge and the wall at 76.144, both roads at 78.007.
- Height: rail level estimated on the LiDAR, 0.15 m above the ground between the rails. **The laid track gives the final value.** For the water towers it is the ground, and their heading is free.

| Model | Object | KP | Lambert-93 | Plane of the route | Heading of +Z | Height, NGF |
|---|---|---|---|---|---|---|
| `mourade_rail_bridge` | O04 | 64.104 | 781361.4, 6284377.1 | 20837.80, 21559.85 | 333.0° | 24.79 |
| `baillargues_road_rail_bridge` | O05 | 64.327 | 781163.5, 6284274.3 | 20638.93, 21458.99 | 332.9° | 24.92 |
| `cadoule_rail_bridge` | O06 | 65.144 | 780438.2, 6283897.8 | 19910.23, 21089.64 | 332.9° | 26.52 |
| `cadoule_ravine_rail_bridge` | O07 | 65.320 | 780282.2, 6283816.2 | 19753.52, 21009.54 | 333.0° | 26.88 |
| `d112_road_bridge` | O08 | 66.026 | 779655.6, 6283490.6 | 19123.97, 20690.13 | 330.7° | 28.07 |
| `balaurie_rail_bridge` | O09 | 66.710 | 779150.9, 6283038.0 | 18615.06, 20242.52 | 304.3° | 28.84 |
| `a9_north_motorway_bridge` | O11 | 67.748 | 778370.0, 6282384.4 | 17828.10, 19596.64 | 339.7° | 30.36 |
| `a709_north_motorway_bridge` | O11 | 67.748 | 778370.0, 6282384.4 | 17828.10, 19596.64 | 339.7° | 30.36 |
| `d24e2_road_bridge` | O12 | 68.241 | 777887.5, 6282292.9 | 17344.94, 19509.81 | 357.9° | 30.37 |
| `saint_aunes_footbridge` | O12 | 68.241 | 777887.5, 6282292.9 | 17344.94, 19509.81 | 357.9° | 30.37 |
| `salaison_viaduct` | O15 | 69.073 | 777081.9, 6282476.3 | 16541.29, 19700.98 | 20.3° | 32.19 |
| `vieille_poste_rail_bridge` | O16 | 69.840 | 776352.0, 6282709.0 | 15813.95, 19940.61 | 8.4° | 33.81 |
| `pont_de_serane_road_bridge` | O18 | 71.013 | 775226.8, 6282464.7 | 14686.70, 19707.20 | 335.0° | 34.52 |
| `m65e1_road_bridge` | O19 | 71.056 | 775188.1, 6282445.9 | 14647.87, 19688.73 | 334.5° | 34.46 |
| `le_cres_water_tower` | O20 | - | 775423.5, 6282021.5 | 14879.12, 19262.30 | 0.0° | 49.90 |
| `sablassou_footbridge` | O21 | 71.816 | 774497.8, 6282127.5 | 13954.79, 19377.10 | 336.3° | 32.76 |
| `montels_covered_cut` | O22 | 71.935 | 774389.7, 6282077.7 | 13846.24, 19328.36 | 335.4° | 32.41 |
| `cycle_path_rail_bridge` | O24 | 73.424 | 773037.8, 6281452.9 | 12488.77, 18716.76 | 335.5° | 30.28 |
| `georges_freche_rail_bridge` | O25 | 73.870 | 772632.5, 6281266.6 | 12081.79, 18534.41 | 335.9° | 29.22 |
| `pompignane_rail_bridge` | O26 | 73.910 | 772596.3, 6281249.6 | 12045.43, 18517.74 | 335.0° | 29.14 |
| `lez_viaduct` | O27 | 74.038 | 772480.9, 6281194.0 | 11929.59, 18463.32 | 332.8° | 28.93 |
| `saint_maur_rail_bridge` | O28 | 74.343 | 772226.0, 6281027.5 | 11673.21, 18299.23 | 321.8° | 28.14 |
| `delmas_rail_bridge` | O29 | 75.137 | 771715.2, 6280422.7 | 11156.78, 17699.54 | 307.5° | 26.72 |
| `vallois_rail_bridge` | O31 | 75.780 | 771337.5, 6279902.9 | 10774.17, 17183.59 | 295.4° | 27.22 |
| `boucheries_rail_bridge` | O32 | 75.853 | 771309.8, 6279835.4 | 10745.85, 17116.38 | 287.5° | 27.38 |
| `citadelle_footbridge` | O35 | 75.986 | 771288.0, 6279704.7 | 10722.87, 16985.90 | 270.2° | 27.51 |
| `citadelle_retaining_wall` | O37 | 76.144 | 771302.8, 6279547.5 | 10736.12, 16828.65 | 261.9° | 27.19 |
| `auguste_comte_footbridge` | O36 | 76.144 | 771302.8, 6279547.5 | 10736.12, 16828.65 | 261.9° | 27.19 |
| `antigone_road_bridge` | O38 | 76.301 | 771327.2, 6279392.4 | 10759.03, 16673.34 | 261.5° | 26.72 |
| `vieussens_road_bridge` | O49 | 77.574 | 770848.9, 6278281.5 | 10270.26, 15567.41 | 272.1° | 26.21 |
| `perronet_road_bridge` | O50 | 77.910 | 770849.4, 6277945.4 | 10267.49, 15231.48 | 270.4° | 24.97 |
| `payroliers_road_bridge` | O51 | 78.007 | 770849.3, 6277848.4 | 10266.55, 15134.50 | 270.6° | 24.52 |
| `liberte_road_bridge` | O51 | 78.007 | 770849.3, 6277848.4 | 10266.55, 15134.50 | 270.6° | 24.52 |
| `montels_saint_pierre_road_bridge` | O53 | 79.162 | 770799.2, 6276696.1 | 10205.36, 13983.14 | 279.8° | 20.41 |
| `kp_79_rail_bridge` | O54 | 79.321 | 770765.8, 6276540.7 | 10170.54, 13828.06 | 283.7° | 20.23 |
| `maurin_avenue_rail_bridge` | O55 | 79.900 | 770579.5, 6275993.4 | 9979.00, 13282.76 | 295.7° | 18.41 |
| `el_alamein_road_bridge` | O56 | 80.108 | 770490.5, 6275805.3 | 9888.31, 13095.60 | 296.3° | 17.49 |
| `gossec_road_bridge` | O57 | 80.329 | 770397.1, 6275605.0 | 9793.01, 12896.26 | 296.7° | 16.58 |
| `pont_de_guerre_road_bridge` | O58 | 80.486 | 770330.3, 6275462.9 | 9724.86, 12754.85 | 295.8° | 15.91 |
| `a709_south_motorway_bridge` | O59 | 80.823 | 770186.6, 6275158.0 | 9578.28, 12451.45 | 295.3° | 15.22 |
| `a9_south_motorway_bridge` | O60 | 81.007 | 770110.3, 6274990.5 | 9500.38, 12284.80 | 295.5° | 14.75 |
| `castelle_road_bridge` | O61 | 81.449 | 769921.7, 6274590.6 | 9308.12, 11886.87 | 295.5° | 12.80 |
| `rieu_coulon_rail_bridge` | O63 | 81.807 | 769770.1, 6274266.3 | 9153.42, 11564.08 | 295.2° | 11.96 |
| `high_speed_flyover` | O62 | 81.878 | 769739.9, 6274202.0 | 9122.65, 11500.10 | 295.4° | 11.49 |
| `maurin_road_bridge` | O64 | 82.239 | 769587.7, 6273874.6 | 8967.32, 11174.29 | 295.9° | 10.46 |
| `m116e1_road_bridge` | O65 | 82.755 | 769368.6, 6273407.3 | 8743.84, 10709.28 | 295.6° | 8.69 |
| `mosson_viaduct` | O66 | 83.840 | 768894.5, 6272431.5 | 8260.65, 9738.39 | 295.4° | 7.86 |
| `m185_road_bridge` | O72 | 84.534 | 768613.9, 6271796.9 | 7974.07, 9106.75 | 295.3° | 6.16 |
| `villeneuve_water_tower` | O73 | - | 769098.1, 6271499.2 | 8455.23, 8804.54 | 0.0° | 14.40 |
| `bouffie_rail_bridge` | O75 | 86.265 | 767721.1, 6270327.3 | 7067.62, 7646.28 | 315.2° | 3.43 |
| `madeleine_rail_bridge` | O77 | 87.167 | 767094.6, 6269678.1 | 6435.22, 7003.34 | 315.0° | 3.04 |
| `d116e3_road_bridge` | O78 | 89.480 | 765485.5, 6268015.8 | 4811.01, 5357.16 | 314.9° | 2.66 |

A track structure of type bridge must reach as far as the model: X -37 to 37 for the Lez, -35 to 34.5 for the Mosson, -21.5 to 21.5 for the Salaison. For the others, the opening in the table `BRIDGES` with 1 m on each side.

## Photos

From [Panoramax](https://panoramax.fr), CC BY-SA 4.0 or Licence Ouverte 2.0.

| Link | What it shows |
|---|---|
| [Avenue Georges Frêche, from below](https://api.panoramax.xyz/#focus=pic&pic=5b2833ca-741f-4d96-87bb-24a7b3c610ae), [from the north](https://api.panoramax.xyz/#focus=pic&pic=53044cb2-3cc3-46ef-917f-ada1581bc9e4), 2025 | Blue arched girders, pale band, ribbed underside, paved slopes |
| [Rue Vallois](https://api.panoramax.xyz/#focus=pic&pic=6b0f8547-38ec-45c5-a1bd-662123ec84eb), 2022 | Concrete deck, dark edge, walls with grooves |
| [Avenue de Saint-Maur](https://api.panoramax.xyz/#focus=pic&pic=53480585-2d8d-46ab-ad7a-a2d7e47f5223), 2025 | Stone abutments, seen from below |
| [Vieussens](https://api.panoramax.xyz/#focus=pic&pic=be87f2f5-bbc9-4b74-a156-0985a99d5f00), [Perronet](https://api.panoramax.xyz/#focus=pic&pic=18db4b0b-0f9f-4058-ae89-7b3c818e2f7b), 2022 | Railings with bars, screens above the tracks |
| [Avenue d'El Alamein](https://api.panoramax.xyz/#focus=pic&pic=99de0717-78e5-4dd4-b7f5-03a09c461eaf), 2025 | Red railing with three rails |
| [Road M65E1](https://api.panoramax.xyz/#focus=pic&pic=54414721-98d5-4738-bed5-2b2822cebb9f), 2023 | Concrete barriers, water tower of Le Crès in the distance |
| [Road D112 from a train](https://api.panoramax.xyz/#focus=pic&pic=3699a179-298c-4ccf-9e53-d085e6f3acae), 2016 | Foot of a support |

**Not found**: the Lez, Mosson and Salaison viaducts, the flyover, the portals of Montels, and the underside of every road bridge.

## Dimensions

| Dimension | Status |
|---|---|
| Edges, skew, slope, height and ends of every deck | measured, IGN LiDAR HD, about 0.2 m |
| Openings and ground under the bridges | measured, IGN LiDAR HD ground model |
| Decks over the tracks | at least 5.72 m above the rail: the contact wire of the game is at 5.5 m. Pont de Sérane and Jasse de Maurin raised by 0.15 m, D116E3 by 0.3 m |
| Supports, thickness of the decks, railings without a photo, road markings | **assumed** |
| **Lez viaduct** | length and height measured. Three stone arches: **assumed**, no photo. Trees hide it from the air |
| **Mosson viaduct** | length and height measured. Four arches: the ground model shows feet of piers near X -16, 0 and 15. Stone arches: assumed |
| Salaison viaduct | length and height measured, three arches assumed |
| Flyover | outside measured, plain walls assumed. The other line crosses its roof, 7.2 m above the rail |
| Montels | length and top measured, inside assumed |
| Bridges at KP 79.32, Rieu Coulon, Bouffie | no opening on the LiDAR: size from lists, only their faces are modelled |
| Water towers | heights confirmed, BD TOPO. Outline from the LiDAR |

## Left out

- Rail bridge at KP 75.735 (O30): neither the LiDAR nor the orthophoto shows an opening there.
- Road on its viaduct beside the line, KP 75.7 to 76.03 (O34), and light masts of the yard (O52).
- Le Corum, Triangle, Polygone, church of Mireval (O33, O40, O41, O79): generated buildings.
- Level crossings: `assets/cad/level_crossing`.

## Rebuilding

From the project root, for each model of `MODELS`. Limits: 10000 for `overbridges.py`, 10000 for the viaducts, 6000 for the rest.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/montpellier_line_bridges/overbridges.py --model d112_road_bridge --output build/d112_road_bridge/model.glb --max-triangles 10000 --expect d112_road_bridge
```

Textures, see `assets/cad/structure_paint`: `bridge_concrete_painted`, 512, `tile=8`, on `bridge_concrete` for all of `overbridges.py`. `bridge_masonry_painted`, 1024, `tile=8`, on `viaduct_stone` for the viaducts and the wall.
