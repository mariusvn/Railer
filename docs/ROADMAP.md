# Railer: roadmap to v0.1

How the work of [PLAN.md](PLAN.md) is split, what blocks what, and what can run in parallel.

![Gantt chart to v0.1](roadmap/gantt.svg)

## In short

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks | 74, plus 8 gates |
| Everything one after the other | 16h27 |
| With 3 agents in parallel | 9h08 |
| Lower limit, with unlimited agents | 8h37 |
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

These tasks have less than 5 minutes of margin: a delay on any of them delays v0.1.

<!-- generated:critical -->
| Task | What | Starts | Lasts |
|---|---|---|---|
| **F6** | Freight wagon in text-to-cad | 0h00 | 0h12 |
| **F7** | Scripted Blender pass and export | 0h12 | 0h08 |
| **G1** | GATE 1: wagon on screen, checked through the API | 0h20 | 0h11 |
| **R1A** | HDR image, pass list, texture pool | 0h32 | 0h05 |
| **T6** | Generated rails, sleepers, ballast, catenary | 0h33 | 0h07 |
| **R1B** | GPU timings and debug panel | 0h37 | 0h04 |
| **R1C** | Shader and profile hot reload | 0h38 | 0h02 |
| **R1D** | Safety net and tone mapping | 0h40 | 0h02 |
| **G2** | GATE 2: trainset on the test route, batch R1 | 0h42 | 0h48 |
| **G3** | GATE 3: measured physics matches the table | 1h30 | 0h43 |
| **GR2** | GATE R2: base image and first timings | 2h13 | 0h57 |
| **G4** | GATE 4: first drive, cab to station stop | 3h10 | 0h57 |
| **G5** | GATE 5: Frontignan - Sète laid out and driven | 4h07 | 1h12 |
| **G6** | GATE 6: Vic-Mireval - Sète at 400 km/h, batch R3 | 5h19 | 2h04 |
| **G7** | GATE 7: v0.1, polish and performance targets | 7h22 | 1h46 |
<!-- end:critical -->

What this means in practice:

- **The wagon comes first in stage 1.** The text-to-cad and Blender pipeline takes longer than the engine foundation, so start it at once.
- **Batch R1 is short but critical**: the pass list blocks everything else in rendering.
- **Gates 4 to 7 follow one another.** Between them, agents prepare the next stages, so each gate finds its work ready.

## What can run in parallel

<!-- generated:agents -->
| Agents | Duration | Saved |
|---|---|---|
| 1 | 10h52 | 34% |
| 2 | 9h14 | 44% |
| 3 | 9h08 | 44% |
| 4 | 9h07 | 45% |
| 6 | 9h06 | 45% |
| 8 | 9h06 | 45% |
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

These have no duration in the chart because the wait does not depend on us. **Start the slow ones now**: photos, sounds and permission requests.

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U1** | Name or pseudonym for the copyright line | G1, at 0h20 | The licence file keeps a placeholder |
| **U2** | TER series seen on the line, cab photos | Z1, at 0h42 | Built from public documents, with estimated values flagged |
| **U3** | Photos of the three stations | B1, at 1h44 | Façades rely on public images and are less accurate |
| **U4** | Reference photos (place, time, weather, lens) | GR2, at 2h13 | Realism can only be judged by eye |
| **U5** | Train sounds: recordings or permission | G4, at 3h10 | Temporary freely licensed or synthesised sounds |
| **U6** | First test drive and feedback | G5, at 4h07 | Handling is tuned on numbers only |
| **U7** | Test on a mid-range graphics card | G7, at 7h22 | The 60 fps target stays an estimate |
| **U8** | Answers from SNCF, Region, Alstom, Compagnons | G7, at 7h22 | Neutral livery, and no public release of the trainset before advice |
<!-- end:inputs -->

None of them blocks the work: the last column says what happens in the meantime.

## All tasks

"Can wait" is how long a task can slip without moving v0.1, as long as an agent is free to do it then.

