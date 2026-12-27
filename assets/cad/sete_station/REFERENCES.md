# Sète station: references

Four separate files describe the station area as it was in summer 2026. Three are here: `sete_station` (passenger building), `sete_train_shed` and `sete_footbridge`. The bascule bridge is in `../foch_bridge`.

No photo or drawing is stored in the project. Photos were opened, compared with renders, and left out.

## Placing the models

The three models share one orientation and one level, so their offsets are simple differences of origin.

- **Y = 0 is the top of the rail, 3.60 m NGF.** Platforms are at +0.55 m, the forecourt at +0.40 m, the ground north of the tracks at about -0.2 m.
- **+X** runs along the platforms towards Montpellier: grid heading 74.4°, true heading 74.9°.
- **+Z** is the normal of the street front, towards the town: Lambert-93 grid heading **164.4°**, true heading **164.9°**.

| Model | Origin | Lambert-93 | WGS84 |
|---|---|---|---|
| `sete_station` | Middle of the main block, without the central projection | 756445.66, 6257307.87 | 43.4126464 N, 3.6965866 E |
| `sete_train_shed` | Middle of the shed, on the row of columns | 756439.80, 6257328.87 | 43.4128357 N, 3.6965165 E |
| `sete_footbridge` | Middle of the main span, on the deck axis | 756382.46, 6257333.05 | 43.4128779 N, 3.6958094 E |

Accuracy: about 0.3 m for the building and the shed, set on the IGN LiDAR. About 1 m for the footbridge, set on BD TOPO.

BD TOPO alone draws the building 2 to 3 m too far north. Do not use it to check the position.

## Platforms (not modelled)

The engine generates them. Positions are Z values in the frame of `sete_train_shed`: Z grows towards the town. For the frame of `sete_station` subtract 21.8, for `sete_footbridge` add 19.45.

| Platform | Edges under the shed | Height above rail | Status |
|---|---|---|---|
| Side platform, track A | Z +8.3, up to the building wall at +16.6 | 0.55 m | estimated, LiDAR, ±0.25 m |
| Central island, tracks V1 and V2 | Z -4.8 to +1.7 | 0.55 m | estimated, LiDAR, ±0.25 m |
| North island, track D | Z -20.8 to -11.4, passing under the arcade wall | 0.55 m | estimated, LiDAR, ±0.25 m |

- Length: **496 m** each, KP 104.187 to 104.683 (confirmed, SNCF). X = 0 is at KP 104.546. On the LiDAR they run from about X -150 to X +345.
- They are straight from about X -110 to X +100, then curve towards the north on both sides. At X +300 the edges along the tracks have moved by about 5.5 to 7 m.
- The columns of the shed stand on the central island. The brackets, pipes and columns start at platform level, so the platform must be there.
- Stairs of the underpass and their green railings are not modelled: they need a hole in the platform.

## Photos

All on Wikimedia Commons, CC BY-SA 4.0 unless noted.

