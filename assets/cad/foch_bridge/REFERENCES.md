# Pont Maréchal Foch, Sète: references

Scherzer rolling bascule bridge of 1932, double track, over the Canal de Sète. The model shows it closed, as it was in summer 2026. No photo or drawing is stored in the project.

## Placing the model

- **Y = 0 is the top of the rail, 3.60 m NGF.** The water is at about -3.6 m, the quays at about 0 to +0.3 m.
- **Origin**: middle of the leaf, halfway between the two tracks. Lambert-93 **756096.85, 6257258.88**, WGS84 **43.4122332 N, 3.6922769 E**. Accuracy about 0.7 m.
- **+X** runs along the bridge towards Sète station: grid heading 78.0°, true heading 78.5°.
- **+Z** points towards the town: grid heading **168.0°**, true heading **168.5°**. Accuracy about 0.5°.
- The tracks are at Z +2.35 (V1) and Z -2.35 (V2).

The rails, sleepers and overhead line are left to the engine. The top of the steel under the rails is at -0.35 m. The abutments leave room for ballast down to -0.85 m.

## Opening the bridge

The leaf is the node `bascule_span`. Its origin is the **centre of the rolling circle**, at X -29.10, Y +11.30, Z 0.

It rolls, it does not turn around a fixed point. To open by an angle `a` in radians:

- turn the node by `+a` around +Z, which lifts the station end;
- move its origin by `-10.95 * a` along X, 10.95 m being the radius of the circle.

Checked with a render at 60°: the segments stay on their track girders.

## Photos

| Link | What it shows |
|---|---|
| [Pointe-Courte pont Foch](https://commons.wikimedia.org/wiki/File:Pointe-Courte_pont_Foch.JPG) | North side, whole bridge: main source. Panels, heights, counterweight, control cabin |
| [Pont Maréchal FOCH, Sète](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_FOCH,_Sète.jpg) | North side, May 2025: current state |
| [Foch 01](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_Foch,_Sète,_Hérault_01.jpg) to [05](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_Foch,_Sète,_Hérault_05.jpg) | From the station bank: trusses, end portal, overhead line portal. 02 shows the leaf open and its floor |
| [Sète pont chemin fer](https://commons.wikimedia.org/wiki/File:Sète_pont_chemin_fer.jpg) | From the north-west: cabin, machinery, laced diagonals |
| [Vu depuis la Pointe Courte](https://commons.wikimedia.org/wiki/File:Vu_depuis_le_quartier_de_la_Pointe_Courte.JPG) | North side from further away |
| [Inventory 34301.07A, PDF](http://www.inventaires-ferroviaires.fr/mx34/34301.07A.pdf) (all rights reserved) | South side of the segment, rolling tread, view along the track, portal from the east, leaf open |

No close photo of the racks, of the south platform or of the west bank from the track was found in high resolution.

## Dimensions

"Measured" means on the north side photo, scaled with the panels seen on the orthophoto, about ±3 %.

| Dimension | Value | Status |
|---|---|---|
| Leaf length | 58.80 m | confirmed, SNCF Réseau |
| Overall height above rail | 17.4 m, modelled at 17.5 m with the roofing | confirmed, SNCF Réseau. That it is counted from the rail is our reading, and it fits the photo |
| Overall width | about 15 m, modelled at 16.1 m over the rack platforms | confirmed by SNCF Réseau as "about". Ours is measured |
| Tracks | 2 | confirmed |
| Water, quay and rail levels | 0, 3.9 and 3.6 m NGF | estimated, IGN LiDAR HD |
| Panels | 8 of 5.66 m | counted, pitch measured on the IGN orthophoto |
| Distance between trusses | 11 m | measured on the orthophoto |
| Truss height | 7.2 m at the tip, 12.2 m at the heel | measured |
| Rolling radius | 10.95 m | estimated, height of the pinion above the track girder |
| Counterweight | 12.4 m wide, 6.5 m high, 3 to 5 m long | measured, depth estimated |
| Rack platforms | 10.5 m above rail | measured |
| Control cabin | 6.2 x 3.5 m, 8.1 m high | estimated |
| Portal of the overhead line | legs 13.8 m apart, 8.9 m high | estimated from the photos and the orthophoto |
| Abutments | simple blocks | estimated. The quays around belong to the terrain |
| Machinery, floor beams, bracing | see the script | estimated |

## Simplifications

- Rivets are only on the gussets and the lower chords. The lacing of small members, the toothed racks, cables, ladders and the rigid supports of the overhead line are left out.
- The machinery is a plain platform with a housing, and one gear wheel on each side.
- The west lattice portal is simplified, from one distant photo.

## Rebuilding

From the project root. One command builds a model with its three levels of detail: `optimize_building.py` runs the script inside Blender. `cad run` is not used for buildings, see the top of `sete_station/structure_shapes.py`.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/foch_bridge/foch_bridge.py --model foch_bridge --output content-packs/structures/foch_bridge/model.glb --max-triangles 60000 --expect foch_bridge bascule_span
```
