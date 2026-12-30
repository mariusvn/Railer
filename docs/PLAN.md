# Railer: plan

Train simulator in Rust with a homemade engine. First playable target: **free driving** on a real line in Occitanie, with a real TER train.

**Where it is, on 2026-12-30.** Stages 1 to 6 are done. Stage 7 only lacks its last gate, v0.1. Stages 8 (signals) and 9 (AI traffic) were done before that release, and so was the track of the whole line, 304 km from Avignon to Port-Bou. So is stage 10: coupling, saves and missions. Next comes rolling stock, stage 11. Details in [ROADMAP.md](ROADMAP.md).

## Decisions

| Topic | Choice |
|---|---|
| First version | Free driving |
| Base line | Avignon - Port-Bou, highly detailed between Nîmes, Montpellier and Sète |
| First section | Vic-Mireval - Frontignan - Sète, about 14 km |
| Rolling stock | Occitanie TER trainsets, starting with the Z 27500 |
| Other trains | Same rules as the player. The author of a train chooses the version that the AI drives |
| Switches | They follow the planned path; the player does not throw them |
| Routes | Made by us in a homemade editor, from real data |
| Data sources | France ships by default, anyone can add their own |
| Content | Own format, no reading of MSTS files |
| Hard-surface models, stations and main buildings | text-to-cad, then optimisation in Blender |
| Structure | Extensible through data and modules. ECS only after 1.0, if needed |
| Terrain | The rails are the source of truth, the terrain adapts |
| GPU | wgpu, Vulkan backend on Windows and Linux |
| Performance | 60 fps on a mid-range card, so far more on an RTX 4090 |
| Licence | Non-commercial use only |
| Large files | Outside git, delivered inside the installer |
| Releases | Windows installers only, made by hand. No continuous integration until it is needed |

## Licences

Goal: anyone can play, read the code, modify it and share their version, but **nobody can sell a fork**.

| Part | Licence |
|---|---|
| Code | PolyForm Noncommercial 1.0.0 |
| Models, textures, sounds | CC BY-NC-SA 4.0 |
| Track layout and signals derived from OSM or SNCF data | ODbL, required by the sources |

Each folder concerned contains its own `LICENSE` file.

- **The GPL does not fit**: it allows selling.
- **So no Open Rails code is copied**, since it is under the GPL. Its features, its manual and published formulas can still be used, and its source code can be read to understand how it solves a problem. We then write our own implementation, without copying or translating theirs. The same rule applies to `sncf-sigmap` (AGPL) and the drawings in `signalisation-rfn-svg` (GPL).
- **The code is public, but the project is not "open source"** in the official sense, which requires allowing commercial use.
- **Limit: ODbL data can still be sold by anyone.** This covers the track layout of a route, not the game, the models or the sounds.

### SNCF rights

We found no official SNCF rule about simulators, and community opinions contradict each other. Before any publication:

- no logo or brand name, and a **neutral livery** by default;
- the livery is a separate texture that can be replaced without touching the model;
- ask SNCF, the Region and the manufacturer for permission, because the shape of the train may be protected too;
- older stations first. A recent station may be protected by its architect's rights.

