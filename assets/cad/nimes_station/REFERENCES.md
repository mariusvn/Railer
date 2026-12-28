# Nîmes-Centre: references

Six models of the station, from `nimes_station.py`. The viaduct that carries it is in `../nimes_line_viaducts`. No photo is stored in the project. Object numbers are those of `docs/survey/baillargues-nimes.md`.

| Model | Object | What it holds |
|---|---|---|
| `nimes_station_front` | S41 | Front wall between track A and the avenue, walkway beside track A |
| `nimes_train_shed` | S40, S43 | Shells, wall on the island, white membrane, two-storey cabin and flat roofs behind |
| `nimes_canopy_nimes_end`, `nimes_canopy_montpellier_end` | S46, S38 | Flat canopies of platform A/B, stairs railing |
| `nimes_island_building_nimes_end` | S45 | White pavilion with its iron canopy, signal cabin at the tip |
| `nimes_island_building_montpellier_end` | S39 | Two pavilions, flat canopy, small annex |

The side of the tracks is detailed. The street side has its arches, mouldings, clock and pediments, without joints or doors inside the gallery.

## Placing the models

**One place and one heading for the six models.** +X runs along the tracks towards Sète, +Z looks at the town (Avenue Feuchères), Y 0 is the top of the rail. The platforms of the game must be at +0.55 m.

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 grid | Heading of +Z, route | Y 0, NGF |
|---|---|---|---|---|---|
| `nimes_*` | 809895.0, 6304668.0 | 49562.6, 41567.7 | 309.4° | 310.0° | 46.2 |

| In this frame | Z |
|---|---|
| Track A | about +10.4 |
| Platform A/B | +3.0 to +8.8 |
| Tracks B and C | about 0 and -4 |
| Island C/E | -5.5 to -22 |
| Outer faces of the viaduct | +13 on the town side, -36.5 on the square |

BD TOPO buildings to remove: `BATIMENT0000000314426225`, `...6227`, `...6229`.

## Corrections to the survey

- The shed is not seven equal shells: **six high ones, 10.6 m wide, every 14.2 m, over lower strips**, with crescents between them that are **open to the sky**, without glass (LiDAR and photos).
- It is 101 m long, from X -52 to +49.

## Photos

| Link | What it shows |
|---|---|
| [Front, straight on](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_3.jpg), [close](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_4.jpg) (CC BY-SA 4.0) | 19 bays, pediments, clock, mouldings: source of the proportions |
| [Track A, summer 2018](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_depuis_la_voie_A_en_soir%C3%A9e_(%C3%A9t%C3%A9_2018).JPG), [under the shed](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_couverte_depuis_la_voie_A_en_soir%C3%A9e_(%C3%A9t%C3%A9_2018).JPG) (CC BY-SA 4.0) | Canopy, columns, ribs, ties, crescents, pilasters, walkway with its chains |
| [Throat towards Montpellier](https://commons.wikimedia.org/wiki/File:Entr%C3%A9e_Gare_de_N%C3%AEmes_en_soir%C3%A9e_(%C3%A9t%C3%A9_2018).JPG) (CC BY-SA 4.0) | Signal cabin, white pavilion, iron canopy, end of the shed |
| [From the square](https://commons.wikimedia.org/wiki/File:N%C3%AEmes_zuidingang.jpg) (CC BY-SA 3.0) | Shells, membrane, two-storey cabin |
| [From a train, June 2016](https://api.panoramax.xyz/#focus=pic&pic=2151257d-fa25-4c9d-bc3f-3e60910515f0), [another](https://api.panoramax.xyz/#focus=pic&pic=7ffeef9f-cb5b-4352-89ce-0ed0fa27106d), [end of the shed](https://api.panoramax.xyz/#focus=pic&pic=b3bbdd66-8516-47b6-94e0-63be0c50fdca) (Panoramax) | Inside of the front wall: windows with one bar, frames, paired pilasters, blind clock bay |
| [Street, October 2026](https://api.panoramax.xyz/#focus=pic&pic=912e8d6b-0d91-4076-aa7d-09a2431d495f), [corner](https://api.panoramax.xyz/#focus=pic&pic=b6c3b860-e5c6-4da1-8ec4-a4058efa9ce6) (Panoramax) | Gallery, lanterns, blind end bays |

## Dimensions

| Dimension | Status |
|---|---|
| Plans, lengths, ridges, eaves, tops of the canopies, pediments and balustrade | measured, IGN LiDAR HD, about 0.3 m |
| 19 bays of 4.95 m | counted, pitch from the length |
| Openings, mouldings, pilasters | measured on photos, about 5 % |
| Ribs and ties of the shed, columns of the canopies | place from the orthophoto, section estimated |
| Arches of the wall on the island | **estimated**: number and size seen only at an angle |
| Openings of both island buildings | **estimated**: one end seen on one photo. The Montpellier end has no photo and copies the other |

## Left out or simplified

- No SNCF logo, advert, drinks machine or poster: screens and boards are blank. The clock has no hands.
- The holes of the stairs are dark plates on the platform.
- Glass entrance on the square (S42), portals and signals (S37, S47).

## Rebuilding

```powershell
cad run assets/cad/nimes_station/nimes_station.py MODEL

uv run assets/cad/shared/trim_overlaps.py MODEL

$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/shared/structure_document.py --model MODEL --output content-packs/structures/MODEL/model.glb --max-triangles 90000 --expect MODEL
```

The first command checks that every solid is closed, makes the three levels of detail as text-to-cad models, and writes `build/cad/MODEL.faces.json`, which the others read. The second one removes the faces that would flicker: it must end with 0 overlaps left. `nimes_train_shed` needs it twice.

Then the textures, with TextureCraft on the graphics card (`WGPU_BACKEND=vulkan`, set by the script), see `assets/cad/structure_paint`: `unwrap_structure.py MODEL.glb MODEL_painted PIXELS FOLDER MATERIAL...`, then `paint_structure.py MODEL_painted PIXELS FOLDER OUTPUT GROUND`.

| Model | Pixels | Ground | Painted materials |
|---|---|---|---|
| `nimes_station_front` | 4096 | 0.1 | `white_limestone carved_white_limestone weathered_stone station_concrete` |
| `nimes_train_shed` | 4096 | 0.55 | `weathered_stone soffit_concrete station_concrete render_pale_cream canopy_cream shed_roof_brown` |
| both canopies | 2048 | 0.55 | `station_concrete` |
| `nimes_island_building_nimes_end` | 2048 | 0.55 | `render_pale_cream carved_white_limestone shed_roof_brown` |
| `nimes_island_building_montpellier_end` | 2048 | 0.55 | `render_pale_cream carved_white_limestone canopy_cream` |
