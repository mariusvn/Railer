# Level crossing PN 64: references

Road D114E4 on the IGN map, "CD 114-5" at SNCF, KP 94.465, automatic half barriers. No photo is stored in the project.

- **Origin**: track V1, top of the rail, 1.93 m NGF. Lambert-93 **762752.5, 6263880.7**. +X towards Sète, +Z to the right, heading **298.4°**.
- V2 is at Z +3.72.

## Moving the barriers

They are drawn raised, at 82° from the horizontal. Each arm is a node whose origin is on its axis, parallel to Z.

| Node | Axis | To lower it |
|---|---|---|
| `half_barrier_sea` | X -3.45, Y 0.98, Z -5.9 | turn by **-82°** around +Z |
| `half_barrier_town` | X 2.90, Y 0.98, Z 7.6 | turn by **+82°** around +Z |

Usual sequence of this type of crossing [E]: the red light flashes and the bell rings about 7 s, then the arms go down in 6 to 8 s and the bell stops. They are down at least 10 s before the train. After its last axle, they rise in 6 to 8 s and the light goes out when they are up.

## Photos

**No photo of PN 64 was found.** The equipment is that of the same type elsewhere:

| Link | What it shows |
|---|---|
| [Vonnas, PN 12](https://commons.wikimedia.org/wiki/File:Passage_Niveau_12_Ligne_Mâcon_Ambérieu_Vonnas_2.jpg) (CC BY-SA 4.0) | Barrier machine, light with its visor, bell, plate |
| [Beaucroissant](https://commons.wikimedia.org/wiki/File:Ligne_Lyon-Grenoble_à_Beaucroissant_-_2019-09-18_-_IMG_0349.jpg) (CC BY 4.0) | The same, from the side |
| [Cuperly](https://commons.wikimedia.org/wiki/File:Cuperly-FR-51-passage_à_niveau-a2.jpg) (CC BY-SA 4.0) | Machine and counterweights, close up |
| [Morcenx line](https://commons.wikimedia.org/wiki/File:Lig-Morcenx-Bagneres-de-Bigorre_9795.JPG) (CC BY 3.0) | Light and bell, close up |

## Dimensions

- Road: 5.1 m wide, slightly skewed, heights from the LiDAR: measured.
- Barrier on the town side: seen on the 2024 orthophoto. The one on the sea side is assumed to mirror it.
- Relay hut: size from the orthophoto, height estimated. It stands 2.7 m further from the track than in reality, because a mast of the game is there.
- Machines, lights, arms: estimated from the photos. The plate has no text.

## Rebuilding

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/level_crossing/level_crossing.py --model pn64_level_crossing --output content-packs/structures/pn64_level_crossing/model.glb --max-triangles 11200 --expect pn64_level_crossing half_barrier_sea half_barrier_town
```
