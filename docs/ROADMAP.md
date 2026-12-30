# Railer: roadmap to v0.1

How the work of [PLAN.md](PLAN.md) is split, what is done, what blocks what, and what can run in parallel.

## Where we are

<!-- generated:progress -->
| Stage | Done | To check | In progress | To do |
|---|---|---|---|---|
| 1. Foundation | 8 of 8 | - | - | - |
| 2. Track and rendering foundations | 14 of 14 | - | - | - |
| 3. Physics | 7 of 7 | - | - | - |
| 4. Driving and base image | 17 of 17 | - | - | - |
| 5. Route editor | 13 of 13 | - | - | - |
| 6. First section | 13 of 13 | - | - | - |
| 7. Rendering polish and v0.1 | 15 of 16 | - | G7 | - |
<!-- end:progress -->

- **Done**: compiled, tested and checked by the orchestrator, in the game when it can be seen there.
- **To check**: written, compiled and tested, but not yet looked at in the game.
- **In progress**: an agent is on it, or a part is missing.

What "done" does not cover yet:

- **Keyboard, mouse and gamepad**: the user has played a first time and asked for the look rework (tasks L1 to L5). Most of what came since was checked through the control API only, clicks on the new cab included.
- **The editor** lays, edits, saves and test drives, and its interface was compared with the mockups on screen. Every tool was used through the control API, not with a mouse.
- **Rain, night and reflections** were looked at in the game, but their light levels are estimates.
- **Sounds** are synthesised. Those of the train were judged good enough for now by the user. Those of the rain and the wipers have only been measured, never listened to.
- **Frame rate** holds on the RTX 4090. The Low and Medium levels are estimates: nothing has been measured on a mid-range card (U7). The game takes 5.5 GB of graphics memory at Ultra in 2560 x 1369 at Sète, on the whole line, for a target of 8 GB. Development builds are much slower when the Vulkan validation is loaded, see [PLAN.md](PLAN.md#performance).

![Gantt chart to v0.1](roadmap/gantt.svg)

## In short

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks done | 87 of 88, gates included |
| Work left, one task after the other | 1h46 |
| Work left, with 3 agents in parallel | 1h46 |
| Lower limit, with unlimited agents | 1h46 |
<!-- end:summary -->

- **Validation is the bottleneck, not writing code.** Only the orchestrator compiles and launches the game, and almost every gate needs the previous one.
- **More agents quickly stop helping.** See the comparison below.
- **The best way to go faster** is to reach each gate with clean work, so that it passes the first time.

### How to read the times

- Times are Claude working time, not calendar time. **Waiting for the user, reviews, breaks and usage limits are not included.**
- Each task has an estimated amount of text to write, thinking and corrections included, converted at 7.25 s per 1,000 tokens. Tool time (builds, Blender, runs) is added on top and is still an assumption for later stages.
- Expect a factor of two either way. The order and the dependencies are more reliable than the durations.
- **Corrected after gate 1.** Stage 1 tasks show what they really took. Agents were about 40% faster than estimated, so later agent tasks were reduced by that much. Gates keep their first estimate: gate 1 was the easiest one.

## Critical path

These remaining tasks have less than 5 minutes of margin: a delay on any of them delays v0.1.

<!-- generated:critical -->
| Task | What | Starts | Lasts |
|---|---|---|---|
| **G7** | GATE 7: v0.1, polish and performance targets | 0h00 | 1h46 |
<!-- end:critical -->

What this means in practice:

- **Gates 5 to 7 follow one another.** Between them, agents prepare the next stages, so each gate finds its work ready.
- **Polish waits for gate 5**, so that nothing is polished on an editor that still changes.

## What can run in parallel

<!-- generated:agents -->
| Agents | Duration | Saved |
|---|---|---|
| 1 | 1h46 | 0% |
| 2 | 1h46 | 0% |
| 3 | 1h46 | 0% |
| 4 | 1h46 | 0% |
| 6 | 1h46 | 0% |
| 8 | 1h46 | 0% |
<!-- end:agents -->

Three agents are planned: beyond that, the gain is negligible and the risk of conflicts grows.

Each stream owns its files. Two agents never edit the same stream's files at the same time, unless the orchestrator has split them explicitly.

| Stream | Owns | Can move alone because |
|---|---|---|
| Simulation | `railer-sim` | It needs no window or GPU |
| Rendering | the renderer module and shaders | It only reads the state of the world |
| Engine | application, control API, cameras, input, audio, interface | It goes through shared actions |
| Data and editor | `railer-import`, editor mode | Import only needs the file formats |
| 3D assets | `assets/`, `content-packs/` | Only node names link models to the code |
| Research | data sheets in `docs/` | It has no code |

### Rules that keep it safe

1. **Fix the contract first.** File formats (T1), the module interface (T5), the pass list (R1A) and the node names of the Z 27500 (D1) are settled before the tasks that rely on them start.
2. **Agents write, the orchestrator compiles.** Agents may run text-to-cad and Blender for their own models, but never build, test or launch the game.
3. **Work meant for a later gate stays apart**, in its own git worktree. Otherwise half-written code breaks the build of the current gate.
4. **Never pile up unverified code.** Polish tasks (Q1 to Q9) wait for gate 5, even though they could start earlier.
5. **One big check per gate**: build, tests, lints, game driven through the API, reference views and timings, all in one pass.

## What we need from the user

These have no duration in the chart because the wait does not depend on us. The first drive (U6) and some photos of Montpellier Saint-Roch have been received. **The slow ones are photos, sounds and permission requests.**

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U2** | TER series seen on the line, cab photos | Z1, passed: still welcome | Built from public documents, with estimated values flagged |
| **U3** | Photos of the three stations | B1, passed: still welcome | Façades rely on public images and are less accurate |
| **U4** | Reference photos (place, time, weather, lens) | GR2, passed: still welcome | Realism can only be judged by eye |
| **U5** | Train sounds: recordings or permission | G4, passed: still welcome | Temporary freely licensed or synthesised sounds |
| **U6** | First test drive and feedback | G5, passed: still welcome | Handling is tuned on numbers only |
| **U7** | Test on a mid-range graphics card | G7, at 0h00 | The 60 fps target stays an estimate |
| **U8** | Answers from SNCF, Region, Alstom, Compagnons | G7, at 0h00 | Neutral livery, and no public release of the trainset before advice |
<!-- end:inputs -->

None of them blocks the work: the last column says what happens in the meantime.

## All tasks

"Can wait" is how long a task can slip without moving v0.1, as long as an agent is free to do it then.

<!-- generated:tasks -->
### Stage 1: Foundation

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **F1** | Workspace, licences, crate skeletons | done | Engine | nothing | - | - | - |
| **F2** | Window, wgpu setup, camera-relative drawing | done | Rendering | F1 | - | - | - |
| **F3** | glTF loading and drawing | done | Rendering | F1 | - | - | - |
| **F4** | Local control API | done | Engine | F1 | - | - | - |
| **F5** | Free camera and input | done | Engine | F1 | - | - | - |
| **F6** | Freight wagon in text-to-cad | done | 3D assets | nothing | - | - | - |
| **F7** | Scripted Blender pass and export | done | 3D assets | F6 | - | - | - |
| **G1** | GATE 1: wagon on screen, checked through the API | done | Gate | F2, F3, F4, F5, F7 | - | - | - |

### Stage 2: Track and rendering foundations

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **D1** | Z 27500 data sheet and expected values | done | Research | nothing | - | - | - |
| **D2** | Survey of the three stations and landmarks | done | Research | nothing | - | - | - |
| **T1** | File formats, versions, validation | done | Simulation | F1 | - | - | - |
| **T2** | Track geometry: layout, profile, cant | done | Simulation | T1 | - | - | - |
| **T3** | Track graph, switches, paths | done | Simulation | T1 | - | - | - |
| **T4** | Articulated vehicles following a path | done | Simulation | T2, T3 | - | - | - |
| **T5** | Module interface, World, crossing events | done | Simulation | T3 | - | - | - |
| **T6** | Generated rails, sleepers, ballast, catenary | done | Rendering | T2, G1 | - | - | - |
| **T7** | Hand-written test route | done | Simulation | T3 | - | - | - |
| **R1A** | HDR image, pass list, texture pool | done | Rendering | G1 | - | - | - |
| **R1B** | GPU timings and debug panel | done | Rendering | R1A | - | - | - |
| **R1C** | Shader and profile hot reload | done | Rendering | R1A | - | - | - |
| **R1D** | Safety net and tone mapping | done | Rendering | R1A | - | - | - |
| **G2** | GATE 2: trainset on the test route, batch R1 | done | Gate | T4, T5, T6, T7, R1B, R1C, R1D | - | - | - |

### Stage 3: Physics

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **P1** | Vehicle equipment and vehicle files | done | Simulation | T5 | - | - | - |
| **P2** | Electric traction and adhesion | done | Simulation | P1, D1 | - | - | - |
| **P3** | Running, gradient and curve resistance | done | Simulation | P1, D1 | - | - | - |
| **P4** | Couplers and long-train stability | done | Simulation | P1, T4 | - | - | - |
| **P5** | Air brake, propagation, electric brake blending | done | Simulation | P1, D1 | - | - | - |
| **P6** | Exact time control in the API | done | Engine | F4, T5 | - | - | - |
| **G3** | GATE 3: measured physics matches the table | done | Gate | G2, P2, P3, P4, P5, P6 | - | - | - |

### Stage 4: Driving and base image

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **R2A** | Deferred rendering and PBR lighting | done | Rendering | G2 | - | - | - |
| **R2B** | Atmosphere and sky light | done | Rendering | G2 | - | - | - |
| **R2C** | Shadow cascades and contact shadows | done | Rendering | G2 | - | - | - |
| **R2D** | Ambient occlusion | done | Rendering | R2A | - | - | - |
| **R2E** | Automatic exposure and bloom | done | Rendering | G2 | - | - | - |
| **R2F** | Motion vectors and temporal anti-aliasing | done | Rendering | R2A | - | - | - |
| **R2G** | Stable rails and wires, filtered reflections | done | Rendering | R2A | - | - | - |
| **GR2** | GATE R2: base image and first timings | done | Gate | R2B, R2C, R2D, R2E, R2F, R2G | - | - | - |
| **Z1** | Z 27500 exterior and bogies in text-to-cad | done | 3D assets | G1, D1 | - | - | - |
| **Z2** | Z 27500 cab in text-to-cad | done | 3D assets | G1, D1 | - | - | - |
| **Z3** | Z 27500 Blender pass and neutral livery | done | 3D assets | Z1, Z2 | - | - | - |
| **V1** | Clickable cab controls and displays | done | Engine | P1, D1 | - | - | - |
| **V2** | Cab, external and trackside cameras | done | Engine | G2 | - | - | - |
| **V3** | Keyboard and gamepad actions | done | Engine | P1 | - | - | - |
| **V4** | Audio engine and train sounds | done | Engine | P1 | - | - | - |
| **V5** | Path choice menu and driving display | done | Engine | P1, R1B | - | - | - |
| **G4** | GATE 4: first drive, cab to station stop | done | Gate | G3, GR2, Z3, V1, V2, V3, V4, V5 | - | - | - |

### Stage 5: Route editor

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **I1** | Data source files, projection, download cache | done | Data and editor | T1 | - | - | - |
| **I2** | Elevation and image import | done | Data and editor | I1 | - | - | - |
| **I3** | Track, building and signal import | done | Data and editor | I1 | - | - | - |
| **I4** | France sources: OSM, SNCF, IGN | done | Data and editor | I2, I3 | - | - | - |
| **E1** | Editor mode: selection, undo, safe saving | done | Data and editor | G2 | - | - | - |
| **E2** | Overlays for every source | done | Data and editor | E1, I2, I3 | - | - | - |
| **E3** | Track laying with fitted curves | done | Data and editor | E1, I4 | - | - | - |
| **E4** | Profile editor, bridges, tunnels | done | Data and editor | E1, I4 | - | - | - |
| **E5** | Tiled terrain with levels of detail | done | Rendering | G2, I2 | - | - | - |
| **E6** | Terrain that follows the rails | done | Rendering | E5 | - | - | - |
| **E7** | Scenery placement | done | Data and editor | E1 | - | - | - |
| **E8** | Test drive from the editor | done | Data and editor | E1, V5 | - | - | - |
| **G5** | GATE 5: Frontignan - Sète laid out and driven | done | Gate | G4, E2, E3, E4, E6, E7, E8 | - | - | - |

### Stage 6: First section

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **S1** | Route cache and path-based loading | done | Rendering | E5 | - | - | - |
| **S2** | Precomputed visibility and sky visibility | done | Rendering | S1, E6 | - | - | - |
| **S3** | GPU-driven drawing | done | Rendering | GR2 | - | - | - |
| **S4** | Grass, trees, impostors, wind | done | Rendering | S3 | - | - | - |
| **S5** | Local plant species in Blender | done | 3D assets | GR2 | - | - | - |
| **S6** | Ballast at three distances | done | Rendering | GR2 | - | - | - |
| **S7** | Generated ordinary buildings | done | Data and editor | I3, GR2 | - | - | - |
| **S8** | Terrain materials | done | Rendering | E5, GR2 | - | - | - |
| **S9** | Water, horizon, buildings kept out of git | done | Data and editor | I4, E5 | - | - | - |
| **B1** | Sète station and landmarks | done | 3D assets | G2, D2 | - | - | - |
| **B2** | Frontignan station | done | 3D assets | G2, D2 | - | - | - |
| **B3** | Vic-Mireval shelters (building demolished) | done | 3D assets | G2, D2 | - | - | - |
| **G6** | GATE 6: Vic-Mireval - Sète at 400 km/h, batch R3 | done | Gate | G5, S2, S4, S5, S6, S7, S8, B1, B2, B3, S9 | - | - | - |

### Stage 7: Rendering polish and v0.1

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **Q1** | Motion blur | done | Rendering | GR2, G5 | - | - | - |
| **Q2** | Local exposure and colour profiles | done | Rendering | GR2, G5 | - | - | - |
| **Q3** | Volumetric fog | done | Rendering | GR2, G5 | - | - | - |
| **Q4** | Clouds | done | Rendering | GR2, G5 | - | - | - |
| **Q5** | Rain, wet surfaces, windscreen, wipers | done | Rendering | GR2, Z2, G5 | - | - | - |
| **Q6** | Night lighting | done | Rendering | GR2, G5 | - | - | - |
| **Q7** | Reflections | done | Rendering | GR2, G5 | - | - | - |
| **Q8** | Upscaler | done | Rendering | GR2, G5 | - | - | - |
| **Q9** | Quality levels and photo mode | done | Rendering | Q1, Q2, Q8 | - | - | - |
| **K1** | Content archives, hashes, packaging | done | Engine | G4 | - | - | - |
| **L1** | Surfaces of 37 materials and painted textures on models | done | Rendering | Q7 | - | - | - |
| **L2** | Shade under trees and roofs, light of the cab windows, night balance | done | Rendering | Q7 | - | - | - |
| **L3** | Roads, car parks and paved ground from real data | done | Data and editor | Q7 | - | - | - |
| **L4** | Detailed Z 27500: cab, outside and saloon | done | 3D assets | L1 | - | - | - |
| **L5** | Detailed stations, with corrected normals | done | 3D assets | L1 | - | - | - |
| **G7** | GATE 7: v0.1, polish and performance targets | **in progress** | Gate | G6, Q3, Q4, Q5, Q6, Q7, Q9, K1, L2, L3, L4, L5 | 0h00 | 1h46 | **critical** |
<!-- end:tasks -->

## After stage 7

Part of this was done before v0.1, which is still to be released. The large pieces have a plan and a chart of their own.

| Work | Needs | Can run in parallel with |
|---|---|---|
| Sète - Montpellier - Baillargues, in high detail: new route `baillargues_sete` ([survey](survey/baillargues-vic-mireval.md)). Done: 7 stations, signals tried with 316 simulated trips, 52 bridges, 4 level crossings, light under slabs and in tunnels. Left: a few buildings and pylons beside the line, false warnings of the editor on objects over the track | - | Everything below |
| Avignon - Nîmes - Montpellier - Sète - Narbonne, 196 km: new route `avignon_narbonne`, which keeps the tracks of `baillargues_sete` as they are ([Baillargues - Nîmes](survey/baillargues-nimes.md), [Nîmes - Avignon](survey/nimes-avignon.md), [Sète - Narbonne](survey/sete-narbonne.md)). Done: tracks, platforms, signals, landscape, finished models. Also done: 86 ordinary bridges between Nîmes and Avignon. Left: those of the other parts, yards, churches and other P2 to P5 objects of the surveys | the line above | Everything below |
| Narbonne - Port-Bou, 108 km, in normal detail: added to the route `avignon_narbonne`, now 304 km and shown as Avignon - Port-Bou. Done: tracks, 30 platforms in 12 stations, signals, landscape, real trees and ground cover. Left: every model (station buildings, bridges, tunnel mouths), the 21 level crossings, yards | the line above | Everything below |
| Stage 8: signals. Done, on the whole line, see [SIGNALS.md](SIGNALS.md) | - | - |
| Persistent world, cab change, next trip. Done, see [PERSISTENT_WORLD.md](PERSISTENT_WORLD.md) | Stage 8 | - |
| Stage 9: AI traffic and timetables, with a live map. Done on `avignon_narbonne` and `vic_mireval_sete`, see [TRAFFIC.md](TRAFFIC.md). Left: a drive by the user to judge the sounds and the busy stations, and fewer departures given up at busy hours | Stage 8, persistent world | - |
| Generated structures: bridges, level crossings, walls, tunnels and their mouths, with their tool in the editor. Done, see [PLAN.md](PLAN.md#hard-surface-models). Left: place them on the real line | - | Lines, rolling stock |
| Stage 10: coupling, save and resume, missions. Done, see [MISSIONS.md](MISSIONS.md). Left: a drive by the user, and yards with wagons on the real lines | Stages 8 and 9 | Lines, rolling stock |
| Terrain layers in the editor: areas and 3D paths that change heights, ground materials and what stands there. Done, and used on the Avignon - Narbonne route, see [TERRAIN_LAYERS.md](TERRAIN_LAYERS.md) | - | Lines, rolling stock |
| Smaller terrain, on disk and in video memory. Done, see [TERRAIN_MEMORY_PLAN.md](TERRAIN_MEMORY_PLAN.md) | - | Lines, rolling stock |
| Turntables: turned by the player, and joined to the tracks around them. The two of the Nîmes-Courbessac depot (`avignon_narbonne`) come first: their places are left empty, with the tracks around them not laid | Depot of Nîmes, stage 10 | Lines, rolling stock |
| Stage 11: Régio 2N, Régiolis, then diesel, freight, steam | - | Lines, stage 10 |

The critical path is now v0.1 on one side, rolling stock and yards on the other.

## Updating this roadmap

Edit [roadmap/tasks.json](roadmap/tasks.json), the `status` of a task included (`done`, `to check`, `in progress`, or nothing when it is still to do), then run:

```
python docs/roadmap/build_roadmap.py
```

It checks the dependencies, recomputes the schedule and the critical path, redraws the chart and refreshes the tables above. Do not edit the generated tables by hand.
