# Viaducts and high-speed crossings between Saint-Brès and Nîmes: references

Ten models from `nimes_line_viaducts.py`. No photo is stored in the project. Object numbers are those of `docs/survey/baillargues-nimes.md`.

The train crosses most of them at speed: their parapets are right, their faces are simple.

## Placing the models

Same frame as `../montpellier_line_bridges`: origin on track **V2** at the top of the rail, **+X** towards Sète, **+Z** to its right. **The laid track gives the final height and place.**

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 grid | Heading of +Z, route | Y 0, NGF |
|---|---|---|---|---|---|
| `saint_bres_viaduct` | 783085.8, 6285275.8 | 22570.3, 22441.6 | 332.6° | 333.2° | 22.1 |
| `high_speed_covered_crossing` | 784643.7, 6286084.0 | 24135.5, 23234.5 | 332.5° | 333.1° | 19.95 |
| `high_speed_steel_bridge` | 793156.3, 6290093.3 | 32684.7, 27160.0 | 296.3° | 296.9° | 17.65 |
| `vidourle_viaduct` | 793600.8, 6290680.2 | 33134.8, 27742.3 | 312.4° | 313.0° | 18.7 |
| `cubelle_viaduct_section`, 1 | 794088.2, 6291207.8 | 33627.2, 28265.1 | 315.1° | 315.6° | 19.58 |
| `cubelle_viaduct_section`, 2 | 794065.6, 6291184.8 | 33604.4, 28242.2 | 314.0° | 314.5° | 19.51 |
| `cubelle_viaduct_section`, 3 | 794043.4, 6291161.3 | 33581.9, 28219.1 | 313.2° | 313.7° | 19.45 |
| `cubelle_viaduct_section`, 4 | 794021.4, 6291137.7 | 33559.7, 28195.6 | 312.7° | 313.2° | 19.38 |
| `cubelle_viaduct_section`, 5 | 793999.6, 6291113.9 | 33537.7, 28172.1 | 312.5° | 313.0° | 19.32 |
| `cubelle_viaduct_section`, 6 | 793977.8, 6291090.1 | 33515.7, 28148.5 | 312.6° | 313.1° | 19.25 |
| `cubelle_viaduct_section`, 7 | 793955.9, 6291066.4 | 33493.5, 28125.0 | 313.0° | 313.5° | 19.19 |
| `cubelle_viaduct_end`, towards Nîmes | 794102.4, 6291216.6 | 33641.5, 28273.8 | 135.7° | 136.3° | 19.61 |
| `cubelle_viaduct_end`, towards Sète | 793944.9, 6291054.6 | 33482.4, 28113.3 | 313.3° | 313.8° | 19.16 |

**Cubelle**: seven equal sections of four arches, 32.28 m each, follow the curve. The end piece is used twice, turned round towards Nîmes. The track structure must be a bridge from KP 48.485 to 48.750.

**Nîmes viaduct**, KP 26.29 to 27.86. On the route `avignon_narbonne`, one section every 40.5 m follows the track outside the station. Which sections are open is **not** taken from the streets yet:

| Model | Where |
|---|---|
| `nimes_viaduct_open` | Two-track line, where streets pass under it |
| `nimes_viaduct_closed` | Two-track line, along the boulevards |
| `nimes_station_viaduct_town` | Town side of the station. Its Z 0 is at Z +13 in the frame of the station models: X from +49 towards Sète, from -53 towards Nîmes |
| `nimes_station_viaduct_square` | Side of the square. Turned round, its Z 0 is at Z -36.5 in the same frame, X -75 to +60 |

`nimes_station_front` replaces the town side between X -52 and +49.

## Photos

