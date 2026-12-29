# Stations between Nîmes and Avignon: references

Eleven models from `rhone_line_stations.py`. No photo is stored in the project. Object numbers are those of `docs/survey/nimes-avignon.md`. Avignon-Centre is in `assets/cad/avignon_station`.

## Placing the models

Y 0 is the platform. **+Z looks at the tracks.** The origin is the middle of the main block. The platforms of the game give the final height. The plane of the route was fitted on the points of the survey: up to 0.8 m of error. 

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 grid | Heading of +Z, route | Y 0, NGF |
|---|---|---|---|---|---|
| `tarascon_station` | 833377.4, 6301628.9 | 73011.5, 38295.7 | 172.3° | 172.9° | 17.4 |
| `tarascon_platform_shelter` | 833372.6, 6301655.2 | 73006.9, 38322.0 | 176.0° | 176.6° | 17.4 |
| `tarascon_tiled_shelter` | 833373.5, 6301589.8 | 73007.2, 38256.6 | 336.0° | 336.6° | 17.4 |
| `beaucaire_station` | 832556.3, 6301724.0 | 72191.4, 38399.0 | 8.3° | 8.9° | 17.9 |
| `beaucaire_shelter` | 832558.5, 6301749.7 | 72193.9, 38424.7 | 187.0° | 187.6° | 17.9 |
| `jonquieres_station` | 823347.7, 6300963.9 | 62976.6, 37731.0 | 48.9° | 49.5° | 60.1 |
| `jonquieres_goods_shed` | 823362.3, 6300975.0 | 62991.3, 37742.0 | 227.0° | 227.6° | 60.1 |
| `graveson_station` | 840625.8, 6306765.8 | 80310.6, 43359.2 | 317.4° | 318.0° | 19.6 |
| `barbentane_station` | 843187.6, 6312377.8 | 82928.7, 48945.0 | 111.6° | 112.2° | 21.0 |
| `pont_du_gard_station` | 821258.9, 6303153.1 | 60909.8, 39940.6 | 34.4° | 35.0° | 61.0 |
| `pont_du_gard_footbridge` | 821263.0, 6303150.3 | 60913.9, 39937.8 | 34.4° | 35.0° | 61.0 |

The place of both shelters of Tarascon is known to about 1 m, their heading to about 3°. `pont_du_gard_footbridge` starts at the edge of the roof of the hall.

BD TOPO buildings to remove, by the end of their number: `040354839`, `040354844`, `040354857` (Tarascon), `314584676`, `314584683` (Beaucaire), `314848663`, `314848664` (Jonquières), `258140226` (Graveson), `259315985` (Barbentane), and the station of Nîmes-Pont-du-Gard.

**Manduel-Redessan** (S01) has no model: only its two platforms are left, which the game builds.

## Corrections to the survey

- **Beaucaire**: the building still standing (S07) is on the right, closed, over a basement with a passage. The basement with the shelter (S08) is on the other side of the tracks.
- **Jonquières**: two buildings are left, the house and a goods shed on the other platform.
- **Tarascon**: the tracks pass on both sides of the building. The curved hall looks at the line Paris - Marseille.

## Photos

