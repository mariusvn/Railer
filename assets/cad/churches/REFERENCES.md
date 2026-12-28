# Churches: references

Far landmarks: 360 m from the line at Frontignan, 480 m at Vic-la-Gardiole. No photo is stored in the project.

`+X` runs along the nave from the tower to the choir, `+Z` to its right. The origin is beside the tower, on the ground.

| Model | Lambert-93 | Heading of +Z | Ground | Replaces |
|---|---|---|---|---|
| `frontignan_church` (Saint-Paul) | 761139.5, 6261197.5 | 145.5° | 3.2 m | BATIMENT0000000207763023 |
| `vic_church` (Sainte-Léocadie) | 764493.5, 6266121.0 | 112.5° | 8.3 m | BATIMENT0000000207327869 |

## Photos

| Link | What it shows |
|---|---|
| [Frontignan, south-east](https://api.panoramax.xyz/#focus=pic&pic=1d33dea9-0ba2-4d55-916c-41aea6d1f047), November 2025 | Tower with its battlements, turret and iron belfry, choir |
| [Frontignan, tower](https://commons.wikimedia.org/wiki/File:Frontignan_-_Eglise_01.jpg) (CC BY-SA 4.0) | Openings of the tower |
| [Vic, page of Monumentum](https://monumentum.fr/monument-historique/pa00103750/vic-la-gardiole-eglise-sainte-leocadie) | West front with its clock turret and bell wall, south wall with its buttresses |
| [Vic, Hérault tourist office](https://www.herault-tourisme.com/fr/fiche/patrimoine-culturel/eglise-sainte-leocadie-vic-la-gardiole_TFOPCULAR034V50G46O/) (all rights reserved) | South wall and choir |

Not found: the north side of the church of Vic, taken as the mirror of the south.

## Dimensions

Plans, heights of the walls, roofs and towers: measured on the IGN LiDAR HD, about 0.5 m. Openings, buttresses, battlements and belfries: estimated from the photos.

## Rebuilding

From the project root:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/churches/churches.py --model frontignan_church --output content-packs/structures/frontignan_church/model.glb --max-triangles 10000 --expect frontignan_church
```

`--max-triangles 12000` for `vic_church`.
