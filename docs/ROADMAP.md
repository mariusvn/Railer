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
| 5. Route editor | 6 of 13 | - | E1, E2, E3, E4, E7, E8, G5 | - |
| 6. First section | 4 of 13 | S6, S8, S9, B3 | S1, S2, S4, S5 | G6 |
| 7. Rendering polish and v0.1 | 0 of 11 | - | - | Q1, Q2, Q3, Q4, Q5, Q6, Q7, Q8, Q9, K1, G7 |
<!-- end:progress -->

- **Done**: compiled, tested and checked by the orchestrator, in the game when it can be seen there.
- **To check**: written, compiled and tested, but not yet looked at in the game.
- **In progress**: an agent is on it, or a part is missing.

What "done" does not cover yet:

- **Keyboard and gamepad** have not been tried by hand: trips were driven through the control API, which uses the same actions.
- **The editor** imports, lays, edits, saves and test drives through the control API (test drives only by automated tests so far). Its interface (E1 to E4, E7, E8) is written and being connected.
- **Sounds** are synthesised, and judged good enough for now by the user.
- **Frame rate** holds on the RTX 4090. Nothing has been measured on a mid-range card (U7).
- **Licence file**: the copyright line still has a placeholder name (U1).

![Gantt chart to v0.1](roadmap/gantt.svg)

## In short

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks done | 56 of 83, gates included |
| Work left, one task after the other | 7h01 |
| Work left, with 3 agents in parallel | 5h22 |
| Lower limit, with unlimited agents | 5h18 |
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
| **E1** | Editor mode: selection, undo, safe saving | 0h00 | 0h07 |
| **E3** | Track laying with fitted curves | 0h07 | 0h10 |
| **E7** | Scenery placement | 0h13 | 0h04 |
| **E8** | Test drive from the editor | 0h17 | 0h02 |
| **E2** | Overlays for every source | 0h17 | 0h04 |
| **G5** | GATE 5: Frontignan - Sète laid out and driven | 0h21 | 1h12 |
| **G6** | GATE 6: Vic-Mireval - Sète at 400 km/h, batch R3 | 1h32 | 2h04 |
| **G7** | GATE 7: v0.1, polish and performance targets | 3h36 | 1h46 |
<!-- end:critical -->

What this means in practice:

- **Gates 5 to 7 follow one another.** Between them, agents prepare the next stages, so each gate finds its work ready.
- **Polish waits for gate 5**, so that nothing is polished on an editor that still changes.

## What can run in parallel

<!-- generated:agents -->
| Agents | Duration | Saved |
|---|---|---|
| 1 | 5h34 | 21% |
| 2 | 5h27 | 22% |
| 3 | 5h22 | 24% |
| 4 | 5h18 | 24% |
| 6 | 5h18 | 24% |
| 8 | 5h18 | 24% |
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

These have no duration in the chart because the wait does not depend on us. None has been received yet. **The slow ones are photos, sounds and permission requests.**

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U1** | Name or pseudonym for the copyright line | G1, passed: still welcome | The licence file keeps a placeholder |
| **U2** | TER series seen on the line, cab photos | Z1, passed: still welcome | Built from public documents, with estimated values flagged |
| **U3** | Photos of the three stations | B1, passed: still welcome | Façades rely on public images and are less accurate |
| **U4** | Reference photos (place, time, weather, lens) | GR2, passed: still welcome | Realism can only be judged by eye |
| **U5** | Train sounds: recordings or permission | G4, passed: still welcome | Temporary freely licensed or synthesised sounds |
| **U6** | First test drive and feedback | G5, at 0h21 | Handling is tuned on numbers only |
| **U7** | Test on a mid-range graphics card | G7, at 3h36 | The 60 fps target stays an estimate |
| **U8** | Answers from SNCF, Region, Alstom, Compagnons | G7, at 3h36 | Neutral livery, and no public release of the trainset before advice |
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
| **E5** | Tiled terrain with levels of detail | done | Rendering | G2, I2 | - | - | - |
| **E6** | Terrain that follows the rails | done | Rendering | E5 | - | - | - |
| **E1** | Editor mode: selection, undo, safe saving | **in progress** | Data and editor | G2 | 0h00 | 0h07 | **critical** |
| **E3** | Track laying with fitted curves | **in progress** | Data and editor | E1, I4 | 0h07 | 0h10 | **critical** |
| **E4** | Profile editor, bridges, tunnels | **in progress** | Data and editor | E1, I4 | 0h08 | 0h05 | 0h08 |
| **E7** | Scenery placement | **in progress** | Data and editor | E1 | 0h13 | 0h04 | **critical** |
| **E2** | Overlays for every source | **in progress** | Data and editor | E1, I2, I3 | 0h17 | 0h04 | **critical** |
| **E8** | Test drive from the editor | **in progress** | Data and editor | E1, V5 | 0h17 | 0h02 | **critical** |
| **G5** | GATE 5: Frontignan - Sète laid out and driven | **in progress** | Gate | G4, E2, E3, E4, E6, E7, E8 | 0h21 | 1h12 | **critical** |

