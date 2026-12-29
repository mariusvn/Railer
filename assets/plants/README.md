# Building the plants

From the project root:

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/plants/build_plants.py
```

It takes about two minutes, and always gives the same result. Add `-- --species olive reed` to build only some of them, and `-- --preview FOLDER` for pictures.

`--preview` writes two pictures per species. `<species>.png` is lit by Blender, to compare the shapes with the photos. `<species>_normals.png` is lit by the normals of the plants with the formula of the game: **look at it after any change of the foliage**, because a wrong normal only shows there.

## Files of a species

In `content-packs/plants/<species>/`:

| File | Content |
|---|---|
| `model.glb` | `variant_<n>_LOD0` and `variant_<n>_LOD1`. `COLOR_0` is the occlusion, `COLOR_1` the movement in the wind |
| `leaves.png` | Bark on the left quarter, pieces of branch in the rest |
| `impostor_<n>_color.png` | The plant seen from 64 directions |
| `impostor_<n>_relief.png` | Normal, and height towards the viewer |
| `impostors.json` | Size of the images, in metres |

## Adding a species

1. Look at photos, and add them to `REFERENCES.md`.
2. Add an entry at the end of `SPECIES` in `species.py`, and the same one in `crates/railer-scenery/src/vegetation/species.rs`: same name, same order, same number of variants.

## How it works

- `plant_geometry.py`: branches grow towards the free space of a crown, then flat cards of leaves are placed at their ends. The normals of the cards are those of the crown, so that light shows its volume.
- `leaf_textures.py`: draws the pieces of branch from modelled leaves, and the bark from noise.
- `impostors.py`: renders the views. `glb_writer.py`: writes the models.
