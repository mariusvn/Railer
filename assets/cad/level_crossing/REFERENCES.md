# Level crossings: references

Four crossings of line 810000 with automatic half barriers, from one script: the sizes of each are in `CROSSINGS`. No photo is stored in the project.

| Model | KP | Origin, Lambert-93 | Rail level | Heading of +Z | Road |
|---|---|---|---|---|---|
| `pn39_level_crossing` | 72.950 | 773469.6, 6281648.6 | 31.09 m | 335.8° | 8.5 m wide, 18° from square, towards Sète |
| `pn45_level_crossing` | 86.084 | 767849.4, 6270457.8 | 3.59 m | 312.2° | 5.1 m wide, 29° from square, towards Sète |
| `pn47_level_crossing` | 86.934 | 767257.3, 6269842.0 | 3.04 m | 314.6° | 5.1 m wide, 28° from square, towards Nîmes |
| `pn64_level_crossing` | 94.465 | 762752.5, 6263880.7 | 1.93 m | 298.4° | 5.1 m wide, 6° from square, towards Nîmes |

The last column says where the road goes along the line, from the left to the right of the tracks.

- **Origin**: track V1, top of the lower rail, middle of the road. **+X** follows the track towards Sète, **+Z** points to its right.
- PN 45 is in a curve: its panels lean with the rails, 70 mm between the two rails of each track. The others are level.

## Moving the barriers

They are drawn raised, at 82° from the horizontal. Each arm is a node whose origin is on its axis, parallel to Z.

| Node | To lower it |
|---|---|
| `half_barrier_sea` | turn by **-82°** around +Z |
| `half_barrier_town` | turn by **+82°** around +Z |

`half_barrier_sea` is on the left of the tracks, `half_barrier_town` on the right.

Usual sequence of this type of crossing [E]: the red light flashes and the bell rings about 7 s, then the arms go down in 6 to 8 s and the bell stops. They are down at least 10 s before the train. After its last axle, they rise in 6 to 8 s and the light goes out when they are up.

## Photos

From [Panoramax](https://panoramax.fr):

| Link | What it shows |
|---|---|
| [PN 39](https://api.panoramax.xyz/#focus=pic&pic=98ef925f-337d-44d6-9330-e76525fdbfed), 360°, September 2025 (Licence Ouverte 2.0) | Whole crossing: long arms, a light on each side of the road in both directions, black panels, yellow lines, hut and cabinet on the Sète side |
| [PN 47, lowered](https://api.panoramax.xyz/#focus=pic&pic=a96dcc69-77b1-4399-b391-6f49ad10e745), [with its light](https://api.panoramax.xyz/#focus=pic&pic=4f2e9826-08c2-4202-b8db-5e828a628cca), [wider](https://api.panoramax.xyz/#focus=pic&pic=8d481ef4-5791-4d8b-a0be-63367c2f77eb), [from the road](https://api.panoramax.xyz/#focus=pic&pic=b5bfc141-aecd-4c8a-9cce-03e715b7b1cc), March 2020 (CC BY-SA 4.0) | Arms down, lights, plates, white kerbs at the corners, yellow lines, hut |

On the photos of PN 47, the lowered arms, their shadow and the rails run towards the same point of the horizon: **the arms are parallel to the tracks, not square to the road**. The other three are drawn the same way.

**No photo of PN 45 nor PN 64 was found.** Same type of equipment elsewhere, seen for PN 64:

| Link | What it shows |
|---|---|
| [Vonnas, PN 12](https://commons.wikimedia.org/wiki/File:Passage_Niveau_12_Ligne_Mâcon_Ambérieu_Vonnas_2.jpg) (CC BY-SA 4.0) | Barrier machine, light with its visor, bell, plate |
| [Beaucroissant](https://commons.wikimedia.org/wiki/File:Ligne_Lyon-Grenoble_à_Beaucroissant_-_2019-09-18_-_IMG_0349.jpg) (CC BY 4.0) | The same, from the side |
| [Cuperly](https://commons.wikimedia.org/wiki/File:Cuperly-FR-51-passage_à_niveau-a2.jpg) (CC BY-SA 4.0) | Machine and counterweights, close up |
| [Morcenx line](https://commons.wikimedia.org/wiki/File:Lig-Morcenx-Bagneres-de-Bigorre_9795.JPG) (CC BY 3.0) | Light and bell, close up |

## Dimensions

| Dimension | Status |
|---|---|
| Course and width of the roads | measured on the 2024 IGN orthophoto, at 40 cm a pixel for PN 39, 45 and 47: about 0.5 m |
| Heights of the roads | measured, IGN LiDAR HD ground model |
| Distance between the tracks, cant | from the track of the route |
| Barriers of PN 39 and PN 47 | placed with the photos and the orthophoto, about 1 m |
| Barriers of PN 45 | estimated: pale spots on the orthophoto, beside the hut and on the other side |
| Barriers of PN 64 | town side seen on the orthophoto, sea side assumed to mirror it |
| Length of the arms | from the machine to the middle of the road. PN 39: 7.4 m on the sea side, where a pavement stands between the barrier and the road |
| Lights of PN 39 | four, places estimated from the photo |
| Huts | sides from the orthophoto. Height estimated, from the photo for PN 47. Those of PN 45 and PN 47 are 0.4 to 0.7 m further from the track than on the orthophoto, where they lean. That of PN 64 is 2.7 m further than in reality, away from a mast of the game |
| Machines, lights, bells | estimated from the photos. The plates have no text |
| Yellow lines | seen at PN 39 and PN 47, left out at PN 45 and PN 64 |

## Rebuilding

From the project root, for each name of `CROSSINGS`:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/level_crossing/level_crossing.py --model pn64_level_crossing --output content-packs/structures/pn64_level_crossing/model.glb --max-triangles 14600 --expect pn64_level_crossing half_barrier_sea half_barrier_town
```