**Existing example.** [Les Compagnons du Rail](https://www.lescompagnonsdurail.fr/les-autorails-grande-capacite) have published SNCF trains for Open Rails for years, including the Z 27500 in liO livery. Their manual and legal notice mention no agreement with SNCF. This is a sign of tolerance, not a permission. Ask them directly.

**Their files cannot be reused.** Their terms forbid modifying them, redistributing them and converting them for another game, sounds included. Nothing is taken without their written agreement.

## Large files

Git LFS works on a public repository, but the free tier stops at 10 GiB of storage and 10 GiB of downloads per month. **Other people's downloads count against our quota.** We do not use it.

- In git: code, text-to-cad and Blender scripts, `.ron` files.
- Outside git, in `content-packs/`: terrain, models, textures, sounds.
- Publishing: one Windows installer per version in **GitHub Releases**, free, under 2 GiB per file, with no stated download limit. It holds the game and all its content.
- `content/packs.json`, in git, gives the version and the SHA-256 hash of each pack that goes with the code.
- Commands to pack, check, install and assemble the game: [PACKAGING.md](PACKAGING.md).
- The archives of the packs are copied elsewhere at every stage. Until that is done, only one copy exists, on the PC.

## Rendering: wgpu

**Rendering is a project priority.** For techniques, the post-processing chain, the per-pass budget and quality control, see [RENDERING.md](RENDERING.md). It moves forward in four batches, R1 to R4, spread across the stages.

- Bindless, multi-draw indirect and compute shaders cover the needs: many instances, a large terrain, outdoor lighting.
- **Known limit**: a single GPU queue, so no async compute. This costs performance, not effects. Tile uploads are spread over several frames.
- **If wgpu blocks something**, one isolated pass can drop to raw Vulkan (`as_hal_mut`, `create_texture_from_hal`, `create_shader_module_passthrough`). Not tested yet.
- All GPU access stays in a single module.
- `egui-wgpu` 0.38.1 requires `wgpu` 30 and `winit` 0.30. These versions are pinned and upgraded together with egui.

### Performance

| Target | Goal |
|---|---|
| Mid-range card (RTX 3060), 1080p | 60 fps |
| RTX 4090, 1440p | 144 fps |
| Graphics memory | fits a card with 8 GB |

With no mid-range card at hand, the working rule is: **at most 4 ms of GPU time per frame, at 1080p on the RTX 4090**. This assumes the 4090 is about four times faster, to be confirmed on a real card before v0.1. Expensive effects are adjustable. The time of each pass is shown in game.

**Measure without the Vulkan validation**, with `WGPU_VALIDATION=0` or a release build. A development build loads it when the Vulkan SDK is installed, and its cost falls on the processor: on 2026-12-30, 21 to 41 ms per frame at Sète for about 8 ms on the graphics card, solved by this variable.

## Architecture

A Cargo workspace. The libraries that know nothing of the game:

- `railer-sim`: track, trains, brakes, signals. No GPU, audio or window dependency. Testable without a screen.
- `railer-train`: the contract between the game and the simulation of a train. Depends on neither.
- `railer-train-parts`: parts to build the simulation of a train from, with a simple train described by data. Depends on the contract only.
- `railer-train-wasm`: loads the trains made by others, as WASM.
- `railer-z27500`: the systems of the Z 27500.
- `railer-import`: library that downloads and converts real data for the editor. The simulation never depends on it, and the game only through the editor.

The game itself, each crate using only those above it. They are small so that a change compiles again quickly:

- `railer-scenery`: ground, plants, buildings and track, computed on the processor as tiles and meshes.
- `railer-renderer`: the renderer, its shaders, and the scene it draws.
- `railer-play`: a trip without its screens: train, train modules, cameras, keys, settings, streaming.
- `railer-audio`: sounds.
- `railer-editor`: core of the route editor.
- `railer-game`: `GameState`, and everything that can be asked of it: cab, driving, photo mode, loading, opening the editor.
- `railer-widgets`, `railer-editor-interface`, `railer-interface`: what the screens share, those of the editor, those of the game.
- `railer`: the application: window, main loop, control API. The editor is a mode of it, `railer --editor`: same rendering, and immediate test drives.

Principles:

- **No 3D physics engine.** A train is a chain of vehicles constrained to the track. Its position is a graph edge, a distance and a direction. Derailment is a computed criterion.
- **A bogie can carry two car bodies**, as in articulated trainsets like the AGC.
- **A train follows a path**: the list of edges to take, computed at departure from the origin, the destination and the stops. All its axles follow the same list, so a switch cannot split it in two.
- **No ECS before 1.0.** Simple structures are enough. Two rules keep the door open: objects refer to each other by identifier, never by direct reference, and all shared state lives in `World`.
- **Fixed time step** for the simulation, with interpolation when rendering.
- **Designed for 320 km/h, tested at 400.** The path is known in advance: loading follows the time left before arrival, and the editor precomputes what is visible from the track. Details in [RENDERING.md](RENDERING.md).
- **Track events trigger on crossing** (joints, signals, balises, sounds), between the old and the new position. A fast train therefore cannot skip one.
- **Moving origin: it is the camera, every frame.** World positions stay in `f64` and are never shifted.
  - Terrain, track and scenery are stored on the GPU in `f32`, relative to the corner of their 1 km tile. Each frame, only `tile corner - camera` is recomputed, in `f64`, then sent as `f32`.
  - Moving objects send `position - camera` directly. Audio uses the same frame of reference.
  - Temporal anti-aliasing accounts for the camera movement between two frames.
  - **By default, no shader uses an absolute position.** A repeating texture has a period that divides 1 km (1, 2, 2.5, 4 or 5 m).
  - **As a last resort**, to be written only on that day: an integer tile number (`i32`) and a local position (`f32`), never added together in `f32`. The carry from one tile to the next is done per pixel, never per vertex.
- **One projection per route**: transverse Mercator centred on the route. Lambert-93 only works in France. Data is reprojected on import.

Libraries: `wgpu`, `winit`, `glam`, `gltf`, `serde`, `ron`, `kira` (audio), `egui`, `proj4rs` (projections), `tiff`.

### Extending without reworking the code

Three levels, from the simplest to the most powerful:

1. **Through data, without coding.** Routes, trains, consists, data sources, a country's signalling rules: `.ron` files.
2. **Through a Rust module.** One folder per topic (`track`, `brakes`, `traction`, `signals`, `weather`...). Adding a module means creating its folder and adding **one line** to the module list.
3. **Through external mods, after 1.0.** Code loaded without recompiling, probably WASM, isolated from the rest. Not before, because it needs a stable interface. **Exception: trains**, whose own simulation is already loaded as WASM, see [TRAIN_AUTHORING.md](TRAIN_AUTHORING.md).

Module rules:

- A module reads and modifies `World`, and sends events. **It never calls another module directly.**
- Modules run in list order, always the same: same situation, same result.
- A module's interface only contains functions that are already used.

**A train is an assembly of equipment.** `vehicle.ron` lists the equipment with its settings, for example `ElectricTraction`, `AirBrake`, `Pantograph`. Each piece of equipment is a Rust file that receives the controls and returns a force or a state. Adding steam means adding equipment, without touching existing trains. A train can also bring its own simulation instead, as the Z 27500 does: see [TRAIN_SYSTEMS.md](TRAIN_SYSTEMS.md).

### Controlling the game remotely

The game opens a small local HTTP API, so that Claude or a script can launch it, act and check the result with simple `curl` requests. Nothing to install or configure, and no command-line argument per feature.

```
curl localhost:4777/                                             list of commands, with one example each
curl localhost:4777/state                                        camera, trains, speeds, time per pass
curl localhost:4777/screenshot -o view.png                       rendered image
curl localhost:4777/camera -d '{"position":[0,3,20],"target":[0,1,0]}'
curl localhost:4777/time -d '{"paused":true,"steps":600}'        advance by an exact number of steps
curl localhost:4777/batch -d '{"commands":[{"path":"/wait"},{"path":"/screenshot","save_to":"build/view.png"}]}'
curl localhost:4777/quit -X POST
```

- **The API describes itself**: `/` is enough to know how to use it. An error says which field is wrong and what was expected.
- **Each module adds its commands** (throttle, brake, path, weather). The game's buttons and the API go through the same actions: what gets tested is what the player uses.
- **Reliable results**: a command runs between two frames, and the reply is sent once the effect is applied. With time paused and an exact number of steps, a braking test always gives the same result.
- The screenshot is rendered offscreen, so it works even when the window is hidden. It is drawn once, without anti-aliasing, unless `anti_aliasing=true` is asked for.
- **Security**: listens on `127.0.0.1` only, rejects requests coming from a web page, and has no command that runs code or writes a file chosen by the caller.
- On by default in development builds. In the released version, only with `--control`.

## Content format

```
content/                              in git
  routes/<route>/route.ron            name, projection, sources and their licences
  routes/<route>/track.ron            layout, profile, switches, speeds, signals
  routes/<route>/scenery.ron          placed objects, buildings and vegetation areas the author changed
  routes/<route>/services.ron         services: trains, stations in order, frequency and busy hours
  vehicles/<vehicle>/vehicle.ron      mass, resistance, traction, brakes, sounds, version for the AI
  consists/<consist>.ron              ordered list of vehicles
  packs.json                          expected archives: version, size, SHA-256
  sources/<country>.ron               data sources
  signalling/                         signalling rules of a country
  surfaces.ron                        surface of each material name
trains/<train>/                       trains made by others: data, models, simulation.wasm
content-packs/                        outside git
  routes/<route>/terrain/             elevation tiles
  routes/<route>/cache/               slow results, computed again when a source changes
  routes/<route>/buildings.bin        imported buildings the author did not change
  routes/<route>/vegetation.bin       imported vegetation areas the author did not change
  routes/<route>/paving.bin           imported roads, car parks and squares
  vehicles/<vehicle>/                 model.glb, cab.glb, liveries, sounds
  structures/<building>/model.glb     stations and main buildings
```

- **Layout and profile are separate.** Seen from above: straights, arcs, clothoids. In height: gradients joined by rounded transitions. Cant changes gradually along the clothoids.
- **Every element has a fixed identifier.** A signal or a speed limit is attached to a segment identifier and a distance. When the editor cuts or extends a segment, it reattaches everything that was on it.
- **Every file carries a version number**, and every format change comes with its conversion. An old route is kept as a test.
- Rails, sleepers, ballast and catenary are generated from the graph.
- Files are validated on load, with the name of the file and of the faulty field.

## Route editor

Real data is a **starting point and an overlay**, never the final result: the author stays in control of everything.

### Data sources open to everyone

A source is a small `.ron` file with no code to write: address, type, projection, licence, attribution text and field mapping (for example `v_max` to speed). France uses exactly this format, which proves it is sufficient.

Types accepted at first:
- images and elevation: WMS, or a GeoTIFF file;
- tracks, buildings, signals: WFS, Overpass (OSM), or a GeoJSON file.

Any other format is first converted to GeoTIFF or GeoJSON. A source file sometimes comes from a stranger: only `http(s)` addresses are accepted, they are shown before the first download, and response size is limited. The licence of each source used is copied into the route.

### Sources for France

| Need | Source | Finding |
|---|---|---|
| Tracks and switches | OpenStreetMap | Separate tracks. 160 switches found between Nîmes and Sète |
| Curve radii | SNCF, track curves, 2018 copy | 517 straight or curved sections between Tarascon and Sète |
| Gradients | SNCF, track characteristics and gradients | 60 sections between Tarascon and Sète, per track |
| Speeds | OpenStreetMap, checked against SNCF | SNCF only gives a 160 km/h maximum for the whole line |
| Signals and signs | SNCF, permanent signalling, 2018 copy | 961 between Tarascon and Sète. OSM only has 33 between Nîmes and Sète |
| Level crossings | SNCF | 13 between Tarascon and Sète |
| Bare ground | IGN, LiDAR HD MNT, 50 cm | No buildings, vegetation or bridges |
| Bridges and vegetation | IGN, LiDAR HD MNS and MNH | The MNS contains bridge decks |
| Distant terrain | IGN, RGE ALTI | Asked at 8 m, then at 16 m beyond 5 km |
| Canals, lagoons, harbours, rivers | IGN, BD TOPO | Permanent or intermittent. Does not contain the open sea |
| Sea | OpenStreetMap, coastline | Lines with the sea on their right |
| Ordinary buildings | IGN, BD TOPO | Footprint and height |
| Woods, hedges, garrigue, vineyards, orchards | IGN, BD TOPO | 1,056 areas in 56 km² around Frontignan. No marshes |
| Reed beds and salt marshes | OpenStreetMap, wetlands | 66 areas between Sète and Palavas |
| What covers the ground | IGN, CoSIA | Drawn by AI from aerial photos: fields, vineyards, grass, scrub, woods, bare and sealed ground. Written in `tile_*.land`. Without it, or in a country that has none, the photo decides |
| Each tree and bush | IGN, LiDAR HD MNH | Place and height, in the same files. Without it, woods and hedges are planted at random |
| Roads and paths | IGN, BD TOPO | About 10,100 in 111 km² from Vic-Mireval to Sète, with width, lanes and importance. Those on bridges and in tunnels are left out |
| Car parks | IGN, BD TOPO, and OpenStreetMap | 76 and about 270 in the same area. Neither gives the direction of the bays |
| Forecourts and squares | OpenStreetMap | Often with their surface: the forecourt of Sète is in concrete. The quays are not mapped |
| Base map | IGN, orthophotos | Overlay |

- `carto.tchoo.net` relies on OSM and on this SNCF open data. We take the data from its origin, not from the site.
- The signals and curves have disappeared from the SNCF portal. The 2018 copies are stated to be under the ODbL. A more recent version of the signals is in circulation, with a different stated licence: to be clarified before using it.
- **The profile comes from the SNCF gradients, set to the right altitude with the LiDAR.** Raw LiDAR alone gives absurd spikes, up to 670 ‰ in our test. Without official gradients, in another country, the LiDAR is smoothed over 200 m.
- Downloads go into a cache outside git. Within 1 km of the track, LiDAR and detailed photos. Coarser as far as the horizon, 15 km by default.
- Water is burned into the natural terrain: one level per connected body, taken from the ground along its shore, and a bed below. Under bridges the water continues.
- Roads and paved areas are part of the ground, like the elevations: the import writes them in `paving.bin`, and the author does not edit them. The ground around the placed stations is paved too, without any import. Importing one of their sources again only replaces what it gave in the area.
- `scenery.ron` always wins over `buildings.bin` and `vegetation.bin`. Without one of these files, a route opens without what it holds, and says so.
- The source file says what to plant for each word of a vegetation source: plants, density and priority. Where imported areas overlap, only one is planted: the one the author changed, then the highest priority, then the smallest. An area drawn by hand always wins.
- Imported areas keep only their trees more than 1.2 km from the tracks: low plants are not seen from there.

### What the editor can do

1. **Import** an area, with each source as an overlay that can be shown.
2. **Lay the track**: proposal based on OSM and the official radii, deviation shown, manual correction, parallel tracks, switches.
3. **Adjust the profile** along the line, with the real ground, bridges and tunnels.
4. **Adapt the terrain** to the track, automatically, and shape it with layers (see below).
5. **Place the scenery**: stations, buildings, vegetation by area, platforms, catenary.
6. **Test** the route immediately, on a chosen path.

### The terrain follows the rails

**The track is the source of truth.** When the terrain and the rails disagree, the terrain moves.

- The natural terrain (import and manual edits) is never modified. The displayed terrain is **recomputed** from it and from the track, so moving a track restores the original ground at the old location.
- Under the track, a flat platform follows the rail, lower by the thickness of the ballast. Slopes with an adjustable angle then join the natural ground.
- Each section is on the ground, on a bridge or in a tunnel. On a bridge or in a tunnel, the terrain does not move. An opening is cut at each tunnel entrance.
- With several tracks on the ground, each point follows the nearest one. When two tracks cross, only the one on the ground counts.
- **From far away too.** Simplified terrain can rise above the rails: each level of detail is lowered where needed to stay under the platform.
- **Warning** when the rail is too far from the LiDAR ground: it is often a forgotten bridge or a wrong altitude.

**Terrain layers.** Shapes drawn by the author change the ground without ever touching the import: heights, materials, and what stands there. They are stacked, can be hidden, reordered, grouped or deleted, and the ground under the ballast always comes last, since the rails are the source of truth. Beside it, a height effect can go over the earthworks if asked. See [TERRAIN_LAYERS.md](TERRAIN_LAYERS.md).

**Everything by tiles.** The editor only loads what is within a few kilometres of the place looked at: 5 km for the ground, the plants and the track (blocks of 1 km), 3 km for the buildings, more during a test drive. A change only works again on the tiles it touches, in the background, and nothing that goes through the whole route runs on the thread of the frames.

Undo and safe saving from day one: write to a temporary file, then replace. A re-import never overwrites what has been edited.

## Rolling stock

| Order | Series | Why |
|---|---|---|
| 1 | Z 27500 (electric AGC) | Largest series of TER Occitanie, photographed at Port-Bou |
| 2 | Z 56300 (Régio 2N) | Double-deck, very recognisable |
| 3 | Régiolis | Comes next, version to be chosen |
| - | BB 26000 | Model and simple simulation done, chosen by the user before the Régio 2N: it pulls Corail coaches, to be modelled, and freight. [Data sheet](vehicles/bb26000.md) |

The Z 27500 is confirmed on Avignon - Port-Bou by dated photos, and a B 81500 has been photographed there too. Sources in [vehicles/z27500.md](vehicles/z27500.md).

About the Z 27500, detailed in its [data sheet](vehicles/z27500.md): articulated trainset, 4 cars for the Nîmes and Perpignan sets, 160 km/h, one controller for traction and electric braking, another for the air brake. Built with one pantograph per voltage, but the Occitanie sets only have the 1,500 V one. Above 20 km/h, the motor bogies brake with the electric brake only, while the trailer bogies use air.

Each series has a data sheet with its sources, written **before** the model and the physics: dimensions, masses, tractive effort curve, brakes, voltages, desk, sounds. A value that cannot be found is marked as estimated. Sounds are recorded by us, or under a compatible licence.

## Hard-surface models

The same pipeline applies to everything manufactured: car bodies, bogies, cab, signals, catenary masts, **stations and main buildings**. The track is generated by the engine. Terrain, vegetation and characters do not go through it.

```
assets/cad/<object>/*.py         parametric text-to-cad model, the source
  -> build/cad/<object>.glb      raw export, never edited
  -> assets/blender/optimize.py  Blender pass, shared by all
  -> content-packs/...           final model
```

**0. References.** Every model starts from photos of the real thing, found on the internet or taken by us, and is compared with them at the end. The full rule is in `CLAUDE.md`.

**1. text-to-cad.** Real dimensions, one part per function. The GLB export is in metres, Y up, with one named node per part and PBR materials. The engine uses the names: `bogie_1`, `wheelset_1`, `lever_throttle`. A moving part has its origin on its axis.

**2. Blender, scripted.** Start small:
- merge parts by material, never merging two moving parts;
- normals, triangle reduction, `_LOD1` and `_LOD2` levels of detail;
- check that all expected nodes still exist.

Unique UVs, normal maps and hidden face removal are only added if a model shows the need. **The cab is a separate model** (`cab.glb`), so that cleaning up the exterior does not erase it.

Manual touch-ups come last, in a `.blend`, once the dimensions are final. Otherwise they are lost at the next export.

Starting budget, to be adjusted after measurement: 100,000 triangles for a trainset seen up close, 30,000 for a wagon, then 25% and 5% for the next levels.

**Buildings.** We model the stations and whatever makes a place recognisable. Dimensions come from BD TOPO and the LiDAR, façades from our photos. All other buildings are generated from their footprint and height.

**Ordinary bridges, level crossings, walls, tunnels and their mouths.** Generated when the route loads, from the `structure` of an object in `scenery.ron`: a few sizes, the angle of each end, a style. `railer-scenery/src/structures` builds them. An object without a structure keeps its model, and where nothing is placed nothing is generated: a landmark always wins. A tunnel is drawn by dragging along the track: its points give its width, height and middle, and its ends join the lining of the mouths near them. In the editor, the Structure tool fits one to the road and the tracks under the pointer, and "Missing structures" lists those of a whole route, away from the models already placed; `propose_structures` does the same from a terminal. `draw_structures` makes pictures of them without the game.

**Platforms.** They are generated along the track, and so is their furniture: lamp posts, signs with the name of the station, benches and so on follow fixed rules and avoid the models and the buildings around them. `is_furnished: false` in `track.ron` leaves a platform bare, for an author who places everything by hand.

## Stages

Tasks, dependencies, critical path and parallel work are in [ROADMAP.md](ROADMAP.md).

| Stage | State |
|---|---|
| 1 to 6 | Done |
| 7. Rendering polish | Done, except the gate of v0.1: performance on a mid-range card, installer |
| 8. Signals | Done, on the whole line |
| 9. AI traffic | Done, but for the opinion of the user after a drive: sounds, busy stations |
| 10. Missions | Done, but for a drive by the user |
| 11. Other rolling stock | To do |

### Towards v0.1, free driving

1. **Foundation.** Workspace, licences, window, wgpu, free camera, glTF loading, ground and sun. Control API: list of commands, state, screenshot, camera, quit. A simple wagon goes through the whole text-to-cad then Blender pipeline.
   *Done when*: the wagon is displayed at the right size, with separate bogies, and Claude can check it alone through the API.
2. **The track.** First, rendering batch R1 (foundations). Then graph, separate layout and profile, cant, switches, paths, generated rails, file versions, module interface. A small hand-written test route.
   *Done when*: an articulated trainset follows a path through both branches of every switch. Tests: no jump in position or direction, gradients included, and no track event skipped at 400 km/h.
3. **The physics.** First, the Z 27500 data sheet and a table of expected values with their sources. Then traction, running resistance, gradient, curve, adhesion, couplers, air brake and its propagation.
   *Done when*: acceleration, balancing speed and stopping distances match the table. A fictional 40-wagon freight train stays stable and brakes later at the rear than at the front. Adding a dummy piece of equipment only touches its own file and the list.
4. **Driving.** First, rendering batch R2 (base image), to judge the trainset under proper lighting. Then the Z 27500 and its cab, clickable controls, keyboard and gamepad, external views, sounds, driving display.
   *Done when*: you can choose a path, start, drive and stop at a station, entirely from within the game.
5. **The editor.** Data sources, the six functions above, tiled terrain with levels of detail (start of rendering batch R3).
   *Done when*: Frontignan - Sète is imported, laid out, saved, reloaded identically and driven, without touching a file by hand. Tests: cutting a segment moves no signal, and the terrain stays under the rails at every level of detail.
6. **The first section.** Vic-Mireval - Sète and its three stations, progressive loading, vegetation, ballast, generated ordinary buildings (end of batch R3).
   *Done when*: it can be travelled without hitches, including at 400 km/h in testing, and every station is recognisable.
7. **Rendering polish.** Batch R4: motion blur, local exposure, fog, clouds, rain, night, reflections, upscaler, quality levels, photo mode.
   *Done when*: the performance targets are met, and the reference views stand comparison with our photos of the line.

   **→ v0.1**

### The full line

The track, the platforms, the signals and the landscape are done from Avignon to Port-Bou, 304 km. High detail is meant for Nîmes - Montpellier - Sète, normal detail for the rest.

Left: every model from Narbonne to Port-Bou, with its 21 level crossings, and part of the ordinary bridges elsewhere. The generated structures are made for these, but none is placed on the line yet. The yards are missing too. See [ROADMAP.md](ROADMAP.md#after-stage-7).

### Towards the main Open Rails features

8. **Signals.** Import, block sections, routes, interlocking, rules described as data to welcome other countries, speeds, on-board speed control. An occupied switch cannot move.
   Then a world that outlives the trips, and a cab change that never turns the train. See [PERSISTENT_WORLD.md](PERSISTENT_WORLD.md).
9. **AI traffic and timetables.** Automatic driving, route reservation, deadlocks, timetable, dispatcher map. See [TRAFFIC.md](TRAFFIC.md).
10. **Missions.** Coupling and uncoupling, save and resume, report of a trip, missions taken in the world that runs. No written scenarios: they do not lead to the career. See [MISSIONS.md](MISSIONS.md).
11. **Other rolling stock.** Régio 2N, Régiolis and diesel mode, then freight, steam and vacuum brakes.

### Later, on request

The larger ideas, such as a career on a whole network, are in [IDEAS.md](IDEAS.md).

Switches thrown by the player, external mods and ECS (after 1.0), multiplayer, VR, replay, turntables, rack railways, ETCS, ray tracing, DLSS.

An option that divides the resolution of the textures by two, only if the game ever needs more than 8 GB of graphics memory (5.5 GB measured at Sète on the whole line, at Ultra in 2560 x 1369, on 2026-12-30).

## Risks

| Risk | Answer |
|---|---|
| Scope of the project | A single trainset until v0.1. The rule "nothing from stage 8 before v0.1" was not kept: signals and traffic came first, and the release is still to be made |
| The editor becomes a project of its own | Six functions first. Terrain layers and structures came once Frontignan - Sète had been driven |
| Rights on trains, liveries and stations | Neutral livery, no logo, permission requests before publication |
| Module interface too complicated too early | Only functions already in use, written from two real modules |
| Technical data or sounds that cannot be found | Data sheet written before the model, estimated values flagged |
| Signals and curves date from 2018 | Cross-check with OSM, aerial photos and site visits |
| Performance on common cards | 4 ms budget, test on a mid-range card before v0.1, still to be done |
| Poor UV unwrapping on CAD parts | Repeating materials, to be judged on the stage 1 wagon |
| Rails and catenary flickering in the distance | Minimum on-screen thickness, filtered reflections, automatic flicker test |
| Rendering absorbs all the project's time | Four batches with a measured end, no experimental technique before v0.1 |

## Sources

- [Open Rails manual](https://open-rails.readthedocs.io/en/latest/physics.html)
- [PolyForm Noncommercial](https://polyformproject.org/licenses/noncommercial/1.0.0), [Git LFS](https://docs.github.com/en/billing/concepts/product-billing/git-lfs), [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)
- [wgpu, optional features](https://docs.rs/wgpu/latest/wgpu/struct.Features.html), [backend access](https://docs.rs/wgpu/latest/wgpu/struct.Device.html), [single queue](https://github.com/gfx-rs/wgpu/discussions/5525)
- SNCF: [gradients](https://ressources.data.sncf.com/explore/dataset/caracteristique-des-voies-et-declivite/), [level crossings](https://ressources.data.sncf.com/explore/dataset/liste-des-passages-a-niveau/), [2018 copies, including signals and curves](https://signal.eu.org/blog/republication-de-fichiers-opendata-sncf-disparus/)
- [Carto Tchoo](https://carto.tchoo.net/) and [its derived data](https://github.com/nicolaswurtz/extras-opendata-sncf-reseau)
- LiDAR HD: [MNT](https://www.data.gouv.fr/datasets/mnt-lidar-hd), [MNS](https://www.data.gouv.fr/datasets/675871c26e60265b46ab3576), [MNH](https://www.data.gouv.fr/datasets/675871bd6e60265b46ab356f). IGN services: `https://data.geopf.fr/wms-r/wms` and `https://data.geopf.fr/wfs/ows`
- [TER Occitanie rolling stock](https://fr.wikipedia.org/wiki/Mat%C3%A9riel_roulant_du_TER_Occitanie)
