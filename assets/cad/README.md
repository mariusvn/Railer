# Rebuilding a model

From the project root. The `cad` command comes with text-to-cad (`cad.cmd` in Git Bash).

A group becomes a moving part when it contains `origin_marker()`, placed on its axis. A group named `LOD1` or `LOD2` inside it is a level of detail made by hand; the others are reduced automatically.

`shared/` holds the helpers used by several vehicles. `assets/`, `assets/cad/` and the vehicle folders are Python packages, so that the scripts can import it.

Stations, bridges and landmarks are written with the shapes of `sete_station/structure_shapes.py`: see "Rebuilding" in the `REFERENCES.md` of each. From the section Sète - Narbonne on, they go through `cad run` with `shared/structure_document.py`, which checks that every solid is closed and gives whole faces to Blender, then through `shared/trim_overlaps.py`, which cuts every face covered by another one in the same plane: no z-fighting is left inside a model. The older ones are read by Blender directly.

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
$parts = foreach ($car in "m1", "r1", "r2", "m2") { "saloon_$car", "roof_$car" }
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/blender/optimize.py -- --input build/cad/z27500.glb --output content-packs/vehicles/z27500/model.glb --max-triangles 1010000 --texture livery=livery.png --unwrap assets/cad/z27500/livery_projection.py --emissive saloon_light --expect car_m1 car_r1 car_r2 car_m2 $bogies $wheelsets $doors $parts coupler_m1 coupler_m2 pantograph_lower_arm pantograph_upper_arm pantograph_head wiper_m1 wiper_m2
```

The first command writes the raw model directly: it has too many facets to go through CAD faces. `livery.py` needs Pillow and NumPy. It overwrites `livery.png` and `livery_template.png` in `content-packs/vehicles/z27500/`: skip it to keep a livery made by hand.

#### Painted textures

The bogies, the wheelsets, the coupler, the roofs, the seats and their shells, and the finish of the body have textures of their own, `<material>.painted` beside the model. `painted_parts.py` lists them. They only have to be made again when the shape of one of these parts changes: `z27500.py` then prints its name and leaves its plain materials.

```powershell
cad run assets/cad/z27500/z27500.py --painting

& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/cad/z27500/texturecraft/train_unwrap.py -- build/painting

python assets/cad/z27500/texturecraft/train_maps.py build/painting
```

The second command also writes `texturecraft/train_coordinates.bin`, kept in git. With the names of some materials after the folder, such as `interior_shell_painted`, both commands only do these again, and the other textures stay valid. Then, in `build/painting`, with [TextureCraft](https://github.com/storytold/texturecraft) and `WGPU_BACKEND=vulkan`, for each of `bogie` (4096), `coupler` (2048), `roof` (2048), `seat` (1024) and `shell` (1024, `interior_shell_painted_parts.glb`):

```powershell
$env:WGPU_BACKEND = "vulkan"
texturecraft-cli new bogie_painted_parts.glb train_bogie.tcraft --resolution 4096
texturecraft-cli run train_bogie.tcraft bake.highPoly.add '{"path":"bogie_painted_around.glb"}' -o train_bogie.tcraft --in-place
texturecraft-cli run train_bogie.tcraft bake.settings '{"ao":{"maxDistance":0.055,"rays":256},"curvatureMethod":"mesh","maxFrontal":0.0005,"maxRear":0.001}' -o train_bogie.tcraft --in-place
texturecraft-cli bake train_bogie.tcraft --in-place --resolution 4096 --maps worldNormal,id,ambientOcclusion,curvature,position,thickness
texturecraft-cli batch train_bogie.json --in-place
texturecraft-cli export train_bogie.tcraft out_bogie --preset "glTF PBR Metal Roughness"
```

The `train_*.json` recipes are in `texturecraft/`: copy them to `build/painting` first. `maxDistance` is 0.055 for the bogies, 0.1 for the coupler, the seats and their shells, 0.02 for the roofs. `train_wheelset.py FOLDER` draws the wheelsets, and `livery.py` the finish of the body in its second folder. Last, `assets/materials/pack_painted.py` makes each `.painted` file from the three images.

### Cab

```powershell
python assets/cad/z27500/cab_build.py content-packs/vehicles/z27500

