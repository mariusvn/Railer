# Stations between Baillargues and Nîmes: references

Nine models from `nimes_line_stations.py`. No photo is stored in the project. Object numbers are those of `docs/survey/baillargues-nimes.md`.

## Placing the models

Y 0 is the platform. **+Z looks at the tracks.** The origin is the middle of the main block. The platforms of the game give the final height.

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 grid | Heading of +Z, route | Y 0, NGF |
|---|---|---|---|---|---|
| `lunel_station` | 791222.8, 6287359.9 | 30725.3, 24446.3 | 346.5° | 347.0° | 11.0 |
| `lunel_canopy_wide` | 791222.3, 6287375.9 | 30725.0, 24462.3 | 346.5° | 347.0° | 11.6 |
| `lunel_canopy_narrow` | 791219.4, 6287388.0 | 30722.2, 24474.4 | 346.5° | 347.0° | 11.6 |
| `lunel_viel_station` | 788197.6, 6287498.9 | 27702.1, 24614.5 | 345.7° | 346.3° | 15.6 |
| `gallargues_station` | 794380.0, 6291486.2 | 33921.6, 28540.6 | 126.3° | 126.9° | 20.1 |
| `vergeze_station` | 798206.0, 6294187.0 | 37773.0, 31203.3 | 153.8° | 154.4° | 22.9 |
| `milhaud_station` | 804919.9, 6299698.2 | 44539.4, 36647.6 | 315.6° | 316.2° | 32.1 |
| `saint_cesaire_station` | 806836.2, 6302520.5 | 46483.2, 39450.6 | 142.0° | 142.6° | 38.6 |
| `gallargues_shelter`, left | 794402.0, 6291494.0 | 33943.7, 28548.1 | 144.5° | 145.1° | 20.1 |
| `gallargues_shelter`, right | 794412.0, 6291480.0 | 33953.5, 28534.0 | 324.5° | 325.1° | 19.9 |

BD TOPO buildings to remove: `BATIMENT0000000207269742` (Lunel), `BATIMENT0000000208824722` (Lunel-Viel), `BATIMENT0000000225514994` (Gallargues), `BATIMENT0000000314511157` (Vergèze), `BATIMENT0000000225602571` (Milhaud), `BATIMENT0000000314726388` (Saint-Césaire).

**Shelters**: those of Uchaud, Milhaud and the right platform of Vergèze (S26, S27, S28, S31, S32) are plain glass ones of 4 to 5.5 m. Use `platform_furniture_glass_shelter` and `platform_furniture_sign_frame`, which are already in the game.

## Corrections to the survey

- **Vergèze**: the "long platform shelter" (S24) is the marquise of the building. It is part of `vergeze_station`.
- **Lunel**: the station of 2009 is a former goods hall, with a tiled hipped roof, cut stone around its openings and high arched windows.
- **Saint-Césaire**: photos from a train exist, see below.

## Photos

| Link | What it shows |
|---|---|
| [Vergèze](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Verg%C3%A8ze_-_Codognan_par_Cramos.JPG), [from the other platform](https://commons.wikimedia.org/wiki/File:ZGC_en_UM2_%C3%A0_Verg%C3%A8ze_-_Codognan_par_Cramos.JPG), 2013 (CC BY-SA 3.0) | Whole building, marquise, roof |
| [Lunel-Viel, straight on](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Lunel-Viel_par_Cramos.JPG), 2013 (CC BY-SA 3.0) | Track side: every opening measured on it |
| [Gallargues](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Gallargues_par_Cramos.JPG), [shelter](https://commons.wikimedia.org/wiki/File:Gare_de_Gallargues_par_Cramos.JPG), 2013 (CC BY-SA 3.0) | Narrow end, corner of the marquise, shelter |
| [Milhaud](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Milhaud_par_Cramos.JPG), [with a train](https://commons.wikimedia.org/wiki/File:ZGC_%C3%A0_Milhaud_(2)_par_Cramos.JPG), 2013 (CC BY-SA 3.0) | House, annex, bars of the windows |
| [Lunel canopy](https://commons.wikimedia.org/wiki/File:091107_Lunel_IMG_8929.JPG), 2009 (CC BY-SA 3.0) | Section, columns with their rings, letters, railing of the stairs |
| [Lunel building from the street](https://api.panoramax.xyz/#focus=pic&pic=0ccd0ba9-20e7-47d5-bf33-44a2d304a6ea), [other end](https://api.panoramax.xyz/#focus=pic&pic=7603a84e-25dc-45a7-8ee3-413afee77095), 2025 (Panoramax) | Roof, high arched windows. The ground floor is behind a wall |
| [Saint-Césaire, office](https://api.panoramax.xyz/#focus=pic&pic=67165f84-3741-4afb-b555-baae9b0c2b1b), [waiting room](https://api.panoramax.xyz/#focus=pic&pic=152cb029-abf2-472f-9ef9-b5b84b29c8ef), [service wing](https://api.panoramax.xyz/#focus=pic&pic=dc9cd4c3-9e48-4893-8b1e-4056573e0703), June 2016, from a train (Panoramax) | The whole track side |

## Dimensions

| Dimension | Status |
|---|---|
| Plans, eaves and ridges | measured, IGN LiDAR HD and orthophoto, about 0.3 m |
| Openings and mouldings of Vergèze, Lunel-Viel, Milhaud | measured on photos, about 5 % |
| Lunel, ground floor on the track side | **estimated**: no photo from the platform |
| Gallargues, long sides, posts of the marquise and low wing | **estimated**: hidden by trees on the photo. State before the works of 2019-2024 |
| Saint-Césaire | proportions from blurred photos, order of the openings confirmed |
| Street side of every building | openings copied or simplified |

## Left out

- **Footbridge of Valergues** (O12): it is recent, covered, with two stair towers. Only an aerial view was found. A photo from the platform is needed.
- Subway of Lunel (S12), foot crossings of Gallargues and Saint-Césaire (S15, S35).
- Logos, posters and adverts: boards are blank.

## Rebuilding

```powershell
cad run assets/cad/nimes_line_stations/nimes_line_stations.py MODEL

uv run assets/cad/shared/trim_overlaps.py MODEL

$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/shared/structure_document.py --model MODEL --output content-packs/structures/MODEL/model.glb --max-triangles 60000 --expect MODEL
```

The first command checks that every solid is closed, makes the three levels of detail as text-to-cad models, and writes `build/cad/MODEL.faces.json`, which the others read. The second one removes the faces that would flicker: it must end with 0 overlaps left.

Then the textures, with TextureCraft on the graphics card (`WGPU_BACKEND=vulkan`, set by the script), see `assets/cad/structure_paint`: `unwrap_structure.py MODEL.glb MODEL_painted PIXELS FOLDER MATERIAL...`, then `paint_structure.py MODEL_painted PIXELS FOLDER OUTPUT GROUND`.

| Model | Pixels | Painted materials, ground at 0 |
|---|---|---|
| `lunel_station` | 2048 | `render_lunel carved_white_limestone` |
| both canopies of Lunel | 1024 | `station_concrete concrete` |
| `vergeze_station` | 2048 | `render_vergeze carved_white_limestone` |
| `lunel_viel_station` | 2048 | `render_lunel_viel weathered_stone carved_white_limestone rubble_stone render_pale` |
| `gallargues_station` | 2048 | `render_gallargues carved_white_limestone` |
| `gallargues_shelter` | 512 | `render_white render_pale_cream` |
| `milhaud_station` | 2048 | `render_milhaud render_milhaud_low carved_white_limestone` |
| `saint_cesaire_station` | 2048 | `render_saint_cesaire` |
