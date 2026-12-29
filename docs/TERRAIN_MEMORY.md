# Railer: smaller terrain, on disk and in video memory

An idea discussed with the user in December 2026, **done on 2026-12-29**: see [TERRAIN_MEMORY_PLAN.md](TERRAIN_MEMORY_PLAN.md) for what was built and measured. This keeps the reasons. Its sizes are the estimates made before.

## The problem

- **Disk**: the terrain of the three routes takes 5.6 GB. The aerial photos are PNG files (3.9 GB), and the heights are not compressed (1.7 GB).
- **Video memory**: only the detailed tiles follow the train. A simplified version of **every tile of the route** stays loaded, however far it is. For Avignon - Narbonne (196 km, 6,723 tiles), that is about 1.4 GB: 910 MB of uncompressed photos, 460 MB of heights and slopes. It grows with the length of the route.

## The idea

| | Change | Affects | Before | After |
|---|---|---|---|---|
| 1 | Keep the simplified tiles only within a radius of the train | Video memory | 1.4 GB | about 560 MB at 40 km |
| 2 | Encode the photos in BC1 when a tile is loaded | Video memory | 560 MB | about 230 MB |
| 3 | Store the photos as JPEG, quality 85 | Disk | 3.9 GB | about 0.6 GB |
| 4 | Compress the heights without loss | Disk | 1.7 GB | about 0.3 GB |

They are independent. The radius comes first: it gains the most video memory, costs no quality, and stops the growth with the length of the route. 3 and 4 both change the files, so it is better to convert the routes only once.

The disk figures come from 60 tiles of Avignon - Narbonne picked at random, scaled to the three routes.

### Radius

The user wants it large, because of the mountains, but without the whole line. 40 km is a starting point: the imported terrain is 34 km wide on average, so the mountains on both sides stay, and only what is far ahead or behind goes. Forget the tiles a little farther than where they load, about 45 km, so that they do not load and unload in a loop.

### Photos: why JPEG, then BC1

- A graphics card cannot sample JPEG or WebP: they are small on disk only. It reads BC formats directly, in blocks of 4 x 4 texels.
- BC1 takes 8 times less than the current RGBA8, BC7 4 times less. BC1 can show steps in gradients and mix colours inside a block, but the photo only replaces the ground materials between 120 and 500 m from the camera. Closer, it mostly tints them. **BC1 has not been tried on our tiles.** If it looks bad, use BC7 with a fast encoder.
- Alpha only says where there is a photo. Every pixel of the 10,059 current photos is opaque, so the 1-bit alpha of BC1 is enough. JPEG has none: keep PNG for a tile that is only partly covered.
- WebP is smaller (about 0.4 GB), but encoding it with loss probably needs a C library.
- Basis Universal would replace both JPEG and BC1, with a faster conversion. It needs a C++ library, so only consider it if encoding BC1 while driving is too slow.

### Heights

Store the difference with the value predicted from the neighbours already read (west + north - north-west), split the low and high bytes, then deflate. On the sample, this was 6 times smaller without any loss. Rounding the heights more gains little and could make steps near the track.

## Watch out for

- **Objects and ground height**: the simplified tiles are also in `Terrain`, on the processor, which gives the height of the ground. Check who needs it far away before forgetting them. Keeping the heights in RAM and dropping only the graphics part may be enough.
- **Budget of the detailed tiles**: tiles already passed are kept until `detail_memory_budget` is full. Lower it too, or the memory gained there is filled again.
- **Hitches**: decode JPEG and encode BC1 on the loading threads, never on the thread of the frames.
- **Grass**: `GroundPhoto` reads the colours of the photo on the processor, before any BC1. Check that JPEG does not change where grass grows, or its tint.
- **Loss that adds up**: the import must write each JPEG once, from the source image, never from another JPEG.
- **Existing routes**: convert the PNG files, and only delete them once the result is checked, with the agreement of the user.
- **What to look at**: the horizon in clear weather from a high point, then plain fields, roofs, and the edges between tiles.

## Where it is

| What | Where |
|---|---|
| Loading and forgetting tiles | `crates/railer-play/src/streaming/mod.rs` and `plan.rs` |
| Simplified version of a tile | `crates/railer-scenery/src/terrain/distant.rs` |
| Files of the tiles | `crates/railer-scenery/src/terrain/files.rs` |
| Sending tiles to the graphics card | `TileUploader` in `crates/railer-renderer/src/renderer/terrain_drawer.rs`, `create_texture` in `upload_budget.rs` |
| How the photo is drawn | `crates/railer-renderer/src/renderer/shaders/terrain.wgsl` |
| BC textures already used, for the materials | `crates/railer-renderer/src/renderer/ground_materials.rs` |