### Stage 6: First section

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **S3** | GPU-driven drawing | done | Rendering | GR2 | - | - | - |
| **S6** | Ballast at three distances | **to check** | Rendering | GR2 | - | - | - |
| **S7** | Generated ordinary buildings | done | Data and editor | I3, GR2 | - | - | - |
| **S8** | Terrain materials | **to check** | Rendering | E5, GR2 | - | - | - |
| **S9** | Water, horizon, buildings kept out of git | **to check** | Data and editor | I4, E5 | - | - | - |
| **B1** | Sète station and landmarks | done | 3D assets | G2, D2 | - | - | - |
| **B2** | Frontignan station | done | 3D assets | G2, D2 | - | - | - |
| **B3** | Vic-Mireval shelters (building demolished) | **to check** | 3D assets | G2, D2 | - | - | - |
| **S1** | Route cache and path-based loading | **in progress** | Rendering | E5 | 0h00 | 0h08 | 1h18 |
| **S5** | Local plant species in Blender | **in progress** | 3D assets | GR2 | 0h00 | 0h19 | 1h13 |
| **S4** | Grass, trees, impostors, wind | **in progress** | Rendering | S3 | 0h19 | 0h08 | 1h06 |
| **S2** | Precomputed visibility and sky visibility | **in progress** | Rendering | S1, E6 | 0h19 | 0h07 | 1h06 |
| **G6** | GATE 6: Vic-Mireval - Sète at 400 km/h, batch R3 | **to do** | Gate | G5, S2, S4, S5, S6, S7, S8, B1, B2, B3, S9 | 1h32 | 2h04 | **critical** |

### Stage 7: Rendering polish and v0.1

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **K1** | Content archives, hashes, packaging | **to do** | Engine | G4 | 0h21 | 0h03 | 3h12 |
| **Q1** | Motion blur | **to do** | Rendering | GR2, G5 | 1h32 | 0h03 | 1h56 |
| **Q2** | Local exposure and colour profiles | **to do** | Rendering | GR2, G5 | 1h32 | 0h04 | 1h56 |
| **Q8** | Upscaler | **to do** | Rendering | GR2, G5 | 1h32 | 0h07 | 1h53 |
| **Q5** | Rain, wet surfaces, windscreen, wipers | **to do** | Rendering | GR2, Z2, G5 | 1h35 | 0h07 | 1h53 |
| **Q4** | Clouds | **to do** | Rendering | GR2, G5 | 1h36 | 0h05 | 1h55 |
| **Q6** | Night lighting | **to do** | Rendering | GR2, G5 | 1h39 | 0h05 | 1h52 |
| **Q7** | Reflections | **to do** | Rendering | GR2, G5 | 1h41 | 0h05 | 1h50 |
| **Q3** | Volumetric fog | **to do** | Rendering | GR2, G5 | 1h42 | 0h04 | 1h49 |
| **Q9** | Quality levels and photo mode | **to do** | Rendering | Q1, Q2, Q8 | 1h44 | 0h04 | 1h48 |
| **G7** | GATE 7: v0.1, polish and performance targets | **to do** | Gate | G6, Q3, Q4, Q5, Q6, Q7, Q9, K1 | 3h36 | 1h46 | **critical** |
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

Edit [roadmap/tasks.json](roadmap/tasks.json), the `status` of a task included (`done`, `to check`, `in progress`, or nothing when it is still to do), then run:

```
python docs/roadmap/build_roadmap.py
```

It checks the dependencies, recomputes the schedule and the critical path, redraws the chart and refreshes the tables above. Do not edit the generated tables by hand.