python assets/cad/z27500/cab_paint.py content-packs/vehicles/z27500
```

Without a directory, both write in `build/look/vehicles/z27500/`.

- `cab_build.py` takes about 2 minutes. It draws `cab_dials.png`, writes `cab.ron` and builds `cab.glb`. The rows for `content/surfaces.ron` go to `build/look/surfaces_cabin.ron`. Needs Pillow.
- When no painted finish changes shape, give the `cab.glb` in use as a second argument of `cab_build.py`: the new one keeps its unwrapping, and the `.painted` files stay good. It says so, or stops when a finish changed. Copy the file first if both are the same.
- `cab_paint.py` takes about 6 minutes. It paints the wear of the large finishes with TextureCraft and writes one `<material>.painted` for each. Run it after every other `cab_build.py`: the textures follow the unwrapping of the model. Needs TextureCraft, numpy, scipy and Pillow.
- The strength of each kind of wear is the table `WEAR` of `cab_paint.py`; the places that are touched or kicked are in `cab_wear.py`. To look at the layers, open `build/look/texturecraft/cab.tcraft` in TextureCraft. The script it was made with is `texturecraft/steps.json`.
- `cab_parts.py` alone also prints the table of `REFERENCES.md`.

## BB 26000

```powershell
python assets/cad/bb26000/build.py content-packs/vehicles/bb26000

python assets/cad/bb26000/painting.py content-packs/vehicles/bb26000

python assets/cad/bb26000/cab_build.py content-packs/vehicles/bb26000

python assets/cad/bb26000/cab_painting.py content-packs/vehicles/bb26000
```

Without a directory, all of them write in `build/look/vehicles/bb26000/`. Each painting follows the unwrapping of the model: run it again after every build of the same half. They need Blender, TextureCraft, NumPy, SciPy, Pillow and `nvcompress`.

- `build.py` writes two models with text-to-cad: a sculpted one with every bolt and joint, and the lean one of the game. `assets/blender/optimize.py` cleans the second one, then `assemble.py` unwraps it and makes both ends, bogies and wheelsets from one.
- `painting.py` bakes the colours of the sculpted model with Blender (`bake_finishes.py`), its relief with TextureCraft, then adds the weather. The layers are the table `LAYERS`, the places of the dirt are in `masks_of`. A last argument of 4 paints at a quarter of the size, for a quick look.
- `cab_painting.py` draws the holes of the linings, the tear plate and the cloth at their real size, then the wear of the table `WEAR`.
- To look at the layers, open `build/bb26000/texturecraft/locomotive.tcraft` or `build/bb26000/cab_texturecraft/cab.tcraft` in TextureCraft.
- `painted_groups.json` says which plain finishes share a texture.

## Weathered walls

The upright faces of the bridges, tanks and silos share painted sheets, so that rain and rust run down from the top of each wall. After building one of these models:

```powershell
python assets/cad/weathering/paint_sheets.py

& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/cad/weathering/weathered_sides.py -- content-packs/structures/d114_road_bridge/model.glb bridge_concrete:8
```

The first command paints the sheets once, in `build/weathering/<sheet>/<size>/`. It needs TextureCraft, NumPy, SciPy, Pillow and `nvcompress`. The second one changes the model. Then copy `<sheet>_painted.painted` beside it.

| Models | Argument of `weathered_sides.py` | Size of the sheet |
|---|---|---|
| Road bridges | `bridge_concrete:8` | 1024 |
| Rail bridges | `bridge_concrete:8` | 512 |
| Oil tanks | `tank_shell:43:0` | 512 |
| `d129_lift_bridge` | `tower_render:5:10.5` | 1024 |
| `grain_silo` | `silo_concrete:24:52` | 512 |
