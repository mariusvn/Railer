# Railer: plan

Train simulator in Rust with a homemade engine, on a real line in Occitanie. It becomes a **career** in the manner of Euro Truck Simulator 2: take a contract, drive, earn, buy, go farther.

**Where it is, on 2026-12-31.** The simulator is there: 304 km from Avignon to Port-Bou, signals, traffic, coupling, saves and missions. The [career](#career) was written on 2026-12-31, and waits for the drive of the user. Its tasks, and all that is left, are in [ROADMAP.md](ROADMAP.md).

| Stage | State |
|---|---|
| 1 to 6. Foundation, track, physics, driving, editor, first section | Done |
| 7. Rendering polish | Done. Performance on a mid-range card is still to be measured |
| 8. Signals | Done, see [SIGNALS.md](SIGNALS.md) |
| 9. AI traffic | Done, but for a drive by the user, see [WORLD.md](WORLD.md) |
| 10. Coupling, saves, missions | Done, but for a drive by the user, see [WORLD.md](WORLD.md) |
| 11. Other rolling stock | To do, after the first steps of the career |
| 12. [Career](#career) | Written, but for a drive by the user and the tweaks that follow |

## Decisions

| Topic | Choice |
|---|---|
| Game | A career like ETS2, with free driving beside it |
| Base line | Avignon - Port-Bou, highly detailed between Nîmes, Montpellier and Sète |
| Rolling stock | Trains seen on this line, for passengers and freight |
| Other trains | Same rules as the player. The author of a train chooses the version that the AI drives |
| Switches | They follow the planned path. The player says where to go, and never throws them one by one |
| Services, clients, goods | Invented, to be fun, on tracks, stations and signals that are real |
| Routes | Made by us in a homemade editor, from real data |
| Data sources | France ships by default, anyone can add their own |
| Content | Own format, no reading of MSTS files |
| Hard-surface models, stations and main buildings | text-to-cad, then optimisation in Blender |
| Structure | Extensible through data and modules. ECS only after 1.0, if needed |
| Terrain | The rails are the source of truth, the terrain adapts |
| GPU | wgpu, Vulkan backend on Windows and Linux |
| Performance | 60 fps on a mid-range card, so far more on an RTX 4090 |
| Licence | Non-commercial use only |
| Large files | Outside git, downloaded by the installer |
| Releases | Windows installers only, made by hand. No continuous integration until it is needed |

## Career

Decided with the user on 2026-12-30 and 31. It uses the missions and the traffic that exist, see [WORLD.md](WORLD.md).

### Five rules

Anything that needs a sixth one is a reason to look for something simpler.

1. **A contract brings something from A to B, for a client.**
2. **Passengers: the times and the way are given. Freight: the player organises it**, without a time limit.
3. **The more the player supplies, the more they earn.**
4. **Driving well pays better.**
5. **Money is the only progression.** No level, no experience points.

### The loop

Map, contract, drive, report and pay, buy, map.

A new company only asks for a name and the handling, easy or manual. It opens on the map, without a train: the player takes a first contract, the screen fades, and they are in the cab at the platform, a few minutes before the departure.

Services last from 10 minutes to more than an hour, with many stops or few. They are invented, but the last station must let a train turn back without blocking the line, and the whole must not fill it up: `traffic_day` counts the departures given up in a day.

### Contracts

As in ETS2, three menus. One that is not open yet is grey, and says what to buy.

| Menu | Open when the player has | Content | Share |
|---|---|---|---|
| Lent train | Always | Passenger services, with the train of a company | 10 % |
| My locomotive | A locomotive | Wagons of clients | 45 % |
| My full train | Wagons, or a trainset | Goods, or passengers on their own account | 100 % |

- The map shows every contract. A station shows how many leave from it, and a click on it keeps only these in the list.
- A contract shows the final amount. How it is worked out is in its details.
- **A lent contract puts the player in the cab, wherever that is.** The train is made during the fade, on a departure kept for the player, and goes away in the last fade. It always does the whole service. Taking one at a station on its way is written in the code, but not offered for now.
- Several freight contracts at once, if the train can pull them. One passenger service at a time.
- Each contract has its own report. One that is given up pays nothing.

### The map

One screen to choose contracts, set a route and watch the traffic. No mockup is needed for it, by decision of the user.

- Locomotives are arrows, as now, and wagons are rectangles. Those of a contract stand out.
- Accepted contracts are on the right. Pointing at one shows the way of its wagons, or the way and the stops of a service.
- Pointing at a track draws the way from the train:
  - **green**: it can go there in one go, whichever cab that needs;
  - **orange**: another train holds the way now. Its name, and when the way is free;
  - **red**: it needs a turn back, or no track leads there.
- **Waypoints**: "Pass here" on a clicked track makes the way go through it, to choose a loop or another platform. The popup tells the arrival and the minutes lost behind other trains, so that ways can be compared.
- **The map never works out turns back.** To fetch wagons at the depot, the player clicks past the switches, then on the wagons, then past the switches again, then on the destination.
- The train is drawn where it would stop, to see whether its rear clears the switches.
- A click opens a small question with the distance, then keeps the way. The driving display shows the point like a stop, in another colour, and says when it is reached.
- The shunting panel (G) only keeps the vehicles of the train, to uncouple them.

Refused by the user: a guide that gives the shunting steps one by one, since the player organises their train as they like.

### Money

A client pays a fixed part, a part for the distance, and a part per stop. Without the fixed part, work in a yard earned six times less than a lent train.

| | Fixed | Per km | Per stop |
|---|---|---|---|
| Passenger service | 1,000 | 80 | 250 |
| Four wagons | 2,000 | 110 | - |

- **Mark.** It takes the pay from 60 % at 0 to 100 % at 100. Being late only counts there: 10 minutes at one stop cost 20 points, so 8 % of the pay.
- **Energy** is taken from the pay of the player's own trains, never below 0. So there is no debt, no loan and no bankruptcy.
- **Each purchase must change a lot.** With as many empty kilometres as loaded ones, a step still earns more than the one before without any.

| Step | Per hour | Against the one before | Price | Time to earn it |
|---|---|---|---|---|
| Lent train | 900 | | | |
| Small locomotive, 4 wagons | 2,100 | × 2.3 | 3,600 | 4 h |
| Large locomotive, 12 wagons | 5,600 | × 2.7 | 14,500 | 7 h |
| Their own 12 wagons | 13,200 | × 2.3 | 56,500 | 10 h |

Worked out with invented durations, half as many empty kilometres as loaded ones, and a mark of 88. Waits at signals are not counted. To be set again with real trips. All amounts can be multiplied alike to look real.

The passenger branch goes from the lent train to a trainset, then to a locomotive with Corail coaches. Only what the trainset earns was worked out, 5,700 per hour. A player can do both branches, and the locomotives serve both.

### Time, and getting unstuck

- **Fast forward** is the same simulation, run faster: no train is moved nor skipped. The train must stand with its brakes applied. It stops when the signal opens, 2 minutes before a departure, as soon as a control is touched, or when something goes wrong. Behind a black screen, it also brings the player to the departure of a lent contract. From measured steps, × 60 should take about a quarter of a core, without the player's train nor the display.
- **Unstuck**, in the pause menu, against dead ends and bugs: the train goes back to the depot, its contracts are given up and their wagons go back where they were. The player's train also goes to the depot by itself when they take a lent contract.

### Main menu

Continue, New company, Load, then Free drive, which is the present menu, then Options and the editor.

### State

Written and tested on 2026-12-31: the map that sets the route, several contracts, fast forward and unstuck, companies with lent trains, money and purchases. What the user has to judge is in [ROADMAP.md](ROADMAP.md).

For now the shop sells what is modelled, at prices of its own until the small locomotive exists: BB 26000 at 6,000, Z 27500 at 9,000, four Eaos wagons at 5,000, in `content/shop.ron`. The formulas are in `economy.rs`.

A company has its folder, with two files: `company.ron` (money, purchases, contracts done), which does not depend on the track, and `world.save`. When the world cannot be loaded, it is set aside, and the purchases are made again at the depot of a new one.

### Later

- **Company**: loading places and goods that are seen, employees who drive the player's trains, maintenance, track fees, more steps in both branches.
- **Network**: several lines that meet, rather than one from A to B. The track will have to be loaded by areas.
- **Out of the cab**: turn back on foot, walk through the train, step down on the platform.
- **Trains that enter and leave** at the edges of the network or in depots, never out of nowhere.

On request, beside the career: external mods and ECS (after 1.0), multiplayer, VR, replay, rack railways, ETCS, ray tracing, DLSS. An option that divides the resolution of the textures by two, only if the game ever needs more than 8 GB of graphics memory (5.5 GB measured on 2026-12-30).

## Rolling stock

| Order | Series | Why |
|---|---|---|
| - | Z 27500 (electric AGC) | Done. [Data sheet](vehicles/z27500.md) |
| - | BB 26000 | Done, with a simple simulation. Freight and Corail. [Data sheet](vehicles/bb26000.md) |
| - | Eaos wagon | Done |
| 1 | A small locomotive, series to be chosen | First purchase of the career. It has to run on the line, not only in a yard |
| 2 | Corail coaches | Last step of the passenger branch, behind the BB 26000 |
| 3 | Z 56300 (Régio 2N) | Double-deck, very recognisable |
| 4 | Régiolis | Version to be chosen |
| Later | More wagons, diesel, steam | |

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

**2. Blender, scripted.** Merge parts by material, never two moving ones. Normals, triangle reduction, levels of detail. Check that the expected nodes still exist. **The cab is a separate model** (`cab.glb`).

Manual touch-ups come last, in a `.blend`, once the dimensions are final. Otherwise they are lost at the next export.

Trains are as detailed as possible, the cab above all: about 919,000 triangles for the Z 27500 with its saloon. Small details are baked into the textures rather than modelled, as on the BB 26000: about 113,000 outside.

**Buildings.** We model the stations and whatever makes a place recognisable. Dimensions come from BD TOPO and the LiDAR, façades from our photos. All other buildings are generated from their footprint and height.

**Ordinary bridges, level crossings, walls, tunnels and their mouths.** Generated when the route loads, from the `structure` of an object in `scenery.ron`: a few sizes, the angle of each end, a style. `railer-scenery/src/structures` builds them. An object without a structure keeps its model, and where nothing is placed nothing is generated: a landmark always wins. A tunnel is drawn by dragging along the track: its points give its width, height and middle, and its ends join the lining of the mouths near them. In the editor, the Structure tool fits one to the road and the tracks under the pointer, and "Missing structures" lists those of a whole route, away from the models already placed; `propose_structures` does the same from a terminal. `draw_structures` makes pictures of them without the game.

**Platforms.** They are generated along the track, and so is their furniture: lamp posts, signs with the name of the station, benches and so on follow fixed rules and avoid the models and the buildings around them. `is_furnished: false` in `track.ron` leaves a platform bare, for an author who places everything by hand.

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

**A train is an assembly of equipment.** `vehicle.ron` lists the equipment with its settings, for example `ElectricTraction`, `AirBrake`, `Pantograph`. Each piece of equipment is a Rust file that receives the controls and returns a force or a state. Adding steam means adding equipment, without touching existing trains. A train can also bring its own simulation instead, as the Z 27500 does: see [vehicles/z27500-systems.md](vehicles/z27500-systems.md).

### Controlling the game remotely

The game opens a small local HTTP API, so that Claude or a script can launch it, act and check the result with simple `curl` requests. Nothing to install or configure, and no command-line argument per feature.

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
  routes/<route>/yard.ron             sidings, and the wagons that stand there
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

Each one is described in `content/sources`: tracks, wetlands and squares from OpenStreetMap, curves, gradients, signals and level crossings from the SNCF, relief, buildings, plants, water and roads from the IGN.

- The signals and curves have disappeared from the SNCF portal. The 2018 copies are stated to be under the ODbL. A more recent version of the signals is in circulation, with a different stated licence: to be clarified before using it.
- **The profile comes from the SNCF gradients, set to the right altitude with the LiDAR.** Raw LiDAR alone gives absurd spikes, up to 670 ‰ in our test. Without official gradients, in another country, the LiDAR is smoothed over 200 m.
- Downloads go into a cache outside git. Within 1 km of the track, LiDAR and detailed photos. Coarser as far as the horizon, 15 km by default.
- Water is burned into the natural terrain: one level per connected body, taken from the ground along its shore, and a bed below. Under bridges the water continues.
- Roads and paved areas are part of the ground, like the elevations: the import writes them in `paving.bin`, and the author does not edit them. The ground around the placed stations is paved too, without any import. Importing one of their sources again only replaces what it gave in the area.
- `scenery.ron` always wins over `buildings.bin` and `vegetation.bin`. Without one of these files, a route opens without what it holds, and says so.
- The source file says what to plant for each word of a vegetation source: plants, density and priority. Where imported areas overlap, only one is planted: the one the author changed, then the highest priority, then the smallest. An area drawn by hand always wins.
- Imported areas keep only their trees more than 1.2 km from the tracks: low plants are not seen from there.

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

## Rendering: wgpu

**Rendering is a project priority.** For techniques, the post-processing chain, the per-pass budget and quality control, see [RENDERING.md](RENDERING.md).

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

No Git LFS: the downloads of other people would count against our quota.

- In git: code, text-to-cad and Blender scripts, `.ron` files.
- Outside git, in `content-packs/`: terrain, models, textures, sounds.
- Publishing: one small Windows installer per version in **GitHub Releases**, free, with no stated download limit. Since a file there must stay under 2 GiB, the installer downloads the content from the same release, in several archives that players never handle.
- `content/packs.json`, in git, gives the version and the SHA-256 hash of each pack that goes with the code.
- Commands to pack, check, install and assemble the game: [PACKAGING.md](PACKAGING.md).
- The archives of the packs are copied elsewhere at every stage. Until that is done, only one copy exists, on the PC.

## Risks

| Risk | Answer |
|---|---|
| The career piles up conditions and special cases | Five rules. Each step is playable, and tried before the next one |
| Too few trains to buy | The first version sells what is modelled. The small locomotive comes first in stage 11 |
| Prices that make a purchase useless | Worked out beforehand, then measured on real trips at C5 |
| Work that the updates of the line destroy | The file of the company does not depend on the track |
| Rights on trains, liveries and stations | Neutral livery, no logo, permission requests before publication |
| Technical data or sounds that cannot be found | Data sheet written before the model, estimated values flagged |
| Signals and curves date from 2018 | Cross-check with OSM, aerial photos and site visits |
| Performance on common cards | 4 ms budget, test on a mid-range card before v0.1, still to be done |

## Sources

- [Open Rails manual](https://open-rails.readthedocs.io/en/latest/physics.html)
- [PolyForm Noncommercial](https://polyformproject.org/licenses/noncommercial/1.0.0), [Git LFS](https://docs.github.com/en/billing/concepts/product-billing/git-lfs), [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)
- [wgpu, optional features](https://docs.rs/wgpu/latest/wgpu/struct.Features.html), [backend access](https://docs.rs/wgpu/latest/wgpu/struct.Device.html), [single queue](https://github.com/gfx-rs/wgpu/discussions/5525)
- SNCF: [gradients](https://ressources.data.sncf.com/explore/dataset/caracteristique-des-voies-et-declivite/), [level crossings](https://ressources.data.sncf.com/explore/dataset/liste-des-passages-a-niveau/), [2018 copies, including signals and curves](https://signal.eu.org/blog/republication-de-fichiers-opendata-sncf-disparus/)
- [Carto Tchoo](https://carto.tchoo.net/) and [its derived data](https://github.com/nicolaswurtz/extras-opendata-sncf-reseau)
- LiDAR HD: [MNT](https://www.data.gouv.fr/datasets/mnt-lidar-hd), [MNS](https://www.data.gouv.fr/datasets/675871c26e60265b46ab3576), [MNH](https://www.data.gouv.fr/datasets/675871bd6e60265b46ab356f). IGN services: `https://data.geopf.fr/wms-r/wms` and `https://data.geopf.fr/wfs/ows`
- [TER Occitanie rolling stock](https://fr.wikipedia.org/wiki/Mat%C3%A9riel_roulant_du_TER_Occitanie)
