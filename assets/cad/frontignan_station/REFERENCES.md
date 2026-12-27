# Frontignan station: references

`frontignan_station` is one model, as in summer 2026: the building on two levels, the retaining wall with its clock turret, and the small second building north of the garden. The rail bridge just after the station is in `../frontignan_canal_bridge`, the platform furniture in `../vic_mireval_station`.

No photo or drawing is stored in the project. Photos were opened, compared with renders, and left out.

## Placing the model

- **Y = 0 is the top of the rail, 6.10 m NGF**, next to the origin. The line climbs 6.1 ‰ towards Sète here, so the rail is about 0.2 m lower at the second building.
- **Origin**: middle of the upper building. Lambert-93 **761452.24, 6260938.81**, WGS84 **43.4448958 N, 3.7587989 E**, KP 97.706. Accuracy about 0.5 m.
- **+Z** is the normal of the street front, towards the town: grid heading **278.0°**, true heading **278.6°**. Accuracy about 0.5°.
- **+X** runs along the platforms towards Sète: grid heading 188.0°, true heading 188.6°.

| Level | Height above rail | Status |
|---|---|---|
| Street and forecourt | -4.55 m (1.55 m NGF) | estimated, LiDAR |
| Garden between the two buildings | about 0 to +0.1 m | estimated, LiDAR |
| Paving at the foot of the platform wall | +0.12 m, the platform slopes down to the building | estimated, photos and LiDAR |
| Platform edge | +0.25 m | estimated, LiDAR |

**Terrain.** The ground must fall from the garden to the street at the retaining wall, X -29.6 to -11.9, Z +4.9 to +5.3. South of the building, X above 12.5 and Z above about -4, the car park is at street level: the terrain or the engine must hold the edge of the platform there. Walls go down to -4.95 m.

## Platforms (not modelled)

| Platform | Edge along the track | Back | Length |
|---|---|---|---|
| Right, track V2, in front of the building | Z -9.4 | building wall at Z -4.15, garden or fence elsewhere | X -369 to +50, 419 m |
| Left, track V1 | Z -17.9 | Z -21.4 | X -369 to +44, 413 m |

- Track centres: Z -11.0 (V2) and Z -16.3 (V1).
- Lengths are confirmed (SNCF). Positions are estimated from the LiDAR and the orthophoto, ±0.3 m near the building. Further away the platforms follow the track, which curves.
- The canopy brackets are fixed to the wall: nothing stands on the platform. The underpass and its stairs are not modelled, their position was not found.

## Photos

On Wikimedia Commons, CC BY-SA 4.0 unless noted.

| Link | What it shows |
|---|---|
| [Frontignan gare](https://commons.wikimedia.org/wiki/File:Frontignan_gare.JPG) | Street front, 2008: main source for the bays, the rounded corner, the wall and the turret |
| [Gare 257](https://commons.wikimedia.org/wiki/File:Frontignan_(34)_Gare_257.jpg) | Clock turret close up, 2024 |
| [Gare 258](https://commons.wikimedia.org/wiki/File:Frontignan_(34)_Gare_258.jpg) | Platform side, 2024: door, canopy, roof, back of the turret, second building |
| [Z 27765](https://commons.wikimedia.org/wiki/File:GARE_DE_FRONTIGNAN_(16898094030).jpg) (CC BY 2.0) | North gable, name plate, canopy brackets, 2015 |
| [Z 27891](https://commons.wikimedia.org/wiki/File:Z_27891_(16463189424).jpg) (CC BY 2.0) | Canopy from below, corner of the left platform shelter, 2015 |
| [Gare de Frontignan, été 2018](https://commons.wikimedia.org/wiki/File:Gare_de_Frontignan_(été_2018).JPG) | Platforms from the cab, lamp posts |

Not found: the south gable, bays 2 to 6 of the platform side up close, the left platform shelter from the front, any photo of the street front after 2008.

**The rounded street canopy is gone.** It is on the 2008 photo, on the 2018 orthophoto, on the 2021-2023 mosaic and in the LiDAR, but absent from the IGN orthophotos of July 2024 and 2025. It is left out. It was a concrete slab about 3 m deep around the rounded corner, 4.3 m above the street. What the wall looks like where it was removed is unknown.

## Measurements

[IGN LiDAR HD](https://geoservices.ign.fr/lidarhd) (0.5 m), [BD ORTHO](https://geoservices.ign.fr/bdortho) of July 2024 and [BD TOPO](https://geoservices.ign.fr/bdtopo). Bays were scaled by solving the camera of the 2008 photo: positions fit within about 0.2 m.

| Dimension | Value | Status |
|---|---|---|
| Upper building | 24.3 x 8.3 m, eaves 3.85 m and ridge 5.3 m above rail | estimated, LiDAR and photos |
| Lower building, street front | parapet 5.6 m above the street, front 16.55 m in front of the platform wall | estimated. LiDAR gives at least 5.3 m |
| Rounded corner | ellipse of 6.6 x 7.5 m | estimated, orthophoto |
| Street bays | 4 on the straight part, every 4.1 m, 2.9 m wide, 3.2 m high, plus 3 on the curve | counted. Sizes estimated from the 2008 photo |
| Platform bays and canopy brackets | 6 each, every 3.8 m | spacing measured between bays 1 and 2, the others estimated |
| Platform canopy | 19.5 x 2.6 m, 2.75 m above the platform | estimated, orthophoto and LiDAR |
| Clock turret | X -22.0, top 8.3 m above the street | estimated, photos and orthophoto |
| Second building | 10.7 x 8.4 m, ridge 5.3 m above rail | estimated, LiDAR and orthophoto |
| Windows of the second building | 4, every 2.3 m | 3 counted, the fourth estimated |

## Rights and simplifications

- No logo or brand. The station name is kept on the gable and on the turret. Both clocks and the letters are plain geometry, and the clock is stopped.
- The end walls are really about 5° off square with the long walls. The model is square, which moves the corners by up to 0.4 m.
- Bays 2 to 6 of the platform side are plain closed doors. Notices and aerials are left out.
- The six-sided stones of the arches follow the 2024 photo of the turret. Their size is estimated.
- The lamps of the street front and the downpipes are placed from the 2008 photo, about ±0.5 m.
- The tiled shelter of the left platform (10.9 x 3.2 m, BD TOPO) is not modelled: only one corner is visible on the photos.

## Rebuilding

From the project root. One command builds a model with its three levels of detail: `optimize_building.py` runs the script inside Blender. `cad run` is not used for buildings, see the top of `sete_station/structure_shapes.py`.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/frontignan_station/frontignan_station.py --model frontignan_station --output content-packs/structures/frontignan_station/model.glb --max-triangles 60000 --expect frontignan_station
```
