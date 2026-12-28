# Small bridges under the line: references

One script, whose table `BRIDGES` holds the sizes of each bridge. No photo is stored in the project.

Same origin and axes as the road bridges: track V1, top of the rail, +X towards Sète, +Z to the right.

| Model | KP | Under the line | Lambert-93 | Heading of +Z | Rail level |
|---|---|---|---|---|---|
| `ditch_90_52_rail_bridge` | 90.52 | ditch | 764767.5, 6267269.0 | 314.6° | 3.10 m |
| `robine_rail_bridge` | 91.74 | La Robine | 764032.2, 6266296.5 | 300.5° | 2.39 m |
| `robine_flood_rail_bridge` | 91.79 | its flood channel | 764008.4, 6266254.8 | 299.9° | 2.37 m |
| `ditch_93_09_rail_bridge` | 93.09 | ditch | 763396.0, 6265099.0 | 298.4° | 1.84 m |
| `ditch_96_16_rail_bridge` | 96.16 | ditch | 761966.5, 6262392.5 | 298.4° | 2.04 m |
| `frontignan_street_rail_bridge` | 97.64 | street | 761476.4, 6261000.8 | 278.1° | 5.71 m |
| `d129_rail_bridge` | 97.87 | D129 | 761446.2, 6260768.9 | 277.9° | 6.08 m |
| `peyrade_canal_rail_bridge` | 102.284 | Canal de la Peyrade and a cycle path | 758599.0, 6257942.5 | 344.9° | 4.34 m |

**Left out**: KP 100.127, an old path of 8 m in the SNCF list of 2018. Neither the LiDAR nor the orthophoto shows an opening there.

## Photos

| Link | What it shows |
|---|---|
| [D129 bridge](https://api.panoramax.xyz/#focus=pic&pic=7172025c-bfc1-4674-82dd-758d16439b5f), 2026 | Slab, stone wing walls that go down with the bank, railing |
| [Peyrade, from the south](https://api.panoramax.xyz/#focus=pic&pic=f501bafa-c387-4397-86d7-11c0cb9f7848), [underside](https://api.panoramax.xyz/#focus=pic&pic=f5e59e24-a05d-4bfc-85b0-95b92e73bec9) | Concrete deck on ribs, abutment, railing with horizontal rails, cycle path beside the water |

Not found: the other six.

## Dimensions

- Openings, skew, ground under the bridges: measured on the IGN LiDAR HD ground model, about 0.5 m.
- Edges of the decks: measured on the 2024 orthophoto, about 0.3 m.
- Thickness of the decks, wing walls, railings: estimated, from the two bridges with photos.
- The LiDAR ground is closed under the bridges at KP 90.52, 93.09, 96.16 and 97.64: these models only have their two faces, with a dark opening (`is_open=False`).

## Rebuilding

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/rail_bridges/rail_bridges.py --model d129_rail_bridge --output content-packs/structures/d129_rail_bridge/model.glb --max-triangles 3000 --expect d129_rail_bridge
```
