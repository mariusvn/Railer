# Road bridges over the line: references

Five bridges between Vic-Mireval and Sète, from one script. No photo is stored in the project.

| Model | KP | Road |
|---|---|---|
| `d114_road_bridge` | 91.362 | D114, with the cycle path on its deck and the one that passes under it |
| `d114e3_road_bridge` | 92.031 | D114E3 |
| `d612_road_bridge` | 95.671 | D612, also over the former main road |
| `d600_road_bridge` | 102.144 | D600, twin bridges in one model |
| `d2_road_bridge` | 104.822 | D2 viaduct at the end of the platforms of Sète, with 55 m of its south ramp |

## Placing the models

- **Origin**: on track V1, at the top of the rail, where the middle of the bridge crosses it (`d600`: between the two bridges).
- **+X** follows the track towards Sète, **+Z** points to its right (town side at Sète, Gardiole side before).
- Positions are in `scenery.ron`. They come from the track of the route, not from the map: accuracy about 0.5 m for the bridge.

| Model | Lambert-93 | Heading of +Z | Rail level |
|---|---|---|---|
| `d114_road_bridge` | 764228.4, 6266609.1 | 304.9° | 2.55 m |
| `d114e3_road_bridge` | 763890.9, 6266036.1 | 298.4° | 2.29 m |
| `d612_road_bridge` | 762194.8, 6262824.7 | 298.4° | 2.01 m |
| `d600_road_bridge` | 758722.3, 6257977.1 | 344.9° | 4.06 m |
| `d2_road_bridge` | 756156.7, 6257269.3 | 348.8° | 3.66 m |

## Photos

From [Panoramax](https://panoramax.fr), CC BY-SA 4.0 or Licence Ouverte 2.0.

| Link | What it shows |
|---|---|
| [D114, side span](https://api.panoramax.xyz/#focus=pic&pic=5949d305-6c17-4de2-b92f-bf8bfd17c63b), [from the east](https://api.panoramax.xyz/#focus=pic&pic=727239d7-4c60-4e66-98e7-4577e7f2a1a5), [underside](https://api.panoramax.xyz/#focus=pic&pic=9456b56f-6d25-4cb9-a8dd-acf8cf0fc6a7), [further away](https://api.panoramax.xyz/#focus=pic&pic=7edf63f1-d681-40cd-9295-b9b260b29f04) | November 2025. Beams, cap beam, guards over the wires, rusty railing, lower boardwalk with its steel wall |
| [D114, deck](https://api.panoramax.xyz/#focus=pic&pic=66851c19-227c-41c2-8be1-745cef6a1edf) | Cycle path on boards between two mesh fences |
| [D612 towards the sea](https://api.panoramax.xyz/#focus=pic&pic=cf7cdb69-b394-437c-af58-cdd6c3d3d11a), [towards the Gardiole](https://api.panoramax.xyz/#focus=pic&pic=bca0d9e5-b117-4552-bb60-956e469de05d) | 2026. Barriers with three rails, leaning screens |
| [D600, blue bridge](https://api.panoramax.xyz/#focus=pic&pic=7fe7306a-955e-4695-a28d-a809371f0122), [along it](https://api.panoramax.xyz/#focus=pic&pic=1557d10a-f6e1-4a15-9471-ed4dd7b20970), [2026](https://api.panoramax.xyz/#focus=pic&pic=a25b3da1-cf2b-4ef4-b03f-d446d71323f0) | Blue barriers and screens |
| [D600, older bridge](https://api.panoramax.xyz/#focus=pic&pic=1588ef2e-14b3-4e3c-979e-4c12c41d526e), [along it](https://api.panoramax.xyz/#focus=pic&pic=1c13b12f-8bb4-4664-afe4-3d9edbd0cecf) | Concrete barriers, pale railing |
| [D2 from the east](https://api.panoramax.xyz/#focus=pic&pic=c73c70ec-384f-43d5-844a-b5c23057a42c), [further away](https://api.panoramax.xyz/#focus=pic&pic=643fce94-b133-4dc9-9b23-c8426ec2cfb0) | 2026. Slab, tapered walls, ramp with projecting stones |
| [D2 underside, road span](https://api.panoramax.xyz/#focus=pic&pic=86348049-d614-4794-96b7-69193fb22101), [deck](https://api.panoramax.xyz/#focus=pic&pic=23572fa1-9d24-4eef-a939-5e90c497abff) | Thickness of the slab, kerbs, railing, screens |

**Not found**: any photo of the D114E3 bridge. Its supports and railings copy those of the D114. Also the undersides of the D612 and D600 bridges.

## Dimensions

| Dimension | Status |
|---|---|
| Course, width and height of the roads | measured, IGN LiDAR HD surface model, 0.5 m grid, about 0.2 m |
| Ends of the decks | measured, where the surface and the ground models part |
| Height of the older D600 bridge over the tracks | **raised by up to 0.28 m**: measured 6.0 m above the rail, but the contact wire of the game is always at 5.5 m |
| Piers of the D114 and of the D2 | estimated from the photos, about 1 m |
| Piers of the D114E3, D612 and D600 | assumed, clear of the tracks and roads |
| Thickness of the decks | estimated: 0.75 to 1.0 m, 0.5 m for the older D600 bridge |
| Railings, screens, kerbs | estimated from the photos |
| Levels of the lower cycle path | estimated from the shadows of the 2024 orthophoto and the photos |

## Rebuilding

From the project root, for each model of `MODELS`:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/road_bridges/road_bridges.py --model d114_road_bridge --output content-packs/structures/d114_road_bridge/model.glb --max-triangles 16000 --expect d114_road_bridge
```

`--max-triangles`: 16000 for `d114`, 10000 for `d114e3`, 11200 for `d612`, 14600 for `d600`, 40000 for `d2`, which is seen from the platforms.
