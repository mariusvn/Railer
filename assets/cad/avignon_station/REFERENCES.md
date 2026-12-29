# Avignon-Centre: references

Three models from `avignon_station.py`, in one common frame. No photo is stored in the project. Objects S15, S16 and S18 of `docs/survey/nimes-avignon.md`.

## Placing the models

All three go at the same place, with the same heading. X grows eastwards, +Z looks south, Y 0 is the platform. The plane of the route was fitted on the points of the survey: up to 0.8 m of error. 

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 grid | Heading of +Z, route | Y 0, NGF |
|---|---|---|---|---|---|
| `avignon_passenger_building`, `avignon_train_shed`, `avignon_platform_building` | 844929.5, 6317526.6 | 84722.5, 54076.1 | 178.2° | 178.8° | 23.1 |

BD TOPO buildings to remove: those ending in `297734041` (passenger building), `297733116` (shed), `297733114` (platform building) and `297733115` (its canopy).

## Corrections to the survey

- The "large building at the platform ends" (S18) is the **iron train shed**, 125 x 28 m, between two yellow buildings. The platforms outside it have no canopy, except the southern one, against the platform building.
- The front of 1860 is on the town side: a train cannot see it, so it is simple.

## Photos

| Link | What it shows |
|---|---|
| [Shed from the west](https://commons.wikimedia.org/wiki/File:Avignon_Centre_station_2017_4.jpg), [across](https://commons.wikimedia.org/wiki/File:Avignon_Centre_station_2017_1.jpg), [end girder](https://commons.wikimedia.org/wiki/File:Avignon_Centre_station_2017_3.jpg), [southern canopy](https://commons.wikimedia.org/wiki/File:Avignon_Centre_station_2017_6.jpg), 2017 | Girders, legs, corbels, glazed strips, walls and openings, columns |
| [Inside, 2019](https://commons.wikimedia.org/wiki/File:Gare_d%27Avignon-Centre_en_juin_2019_(1).jpg), [with a train, 2018](https://commons.wikimedia.org/wiki/File:CC_6558_sous_les_marquises_d%27Avignon_en_soir%C3%A9e_(juillet_2018).JPG) | Whole section, lantern, small upper windows |
| [From the hotel](https://commons.wikimedia.org/wiki/File:Gare_de_Avignon-Centre_as_seen_from_the_Hotel._.jpg) | End pavilion with its slate roof, shed above it |
| [Front, 2014](https://commons.wikimedia.org/wiki/File:The_facade_of_Gare_de_Avignon-Centre,_11.08.14.jpg), [2026](https://commons.wikimedia.org/wiki/File:Gare_d%27Avignon-Centre,_fa%C3%A7ade,_Avignon,_2026.jpg) | Five bays, balustrade, clock, low annexes |

## Dimensions

| Dimension | Status |
|---|---|
| Plans, eaves, ridges, curve of the shed (28.2 m wide, 8.7 to 15.1 m high), lantern | measured, IGN BD TOPO, LiDAR HD and orthophoto, about 0.3 m |
| Pitch of the girders (7.83 m) and of the openings | **estimated** from photos |
| Order of the doors and windows, depth of the girders | estimated from photos |
| Town side | simplified |

No logo, no advert.

## Rebuilding

```powershell
cad run assets/cad/avignon_station/avignon_station.py MODEL

uv run assets/cad/shared/trim_overlaps.py MODEL

$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/shared/structure_document.py --model MODEL --output content-packs/structures/MODEL/model.glb --max-triangles 70000 --expect MODEL
```

The second command must end with 0 overlaps left. Then the textures, with TextureCraft on the graphics card (`WGPU_BACKEND=vulkan`, set by the script), see `assets/cad/structure_paint`: `unwrap_structure.py MODEL.glb MODEL_painted PIXELS FOLDER MATERIAL...`, then `paint_structure.py MODEL_painted PIXELS FOLDER OUTPUT GROUND`. With `tile=METRES`, only the first one, and the repeating `.painted` file is copied beside the model.

| Model | Pixels | Ground | Painted materials |
|---|---|---|---|
| `avignon_passenger_building` | 4096 | 0 | `render_avignon avignon_stone render_avignon_foot render_avignon_town` |
| `avignon_platform_building` | 4096 | 0 | `render_avignon avignon_stone render_avignon_foot render_avignon_town` |
| `avignon_train_shed`, `avignon_platform_building` | `tile=6` | | `shed_ceiling_brown_painted`: `shed_ceiling_brown` |
