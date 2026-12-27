# Frontignan canal bridge: references

Rail bridge over the Canal du Rhône à Sète and its two quays, KP 97.77, with the two white steel decks installed in November 2021. Older photos show the green riveted bridge that they replaced: do not use them for the decks. No photo is stored in the project.

## Placing the model

- **Y = 0 is the top of the rail, 6.25 m NGF.** The bridge is level. The quays are at about -5.05 m, the water at about -6.1 m.
- **Origin**: middle of the canal span, halfway between the tracks. Lambert-93 **761456.56, 6260865.69**, WGS84 **43.4442376 N, 3.7588436 E**. Accuracy about 0.5 m in plan and 0.2 m in height.
- **+X** runs along the bridge towards Sète: grid heading 187.6°, true heading 188.2°.
- **+Z** points towards the town: grid heading **277.6°**, true heading **278.2°**. Accuracy about 0.5°.
- The tracks are at Z -2.7 (V1) and Z +2.7 (V2). They curve very slightly, by about 0.2 m over the bridge.

The engine makes the rails, sleepers and ballast. The decks are troughs: their floor is at **-0.65 m**, and ballast fills them between Z 0.75 and 4.95 on each side. Terrain, quays and water are not in the model: piers and abutments go down to -5.6 m.

The platforms of the station end about 5 m before the north abutment, where its upright walls start.

## Photos

| Link | What it shows |
|---|---|
| [Inventory page](http://www.massifcentralferroviaire.com/fiches/fichepra.php?VARpontsrailsID=1208) (all rights reserved) | **New bridge, 6 May 2023**, town side, Sète half: only photo found, main source. Also the old bridge in 2016 |
| [Works, Hérault Tribune](https://echo-des-tribunes.com/herault-tribune/articles/frontignan-travaux-pour-le-remplacement-du-pont-ferroviaire) (all rights reserved) | Old decks, with the north pier and abutment that were kept |
| [Railway bridge 01](https://commons.wikimedia.org/wiki/File:Railway_bridge,_Frontignan_01.jpg) (CC BY-SA 4.0) | Old deck, and the stone pier with its round noses |

Not found: the new bridge from the sea side, from below, or its north half.

## Dimensions

| Dimension | Value | Status |
|---|---|---|
| Decks | two, one per track, renewed in November 2021 | confirmed, press and inventory |
| Total length | 46 m, modelled as 41.6 m of spans plus the seats | confirmed, inventory |
| Canal span | 26 m | estimated, orthophoto of July 2024 |
| End spans over the quays | 7.8 m each | estimated, orthophoto |
| Skew | ends move 0.6 m per metre of width, about 31° | estimated, orthophoto |
| Width over the walkways | 12.4 m | estimated, orthophoto |
| Girders | two per deck, 4.2 m apart, 1.4 m deep, top 0.3 m above rail | spacing from the orthophoto, depth from the 2023 photo |
| Walkway and railing | walkway 0.25 m below the top of the rail, handrail 0.95 m above it | estimated, photo |
| Railing posts | every 1.5 m on the canal span, 1.13 m on the end spans | estimated by solving the camera of the photo |
| Piers and abutments | see the script | estimated, photo |
| Underside: cross beams, bearings | see the script | assumed, usual for this type of deck |

## Simplifications

- The north half mirrors the south half, except its abutment, which has upright walls as on the photos of the works.
- The dark cover between the end spans is assumed to be a grating.
- Pipes, cables, signals, masts and the joints of the masonry are left out.

## Rebuilding

From the project root. One command builds a model with its three levels of detail: `optimize_building.py` runs the script inside Blender. `cad run` is not used for buildings, see the top of `sete_station/structure_shapes.py`.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/frontignan_canal_bridge/frontignan_canal_bridge.py --model frontignan_canal_bridge --output content-packs/structures/frontignan_canal_bridge/model.glb --max-triangles 60000 --expect frontignan_canal_bridge
```
