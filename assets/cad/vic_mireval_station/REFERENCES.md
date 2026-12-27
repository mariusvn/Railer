# Vic-Mireval shelters and platform furniture: references

The station building was demolished between 2018 and 2021. Two small tiled shelters remain, facing each other. This folder also holds the furniture shared by Sète, Frontignan and Vic-Mireval.

No photo is stored in the project.

## Placing the shelters

**Y = 0 is the top of the rail, 2.75 m NGF.** The floor of the shelter is at +0.45 m, its walls go down to 0. **+Z** is the open side, towards the track. **+X** is on the right for someone facing the shelter from the track.

| Model | Platform | Lambert-93 | WGS84 | +Z, grid | +Z, true | +X points to |
|---|---|---|---|---|---|---|
| `vic_mireval_shelter` | right, track V2 | 764669.23, 6267179.98 | 43.5007582 N, 3.7992990 E | 133.5° | 134.1° | Montpellier |
| `vic_mireval_shelter_left` | left, track V1 | 764682.13, 6267168.22 | 43.5006513 N, 3.7994569 E | 313.5° | 314.1° | Sète |

Accuracy about 0.4 m and 1°. The origin is the middle of the floor plan. Both are at KP 90.648.

The two shelters are **mirror images**: on the 2018 cab view both have their way in at the Montpellier end. The second file is the same script with `mirror=-1`. Placing the first one twice also works, but then the left shelter opens at the wrong end.

**Name sign**: front face of the `sign_face` panel on the lintel, plane Z = +1.69, from Y 2.98 to 3.28. X goes from -0.78 to +0.98 on the right shelter, from -0.98 to +0.78 on the left one.

## Platforms (not modelled)

| Platform | Edge, in the frame of its shelter | Length |
|---|---|---|
| Right | Z +4.9 | X from +10 down to -153, 163 m |
| Left | Z +5.9 | X from -9.5 up to +153, 163 m |

- Edge height +0.55 m past the shelters. The platforms go down to about +0.1 m at the foot crossing, at the Montpellier end.
- The tracks are at Z +6.5 and +10.0 in the frame of the right shelter.
- All estimated on the LiDAR and the orthophoto, ±0.3 m, and ±2 m for the length. The line starts to curve left at the Sète end.

## Shelter: photos and dimensions

On Wikimedia Commons, CC BY-SA 4.0.

| Link | What it shows |
|---|---|
| [Mireval gare 1](https://commons.wikimedia.org/wiki/File:Mireval_gare_1.jpg) | Right shelter straight on, 2011: main source |
| [Gare de Vic-Mireval, été 2018](https://commons.wikimedia.org/wiki/File:Gare_de_Vic-Mireval_(été_2018).JPG) | Both shelters from the Montpellier end: gables, side openings, lamps, fences |
| [Vic - Mireval vers Montpellier](https://commons.wikimedia.org/wiki/File:Vic_-_Mireval_vers_Montpellier_par_Cramos.JPG) | Right shelter from the Sète end, 2017 |

| Dimension | Value | Status |
|---|---|---|
| Roof | 5.5 x 3.6 m, ridge 3.8 m above the floor | estimated, orthophoto, LiDAR (3.7 m) and photos |
| Walls | 5.36 x 3.3 m, eaves 2.9 m above the floor | estimated, photos |
| Pillars | 0.52 m, joints every 0.31 m | estimated, photo |
| Way in | 1.36 m wide, next to a 0.6 m wall | estimated, photo |
| Tiles | 22 columns of half-round tiles | counted, about ±1. 5 rows, counted on the 2011 photo |
| Seats | 6 | counted |

Not found: the rear, and anything after 2018. The rear is modelled as a plain wall. The yellow window frames of 2011 are gone in 2017 and are left out.

## Platform furniture

Origin on the ground, in the middle of the object. **+Z** is the front, **+X** runs along the platform. No logo, text or brand. Sizes are estimated from photos, about ±10 %.

| Model `platform_furniture_*` | Size, X x Z x height | Based on |
|---|---|---|
| `bench` | 1.6 x 0.5 x 0.62 m, seat at 0.45 m | Sète [2026 07](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_07.jpg), [2026 24](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_24.jpg), [2025 1](https://commons.wikimedia.org/wiki/File:Sète_station_2025_1.jpg) |
| `lamp_post` | 5.0 m high, one head over +Z | Vic-Mireval, 2017 and 2018 photos above |
| `sign_frame` | 1.5 m wide, top at 2.95 m | Frontignan [Gare 258](https://commons.wikimedia.org/wiki/File:Frontignan_(34)_Gare_258.jpg) |
| `ticket_machine` | 0.62 x 0.53 x 1.9 m | Regional machines: [2021 01](https://commons.wikimedia.org/wiki/File:Ticket_machine_(France)_in_2021.01.jpg), [Mérignac Arlac](https://commons.wikimedia.org/wiki/File:Distributeur_de_billets_de_train_à_Mérignac_Arlac_(Gironde).JPG). No clear photo of one in the three stations |
| `bin` | 0.52 m wide, 0.91 m high | Sète [2026 48](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_48.jpg) |
| `clock` | 0.7 m across, top at 3.5 m, two faces | Face from Sète [2025 6](https://commons.wikimedia.org/wiki/File:Sète_station_2025_6.jpg). There it hangs beside a screen: the plain post is ours |
| `fence` | 2.5 m, 1.85 m high | Vic-Mireval, 2018 |
| `glass_shelter` | roof 4.8 x 2.9 m, 2.5 m high | Sète [2026 60](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_60.jpg). Its length is a guess |

### Faces to write on

| Model | Material | Rectangle |
|---|---|---|
| `sign_frame` | `sign_face` | X -0.72 to +0.72, Y 2.58 to 2.92, on the planes Z = +0.062 and Z = -0.062 |
| `glass_shelter` | `poster_blank` | Z -0.45 to +0.45, Y 0.75 to 1.95, on the planes X = -2.055 (outside) and X = -1.945 (inside) |

### Notes

- **Fence**: one post at the origin and the mesh towards +X. Repeat every 2.5 m, and end a run with one more section or a post against a wall. Sète has the same fence in dark grey.
- **Clock**: stopped at ten past ten on both sides.
- The lamps of Sète have two heads, and the old ones of Frontignan a round globe. Only the Vic-Mireval type is modelled.

## Rebuilding

From the project root. One command builds a model with its three levels of detail: `optimize_building.py` runs the script inside Blender. `cad run` is not used for buildings, see the top of `sete_station/structure_shapes.py`.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
foreach ($name in "vic_mireval_shelter", "vic_mireval_shelter_left") {
    & $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/vic_mireval_station/vic_mireval_shelter.py --model $name --output content-packs/structures/$name/model.glb --max-triangles 60000 --expect $name
}
foreach ($piece in "bench", "lamp_post", "sign_frame", "ticket_machine", "bin", "clock", "fence", "glass_shelter") {
    $name = "platform_furniture_$piece"
    & $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/vic_mireval_station/platform_furniture.py --model $name --output content-packs/structures/$name/model.glb --max-triangles 6000 --expect $name
}
```