| Link | What it shows |
|---|---|
| [Tarascon, curved hall](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_et_poste_de_la_gare_de_Tarascon_par_Cramos.JPG), [platform shelter](https://commons.wikimedia.org/wiki/File:Abri_dir_Avignon_%C3%A0_Tarascon_par_Cramos.JPG), 2013; [tiled shelter](https://commons.wikimedia.org/wiki/File:Gare_de_Tarascon_12.jpg), [arched doors](https://commons.wikimedia.org/wiki/File:Gare_de_Tarascon_07.jpg), 2021 | Every opening of the southern side, letters, piers, panes |
| [Beaucaire, end of the building](https://commons.wikimedia.org/wiki/File:Gare_de_Beaucaire_02.jpg), [passage](https://commons.wikimedia.org/wiki/File:Gare_de_Beaucaire_01.jpg), 2015; [shelter](https://commons.wikimedia.org/wiki/File:Abri_de_Beaucaire_par_Cramos.JPG), 2013 | Blocked bay, chimneys, sign, basement, concrete shelter and its wall |
| [Jonquières](https://commons.wikimedia.org/wiki/File:Vue_de_la_gare_de_Jonqui%C3%A8res-St-Vincent_par_Cramos.jpg), 2013 | Corner of the house behind trees, gable of the shed |
| [Graveson, tracks](https://commons.wikimedia.org/wiki/File:Graveson-gare_voies.jpg), [yard](https://commons.wikimedia.org/wiki/File:Graveson-gare_cour.jpg), 2018 | All four sides |
| [Barbentane, tracks](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_BV_PLM.jpg), [from the bridge](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_gare_PLM.jpg), 2018 | Pediment, low gabled end, chimneys |
| [Nîmes-Pont-du-Gard, footbridge](https://commons.wikimedia.org/wiki/File:Platforme_TER_-_Gare_de_N%C3%AEmes-Pont-du-Gard_(Redessan,_FR30)_-_30-11-2023_1.jpg), [stairs of the hall](https://commons.wikimedia.org/wiki/File:Escaliers_-_Gare_de_N%C3%AEmes-Pont-du-Gard_(Redessan,_FR30)_-_30-11-2023.jpg), 2023; [long wing](https://commons.wikimedia.org/wiki/File:N%C3%AEmes-Pont-du-Gard_2020_06.jpg), 2020; [lower platforms](https://commons.wikimedia.org/wiki/File:L05_935_Bf_N%C3%AEmes_Pont-du-Gard.jpg), 2025 | Screens, posts, lift, terracotta panels, timber under the roof |

## Dimensions

| Dimension | Status |
|---|---|
| Plans, eaves and ridges | measured, IGN BD TOPO, LiDAR HD and orthophoto, about 0.3 m |
| Openings of Tarascon (south), Graveson, Barbentane | read on photos, about 10 % |
| Tarascon, side of the line of Nîmes; Beaucaire, side of the tracks; Jonquières, fronts | **estimated**: hidden or not on any photo |
| Barbentane, southern low end | **assumed** the same as the northern one, as its plan is |
| Pont-du-Gard, hall inside and side of the square; stairs of the footbridge | simplified, stairs **assumed** |
| Street sides | simplified |

Graffiti, logos and posters are left out.

## Rebuilding

```powershell
cad run assets/cad/rhone_line_stations/rhone_line_stations.py MODEL

uv run assets/cad/shared/trim_overlaps.py MODEL

$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/shared/structure_document.py --model MODEL --output content-packs/structures/MODEL/model.glb --max-triangles 70000 --expect MODEL
```

The second command must end with 0 overlaps left. Then the textures, with TextureCraft on the graphics card (`WGPU_BACKEND=vulkan`, set by the script), see `assets/cad/structure_paint`: `unwrap_structure.py MODEL.glb MODEL_painted PIXELS FOLDER MATERIAL...`, then `paint_structure.py MODEL_painted PIXELS FOLDER OUTPUT GROUND`. With `tile=METRES`, only the first one, and the repeating `.painted` file is copied beside the model.

| Model | Pixels | Ground | Painted materials |
|---|---|---|---|
| `tarascon_station` | 4096 | 0 | `render_tarascon tarascon_band render_tarascon_white` |
| `tarascon_platform_shelter` | 1024 | 0 | `shelter_concrete` |
| `tarascon_tiled_shelter` | 1024 | 0 | `render_tarascon_white shelter_concrete` |
| `beaucaire_station` | 2048 | 0 | `render_beaucaire tarascon_band rubble_stone` |
| `beaucaire_shelter` | 1024 | 0 | `shelter_concrete rubble_stone tarascon_band` |
| `jonquieres_station` | 2048 | 0 | `render_jonquieres carved_plm_stone` |
| `jonquieres_goods_shed` | 1024 | 0 | `render_jonquieres carved_plm_stone` |
| `graveson_station` | 2048 | 0 | `render_graveson carved_plm_stone` |
| `barbentane_station` | 2048 | 0 | `render_barbentane carved_plm_stone` |
| `pont_du_gard_station` | 2048 | 0 | `terracotta_panel` |
| `pont_du_gard_footbridge` | | | plain |
