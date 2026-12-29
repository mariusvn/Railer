# Terrain layers

Non-destructive changes of the imported ground, drawn as areas and splines, in the spirit of MicroVerse. A layer changes the heights, the ground materials, or both. It can be hidden, reordered, moved or deleted, and the imported ground comes back as it was.

It shapes the **landscape**: hills, hollows, dykes, ditches, paths, clearings, yards. It does not lay tracks. The track has the last word on the ground under its ballast, and beside it too unless a height effect goes over its earthworks.

Status: **written and checked on 2026-12-29**, and used on the Avignon - Narbonne route. Interface: [approved mockup](ui-mockups/editor-terrain.html).

## Feasibility

**It can be done, without reworking the terrain.** The displayed ground is already computed from the natural tiles each time, in the background, and never written back. `natural_heights` in `terrain/natural.rs` was left as the place where layers go. The editor and the game both load tiles through `TerrainSource::load`, so one implementation serves both.

| Part | Already there | To write | Difficulty |
|---|---|---|---|
| Heights | Natural tiles kept intact, tiles computed again in threads | Shapes, falloff, blend modes | Low |
| Undo, saving, API | Commands, undo steps, safe saving of `scenery.ron` | A few commands and one list in the file | Low |
| Splatmap | 11 usable ground materials, but **no splatmap**: the shader chooses from the photo, slope and altitude | An override, only on the tiles that have paint: see "Paint is an override" | Medium |
| Far view | The aerial photo replaces the materials from 120 to 500 m | Nothing: paint is only seen close by, with the materials | None |
| Clearing | Grass and plants already avoid tracks and buildings | Read the layers for each category, and the paint for grass | Medium |
| Interface | "Terrain" mode with only the Select tool | Layer list, drawing tools, handles | The largest part |

### What needs care

1. **The photo.** It stays as it is in the distance, on painted ground too (decided by the user). Paint only acts where our materials are drawn, and fades into the photo from 120 to 500 m like them. So a painted area is not seen from far away. The tint that the photo gives to the materials is kept, so that this change stays smooth.
2. **Seams between tiles.** A layer must only depend on the position in the world and on the ground at that point. Effects that look around them (smoothing, erosion, limits by slope on heights) need the neighbouring tiles, so they come later.
3. **Resolution.** Tiles far from the track have fewer samples than one per metre. A touched tile gets more only when the edge of a layer is too narrow for its samples, up to about 1 m. Nothing sharper than that is possible. Neighbours must know the new resolution, or cracks appear.
4. **Two sources of height in the editor.** The profile, the problems and the placement of objects read the imported grids (`Layers::ground_height`), or the terrain saved with the route around the camera (`SavedGround`) outside the last import, not the displayed tiles. All must go through the terrain layers, or objects would float.
5. **Speed while dragging.** A change computes whole tiles of 1 km² again, on the CPU. The shape follows the pointer at once and the ground catches up: see "Measured". A change of the scenery also validates every building again, which must be avoided for layers.
6. **Water.** Raising the ground above the water dries it. Digging only shows water where the import already has some: no new lake in the first version.
7. **Beside the track.** The earthworks of the track are applied after the layers. A ditch dug inside their slopes is filled again, unless its height effect has `over_track`.

### Licence

MicroVerse is a commercial product. Only its documentation was read, not its code or shaders. We take the idea and the behaviour, with our own structure, names and code, and none of its assets.

## What we take from MicroVerse

| MicroVerse | Here |
|---|---|
| Ordered stamps, lower ones over higher ones | Ordered layers, the top of the list wins, as in an image editor |
| Falloff: range, spline area, texture, painted mask | Rectangle, ellipse, drawn polygon, path. Falloff in metres, linear or smooth |
| Height: Max, Min, Add, Subtract, Multiply, Override, Blend | Set, raise or lower, only fill, only dig, with a strength. No Multiply: it means nothing on real altitudes |
| Spline path: width per point, smoothness, texture, embankment texture, clearing of trees | A path with several effects, each with its own width and fade |
| Texture stamps with filters by height and slope, noise | A material with a strength and noise on its edge. Filters later |
| Occlusion and clear stamps | A clear effect, by category. No general occlusion |
| Rebuild of everything on the GPU | Only the touched tiles, on the CPU, because plants, collisions of the camera and objects read the heights there |

