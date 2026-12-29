# Railer: plan for a smaller terrain

How [TERRAIN_MEMORY.md](TERRAIN_MEMORY.md) was done. **Finished on 2026-12-29**, except the old files, which wait for the agreement of the user in `content-packs/replaced/`.

## Result

Measured at Ultra on an RTX 4090, Avignon - Narbonne, at Vic-Mireval, before and after:

| | Before | After |
|---|---|---|
| Graphics memory of the game | 6,647 MB | 4,696 MB |
| Distant tiles loaded | 6,723 | 2,652 |
| All the surroundings loaded after | 60 s | 32 s |
| Loading of the trip | 8.3 s | 7.9 s |
| Late tiles at 400 km/h | 0 over 20 km | 0 over 5 km |
| Terrain of the three routes, disk | 5.93 GB | 1.06 GB |

What differs from the plan below:

- **BC1 alone changed the ground near the camera.** The shader chooses the materials from ratios between the colours of the photo at 4 m per texel, and BC1 moves them towards grey: gravel appeared along the roads. The detailed tiles therefore also keep the levels from 256 texels down without compression (`tint_texture`), 0.35 MB each.
- **Encoder**: `texpresso`, range fit. 0.12 s for a photo of 2048 x 2048, on a loading thread. Its finer fit takes 4.7 s for a colour error of 2.8 instead of 3.7 out of 255.
- **`detail_memory_budget`** went down by the ratio measured on detailed tiles, 0.59: 320, 640, 960 and 1,792 MB. Only Ultra was run.
- `avignon_narbonne` is now under the 2 GiB limit of an archive.

## Targets

| | Now | Target | Checked with |
|---|---|---|---|
| Distant tiles of Avignon - Narbonne, video memory | 1,437 MB | 270 MB at most | `graphics_memory_megabytes` in `GET /state`, same place before and after |
| One photo of 2048 x 2048, video memory | 22.4 MB | 2.8 MB | computed |
| Terrain of the three routes, disk | 5.9 GB | about 1 GB | size of the folders |
| Heights | - | identical, to the bit | the converter |
| Frame times and late tiles | those of gate A0 | no worse | `/fast_run` |

Computed on 2026-12-29 from the headers of the 10,059 tiles, in millions of bytes. "At most" is the worst place of the route:

| Avignon - Narbonne | Tiles | RGBA8 | BC1 |
|---|---|---|---|
| Whole route | 6,723 | 1,437 MB | 602 MB |
| 45 km | 3,046 | 707 MB | 296 MB |
| 40 km | 2,678 | 631 MB | 264 MB |
| 30 km | 1,881 | 461 MB | 193 MB |
| 20 km | 1,136 | 308 MB | 129 MB |

This changes three things in the first idea:

- **The radius only helps the long route.** At 40 km, the two short routes keep every tile. There, only BC1 gains something.
- **BC1 gains the most near the train.** The photos of the detailed tiles are 22.4 MB each, and the idea only counted the distant ones. So `detail_memory_budget` must go down in the same step, or the gain is filled with more tiles.
- **A distant tile can be forgotten whole, heights included.** `place_objects` gives a height of 0 to an object without ground, but this already happens before the first load, and each arriving tile puts the objects back. Beyond 45 km nobody sees it, and the other readers of `Terrain` look near the camera.

## Gantt chart

![Gantt chart of the smaller terrain](roadmap/terrain_gantt.svg)

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks done | 8 of 9, gates included |
| Work left, one task after the other | 0h06 |
| Work left, with 2 agents in parallel | 0h06 |
| Lower limit, with unlimited agents | 0h06 |
<!-- end:summary -->