<!-- generated:tasks -->
### Stage 1: Foundation

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **F1** | Workspace, licences, crate skeletons | Engine | nothing | 0h00 | 0h02 | 0h16 |
| **F6** | Freight wagon in text-to-cad | 3D assets | nothing | 0h00 | 0h12 | **critical** |
| **F2** | Window, wgpu setup, camera-relative drawing | Rendering | F1 | 0h02 | 0h04 | 0h16 |
| **F4** | Local control API | Engine | F1 | 0h07 | 0h04 | 0h12 |
| **F3** | glTF loading and drawing | Rendering | F1 | 0h10 | 0h03 | 0h10 |
| **F5** | Free camera and input | Engine | F1 | 0h11 | 0h01 | 0h10 |
| **F7** | Scripted Blender pass and export | 3D assets | F6 | 0h12 | 0h08 | **critical** |
| **G1** | GATE 1: wagon on screen, checked through the API | Gate | F2, F3, F4, F5, F7 | 0h20 | 0h11 | **critical** |

### Stage 2: Track and rendering foundations

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **D1** | Z 27500 data sheet and expected values | Research | nothing | 0h00 | 0h10 | 1h14 |
| **T1** | File formats, versions, validation | Simulation | F1 | 0h12 | 0h05 | 0h12 |
| **D2** | Survey of the three stations and landmarks | Research | nothing | 0h12 | 0h06 | 4h34 |
| **T2** | Track geometry: layout, profile, cant | Simulation | T1 | 0h17 | 0h07 | 0h12 |
| **T3** | Track graph, switches, paths | Simulation | T1 | 0h18 | 0h05 | 0h15 |
| **T5** | Module interface, World, crossing events | Simulation | T3 | 0h23 | 0h04 | 0h15 |
| **T4** | Articulated vehicles following a path | Simulation | T2, T3 | 0h23 | 0h04 | 0h15 |
| **T7** | Hand-written test route | Simulation | T3 | 0h26 | 0h01 | 0h15 |
| **R1A** | HDR image, pass list, texture pool | Rendering | G1 | 0h32 | 0h05 | **critical** |
| **T6** | Generated rails, sleepers, ballast, catenary | Rendering | T2, G1 | 0h33 | 0h07 | **critical** |
| **R1B** | GPU timings and debug panel | Rendering | R1A | 0h37 | 0h04 | **critical** |
| **R1C** | Shader and profile hot reload | Rendering | R1A | 0h38 | 0h02 | **critical** |
| **R1D** | Safety net and tone mapping | Rendering | R1A | 0h40 | 0h02 | **critical** |
| **G2** | GATE 2: trainset on the test route, batch R1 | Gate | T4, T5, T6, T7, R1B, R1C, R1D | 0h42 | 0h48 | **critical** |

### Stage 3: Physics

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **P1** | Vehicle equipment and vehicle files | Simulation | T5 | 0h27 | 0h04 | 0h53 |
| **P6** | Exact time control in the API | Engine | F4, T5 | 0h28 | 0h02 | 1h01 |
| **P5** | Air brake, propagation, electric brake blending | Simulation | P1, D1 | 0h31 | 0h07 | 0h53 |
| **P2** | Electric traction and adhesion | Simulation | P1, D1 | 0h40 | 0h05 | 0h45 |
| **P4** | Couplers and long-train stability | Simulation | P1, T4 | 0h41 | 0h05 | 0h45 |
| **P3** | Running, gradient and curve resistance | Simulation | P1, D1 | 0h45 | 0h02 | 0h43 |
| **G3** | GATE 3: measured physics matches the table | Gate | G2, P2, P3, P4, P5, P6 | 1h30 | 0h43 | **critical** |

