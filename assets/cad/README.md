# Rebuilding a model

From the project root. The `cad` command comes with text-to-cad (`cad.cmd` in Git Bash).

A group becomes a moving part when it contains `origin_marker()`, placed on its axis. A group named `LOD1` or `LOD2` inside it is a level of detail made by hand; the others are reduced automatically.

`shared/` holds the helpers used by several vehicles. `assets/`, `assets/cad/` and the vehicle folders are Python packages, so that the scripts can import it.

## Eaos wagon

```powershell
cad run assets/cad/eaos_wagon/eaos_wagon.py

& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python assets/blender/optimize.py -- --input build/cad/eaos_wagon.glb --output content-packs/vehicles/eaos_wagon/model.glb --max-triangles 30000 --expect body bogie_1 bogie_2 wheelset_1 wheelset_2 wheelset_3 wheelset_4
```

The first command writes `build/cad/eaos_wagon.glb`, the second the final model. The second fails with a non-zero exit code if a node is missing.

## Z 27500

```powershell
cad run assets/cad/z27500/z27500.py

python assets/cad/z27500/livery.py

$doors = foreach ($car in "m1", "r1", "r2", "m2") { foreach ($side in "left", "right") { foreach ($end in "front", "rear") { "door_${car}_${side}_$end" } } }
$bogies = 1..5 | ForEach-Object { "bogie_$_" }
$wheelsets = 1..10 | ForEach-Object { "wheelset_$_" }
$saloons = "m1", "r1", "r2", "m2" | ForEach-Object { "saloon_$_" }
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/blender/optimize.py -- --input build/cad/z27500.glb --output content-packs/vehicles/z27500/model.glb --max-triangles 350000 --texture livery=livery.png --unwrap assets/cad/z27500/livery_projection.py --emissive saloon_light --expect car_m1 car_r1 car_r2 car_m2 $bogies $wheelsets $doors $saloons pantograph_lower_arm pantograph_upper_arm pantograph_head wiper_m1 wiper_m2
```

`livery.py` needs Pillow. It overwrites `livery.png` and `livery_template.png` in `content-packs/vehicles/z27500/`: skip it to keep a livery made by hand.

### Cab

```powershell
python assets/cad/z27500/cab_build.py content-packs/vehicles/z27500

python assets/cad/z27500/cab_paint.py content-packs/vehicles/z27500
```

Without a directory, both write in `build/look/vehicles/z27500/`.

- `cab_build.py` takes about 2 minutes. It draws `cab_dials.png`, writes `cab.ron` and builds `cab.glb`. The rows for `content/surfaces.ron` go to `build/look/surfaces_cabin.ron`. Needs Pillow.
- `cab_paint.py` takes about 6 minutes. It paints the wear of the large finishes with TextureCraft and writes one `<material>.painted` for each. Run it after **every** `cab_build.py`: the textures follow the unwrapping of the model. Needs TextureCraft, numpy, scipy and Pillow.
- The strength of each kind of wear is the table `WEAR` of `cab_paint.py`; the places that are touched or kicked are in `cab_wear.py`. To look at the layers, open `build/look/texturecraft/cab.tcraft` in TextureCraft. The script it was made with is `texturecraft/steps.json`.
- `cab_parts.py` alone also prints the table of `REFERENCES.md`.