**Left out:** mesh stamps, holes (tunnels already have theirs), ambiance, roads with junctions (they are imported), distance fields.

**Not known:** its spline module is documented online behind a sign-in page, so the exact profile of its embankments and what happens where splines cross were not found. Our rules below are our own.

## Design

### Data

A list in `scenery.ron`, `terrain_layers`, empty when missing, so that existing routes load as before. Undo, saving, backups and packaging then work without a new file. Layers use the same ids as other scenery, so selection and deletion work too.

A layer is **one shape with a list of effects**:

- **name**, **visible**, and the **group** it is in, if any;
- **shape**: `Rectangle` (centre, size, heading), `Ellipse` (the same), `Polygon` (points, straight or curved sides), `Path` (a 3D spline, see below);
- **effects**, as many as wanted, several of the same kind included.

**A path is a 3D spline.** Each point has a position, a height, and a share of the widths, 100 % by default. The curve is smooth seen from above and in height too, and never rises above or dips below the points on each side of it, so a ramp has no bumps. New points take the height of the ground. A height effect that follows the path shapes the ground to it, digging and filling as needed. The other effects ignore its heights.

Each effect has its own extent, so that a path can be levelled over 4 m and cleared over 5 m:

- **on or off**, **strength** (0 to 100 %);
- **size**: the width along a path, the metres added around any other shape (negative to stay inside);
- **fade**: metres outside that size, smooth or straight, with an uneven edge if wanted.

| Effect | Settings |
|---|---|
| Height | Raise or lower by, flatten at an altitude, or follow the path. Fill and dig, only fill or only dig. Over the track's earthworks (`over_track`, no by default) |
| Paint | Material, and whether it covers imported roads (no by default) |
| Clear | Any of grass, trees and plants, buildings, objects, imported roads. See "Clearing" |

A **group** holds layers that follow each other in the list. It has a name, and is shown, hidden, moved, copied and reordered as one. There are no groups inside groups.

Hidden layers are hidden in the game too: what the editor shows is what is driven through.

### Order

1. Imported ground
2. Layers, from the bottom of the list to the top, and in each one its effects from the bottom to the top
3. Earthworks of the track
4. Height effects with `over_track`, in the same order as in step 2

An effect with `over_track` is applied after the earthworks of the track, so over every ordinary layer. The ground right under the ballast always stays that of the track: rails are never buried or left hanging.

Where a path crosses itself, the nearest part of its axis wins. Where two layers cross, the list decides.

### Paint is an override

There is no splatmap of the route, neither on disk nor in memory.

- **On disk**: only the layers themselves, a few points and settings each, in `scenery.ron`.
- **In memory**: only a tile touched by a visible painted layer gets a small texture with the material and its strength, made from the layers when the detailed tile is loaded and freed with it. Distant tiles never have one. Other tiles share one empty texel, as they already do for roads.
- **In the shader**: the ground is chosen exactly as today. Then, only where our materials are drawn, the painted material replaces that choice, in proportion to the strength. The photo still takes over in the distance. Without paint, the image must be identical to today's.

### Clearing

A clear effect hides what stands within its size, by category. Nothing is deleted: turning it off, or hiding the layer or its group, brings everything back, and a new import stays cleared.

- **Grass** is cut at the size of the effect, with an uneven edge of about a metre.
- **Trees and plants** go when their foot is in the shape.
- **Buildings and objects** go whole, when their middle is in the shape. Never half a building.
- **Imported roads** are cut at the edge of the shape.
- Tracks, platforms, signals and catenary are never cleared.
- Order does not matter: what any visible layer clears is cleared. An object to keep inside a cleared area can be marked "always shown".

Buildings are built again by tile, in the background, during the drag too.

### Examples