### Stage 4: Driving and base image

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **Z1** | Z 27500 exterior and bogies in text-to-cad | 3D assets | G1, D1 | 0h42 | 0h28 | 1h42 |
| **Z2** | Z 27500 cab in text-to-cad | 3D assets | G1, D1 | 0h46 | 0h26 | 1h40 |
| **V1** | Clickable cab controls and displays | Engine | P1, D1 | 0h47 | 0h07 | 2h16 |
| **V4** | Audio engine and train sounds | Engine | P1 | 0h54 | 0h06 | 2h10 |
| **V5** | Path choice menu and driving display | Engine | P1, R1B | 1h00 | 0h04 | 2h06 |
| **V3** | Keyboard and gamepad actions | Engine | P1 | 1h04 | 0h02 | 2h03 |
| **Z3** | Z 27500 Blender pass and neutral livery | 3D assets | Z1, Z2 | 1h12 | 0h18 | 1h40 |
| **R2B** | Atmosphere and sky light | Rendering | G2 | 1h30 | 0h05 | 0h38 |
| **R2C** | Shadow cascades and contact shadows | Rendering | G2 | 1h30 | 0h06 | 0h37 |
| **R2A** | Deferred rendering and PBR lighting | Rendering | G2 | 1h30 | 0h08 | 0h29 |
| **R2E** | Automatic exposure and bloom | Rendering | G2 | 1h35 | 0h03 | 0h35 |
| **V2** | Cab, external and trackside cameras | Engine | G2 | 1h36 | 0h03 | 1h31 |
| **R2G** | Stable rails and wires, filtered reflections | Rendering | R2A | 1h38 | 0h04 | 0h32 |
| **R2F** | Motion vectors and temporal anti-aliasing | Rendering | R2A | 1h38 | 0h06 | 0h29 |
| **R2D** | Ambient occlusion | Rendering | R2A | 1h39 | 0h03 | 0h31 |
| **GR2** | GATE R2: base image and first timings | Gate | R2B, R2C, R2D, R2E, R2F, R2G | 2h13 | 0h57 | **critical** |
| **G4** | GATE 4: first drive, cab to station stop | Gate | G3, GR2, Z3, V1, V2, V3, V4, V5 | 3h10 | 0h57 | **critical** |

### Stage 5: Route editor

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **I1** | Data source files, projection, download cache | Data and editor | T1 | 0h20 | 0h06 | 3h23 |
| **I3** | Track, building and signal import | Data and editor | I1 | 0h27 | 0h05 | 3h21 |
| **I2** | Elevation and image import | Data and editor | I1 | 0h29 | 0h04 | 3h21 |
| **I4** | France sources: OSM, SNCF, IGN | Data and editor | I2, I3 | 1h07 | 0h04 | 2h47 |
| **E1** | Editor mode: selection, undo, safe saving | Data and editor | G2 | 1h42 | 0h07 | 2h08 |
| **E5** | Tiled terrain with levels of detail | Rendering | G2, I2 | 1h42 | 0h07 | 2h12 |
| **E6** | Terrain that follows the rails | Rendering | E5 | 1h49 | 0h06 | 2h12 |
| **E3** | Track laying with fitted curves | Data and editor | E1, I4 | 1h49 | 0h10 | 2h08 |
| **E4** | Profile editor, bridges, tunnels | Data and editor | E1, I4 | 1h55 | 0h05 | 2h07 |
| **E7** | Scenery placement | Data and editor | E1 | 1h59 | 0h04 | 2h04 |
| **E2** | Overlays for every source | Data and editor | E1, I2, I3 | 2h00 | 0h04 | 2h03 |
| **E8** | Test drive from the editor | Data and editor | E1, V5 | 2h03 | 0h02 | 2h02 |
| **G5** | GATE 5: Frontignan - Sète laid out and driven | Gate | G4, E2, E3, E4, E6, E7, E8 | 4h07 | 1h12 | **critical** |

