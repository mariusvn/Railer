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
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/blender/optimize.py -- --input build/cad/z27500.glb --output content-packs/vehicles/z27500/model.glb --max-triangles 950000 --texture livery=livery.png --unwrap assets/cad/z27500/livery_projection.py --emissive saloon_light --expect car_m1 car_r1 car_r2 car_m2 $bogies $wheelsets $doors $saloons pantograph_lower_arm pantograph_upper_arm pantograph_head wiper_m1 wiper_m2
```

The first command writes the raw model directly: it has too many facets to go through CAD faces. `livery.py` needs Pillow and NumPy. It overwrites `livery.png` and `livery_template.png` in `content-packs/vehicles/z27500/`: skip it to keep a livery made by hand.

### Cab

```powershell
python assets/cad/z27500/cab_dials.py

python assets/cad/z27500/cab_parts.py

cad run assets/cad/z27500/cab.py

$parts = python -c "import sys; sys.path.insert(0, 'assets/cad/z27500'); from cab_parts import PARTS; print(*(part.node for part in PARTS))"
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/blender/optimize.py -- --input build/cad/z27500_cab.glb --output content-packs/vehicles/z27500/cab.glb --max-triangles 80000 --texture cab_dials=cab_dials.png --unwrap assets/cad/z27500/cab_dials.py --emissive lamp_red lamp_amber lamp_scarlet lamp_white --detail-levels 1 --expect cab $parts.Split(" ")
```

`cab_dials.py` draws `cab_dials.png` and needs Pillow. `cab_parts.py` writes `cab.ron` and prints the table of `REFERENCES.md`. Run all four after a change: the places on the image depend on the list of prints.
