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

## Freight wagons

```powershell
python assets/cad/freight_wagons/build.py running_gear zacns_wagon zags_wagon faccns_wagon tagnpps_wagon eaos_wagon sgnss_wagon shimmns_wagon snps_wagon
```

```powershell
python assets/cad/freight_wagons/build.py heavy_running_gear samms_wagon samms_vab_wagon
```

Writes `model.glb` and its painted textures in `content-packs/vehicles/<wagon>/`. Name only the wagons to build again: a running gear is needed once. `--only-shapes` leaves the textures as they are, `--only-paint` the shapes, `--scale 4` paints at a quarter of the size. Needs the same programs as the BB 26000. The old Eaos below is replaced by this one.

- `UNITS` in `build.py` lists what shares a texture: a running gear, the body of a wagon, its loads. `WAGONS` says how they go together, and where each piece of a load stands.
- Each unit is written twice, sculpted for the bakes and lean for the game. Buffers, coupling, hoses and steps are in `running_gear.py`, the texts in `inscriptions.py`.
- Budget of a wagon: 12,000 triangles close by, 4,000 then 1,300 farther away, and three materials with its loads. All levels share the same texture.
- `half` is turned to make the other half, and shares its texture. What exists once goes in `details`.
- The build stops when the texture of a node is stretched. Stains follow the sheets: on a round tank, `painting.py` measures them around it.
- Loads are nodes named `load_...`, for `loads` in `vehicle.ron`.

## BB 63500

```powershell
python assets/cad/bb63500/outside_build.py content-packs/vehicles/bb63500

python assets/cad/bb63500/cab_build.py content-packs/vehicles/bb63500

python assets/cad/bb63500/cab_painting.py content-packs/vehicles/bb63500
```

Without a directory, all of them write in `build/look/vehicles/bb63500/`. They need the same programs as the BB 26000. This is the example to copy for a new vehicle:

- `shared/vehicle_build.py` does the outside: raw models, optimisation, unwrapping, assembly, baking, painting. A vehicle gives it its units (what shares a texture), its nodes, its masks and its layers. `--only-shapes`, `--only-paint UNIT --` and `--scale 4` do a part of it. One end, one bogie and one wheelset make them all.
- `shared/weathering.py` places the dirt by hand (soot of the louvres, runs, brown water, chips) from the hollows and edges of the bakes. A look takes it with a third member, see `looks` in `bb63500/outside_build.py`. No grunge of the TextureCraft generators: on a long model it is stretched into dashes.
- Each painted finish also needs a row in `content/surfaces.ron`: its fine grain is what keeps it sharp from close by. Without it, a cab looks blurred.
- `shared/cab_texturing.py` paints the finishes of a cab.
- `shared/one_at_a_time.py` makes the vehicles that are built at the same time wait for the graphics card.

## Corail coaches

```powershell
python assets/cad/corail/outside_build.py content-packs/vehicles/corail_b11tu
```

Three coaches from five shared units: two bodies, the ends, the bogies and the small parts. Every painted unit but the bodies is the same in all of them. Doors, glass and lamps have no baked texture.

## BB 7200, CC 6500, Z 7300 and Z 56300

```powershell
python assets/cad/bb7200/outside_build.py content-packs/vehicles/bb7200

python assets/cad/bb7200/cab_build.py content-packs/vehicles/bb7200

python assets/cad/bb7200/cab_painting.py content-packs/vehicles/bb7200
```

The same three programs are in `cc6500/`, `z7300/` and `z56300/`. They work as those of the BB 63500. `cab_painting.py` always comes after `cab_build.py`: a new build moves pieces of the textures.

- `--units UNIT [UNIT ...] --` builds and paints only these, with the fittings. Always use it for a part of a vehicle: without it every unit is unwrapped again, and its texture has to be painted again.
- Hard paint: `nicked` in the table `WEAR` of a cab gives small bare chips on the edges instead of a soft wear, see the CC 6500.
- Lamps that the game does not drive yet have an unlit finish: nothing would turn them off.
- `LINKS` in `cab_parts.py` says what each part of the desk stands for, with the helpers of `shared/desk_links.py`. After a change there, without touching the model: `python assets/cad/<vehicle>/cab_parts.py content-packs/vehicles/<vehicle>/cab.ron`, then `python assets/cad/shared/check_desk.py <vehicle>`.

## Saloons

The rooms of the Corail coaches, the Z 7300 and the Z 56300 are units named `interior_<vehicle>_<kind>`: cloth, hard parts and floors, because each has its own fine grain in `content/surfaces.ron`. The engine lights at night the finishes whose name starts with `interior_`.

```powershell
python assets/cad/z7300/outside_build.py --scale 4 --units interior_z7300_cloth interior_z7300_hard interior_z7300_floor -- content-packs/vehicles/z7300
```

- A seat, a table, a bay of wall with its window and its rack are made once and placed many times: they share their texture, which stays sharp. The places are in `saloon_layout.py` (`compartments_layout.py` for the couchettes): a part is a node, whether it is turned by half a turn, and its place in metres.
- `seats_ron()` of the layout of the Z 7300 and `python assets/cad/corail/saloon_layout.py` print the places of the seats, for the passengers.
- `preview_model.py --lit` turns the lamps of the saloon on.

## Checking a model

Before the game, with `blender --background --factory-startup --python`:

- `assets/blender/check_faces.py -- MODEL.glb` casts rays from everywhere and lists the faces that show their back, which the engine leaves out: less than 0.1 % is good. `--from X Y Z` does it from a seat, for a cab.
- `assets/blender/check_overlaps.py -- MODEL.glb` lists the faces that lie on each other, less than 0.4 mm apart. Prints and screws do by design. Plates and panels must not.
- `assets/blender/check_sight.py -- CAB.glb CAB.ron` lists the instruments that something hides from the seat. The speed, the pressures and the KVB must show in full.
- `assets/blender/check_desk_parts.py -- VEHICLE [CAB.glb CAB.ron]` lists labels under a part, hidden or off their panel, buttons that float or go past an edge, and feet of levers that tilt with them.
- `assets/blender/preview_model.py -- --out PREFIX --textures build/<vehicle> --outside LENGTH --file MODEL.glb` takes the same pictures of every vehicle, with its textures, and shows these faces in magenta. `--seat X Y Z` does it for a cab.

Then in the game: both cabs in every direction, lights by night, moving parts at both ends of their travel, and the reduced levels.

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