| Wanted | Layer |
|---|---|
| Hill | Ellipse: raise 12 m, wide smooth fade |
| Building plot | Polygon: flatten, paint concrete slabs, clear buildings and plants 3 m further out |
| Path on a slope | Path: height that follows the points over 4 m, paint field soil over 3 m, clear grass and plants over 5 m |
| Dyke along a canal | Path: height of the points over 8 m, only fill, gravel over 6 m, dry grass under it over 26 m |
| Ditch | Path: lower by 1.2 m over 1.5 m, only dig |
| Demolished block | Polygon: clear buildings and plants, nothing else |

### Interface

In the Terrain function of the editor. The mockup computes its ground from the layers, so it can be tried.

- **The list shows the order of the calculation**: the earthworks of the track are fixed at the top, the imported ground at the bottom, and the layers are between them. A height effect with `over_track` is the exception: it is calculated after the earthworks. Each one says what it does under its name.
- **One tool per shape**, and "Start with" chooses its first settings: raise, dig, flatten, paint, clear, or dirt track, dyke, ditch for a path. Everything can be changed afterwards.
- **The effects are a list in the properties.** One is open at a time, and the map shows its extent with a thick line and its fade with dashes. The others stay as thin lines.
- **Groups** fold in the list. Ctrl+click selects several layers, Ctrl+G groups them, and dragging a layer into a group or out of it works too.
- **Points are placed in 3D.** In the 3D view, dragging a point moves it. It keeps its height above the ground under it, so a point on the ground stays on it. A line shows how far it is from the imported ground. A double click adds a point, Delete removes the selected one.
- **A height gizmo** in the 3D view (stem, cone and ring, with its value) is dragged up or down. It is on the chosen point of a followed path, in the middle of a followed path when no point is chosen (all its points move), and in the middle of a shape whose open effect is "Raise or lower by" or "Flatten at".
- **Numbers change by dragging** left or right over them. Shift is 10 times faster, Alt 10 times slower. A click still types.
- **The profile panel** shows the path from the side, with the ground before and after and the slope in % between the points, which can be dragged there too. "Even slope" makes a regular ramp from end to end, and "Put on the ground" puts all the points on the ground.
- **A section across the shape** shows the ground before and after.
- What the selected layer clears stays visible as a dashed outline.
- **Paint over the photo**: the map is seen from too far for the materials, so the editor, and only the editor, can tint the painted areas.

### Control API

`add_terrain_layer`, `change_terrain_layer` (its effects included), `move_terrain_layers` (place in the list and group), `group_terrain_layers` and `change_terrain_group` in `/editor/apply`. `delete` works as for other elements. Everything the interface does stays possible by script.

## Where it is in the code

| What | Where |
|---|---|
| File format | `railer-sim/src/format/terrain_layers.rs` |
| Shapes, curves, heights, paint and clearing of a tile | `railer-scenery/src/terrain/layer_shapes.rs`, `layers.rs` |
| Commands, groups | `railer-editor/src/terrain_layers.rs` |
| Interface: list, properties, map and 3D handles, profile of a path | `railer-editor-interface/src/terrain_list.rs`, `terrain_properties.rs`, `terrain_map.rs`, `path_profile.rs` |
| Tests with the mouse, without a window | `railer-editor-interface/src/gesture_tests.rs` |

## Measured

On an RTX 4090. On a copy of Avignon - Narbonne, 196 km and 356,000 buildings: every tool of the editor, terrain layers included, holds the screen for less than 0.1 s (20 s before the editor worked by tiles), and what changed is shown 0.2 to 1 s later. On a copy of Vic-Mireval - Sète with six layers:

- the ground follows a change about 0.3 s later, while the handles follow at once and frames stay around 10 ms;
- at 600 km/h in the game, on the first 8.3 of 11.4 km: 6.1 ms per frame, no slow frame, no late tile.

## Known limits

- Edges of paint and heights are not sharper than about 1 m.
- A ditch inside the slopes of the track is filled again, unless it goes over the earthworks. Digging makes no new lake.
- In the editor only, a hidden level crossing still leaves its cut in the ballast, and hidden objects still push the furniture of the platforms aside. The game is right.
- Ground raised by less than 2.5 m above water can be flattened to the water from far away, as for imported banks.

## Later, on request

Smoothing, terraces, noise on heights, limits by slope and altitude, height images as stamps, hand-painted masks, groups inside groups, new lakes.