Times are Claude working time, builds and runs included, with the assumptions of [ROADMAP.md](ROADMAP.md#how-to-read-the-times). Expect a factor of two. The gates need the orchestrator, who is also the one of G7: one of the two waits.

### Critical path

<!-- generated:critical -->
| Task | What | Starts | Lasts |
|---|---|---|---|
| **GC** | GATE C: archives, documents, old files removed | 0h00 | 0h06 |
<!-- end:critical -->

### Needed from the user

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U1** | Look approved: horizon, BC1 or BC7 | GB, passed: still welcome | The routes are not converted, and stage A stays on its branch |
| **U2** | Agreement to delete the old files | GC, at 0h00 | They stay in `content-packs/replaced/`, 5.9 GB, and nothing else waits |
<!-- end:inputs -->

## Tasks

<!-- generated:tasks -->
### Stage A: Video memory

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **GA0** | GATE A0: figures and views before the change | done | Gate | nothing | - | - | - |
| **A1** | Distant tiles only within 40 km | done | Streaming | nothing | - | - | - |
| **A2** | Photos encoded in BC1 while loading | done | Rendering | nothing | - | - | - |
| **GA** | GATE A: memory, horizon, hitches, budgets | done | Gate | GA0, A1, A2 | - | - | - |

### Stage B: Disk

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **B1** | Photos read and written as JPEG | done | Terrain files | nothing | - | - | - |
| **B2** | Heights compressed, version 2 of the format | done | Terrain files | B1 | - | - | - |
| **B3** | Converter that checks what it writes | done | Terrain files | B2 | - | - | - |
| **GB** | GATE B: three routes converted and compared | done | Gate | GA, B3 | - | - | - |
| **GC** | GATE C: archives, documents, old files removed | **in progress** | Gate | GB | 0h00 | 0h06 | **critical** |
<!-- end:tasks -->

Two agents write, each with its own files. They never compile, test or launch anything. Stage B is written in its own worktree while gate A runs.

| Agent | Tasks | Owns |
|---|---|---|
| 1 | A1, then B1, B2, B3 | `railer-play/src/streaming/mod.rs` and `plan.rs`, then `railer-scenery/src/terrain/files.rs` and the converter |
| 2 | A2 | `railer-scenery/src/terrain/textures.rs`, `distant.rs`, `loader.rs`, `railer-play/src/streaming/tile.rs`, `railer-renderer/src/renderer/upload_budget.rs`, `terrain_drawer.rs` |

### GA0. Before the change

- Avignon - Narbonne, one fixed place in the middle of the line: `graphics_memory_megabytes`, the figures of `streaming`, a `/fast_run`.
- Reference images: the horizon from a high point in clear weather, plain fields, roofs, an edge between tiles, grass beside the track.

### A1. Radius

- Load the distant version within 40 km of the camera, forget it beyond 45 km. Two constants in `plan.rs`, no setting.
- Forgetting removes the ground, the tall plants and the distant buildings from the graphics card, and the tile from `Terrain` and `StreamedTile`. It is then in the same state as before its first load, so `needs_distant` and `missing_count` do not change.
- Beyond 45 km, forget the details first, if the budget had kept them.
- A jump of the camera, or another station, must not show a hole: `load_around` already waits for 4 km.
- One test on the choice of tiles: nothing is loaded and forgotten in turn between 40 and 45 km.

### A2. BC1

- First compare the Rust encoders: licence allowed by the project, no C or C++ library, speed on 2048 x 2048. BC7 only if BC1 looks bad.
- Encode on the loading threads, all levels, after `GroundPhoto` has read the colours. The editor sends its tiles from the thread of the frames (`upload_tile`), so the encoding cannot be in `TileUploader::upload`.
- `create_texture` must count in blocks of 4 x 4, also for the levels of 2 and 1 texels, and cut its bands between two rows of blocks.
- Keep RGBA8 for a card without `TEXTURE_COMPRESSION_BC`, which the renderer already treats as optional.
- `image_bytes` must count the encoded size: the budgets of the game and of the editor rely on it.

### GA. Video memory

- One pass: build, tests, lints, then the measures and images of gate A0 again.
- Choose the four values of `detail_memory_budget` from the measures.
- Time to encode one 2048 photo, and no late tile at 400 km/h.
- Show the images to the user, before and after.

### B1. JPEG

- `write_image`: JPEG of quality 85 when every pixel is opaque, PNG otherwise. Then remove the file of the other kind, so that a tile never has two photos.
- `read_image`: JPEG first, then PNG. Both stay readable.
- `image` is already in the workspace with its JPEG support: no new dependency.

### B2. Heights

- Version 2: difference with the predicted value, low and high bytes apart, deflate. `flate2` is already built through other crates.
- The header stays as it is and is not compressed: `list` only reads that. The water is compressed apart from the heights, because `read_water` skips them, for the four neighbours of each tile.
- Version 1 stays readable, for the converter and for routes not converted yet.
- One test: random heights, water included, come back identical.

### B3. Converter

- Writes a new folder beside `terrain`, and never touches the old one.
- Reads each file back: heights and water identical, photo of the same size. Stops at the first difference.
- Uses all the cores, and can start again where it stopped.
- The JPEG files come from the PNG files, which have no loss.

### GB. Conversion

- Close the game and the editor. Convert `vic_mireval_sete`, check it in the game, then the two others. They need about 1 GB more, and the disk has 133 GB free.
- Move the old folders to `content-packs/replaced/`, as `content_packs.py` does.
- Compare the grass and its tint with gate A0: it reads the colours of the photo, and JPEG changes them a little.
- Loading time of a trip, before and after.

### GC. End

- `python tools/content_packs.py pack`: every route gets a new hash. **The game before this change cannot read the new tiles**, so the next version and its archives go out together.
- Update [TERRAIN_MEMORY.md](TERRAIN_MEMORY.md), the description of the format in `files.rs` and [ROADMAP.md](ROADMAP.md).
- Delete the old folders, only once the user agrees.

## Risks

| Risk | Sign | Answer |
|---|---|---|
| BC1 shows steps or wrong colours | Plain fields and sky-lit slopes in gate A | BC7, still 4 times smaller than now |
| Encoding is too slow while driving | Late tiles at 400 km/h | Encode the largest level faster, then consider Basis Universal |
| Mountains appear or disappear | Horizon from a high point | A larger radius: 45 km costs about 30 MB more in BC1 |
| Grass changes with JPEG | Images beside the track | Higher quality, for the tiles near the track only |

## Left out

WebP, Basis Universal, a setting for the radius, and rounding the heights more: the idea already explains why.

## Updating this plan

Edit [roadmap/terrain_tasks.json](roadmap/terrain_tasks.json), then run `python docs/roadmap/build_roadmap.py terrain_tasks.json`.
