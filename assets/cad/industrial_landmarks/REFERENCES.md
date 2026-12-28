# Industrial landmarks: references

Buildings and masts that make the skyline between Frontignan and Sète. Seen from 40 m to 1.2 km. Names and logos of the companies are left out. No photo is stored in the project.

| Model | What it is | Origin (Lambert-93) | Axes |
|---|---|---|---|
| `waste_to_energy_plant` | Energy recovery plant, KP 102.6 right | 758280, 6257986, ground 2.3 m | +X grid heading 75.5°, +Z towards the line |
| `grain_silo` | Silo of the commercial port | 758531, 6256971, middle of the tower, ground 2.1 m | +X along the cells, grid heading 325.6° |
| `port_crane` | Three cranes on the quay beside it | see `scenery.ron`, ids 37105 to 37107 | +X is the direction of the jib |
| `lattice_floodlight_mast` | Four masts of the stadium of Frontignan, KP 97.9 left | ids 37108 to 37111 | |

Generated buildings replaced: BATIMENT0000000207225745, 0000000207225802, 0000000241367519, 0000002000326035 and 0000002491215395 (plant), 0000000335254604 and 0000000335254620 (silo).

## Photos

| Link | What it shows |
|---|---|
| [Plant, May 2026](https://api.panoramax.xyz/#focus=pic&pic=6c5e87c7-ddeb-4e55-8f6e-30bbef9546ea), [2021](https://api.panoramax.xyz/#focus=pic&pic=62dbbf89-1c73-469e-b067-c0c0aba1ead6) | Vaulted hall, white and blue bands, tall slate building behind, chimneys |
| [Silo, from the east](https://api.panoramax.xyz/#focus=pic&pic=484d495d-410f-4f4b-94b3-86b842890c53), [the same](https://api.panoramax.xyz/#focus=pic&pic=194e5271-b2bb-4374-9184-7af503c3a94c), [from the north](https://api.panoramax.xyz/#focus=pic&pic=ea11663b-6d30-49fe-9a99-31bca8d306fe) | March 2025. Tower, cells, blue gallery, conveyors, crane behind |
| [Floodlight mast, May 2026](https://api.panoramax.xyz/#focus=pic&pic=8b362432-de97-4309-984a-de159e4bc18e) | Lattice mast behind the red wall |

Not found: the plant from the line, the cranes from close by.

## Dimensions

- Silo and older part of the plant: measured on the IGN LiDAR HD, about 0.3 m.
- Tall building of the plant (36.9 m): BD TOPO for its plan and height, photos for its colour. It is newer than the LiDAR.
- Chimneys: 37 m from the LiDAR and a photo, the second one 41 m estimated.
- Cranes: places from the orthophoto, shape and height (41 m) estimated from one distant photo.
- Masts: 28 m, BD TOPO gives 29 m for one of them.

## Rebuilding

From the project root:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/industrial_landmarks/industrial_landmarks.py --model grain_silo --output content-packs/structures/grain_silo/model.glb --max-triangles 9000 --expect grain_silo
```
