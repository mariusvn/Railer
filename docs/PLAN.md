# Railer: plan

Train simulator in Rust with a homemade engine, on a real line in Occitanie. Its **career** mixes Derail Valley and Train Sim World: shunting by hand in the yards, then speed on a real line.

**Where it is, on 2027-01-02.** The simulator is there: 304 km from Avignon to Port-Bou, signals, traffic, coupling, saves and missions, seven trains to drive, passengers and road traffic. A first career was found to be mostly waiting. The [new one](#career), by hand, replaces it, and already runs on a part of the [network](#network) at a time. What is left is in [ROADMAP.md](ROADMAP.md).

| Stage | State |
|---|---|
| 1 to 6. Foundation, track, physics, driving, editor, first section | Done |
| 7. Rendering polish | Done. Performance on a mid-range card is still to be measured |
| 8. Signals | Done, see [SIGNALS.md](SIGNALS.md) |
| 9. AI traffic | Done, but for a drive by the user, see [WORLD.md](WORLD.md) |
| 10. Coupling, saves, missions | Done, but for a drive by the user, see [WORLD.md](WORLD.md) |
| 11. [Career](#career) by hand | Written, but for a drive by the user and the tweaks that follow |
| 12. Other [rolling stock](#rolling-stock) | Done: seven trains, the Corail coaches and ten wagons. Prices and pay by seat are left |
| 13. Passengers, road traffic, yard workers, seasons | Done, see [WORLD.md](WORLD.md#passengers-and-cars) |
| 14. [Network](#network) | Done for the career. Left: free drive, then the editor and the content packs by region |

## Decisions

| Topic | Choice |
|---|---|
| Game | A career of manual work: shunting, then the line. Free driving beside it |
| Base line | Avignon - Port-Bou, highly detailed between Nîmes, Montpellier and Sète |
| Rolling stock | Trains seen on this line, for passengers and freight |
| Other trains | In free drive only, with the rules of the player. The author of a train chooses the version that the AI drives. Scenery in the career, later |
| Switches | Career: set one by one by the player, on the map. Free drive: they follow the planned path |
| Services, clients, goods | Invented, to be fun, on a line that is real. Some yards may be invented too |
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

Direction decided with the user on 2026-12-31, after they drove the first career: it was mostly waiting. **The player does the railway work by hand.** A yard is slow and technical, as in Derail Valley. The line is fast, as in Train Sim World. Written on 2026-12-31, and waiting for the drive of the user: see [ROADMAP.md](ROADMAP.md).

### The principle

**Few pieces, that behave the same everywhere. The difficulty comes from how they combine.** Basic to understand, complex to master.

| Piece | What it does |
|---|---|
| Switch | Sends left or right, and stays there |
| Track | Has a name, a length, and sometimes a dead end |
| Wagon | Has a number, takes room, weighs, and is due somewhere |
| Signal | Tells what is ahead |
| Load | Is damaged by what shakes it |

The rest needs no rule of its own: two contracts make the order of the wagons a problem, a short track makes the player cut the train, a forgotten switch is a surprise at 100 km/h.

**The game always says what and where, never how.** At any time, the map answers three questions:

1. **Which wagons?** Those of the contracts under way stand out, one colour per contract, with their numbers.
2. **Where to?** The track they are due on has the same colour, and its name.
3. **Where does my train go now?** A line shows its way by the switches as they stand, ahead and behind, up to its end. A click on a switch moves the line at once.

**Before adding anything**: does it combine with these pieces, or does it bring a rule of its own? In the second case, make it simpler or leave it out.

### Rules

1. **The player sets the switches, one by one.** The game never chooses a way for them, nor gives the shunting steps.
2. **Nothing makes the player wait.** No other train, no departure time, no black screen before a departure.
3. **Mistakes cost money, never the game.** No derailment, no debt, no bankruptcy.
4. **One number tells how the train was driven**: the condition of the load, or the comfort of the passengers.
5. **Money is the only progression**, for now.

### The loop

Take one or several contracts, make up the train in the yard, set the way, drive the line, sort the wagons at the other end, hand the contracts in, get paid, buy.

A new company starts with a lent train, ready at Montpellier Saint-Roch, to bring to Nîmes: the player sees the line first, then boards their own locomotive at the depot. The trip ends at a platform, since entering the depot from there needs a turn back. That first locomotive is a BB 26000, chosen before the BB 63500 was modelled.

### Switches

- A click on a switch of the map moves it, **at any distance, even while the train runs**.
- It stays as it was left, for good. Nothing sets the main line straight again. The map shows in colour those that leave the main line.
- **Under a vehicle**, it refuses to move.
- **Taken from one of its two branches** when it is set for the other one, it moves by itself.
- **Set wrong ahead of the train**, the train goes the wrong way, and the player has to come back.
- The way under the train never changes. Ahead and behind, it follows the switches.

### Names of tracks and numbers of wagons

- **Every track where wagons may stand has a name**, by site: `Nîmes A1`, `Nîmes A2`, `Lunel B1`. A letter for tracks side by side that open on the same switches, then a number across them. A sign at its entrance shows it, and so does the map.
- **Every wagon has a number** for life, with its type: `EAOS 142`. It is on the map, in the contract, and painted on the wagon.
- A contract reads: bring `EAOS 142`, `143` and `147` from `Nîmes A3` to `Lunel B1`.

### Signals

They show the way that the train will really take, with the aspects that exist.

| Ahead | Signal |
|---|---|
| Free and straight | Clear |
| A switch leads to a diverging track | Slowdown, then its reminder, as today |
| A switch that would move by itself | Read as already moved: never closed for that |
| The end of the track | Warning: be able to stop |
| Wagons | Stop, then go on sight. In a yard, the white light: 30 km/h, on sight |

A carré is never closed for good: nothing would open it. The end of the track cannot be a red signal either, since every track of a depot is a dead end that trains must enter. Details in [SIGNALS.md](SIGNALS.md#switches-set-by-the-player).

### Condition of the load

**What shakes the load damages it.** The player sees one gauge, and the cause of each loss when it happens. It starts at 100 % for each contract, only goes down, and multiplies the pay. Only the wagons in the train are hurt. All the numbers are first guesses, to be set by driving.

| Cause | Measure | Loss |
|---|---|---|
| Hard braking | More than 75 % of the full service braking for 2 s, above 10 km/h | 5 % each time |
| Emergency braking | By the driver or by the safety systems, above 10 km/h | 15 % each time |
| Shock against wagons or the end of a track | Speed of the shock | Nothing up to 5 km/h, everything from 15 km/h |
| Curve or switch taken too fast | Force to the side, cant taken away | Nothing up to 2 m/s², everything from 4 m/s² |

- **The braking is a share of what the train can do**, read in its brake pipe, so its weight needs no formula: a heavy train takes longer to stop, and has to brake earlier to brake gently. The electric brake of the locomotive does not count.
- **Passengers** have the same number, called comfort. Their hard braking is the one of the present report, 1.1 m/s², and jolts count too.
- At the legal speed, the line never asks for more than 1.9 m/s² to the side: who respects the limits never damages anything in a curve.
- **No fine for speed.** The safety systems are always on in the career: well above the limit, the speed control brakes in emergency, and that damages the load. It only knows what it read on the track, so in a yard, without signals, the curves and the shocks do the work.

### Contracts

| Kind | What | Later |
|---|---|---|
| Freight | Wagons given by their numbers, from a named track to another one | Wagons to fill |
| Passengers | A train, stations in order | A time between two stops, perhaps |

- **Freight only goes to places made for it**, those listed in `yard.ron`: never to a station with two platforms on the main line. Real yards first, then invented ones where the game gains by it.
- **Short trips at first**: up to about 60 km, for everybody, since there are no licences yet.
- Several freight contracts at once, if the train can pull them. The wagons of different contracts may go to different places: their order in the train is the puzzle.
- **No wagon belongs to the player.** They are all of clients. The player only buys what pulls: locomotives and trainsets.
- **A destination always has room, and is never a run-round track.** The game must not block the player by itself.
- **Passengers have no timetable.** The train waits for the player, and leaves when its doors are closed. Any platform of the right station will do. A stop that was missed is not paid.
- All the wagons of a contract carry the same goods, or are empty. In one rake, wagons with other goods are for another client.
- **The player hands a contract in**, with a button on the map, from anywhere. Nothing ends by itself, so they can take their time to place the wagons well.
  - Freight: all the wagons stand within the named track, uncoupled from the locomotive, in any order. Passengers: the last stop is done.
  - Until then the button is grey and says what is missing, such as `EAOS 147 is not on Lunel B1`.
  - The pay and the report come at that moment. The wagons stay where they are, and may serve another contract.
  - Later, on foot, this may be done at an office in the station.
- A contract that is given up pays nothing, and its wagons go back where they were.

### Goods

Added on 2027-01-01. **Each kind has a weight, and at most one weakness**, so that the player can remember it. All in one table, `goods.rs`.

| Goods | Price, for 1 empty | Weakness |
|---|---|---|
| Ballast, coal | 1.4 | None |
| Scrap | 1.5 | None |
| Wheat | 1.6 | None |
| Logs | 1.6 | Curves |
| Containers | 1.7 | Shocks |
| Fuel, steel coils | 1.9 | Hard braking |
| Fruit | 2.5 | Time: 1 % every 3 minutes out of the yards |
| Gas | 2.5 | Shocks |
| Military vehicles | 3.0 | Curves |

- **The weakness counts for 1.5 times the loss, everything else for half.** An empty wagon keeps the losses of the table above.
- A loaded wagon weighs 60 to 90 t instead of 20 to 34 t. Its brakes are stronger too, but not as much as its weight.
- **At another site, handing in changes the load**: what arrived is unloaded, and wagons that came empty are filled. So a heavy trip follows a light one. A move inside one yard changes nothing.
- The wagon says which goods it takes, and how much: see [TRAIN_AUTHORING.md](TRAIN_AUTHORING.md#wagons-and-their-loads).

### Money

`pay = price × share × condition`, **and never less than 10 % of `price × share`** once delivered. So a ruined load still has to be brought, for next to nothing.

- The price depends on the distance, and on the wagons and their goods or on the stops. A move inside one yard pays little: with the first prices, it paid more per hour than the line.
- The share has two values: small with a lent train, whole with one's own locomotive or trainset.
- The energy is no longer charged, to keep one clear sum. It may come back with the fuel.
- **Everything has to be balanced again**, on real trips, once it can be played.

### Getting in front of the wagons

No automatic help: finding how to run round one's wagons is part of the game. The map has to make it possible.

- **Each yard needs a run-round track**: parallel to another one, joined to it at both ends, with room for the locomotive beyond.
- Pushing the wagons is always possible.
- **The depot of Nîmes only opens towards Avignon.** To go to Lunel, the locomotive leaves on the wrong side of its wagons: it pushes them 2.5 km to the station of Nîmes, where two tracks of 400 m let it run round. A good puzzle, but the first one that every player meets.
- The map shows dead ends and the length of the tracks.
- "Unstuck", in the pause menu, stays for real dead ends and bugs.

### First person

Right after the switches and the pay, and simple: walk, climb in and out of a cab, couple and uncouple by hand. No tools, no inventory. The map and the keys keep doing everything, so that no step depends on it.

### Free drive

Beside the career, it keeps what exists: traffic, timetables, dispatcher, automatic ways, fast forward. None of it runs in a company. See [WORLD.md](WORLD.md).

### Later

- **Events on the line**, the first thing after this version, to be designed with the user. Made with the pieces that exist: works are a lower speed limit, a level crossing out of order is a signal, slippery rails are less adhesion. Until then, the line has little to offer and is not to be judged.
- **Other trains as scenery**: on the other track, made and removed out of sight, never in the way.
- **Loading**: contracts where wagons are to be filled or emptied. Goods chosen by the site. **Licences**. A time for passengers.
- **Yards**, real then invented, drawn by the user in the editor.
- **Company**: maintenance, fuel, employees.
- **Lines that meet**, once the [network](#network) is there to hold them.

On request, beside the career: external mods and ECS (after 1.0), multiplayer, VR, replay, rack railways, ETCS, ray tracing, DLSS. An option that divides the resolution of the textures by two, only if the game ever needs more than 8 GB of graphics memory (5.5 GB measured on 2026-12-30).

## Network

Decided with the user on 2027-01-02: **the game will hold a network, not one line**. It only reads a large area around the player, never the other end of the country. Steps in [ROADMAP.md](ROADMAP.md#the-network).

**The image stays the same as with everything loaded.** Nothing appears, disappears nor gets simpler because of it.

| Level | What | Around the player |
|---|---|---|
| Atlas | Simplified lines, stations, yards, list of the squares | The whole network, always |
| Simulated area | Track, switches, signals, trains | About 60 km: 11 minutes at 320 km/h |
| Displayed area | Ground, track, objects, buildings, plants | 40 km, then forgotten at 45 km, as the ground |

- **A long route is cut into squares of 32 km**, `square_side` in `route.ron`. A short one stays whole. What a square holds only depends on where it is, and lists are in the order of the ids: see `squares.rs`.
- **Nothing is cut at the edge of a square.** A segment is in the one where it starts, even if it goes 27 km further. The list of the squares tells how far the content of each really goes.
- **The area changes without a pause**: the next one is made on another thread, and replaces the present one between two frames. When it does changes nothing: a train never sees nor holds anything near an edge.
- **Going far is a jump** behind the black screen, as for any other train: the area of the destination loads first.
- **The atlas is a whole track, only lighter** (`network.ron`): exact layout, nodes and platforms, without signals, limits nor gradients. So the map, the contracts, the depot and the trains that sleep use the same code as the area, with `World::network` instead of `World::track`.
- **A save only depends on the track under its trains**, and ahead of them: the rest of the network may change.
- **What is far away sleeps.** Standing trains are put aside as they are, and come back when the player does: see `area.rs`. Switches stay as they were left.
- **One projection**, that of the present line. At the other end of France, lengths are wrong by 0.5 % at most, and nothing has to be imported again.

## Rolling stock

Chosen with the user on 2027-01-01. **Each one has a reason to be bought, and a link with this line.**

| Bought | Series | Role |
|---|---|---|
| 1 | BB 63500 | Small diesel: at ease in the yards, slow on the line |
| 2 | Z 7300 | Two cars: the small and cheap passenger train, driven by notches |
| 3 | BB 7200 | The true line locomotive, with a set speed |
| 4 | Z 27500 (electric AGC) | The regional trainset. [Data sheet](vehicles/z27500.md) |
| 5 | BB 26000 | Stronger, and its electric brake never hurts the load. [Data sheet](vehicles/bb26000.md) |
| 6 | Z 56300 (Régio 2N) | Six cars, two decks: the big passenger train |
| 7 | CC 6500 | The one to collect, driven notch by notch, with two gears |
| - | Corail coaches | Passengers behind the locomotives, and the night train to Cerbère |
| - | Ten freight wagons | One for each kind of goods, all of clients |

All of them are modelled, and the seven are in the shop since 2027-01-02. Their prices, from 4,000 to 20,000 €, are first guesses: passengers pay the same whatever the train.

Left out for now: Régiolis, too close to the Z 27500. BB 27000, too close to the BB 26000. BB 67400, for a line without overhead wires. TGV, for a high-speed line.

**To be changed for them to make sense**, none of it done:

- Passengers pay by the number of seats: two cars now pay as much as six.
- Some tracks of the yards have no overhead wires. The game electrifies them all, so the BB 63500 would be of no use after the second purchase.
- The prices: the BB 26000 costs less than one military contract pays.

### What makes each one different to drive

Decided with the user on 2027-01-02. Facts and sources: [driving-differences.md](vehicles/driving-differences.md). Desks: [desks.md](vehicles/desks.md).

**One simulation, pieces of equipment to choose from.** `railer-train-parts` has one file for each piece, and the vehicle file lists those of the train. A new locomotive is a new list, not new code.

| Piece | Trains |
|---|---|
| Direct brake, for the locomotive alone | All the locomotives, Z 7300 |
| Sand, by hand or by itself when the wheels slip | All but the BB 63500 |
| Slipping: no protection, a slow one or a modern one | None on the BB 63500, CC 6500 and Z 7300, slow on the BB 7200 |
| Diesel engine | BB 63500 |
| Notches, couplings, resistors that heat up, field weakening | CC 6500, Z 7300 |
| Two gears | CC 6500 |
| Set speed | BB 7200, BB 26000, Z 27500, Z 56300 |
| Freight or passenger position of the brake, set by the game when the train is made up | All the locomotives |
| Electropneumatic brake: the whole train brakes at once | Ordered by the line locomotives, obeyed by the Corail coaches |
| Brake handle that stays where it is put | BB 63500 |
| Battery, breaker, compressor: start from cold | All but the BB 63500, which has its engine, and the Z 56300 |
| Data of the train on the wheels of the KVB | BB 7200, BB 26000, CC 6500 |
| Vigilance device, isolated unless the player wants it | All |

In easy handling, the train does by itself whatever is a sequence rather than a choice: starting up, field weakening, data of the KVB.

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

**Platforms.** They are generated along the track, and so is their furniture: lamp posts, signs with the name of the station, benches and so on follow fixed rules and avoid the models and the buildings around them. `is_furnished: false` on the platform, in the file of the track, leaves a platform bare, for an author who places everything by hand.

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
- `railer-play`: a trip without its screens: train, train modules, passengers, road traffic, cameras, keys, settings, streaming.
- `railer-audio`: sounds.
- `railer-editor`: core of the route editor.
- `railer-game`: `GameState`, and everything that can be asked of it: cab, driving, photo mode, loading, opening the editor.
- `railer-widgets`, `railer-editor-interface`, `railer-interface`: what the screens share, those of the editor, those of the game.
- `railer`: the application: window, main loop, control API. The editor is a mode of it, `railer --editor`: same rendering, and immediate test drives.

Principles:

- **No 3D physics engine.** A train is a chain of vehicles constrained to the track. Its position is a graph edge, a distance and a direction. There is no derailment.
- **A bogie can carry two car bodies**, as in articulated trainsets like the AGC.
- **A train follows a path**: a list of edges. All its axles follow the same list, so a switch cannot split it in two. In free drive it is computed at departure, from the origin, the destination and the stops. In the career, it follows the switches as they stand, and is made again at both ends of the train when one moves.
- **No ECS before 1.0.** Simple structures are enough. Two rules keep the door open: objects refer to each other by identifier, never by direct reference, and all shared state lives in `World`.
- **Fixed time step** for the simulation, with interpolation when rendering.
- **Designed for 320 km/h, tested at 400.** The path ahead is known: loading follows the time left before arrival, and the editor precomputes what is visible from the track. Details in [RENDERING.md](RENDERING.md).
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
  routes/<route>/track.ron            layout, profile, switches, speeds, signals. A long route has none, see its squares
  routes/<route>/scenery.ron          placed objects, buildings and vegetation areas the author changed
  routes/<route>/services.ron         services: trains, stations in order, frequency and busy hours
  routes/<route>/yard.ron             named tracks, those to run round, and the wagons that stand there
  routes/<route>/network.ron          of a long route: its atlas, made by the editor
  routes/<route>/squares.ron          of a long route: its squares, and how far each one goes
  routes/<route>/squares/<square>/    its track.ron and its scenery.ron, cut. The scenery.ron of the route keeps what belongs to no place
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
  routes/<route>/squares/<square>/    of a long route: its buildings.bin and its vegetation.bin, cut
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
| The line is empty without other trains nor events | Short trips. It is judged once events exist, right after this version |
| Shunting is no fun with the tracks that exist | Tried at Nîmes, Lunel and the Prés-d'Arènes, before drawing any yard |
| Damage feels unfair | Every loss is shown when it happens, with its cause. Thresholds in one table |
| Two ways to run the world, career and free drive | One switch in the signals. Trains, physics, coupling and saves are shared |
| The career piles up conditions and special cases | Five rules, and one question before adding anything: does it combine with what exists? |
| Work that the updates of the line destroy | The file of the company does not depend on the track, and its world only on the track under and ahead of its trains |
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