| Link | What it shows |
|---|---|
| [Cubelle, both ends](https://api.panoramax.xyz/#focus=pic&pic=aea2b2d5-d761-468c-ad2e-eabf190394bc), [passage under an arch](https://api.panoramax.xyz/#focus=pic&pic=23072612-155f-4705-9d1a-71fd297567dd), [from the south](https://api.panoramax.xyz/#focus=pic&pic=299d34c2-c599-4ec7-99d8-517c6de7ccfd), August 2024 (Panoramax) | Pale ashlar, round arches, imposts, cornice, parapet, refuges |
| [Vidourle from a train](https://api.panoramax.xyz/#focus=pic&pic=0321f552-a38f-434b-914b-fc4cd0335ed3), [end of the wall](https://api.panoramax.xyz/#focus=pic&pic=5bc75a09-91c0-42d2-927a-15548e281818), June 2016 (Panoramax) | Stone parapet with a rail on it |
| [Saint-Brès from the N 113](https://api.panoramax.xyz/#focus=pic&pic=46e60ce2-5389-4553-a842-9b97ff62e3a9), March 2025 (Panoramax) | Rubble parapets, road right beside the line |
| [Covered crossing, inside](https://api.panoramax.xyz/#focus=pic&pic=a4105cad-99be-4879-9656-949174422d4b), [portal end](https://api.panoramax.xyz/#focus=pic&pic=5cbbb6ba-ca20-4c65-8d27-4c3283036b9e), [wing wall](https://api.panoramax.xyz/#focus=pic&pic=93f33f9c-0b21-43e8-924f-035b770d8459), June 2016 (Panoramax) | Tall slits on one side, plain wall, sloping coping |
| [Steel bridge, KP 49.97](https://api.panoramax.xyz/#focus=pic&pic=04a879c8-651e-4ed7-8dea-8c33b946e378), June 2016 (Panoramax) | Blue girders, wall on a paler base |
| [Nîmes, town side](https://commons.wikimedia.org/wiki/File:Fa%C3%A7ade_de_la_gare_de_N%C3%AEmes.JPG), 2008 (CC BY-SA 2.5), [2026](https://api.panoramax.xyz/#focus=pic&pic=400652fc-d362-401c-9bfe-68dd8f5d5de4), [open arches](https://api.panoramax.xyz/#focus=pic&pic=29284f0c-4368-446c-9df3-3dbfd03042d3) (Panoramax) | Rubble, rings, louvres, doors, parapet with its refuges on corbels |
| [Nîmes, square](https://commons.wikimedia.org/wiki/File:N%C3%AEmes_zuidingang.jpg), [street under the arches](https://commons.wikimedia.org/wiki/File:N%C3%AEmes_spoorviaduct.jpg), 2014 (CC BY-SA 3.0) | Louvres, low kerb, pipes |

## Dimensions

| Dimension | Status |
|---|---|
| Lengths, edges of the decks, rail and ground levels | measured, IGN LiDAR HD, about 0.3 m |
| Cubelle: 28 arches, one every 8.07 m, refuges every 32 m | period measured on the LiDAR ground, refuges on the orthophoto, shape on photos |
| Saint-Brès: 12 arches, one every 9.3 m | period from the LiDAR ground. Shape of the arches **assumed** |
| Vidourle: 6 arches, one every 15.4 m | open length measured, 92 m. Number and shape of the arches **assumed**, no photo of the side |
| Nîmes: one arch every 8.1 m | length of the viaduct divided by its 187 arches |
| Covered crossing: 78.4 x 19.2 m, top 7.6 m above the rail | measured. Ten slits, their size estimated |
| Steel bridge: 13.8 m wide, 64° to the track, top 7.95 m | measured. Place of both walls and depth of the girders estimated |

## Rebuilding

```powershell
cad run assets/cad/nimes_line_viaducts/nimes_line_viaducts.py MODEL

uv run assets/cad/shared/trim_overlaps.py MODEL

$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/shared/structure_document.py --model MODEL --output content-packs/structures/MODEL/model.glb --max-triangles 24000 --expect MODEL
```

The first command checks that every solid is closed, makes the three levels of detail as text-to-cad models, and writes `build/cad/MODEL.faces.json`, which the others read. The second one removes the faces that would flicker: it must end with 0 overlaps left.

Then the textures, with TextureCraft on the graphics card (`WGPU_BACKEND=vulkan`, set by the script), see `assets/cad/structure_paint`: `unwrap_structure.py MODEL.glb MODEL_painted PIXELS FOLDER MATERIAL...`, then `paint_structure.py MODEL_painted PIXELS FOLDER OUTPUT GROUND`.

| Model | Pixels | Ground | Painted materials |
|---|---|---|---|
| `cubelle_viaduct_section`, `cubelle_viaduct_end` | 2048, 1024 | -8 | `viaduct_stone weathered_stone` |
| `nimes_viaduct_open`, `nimes_viaduct_closed`, `nimes_station_viaduct_town` | 2048 | -7.2 | `viaduct_stone_nimes weathered_stone` |
| `nimes_station_viaduct_square` | 2048 | -7.2 | `viaduct_stone_nimes weathered_stone` |

`saint_bres_viaduct` and `vidourle_viaduct` use the repeating `bridge_masonry_painted`, 1024, `tile=8`, on `viaduct_stone`. `bridge_concrete_painted`, 512, `tile=8`, goes on the `bridge_concrete` of both high-speed crossings, and of the parapets of the other viaducts.
