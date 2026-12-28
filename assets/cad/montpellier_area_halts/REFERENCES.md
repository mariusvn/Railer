# Baillargues, Saint-Aunès, Villeneuve-lès-Maguelone: references

One script for the four small models of these stations. No photo is stored in the project. Object numbers are those of `docs/survey/baillargues-vic-mireval.md`.

## Placing the models

`Y` 0 is the platform or the ground. **+Z** looks at the track. The origin is the middle of the plan, except for the wall.

| Model | Object | Lambert-93 | Plane of the route | Heading of +Z | Height, NGF |
|---|---|---|---|---|---|
| `baillargues_shelter` | O02, left platform | 781311.13, 6284338.98 | 20787.13, 21522.26 | 333.3° | 25.3 |
| `baillargues_shelter` | O01, right platform | 781374.50, 6284393.83 | 20851.02, 21576.48 | 153.2° | 25.3 |
| `saint_aunes_shelter` | O13, right platform | 777749.45, 6282302.12 | 17206.98, 19520.41 | 184.9° | 31.1 |
| `saint_aunes_wall` | O14 | 777769.38, 6282299.17 | 17226.88, 19517.26 | 184.9° | 31.1 |
| `villeneuve_station` | O67 | 768718.20, 6271992.85 | 8080.22, 9301.65 | 295.7° | 6.95 |
| `vic_mireval_shelter_left` | O69, left platform | 768721.31, 6272004.99 | 8083.45, 9313.75 | 295.7° | 6.55, top of the rail |
| `vic_mireval_shelter` | O70, right platform | 768698.28, 6271993.61 | 8060.32, 9302.59 | 115.7° | 6.55, top of the rail |

BD TOPO buildings to remove: `BATIMENT0000002000320072` and `BATIMENT0000000044548276` (Baillargues), `BATIMENT0000000208650186` (Villeneuve). **Keep** `BATIMENT0000000208570083` at Saint-Aunès: it is a tiled outbuilding behind the platform, not the shelter.

`baillargues_shelter` has a concrete base 3 m deep: behind the left platform the ground falls to 22.6 m NGF.

## Photos

On Wikimedia Commons, opened once. Our tools no longer request that site.

| File | What it shows |
|---|---|
| Gare de Baillargues juillet 2017 (CC BY-SA 4.0) | Shelter of the left platform: closed end, posts, roof |
| Gare de St-Aunèes par Cramos, ZGC en gare de St-Aunès par Cramos, 2013 (CC BY-SA 3.0) | Shelter, wall with its buttresses, steps |
| BV Villeneuve-lès-Maguelone par Cramos, (2), 2017 (CC BY-SA 4.0) | Building from the track and its gable towards Sète |
| Villeneuve les Maguelone gare, 2011 (CC BY-SA 4.0) | Building and left shelter from the front |

## Dimensions

| Dimension | Status |
|---|---|
| Outlines, roofs and ridges, wall and steps of Saint-Aunès | measured, IGN LiDAR HD and orthophoto, about 0.3 m |
| Shelter of Saint-Aunès | 3.9 x 1.7 m, plan from the orthophoto, height estimated 2.3 m |
| Windows, doors, corners, chimneys, panels, benches | estimated from photos |
| Rear of the station of Villeneuve and its gable towards Montpellier | copied from the sides that are known |
| Right shelter of Baillargues | same model as the left one, turned: no photo |

Left to the generated buildings, because no photo was found: the annex of Villeneuve (O68) and the former station of Les Mazes-le-Crès (O17). The ramps and stairs of the subway of Baillargues (O03) are not modelled.

## Rebuilding

From the project root, for each model of `MODELS`. Limits: 6000, and 24000 for `villeneuve_station`.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/montpellier_area_halts/halts.py --model villeneuve_station --output build/villeneuve_station/model.glb --max-triangles 24000 --expect villeneuve_station
```

`villeneuve_station` then gets `villeneuve_station_painted`, 2048, from `render_beige white_limestone carved_white_limestone rubble_stone blind_door brick`, with the ground at 0. See `assets/cad/structure_paint`.