### Stage 6: First section

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **B1** | Sète station and landmarks | 3D assets | G2, D2 | 1h44 | 0h26 | 3h08 |
| **B2** | Frontignan station | 3D assets | G2, D2 | 2h04 | 0h16 | 2h59 |
| **S1** | Route cache and path-based loading | Rendering | E5 | 2h05 | 0h08 | 2h59 |
| **B3** | Vic-Mireval shelters (building demolished) | 3D assets | G2, D2 | 2h11 | 0h06 | 3h01 |
| **S2** | Precomputed visibility and sky visibility | Rendering | S1, E6 | 2h13 | 0h07 | 2h59 |
| **S7** | Generated ordinary buildings | Data and editor | I3, GR2 | 3h10 | 0h05 | 2h03 |
| **S3** | GPU-driven drawing | Rendering | GR2 | 3h10 | 0h07 | 1h53 |
| **S5** | Local plant species in Blender | 3D assets | GR2 | 3h10 | 0h19 | 1h50 |
| **S8** | Terrain materials | Rendering | E5, GR2 | 3h15 | 0h04 | 1h59 |
| **S4** | Grass, trees, impostors, wind | Rendering | S3 | 3h17 | 0h08 | 1h53 |
| **S6** | Ballast at three distances | Rendering | GR2 | 3h19 | 0h04 | 1h56 |
| **G6** | GATE 6: Vic-Mireval - Sète at 400 km/h, batch R3 | Gate | G5, S2, S4, S5, S6, S7, S8, B1, B2, B3 | 5h19 | 2h04 | **critical** |

### Stage 7: Rendering polish and v0.1

| Task | What | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|
| **K1** | Content archives, hashes, packaging | Engine | G4 | 4h07 | 0h03 | 3h12 |
| **Q1** | Motion blur | Rendering | GR2, G5 | 5h19 | 0h03 | 1h56 |
| **Q2** | Local exposure and colour profiles | Rendering | GR2, G5 | 5h19 | 0h04 | 1h56 |
| **Q8** | Upscaler | Rendering | GR2, G5 | 5h19 | 0h07 | 1h53 |
| **Q5** | Rain, wet surfaces, windscreen, wipers | Rendering | GR2, Z2, G5 | 5h22 | 0h07 | 1h53 |
| **Q4** | Clouds | Rendering | GR2, G5 | 5h22 | 0h05 | 1h55 |
| **Q6** | Night lighting | Rendering | GR2, G5 | 5h25 | 0h05 | 1h52 |
| **Q7** | Reflections | Rendering | GR2, G5 | 5h27 | 0h05 | 1h50 |
| **Q3** | Volumetric fog | Rendering | GR2, G5 | 5h29 | 0h04 | 1h49 |
| **Q9** | Quality levels and photo mode | Rendering | Q1, Q2, Q8 | 5h30 | 0h04 | 1h48 |
| **G7** | GATE 7: v0.1, polish and performance targets | Gate | G6, Q3, Q4, Q5, Q6, Q7, Q9, K1 | 7h22 | 1h46 | **critical** |
<!-- end:tasks -->

## After v0.1

Not estimated yet: these are split into tasks once v0.1 is done, with real figures.

| Work | Needs | Can run in parallel with |
|---|---|---|
| Sète - Montpellier, then Montpellier - Nîmes, in high detail | v0.1 | Everything below |
| Nîmes - Avignon and Sète - Port-Bou, in normal detail | v0.1 | Everything below |
| Stage 8: signals | v0.1 | Lines, rolling stock |
| Stage 9: AI traffic and timetables | Stage 8 | Lines, rolling stock |
| Stage 10: activities, save and resume | Stage 8, and stage 9 for traffic | Lines, rolling stock |
| Stage 11: Régio 2N, Régiolis, then diesel, freight, steam | v0.1 | Lines, stages 8 to 10 |

The critical path after v0.1 is signals, then AI traffic, then activities.

## Updating this roadmap

Edit [roadmap/tasks.json](roadmap/tasks.json), then run:

```
python docs/roadmap/build_roadmap.py
```

It checks the dependencies, recomputes the schedule and the critical path, redraws the chart and refreshes the tables above. Do not edit the generated tables by hand.