| Link | What it shows |
|---|---|
| [TER TGV 2026 43](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_43.jpg) | Street front, straight on, July 2026: heights, flagpole, colours |
| [Station 2025 4](https://commons.wikimedia.org/wiki/File:Sète_station_2025_4.jpg) | Five central bays: main source for the centre, attic, clock and joinery |
| [Sete gare face](https://commons.wikimedia.org/wiki/File:Sete_gare_face.JPG) | Whole street front: number of bays, pilasters, end pediments, roof |
| [Gare 301](https://commons.wikimedia.org/wiki/File:Sète_(34)_Gare_301.jpg), [302](https://commons.wikimedia.org/wiki/File:Sète_(34)_Gare_302.jpg), [303](https://commons.wikimedia.org/wiki/File:Sète_(34)_Gare_303.jpg) | Street front, 2024 |
| [TER TGV 2026 42](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_42.jpg) | South-west corner of the building, town stairs of the footbridge |
| [Quais et voies, 2018](https://commons.wikimedia.org/wiki/File:Quais_et_voies_de_la_gare_de_Sète_(été_2018).JPG) | West gables on axis, west end wall of the building: scale of the gable |
| [TER TGV 2026 24](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_24.jpg) | East gables on axis, end pier of the arcade |
| [Station 2025 2](https://commons.wikimedia.org/wiki/File:Sète_station_2025_2.jpg), [2025 3](https://commons.wikimedia.org/wiki/File:Sète_station_2025_3.jpg) | East gable: slotted beam, fins, verge boards |
| [TER en gare de Sète](https://commons.wikimedia.org/wiki/File:TER_EN_GARE_DE_SETE_(17085009151).jpg) (CC BY 2.0) | Close view of the gable, its round heads, columns, brackets |
| [Gare 2023 12](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_2023_12.jpg) | One bay straight on: arcade, columns, slotted beam, trusses. Main source for the shed |
| [Gare 2023 04](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_2023_04.jpg) | 360° view from the central island |
| [Gare 2023 13](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_2023_13.jpg), [SNCF 03](https://commons.wikimedia.org/wiki/File:Sete_Gare_SNCF_03.JPG) (CC0), [marquises, voie C](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_sous_les_marquises_depuis_la_voie_C_(2018).JPG) | Inside the shed: count of the arches and columns |
| [TER TGV 2026 28](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_28.jpg) | Column up close, joinery in 2026 |
| [Station 2025 4](https://commons.wikimedia.org/wiki/File:Sète_station_2025_4.jpg) in full size | Mouldings of the frames, panels of the doors, carved attic, numerals of the clock |
| [TER en gare de Sète](https://commons.wikimedia.org/wiki/File:TER_EN_GARE_DE_SETE_(17085009151).jpg) in full size (CC BY 2.0) | Rivets, slots, fins with their holes, scalloped red board |
| [Gare 2023 12](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_2023_12.jpg), [2023 13](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_2023_13.jpg) in full size | 12 slots per half bay, struts and nodes of the trusses, wall posts with collars, ribs of the roof, corrugated rooflights |
| [TER TGV 2026 28](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_28.jpg) in full size | Column with eight sides, its fluted band and pedestal, straps, loudspeaker |
| [TER TGV 2026 21](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_21.jpg), [22](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_22.jpg), [23](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_23.jpg), [35](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_35.jpg), [36](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_36.jpg) | Footbridge: position of the stairs and lifts, heights only |

No good photo was found of the outside of the arcade wall, the east end wall of the building without its fence, or the roofs from close up.

## Measurements

| Link | Used for |
|---|---|
| [IGN LiDAR HD](https://geoservices.ign.fr/lidarhd), surface and ground models, 0.5 m | Walls, ridges, eaves, platform edges, levels |
| [IGN BD ORTHO](https://geoservices.ign.fr/bdortho), July 2024 | Rooflights, central projection, lifts and stairs of the footbridge |
| [IGN BD TOPO](https://geoservices.ign.fr/bdtopo) | Orientation, length, and the footbridge axis with its altitudes |

## Dimensions

"LiDAR" is about ±0.2 m in height and ±0.5 m in plan. "Photo" is measured on a photo and scaled with the LiDAR, about ±5 %.

| Dimension | Value | Status |
|---|---|---|
| Building, length over the cornices | 98.5 m | confirmed, BD TOPO |
| Building, depth of the main block | 10.3 m, plus 4.2 m for the centre | estimated, LiDAR |
| Centre, width | 23.7 m | estimated, LiDAR and photo |
| Cornice above the forecourt | 7.3 m | estimated, LiDAR |
| Main ridge above the forecourt | 8.9 m | estimated, LiDAR |
| Top of the clock hood above the forecourt | 11.5 m | estimated, photo, LiDAR gives at least 11.1 m |
| Flagpole above the forecourt | 17.2 m | estimated, photo |
| Bays on the street | 9 + 5 + 9, wings every 3.95 m | counted. Pitch estimated |
| Openings on the street | 2.0 to 2.2 m wide, 4.95 to 5.2 m high | estimated, photo |
| Bays on the platform | 25, every 3.93 m | counted on photos, pitch from the length |
| Openings on the platform and in the arcade | 1.85 m wide, 4.2 m high | estimated, photo |
| Shed, length | 98.2 m between gables | confirmed, BD TOPO gives 98.7 m with the roof |
| Shed, two spans | 16.6 m each | estimated, LiDAR. BD TOPO gives 31.5 m overall instead of 34 m |
| Shed ridges above rail | 11.1 m | estimated, LiDAR |
| Shed valley and eaves above rail | 7.8 m | estimated, LiDAR |
| Columns | 14, two bays apart, one bay apart in the middle | counted |
| Gable beam above rail | 6.75 to 7.5 m | estimated, photo |
| Rooflights | 78.6 x 5.9 m each | estimated, orthophoto |
| Trusses, purlins, tie rods, brackets, mouldings | see the scripts | estimated from photos |
| Slots of the beam over the columns | 24 per bay, every 0.148 m | counted, pitch measured on the photo |
| Columns | 0.23 m across the flats, pedestal 0.38 m | measured on photos, about ±5 % |
| Ribs of the roof | every 0.22 m | estimated, reduced from about 0.2 m for the triangle budget |
| Footbridge, span and width | 71 m and 4 m | confirmed, town and contractor |
| Footbridge, deck above rail | 8.4 m | confirmed to about 0.5 m, BD TOPO altitude 12.0 m |
| Footbridge, top of the arches above rail | 14.6 m | estimated, shadow on the orthophoto |
| Footbridge, lifts and stairs | see the script | estimated, about 1 m |

## Rights and simplifications

- **Footbridge**: the 2024 one is protected by the rights of its architect. The model is a plain arch footbridge of the same position, span, width and heights. The shape of the arches, their feet, the cross tubes, the screens, the railings and the lift towers are ours on purpose. Do not make it closer to the photos.
- No SNCF logo, brand or shop sign. "GARE DE SETE" is kept, without the logo that follows it.
- The murals in the arcade are recent art: the arches are left open.
- The carved scrolls, leaves, garlands, children beside the clock and coat of arms are simplified shapes.
- The entrance is modelled closed. The clock is stopped.
- Signs, screens, cameras and the fence and shelter at the east end are left out. Floodlights and loudspeakers are in the shed model: their type is on the photos, their exact number and places are estimated.

## Rebuilding

From the project root. One command builds a model with its three levels of detail: `optimize_building.py` runs the script inside Blender. `cad run` is not used for buildings, see the top of `sete_station/structure_shapes.py`.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/sete_station/sete_station.py --model sete_station --output content-packs/structures/sete_station/model.glb --max-triangles 200000 --expect sete_station
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/sete_station/sete_train_shed.py --model sete_train_shed --output content-packs/structures/sete_train_shed/model.glb --max-triangles 350000 --expect sete_train_shed
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/sete_station/sete_footbridge.py --model sete_footbridge --output content-packs/structures/sete_footbridge/model.glb --max-triangles 60000 --expect sete_footbridge
```
