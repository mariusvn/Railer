# Railer: rendering

Goal: an image that stands comparison with a photo taken at the same place, on the Nîmes - Sète line, without flicker, smooth on a mid-range card, and **without hitches up to 320 km/h**.

The choices below came from publications and existing engines. The four batches are written, and the figures given with a date or a place are ours. **Nothing has been measured on a mid-range card yet.**

Measure with `WGPU_VALIDATION=0` or a release build: the Vulkan validation of a development build slows the processor side down a lot, not the graphics card.

## What makes a train simulator hard

| Problem | Figure | Consequence |
|---|---|---|
| Very thin rails | A rail head is 72 mm wide, less than one pixel beyond 67 m (1080p, 60° vertical field of view) | The vanishing point, at the centre of the screen, flickers first |
| Even thinner catenary | A 12 mm wire drops below one pixel beyond 11 m | Almost always sub-pixel: anti-aliasing alone is not enough |
| Sleepers and speed | Per frame, at 60 fps: 74 cm at 160 km/h, 1.48 m at 320 km/h, with one sleeper every 60 cm | Without motion blur, sleepers flash or seem to move backwards |
| Dark cab, bright sun outside | Huge brightness gap within the same image | A single exposure is not enough |
| Very long views, close to the ground | Several kilometres visible | Depth precision, levels of detail, haze |
| Continuous loading | One 1 km tile every 22 s at 160 km/h, every 11 s at 320 km/h | Load ahead, without hitches |
| Two TGVs passing each other | 640 km/h relative speed, or 3 m per frame | Per-object blur and exact motion vectors |

## An architecture for trains

A shooter must plan for everything: the player goes wherever they want. **A train follows a path known in advance, inside a narrow corridor.** The whole engine builds on that.

### What we exploit

| Fact | What we gain |
|---|---|
| The path is known | Tiles load according to the **time left before arrival**, not distance. We keep 60 s ahead, or 5.3 km at 320 km/h |
| The camera stays near the track | An object never seen from closer than 300 m does not need its detailed model. The editor strips those levels from the published route: less disk, memory and loading |
| Viewpoints are predictable | The editor precomputes, section by section, **what is visible** from the track corridor. This replaces most of the expensive culling in game |
| Almost everything is static | Scenery is sent to the GPU once, distant shadows are reused. Only trains, vegetation and weather move |
| Few moving objects | A few dozen vehicles: no need for a system built for thousands of actors |
| The faster we go, the less close detail is visible | Ballast stones and trackside grass get lighter with speed, under the motion blur |

**Outside the corridor**, with the free camera or in the editor, we fall back to distance-based loading and regular culling. It is slower, but never broken.

### What we do not need
Destruction, general 3D physics, crowds of thousands, hundreds of moving lights, mouse response within a few milliseconds. Nothing is written for these cases.

### Holding 320 km/h
- **Margin**: everything is tested at 400 km/h.
- **Ready-to-use files.** Readable sources (`.ron`, `.glb`, GeoTIFF) are converted into a cache that the game copies almost as is to the GPU. No parsing or compression while driving. This cache can be regenerated and is never the source.
- **Limited throughput**: loading on separate threads, GPU uploads capped per frame, memory reserved in advance.
- **If the disk cannot keep up**, a simplified version already in memory is shown, never a hole or a pause. Simplified tiles stay loaded within 40 km of the camera, and are forgotten beyond 45 km.
- **The track** comes by blocks of 1 km, as far as the ground that carries it: 40 km, forgotten beyond 45 km. So it never appears nor leaves before the ground. A screenshot waits for all of them, and a jump of the camera for those within 12 km.
- **Sudden change** (teleport, different path): a short loading screen, on purpose.
- **Start of the game**: the window opens first, and the thread of the window never does slow work. Another one creates the device, shows `start_image.png` by copying it to the window, compiles the shaders, each group on its own thread, and reads the menu. `crates/railer/src/app.rs`.
- **Start of a trip**: `trip_preparation.rs` reads and computes everything on other threads, and sends the results one by one to `loading.rs`, which gives them to the graphics card for a few milliseconds per frame. The images of the models are read and sent by those threads too. The place of a model is known before the model is there: its instances stay invisible until then.
- **What a trip waits for**: the track up to 4 km, the models up to 3 km, the simplified tiles up to 1.2 km and the details up to 200 m from the platform. The rest arrives while the train leaves, with more threads than usual until everything is there up to 4 km. Screenshots and photos wait for all of it.
- **To find a freeze**: `RUST_LOG=railer=debug,railer_game=debug` writes when each part of a loading is ready, and which steps kept a frame for more than 12 ms.
- **Nothing is missed between two steps.** At 320 km/h, a train moves 89 cm per 10 ms step. Joints, signals, balises and sounds trigger when the train **crosses** their position between two steps, never by testing whether it is on top of them.

## Renderer architecture

**Deferred rendering with a compact G-buffer.** Surfaces are recorded first, then lighting is computed once per pixel. Dense vegetation costs less this way, and occlusion, contact shadows and rain reuse the same data. Glass and other transparent surfaces come afterwards, in forward rendering.

**GPU-driven rendering.** The GPU itself chooses what it draws: culling in a compute shader, then `multi_draw_indexed_indirect_count` and bindless textures. Bevy, which also uses wgpu, went from 33.6 to 10.2 ms on a large scene with this approach.

**A list of passes, not a render graph.** wgpu already handles synchronisation. An ordered list and a pool of shared textures are enough. Each pass declares its inputs, outputs, settings and quality level, and a module can add its own.

**Light in real units**: lux for the sun, lumens for lamps. Settings stay correct from noon to night, without per-scene tweaks.

### What we do not do from the start

| Technique | Reason | When to reconsider |
|---|---|---|
| Virtual geometry (Nanite style), mesh shaders | Our models have levels of detail, and mesh shaders are experimental in wgpu | If geometry exceeds its budget |
| Two-pass occlusion culling | Bevy warns that it can slow down some scenes, and precomputed visibility already does most of the work | If precomputed visibility is not enough in Montpellier |
| Ray-traced lighting | Experimental in wgpu. Bevy says its own is not production ready, and its scenes cost 8 to 15 ms on an RTX 3080 | High-end option after v0.1 |

## Techniques by topic

### Track and catenary
- **Minimum on-screen width**: a wire or a rail never goes below one pixel. It becomes more transparent instead, so its average brightness stays correct.
- **Stable reflections**: roughness filtering based on visible curvature (Tokuyoshi and Kaplanyan), essential on polished steel.
- Rail in two materials: polished top, rusty sides.
- **Ballast at three distances**: real instanced stones near the camera, simulated relief next, plain texture far away.
- Exact motion vectors, otherwise temporal accumulation confuses two neighbouring sleepers.

### Terrain
- Grid with continuous levels of detail (CDLOD): no visible seams or popping.
- Materials blended by slope, altitude and ground type. Hex-tiling to break up repetition. In the distance, colour taken from aerial photos.
- What the ground is (plants, scrub, open or hard) is computed once per tile on the processor, on cells of 2 m, and used by both the shader and the grass. It comes from the land cover map where there is one, from wide patches of the photo elsewhere, with a fade of 40 m between them, so it also works without any map. Tiles far from any track, only seen from far away, have none.
- Roads, car parks and squares: each detailed tile has a texture with the distance to the nearest edge, which stays sharp between texels 1 m apart, and one with the number of the road and the kind of area. The markings are computed from the road itself, for two lanes and 5 m or more. The guess from the photo is only used elsewhere, and leans to old asphalt between houses.
- The photo is read through a cubic filter to colour the materials: its large texels would draw stars. Close by, it hardly colours what is paved, because of its cars and shadows.
- Fields: each cell of about 2 m has its own material and the direction of its rows, which replace the soft materials that the shader would choose (grass, soils, rocky patches), but not gravel, shore, cliffs or paving. Ploughed soil and crop rows are turned along the direction, and these materials keep more of their own colour close by. They fade into each other over about 4 m, up to four at the same place, and the heights of their textures decide which one shows: clods come out of the grass. Only the places near a limit pay for it. A land cover map has no shades, so the photo gives them: where a place is brighter or greener than the ground around, another material shows through and the plants are sparser and shorter.
- Small relief of the soils and of the grass, from the heights of their textures: parallax up to 18 m from the camera (4 to 10 steps), small shadows of the sun up to 45 m (4 steps), and darker hollows up to 90 m. The triangles stay flat. No cost was measured in the fields around Villeneuve-lès-Maguelone, at about 7 ms per frame.
- Painted ground: a tile touched by a painted terrain layer has a texture with the material and its strength, which replaces the choice of the shader close by. The photo still takes over in the distance. See [TERRAIN_LAYERS.md](TERRAIN_LAYERS.md).
- Contour lines of the editor are drawn by the shader of the ground, 1.5 pixels wide, so the relief hides them and they follow every change. They fade where the ground is almost flat or where they would touch.
- Only the simplified tiles within about 40 km are kept, so memory does not grow with the length of the line.
- Photos are JPEG on the disk, encoded in BC1 on the loading threads. The shader chooses the materials from ratios between the colours of the photo, which BC1 spoils: detailed tiles also keep their levels from 256 texels down without compression. Heights are compressed without any loss.
- Levels of detail stay under the track platform, as described in the plan.
- Shores: the edge of the water is smoothed into a beach, and the coarser levels are flat around it. The depth held by a texture draws the water line, so the triangles never show.

### Vegetation
- Garrigue, vineyards, pines and lagoon reeds: a few accurate species are better than many generic ones.
- Near: real models. Far: impostors, images of the tree seen from several angles. The transition between them is gradual.
- Grass: four levels of tufts fixed to the world, to 300 m. The coarser ones go on under the finer ones, and each tuft sinks into the ground at its own distance. The aerial photo decides where it grows, never on paving. Some stems carry a flower in place of an ear, without any other triangle: `flower_at` in `vegetation/grass.rs` gathers them in spots by kind. Blades are lit as if they were round, and bent ones are paler, which shows the gusts. Speed only makes the nearest levels less dense.
- Detail focus: from the front of the train, levels of detail of models, plants and grass are chosen from a distance that is shorter ahead along the track, and longer to the sides and behind. It follows the track, not the head. In the other views, it is the real distance. The formula and why details only appear as the train comes closer are in `renderer/detail_focus.rs`.
- Leaves are cut out in the depth pass, so lighting is only paid for once.
- Crowns read as volumes: the colour holds the occlusion of the closest leaves, a shade by depth below the surface of the crown dims the light of the sky and what goes through the leaves, and the sky visibility grid darkens them from top to bottom. The depth comes from the shape of the leaves (`crown_shade`), the same for models and impostors, so nothing changes from one to the other. Leaves only keep 30 % of their shine: a whole crown that shines like one smooth surface is white against the sun.
- Seasons: four numbers in the uniforms of the vegetation (`Meadow`) make the grass greener, shorter or without flowers, and turn the leaves of the planes and vines golden in autumn. In winter these leaves are left out in the shader, in their impostors and their shadows too: no other model is needed. Every other species of the line keeps its leaves. Summer changes nothing.
- Wind shared by the whole scene, stronger when the train passes.

### Passengers and cars
- **Persons** follow 22 bones, computed on the processor and applied in the vertex shader. Engines for thousands of persons bake the animations in textures instead ([GPU Gems 3](https://developer.nvidia.com/gpugems/GPUGems3/gpugems3_ch02.html)): a platform has a hundred at most, and bones of their own allow to blend two gestures and to fit an animation to each size. The code is in `people.rs`, `renderer/people_drawer.rs` and `shaders/people.wgsl`.
- **What keeps a crowd cheap**: all the persons share three buffers, and those with the same model and level are one draw. Four levels of detail, of about 8,000, 3,500, 1,300 and 450 triangles, chosen from the height on the screen. Bones move in one image out of two below 200 pixels, four below 90, eight below 40. Each view only draws those it touches, and each cascade uses lower levels than the camera. `PeopleDetail` in `renderer/quality.rs` sets the limits of each quality level. On 2027-01-02 at Montpellier, in 1280 x 720 at Ultra on the RTX 4090, 300 persons and 60 cars cost 0.36 ms from outside and nothing that can be measured from the cab, for a target of 0.5 ms.
- Both passes that matter use the same bones: geometry with its motion vectors, from the bones of the previous image, and shadows.
- A walk goes on with the metres walked and not with the time, and each pair of person and animation has its height corrected when it is read: feet neither slide nor float.
- One texture of 1024 x 1024 for a person, in the format of the painted materials. Its alpha cuts the hair out, and its third detail tells clothes from skin. `PersonInstance::outfit` turns the hue and the brightness of the clothes, apart above and below the waist, whose height `people.ron` gives for each model: 22 persons look like many more for a few instructions.
- **What they carry** (`luggage.rs`) is made in code and added to the buffers of each person: the rucksack follows a bone, while the suitcase and the umbrella have a place of their own, computed from the hand. The arm that pulls or holds leaves its animation. Nothing is drawn below 24 pixels.
- **Cars** are models like the others, with their wheels apart up to 220 m. Materials whose name ends with `_tinted` take the colour of the instance. Windows are opaque: no sorting, and nothing to show inside. At night, the six nearest ones light the road, and the lights of the far ones go with those of the signals, which keep the priority.

### Light and shadows
- **Sun**: 4 stabilised shadow cascades. The most distant ones are not recomputed every frame. From the seat of the driver, the first one only holds the cab: texels of 3 mm instead of 17, for the same cost.
- **Contact shadows** in screen space for small details.
- **Sky light** computed from the atmosphere, attenuated by GTAO ambient occlusion, up to 2 m around each surface, and 15 cm in the driving cab, where it would otherwise darken everything. Its noise is the same in each square of 4 by 4 pixels, which the filter covers exactly: no grain is left for temporal anti-aliasing. In July at noon: about 86 000 lux of sun and 18 000 of sky on the ground, and 16 000 on a ceiling above an open sunlit ground.
- **Light of the sky and light of the ground are kept apart** (`ambient_irradiance`): the first is dimmed by the share of the sky that is seen, the second by the light that the ground around receives. A shed roof is lit from below, by the ballast and the platforms. What hides the sky sends back 30 % of the light of the ground.
- **Tunnels, station halls and the underside of bridges**: the editor precomputes how much of the sky is visible, on a coarse grid per tile. Without it, the inside of a tunnel would be lit as if it were outdoors. Two cells beyond the edge of a roof or under a gap of it also see less sky. Each cell also holds the light on the ground, averaged over 10 m around.
- **Dark places**: a cell that sees less than 5 % of the sky is either inside a closed building, where nobody goes and which must not darken the walls around, or under a wide roof. `railer-scenery/src/dark_places.rs` finds the second ones from the tracks, one free step after the other. There, the second visibility is that of the light from the side, through the ends and the openings, which is what lights the walls and the pillars, and the light on the ground reaches up to 30 m. The cells behind a wall take the darkness of the place, so that no light comes through it. The shares are stored as square roots, for the darkest ones. Without a track, a dark place still counts as a closed building.
- **Exposure in dark places**: around the camera and up to 24 m ahead, the light on the ground tells how dark the place is (`SkyGrid::darkness`), from 0 in a train shed or a street to 1 in a tunnel or under a slab. The exposure keeps this share of the `kept_darkness` stops of the profile, by day only. The lamps of the cab, of the saloons and the headlights are lit there (`Darkness::around`), and those of the dials are stronger than at night.
- **Air of dark places**: the haze and the fog only send back the light that they receive. Each tile gives a box around its dark cells, and the four nearest ones go to the shaders. A ray that crosses one reads the grid 8 times along it (`dark_air`), the others read nothing.
- **Colour of the shade**: where less than 12 % of the sky is seen, its light came by the walls, and turns from blue to grey (`greyed`), like that of the ground.
- **Driving cab**: in the cab view, the sky does not light what is inside from everywhere. The windscreen and the side windows of `cab_windows` in `vehicle.ron` are area lights, each split at the horizon between the sky and the ground (`shaders/cab_light.wgsl`). The light that enters, sun included, then goes from wall to wall: one term, stronger from the rear and from above. What is below `desk_edge` of `cab.ron` hardly sees the windows; this shade comes over 4 cm, or a desk exactly at that height would go from light to shade at each frame. Reflections show the outside only where they go through a window. By day the desk is up to 1 stop darker than under the open sky with the sun in the windscreen, and about 2 without it, which the local exposure of the `cab` profile partly gives back. The sky in front of the windscreen decides for the whole cab, in a tunnel or a shed.
- **Saloon**: a material whose name starts with `interior_`, and has a row in `content/surfaces.ron`, gets 25 % of the light of the outside. It does not know where the windows are.
- **Trees** hide the sky too, in a second grid made from the plants of the tile: the thickness of the leaves spread over 10 m, their top and their bottom. At least 25 % of the light and 65 % of the rain get through. In a wood, the ground gets 10 to 15 times less light than in the sun.
- **Reflections**: screen-space, one ray per pixel at High and Ultra and one for four pixels at Medium (`reflection_pixel_size`): polished things in the cab are too small for half the resolution. Things are taken to be 2 cm thick plus 5.5 % of their distance. In the cab, a ray that finds nothing sees a simple room (`cab_room_color`): desk, panels, seat, walls. The tiling relief fades on polished materials, where its 8-bit steps would show. At 1080p on the RTX 4090: 0.3 ms in the cab by day, up to 1.1 ms in the rain at Ultra.
- **Night**: lamps grouped by screen area, headlights, signals, platforms, windows. The nearest 64 lamps light the scene, from a list for each of 32 by 16 tiles. They cast no shadows, but they only reach the inside of the driving cab through its windows, and what is in a saloon gets 15 % of those outside.
- **Night exposure**: the lowest exposure of the `night` profile, EV 1.5, is the one of nearly every night image. The lamps are chosen for it, weaker than real ones where one image has to show both the lamp and what it lights: 15 lux in a saloon, about 10 under a lamp post, 10 in the cab with its light on. At dusk they are stronger (`Darkness::dimmed`). Without its light, the cab only has a small lamp over each dial, its screens and its indicator lamps.

### Sky and weather
- Hillaire's physical atmosphere, the one used in Unreal Engine: sky, low sun and distant haze consistent with one another.
- Volumetric fog on a view-aligned grid, lit by the sun and the headlights. The grid only holds the droplets of the fog: the haze stays in the aerial perspective, so it is never counted twice.
- Clouds: a simple layer first, reduced-resolution volumetric clouds later. Their map also gives their shadow on the ground, and their coverage dims the sun, the sky light and the haze.
- Rain: wet ground and car bodies, puddles, drops on the windscreen and wipers. **The cab is what the player looks at most.** Three passes, which do not run in dry weather:
  - Wet surfaces: right after the geometry, changes the colour, the normal and the roughness of what the rain reaches, so that every light and reflection sees the water. Dry under the roofs of the sky visibility grid, and in the cab.
  - Rain: one streak per drop, in a box that follows the camera. Unlike layers over the image, streaks converge ahead of a fast train, and each one knows whether a roof or the cab is above it.
  - Windscreen: drops computed in the plane of each window of `cab_windows` in `vehicle.ron`. The simulation remembers when the wiper last went over each slice of its sweep.

### Materials
- Standard PBR, plus clear coat for car bodies, glass, and seat fabric.
- Levels of detail of the models: a level is chosen from the size of the part on the screen. A level missing from the file looks like the one before. The nodes whose name starts with `saloon_` hold the inside of a car: they lose their details three times nearer, because they are only seen through the windows. The first two shadow cascades show the full detail near the camera, only the first one for a saloon, and the next ones the first reduced level.
- Dirt, wear and water as layers shared by all objects, set per vehicle and by weather.
- BC7 compressed textures, loaded by mip level according to distance.

#### Surfaces of the models

Models keep plain glTF materials: a name, a colour, a metallic share, a roughness. The engine adds the grain, the scratches and the joints, so that no model has to be unwrapped. The code is in `renderer/model_surfaces.rs` and `shaders/model_surfaces.wgsl`.

- `content/surfaces.ron` gives a surface to each material **name**: the texture, the metres that one repetition covers, a factor on the relief, and how much the texture changes the colour. A name that is not there stays plain. Development builds read the file again when it changes. When it is wrong, the previous surfaces stay and the debug panel shows the error.
- The 37 textures are in `content-packs/materials/surfaces/<name>.material`, in the format of `assets/materials/generate.py`, all with the same side. If one is missing, every model stays plain, and one line of the log says so.
- The colour and the roughness of a texture count **relative to their average**, read from its smallest level. From far away, a material is then exactly the one of the model. The relief lost in the smaller levels is already in their roughness, and `filtered_roughness` handles what still changes from one pixel to the next.
- The texture is projected along the axis of the node that the surface faces most. Two projections are only mixed near 45 degrees. Pixels are read from the position in the node, before its transform, so the pattern moves with the part. Reduced levels of detail are put in the axes of their part when the model is read, so it does not jump from one level to the next.
- On vertical faces, +v goes down. On level faces, u follows X and v follows Z of the node, in the axes of the glTF file. `roof_tiles` is the exception: its rows always go down the slope.
- To get the grain or the ribs in another direction, turn the node, not its vertices.
- Static meshes (buildings, platforms, masts) do not use the table: the surface is in their `Material`, and their texture coordinates are metres on the surface, to the right and upwards. By default, `track_mesh::vertex` computes them from the origin of the mesh, so a wall goes on from one piece to the next. Platforms count along the track, and the size of their textures must divide `SURFACE_PERIOD`.
- The relief also applies to glass. Wires and rails have none.

#### Painted textures

A material can also have textures of its own, for what is unique to an object: wear on the edges, grime in the corners, smudges, labels. The code is in `renderer/painted_textures.rs` and `shaders/mesh_material.wgsl`.

- The file is `<material>.painted`, beside the model, for the glTF material of that name. `assets/materials/pack_painted.py` makes it from PNG images. It holds the signature `RLMP`, the version, the width and the height, then two BC7 textures with all their levels: colour in sRGB with the ambient occlusion in the alpha, then normal x and y, roughness and metallic.
- They replace the colour, the roughness and the metallic share of the glTF file. A file `<material>.png` still wins for the colour, and the painted file gives the rest, occlusion included.
- The model must have texture coordinates for this material, in its hand-made levels of detail too. The normal map follows OpenGL: green towards the top of the image. No tangent is stored: the shader finds the directions of u and v from one pixel to the next, so mirrored coordinates are right.
- The surface of `content/surfaces.ron` adds its fine relief on top. Keep its `color` low.
- The painted occlusion only dims the light that comes from everywhere, not the sun nor the lamps. It takes four bits of the flags of the geometry buffer, with a noise that temporal anti-aliasing averages. The lighting keeps the darkest of this one and of the one computed from the image.
- A broken file leaves the material as it was, with an error that names it. Graphics cards that cannot bind all the textures at once do not show painted textures.

## Post-processing

### Pass order

| # | Pass | Role | Player setting |
|---|---|---|---|
| 1 | Safety net | Replaces invalid or infinite values. Without it, a single faulty pixel becomes a black square after bloom | No |
| 2 | Temporal anti-aliasing or upscaler | Smooths and stabilises, and enlarges the image if needed | Quality |
| 3 | Automatic exposure | Brightness histogram, slow adaptation like the eye. In the cab, metering favours the outside view | No |
| 3b | Signal lights | The lit lenses of the signals and their halo. At the size shown and without jitter: a lens far away is a point of 1.7 pixels, which would flicker before anti-aliasing | No |
| 4 | Depth of field | Photo mode and external views only | Yes |
| 5 | Motion blur | Per object and per camera, scaled by shutter speed. The dashboard stays sharp | Intensity |
| 6 | Rain, then drops on the windows | Only when it rains. After the passes above, which would smear what does not move like the landscape | No |
| 7 | Bloom | Soft halo around lamps and reflections, without a harsh threshold. Made from the average light that temporal anti-aliasing keeps for it, or the halo of a lamp of a few pixels would flash | Intensity |
| 8 | Local exposure | Keeps both the dark cab and the bright landscape readable | No |
| 9 | Colour grading | Colour mood, deliberately light. Before tone mapping, whose result only has 8 bits, so that it can be switched off and timed on its own | No |
| 10 | Tone mapping | Brings real light down to screen colours | No |
| 11 | Sharpening, grain, dithering | Dithering avoids banding in the sky | Sharpening, grain |
| 12 | Interface | Always sharp, never affected by the rest | No |

### Choices
- **Anti-aliasing**: our own TAA first, with rejection of old colours (neighbourhood clipping). Same interface for an upscaler.
- **Upscaler**: our own TAA, which keeps its history at the size shown and weighs each sample by its distance to the pixel. FSR 3.1 (MIT) was the first candidate, but it is a chain of compute shaders to port and maintain, and it would replace the rules that keep masts and wires from leaving trails. To be reconsidered if the image at half resolution is not good enough. The jitter gets longer and textures are read more finely as the scale goes down. Without the TAA pass, the image is drawn at full size. Screenshots are never upscaled. DLSS as an option through `dlss_wgpu`, licence to be checked.
- **No dynamic resolution**: every image of the frame would have to be allocated again at each change, or every shader would have to work in a part of its images.
- **Tone mapping**: AgX by default, because it desaturates highlights cleanly. To be compared with Tony McMapface (Apache 2.0) on our reference photos. No ACES, which shifts hues. AgX alone is flat: the profiles add a little contrast around middle grey and a little saturation, more outside (1.12 and 1.1) than in the cab (1.06 and 1.08), and none at night.
- **Depth of field**: the circle of confusion of a thin lens, from the aperture and the field of view, on a sensor 24 mm high. At half size, in six steps: circles, near and far layers, largest near radius of each tile, 64 samples in a disc (256 for a screenshot), a step that fills the gaps between them, and the composite at full size. A sharp surface is in neither layer, so it leaves no halo. Discs stop at 5 % of the height of the image. Photo mode sets the lens. The external views can have it too, at f/1.4 and focused on the train: with a usual lens, only what is close to the camera then shows any blur.
- **No gimmick effects by default**: no chromatic aberration, vignetting or lens dirt. They only exist in photo mode.

### What makes the chain robust
- Each pass can be **switched off on its own**: the image stays correct, just less beautiful.
- The temporal history is **cleared** when the camera, window size or path changes, to avoid ghost images.
- Settings live in **`.ron` profiles** (cab, outside, night, rain) that blend smoothly.
- Each pass has its GPU timing and its debug view.

### What makes it pleasant to use
- Shaders and profiles are **hot reloaded**, without restarting the game. A broken shader shows the error and keeps the previous version.
- In-game settings panel, and a **split screen** to compare before and after.
- Everything also goes through the control API: switch off a pass, change profile, take a screenshot, read timings.
- Photo mode, with F4 or from the pause menu: free camera, field of view, exposure, depth of field, time and weather, and images up to 7680 x 4320. Still to do: shutter speed.

## Budget

Reminder of the rule: **4 ms of GPU time at 1080p on the RTX 4090**, to aim for 60 fps on a mid-range card. Starting split, never corrected since:

| Item | ms |
|---|---|
| Object culling | 0.20 |
| Surfaces: terrain, track, trains, buildings | 0.90 |
| Vegetation | 0.60 |
| Shadows | 0.60 |
| Lighting | 0.35 |
| Ambient occlusion and contact shadows | 0.25 |
| Atmosphere, fog, clouds | 0.50 |
| Transparents, cab, rain | 0.20 |
| Temporal anti-aliasing | 0.15 |
| Rest of post-processing | 0.25 |
| **Total** | **4.00** |

One measure to compare, on 2026-12-30 at Sète, outside, in clear weather, at **Ultra in 2560 x 1369**, so 1.7 times more pixels: 7.7 ms in all, of which surfaces and vegetation 3.1, reflections 1.1, shadows 0.8. High in 1080p is still to be measured on this line.

When it rains, wet surfaces, falling drops and windows may take 0.5 ms more.

Reference point: Intel's GTAO implementation reports 0.56 ms at 1080p on an RTX 2060.

Four quality levels act on every pass, from one table in `renderer/quality.rs`. High is the reference of the budget.

| | Low | Medium | High | Ultra |
|---|---|---|---|---|
| Upscaling, can be changed alone | Performance, 1/2 | Quality, 1/1.5 | Off | Off |
| Shadow maps | 3 of 1024 | 4 of 1536 | 4 of 2048 | 4 of 4096 |
| Fog grid | 80 x 45 x 32 | 120 x 68 x 48 | 160 x 90 x 64 | 240 x 135 x 96 |
| Ambient occlusion, slices x steps | 1 x 3 | 2 x 3 | 2 x 4 | 3 x 6 |
| Steps of a reflected ray | None, sky only | 32 | 48 | 96 |
| Clouds, octaves and steps to the sun | 4 and 1 | 5 and 2 | 6 and 3 | 7 and 5 |
| Plants: range of the models, visible range, density | 0.5, 0.5, 0.75 | 0.75, 0.75, 1 | 1, 1, 1 | 1.5, 1, 1 |
| Grass: range, density | 0.4, 0.5 | 0.7, 0.75 | 1, 1 | 1.25, 1.5 |
| Detail focus: nearer ahead, farther aside, grass density | 2.6, 4, 0.7 | 2.6, 4, 0.7 | 2.6, 4, 0.7 | 2.6, 3, 0.75 |
| Memory of the detailed tiles | 512 MB | 1 GB | 1.5 GB | 3 GB |

Still to do: suggest a level at first launch, based on a short measurement.

**Smoothness**: the goal also covers the worst frames, not just the average. Fewer than 1% of frames may exceed twice the target time. Shaders are prepared during loading, and GPU uploads have a per-frame budget.

## Checking quality

A high standard has to be measured, otherwise it drops without anyone noticing.

1. **Reference photos** taken on the line, with place, time, weather and focal length noted. We put the game camera at the same place and compare side by side.
2. **Reference views**: about ten fixed views, captured through the API in one go, at the end of each batch, and compared with the previous batch. Examples: vanishing point on a straight line, backlit catenary, cab at noon, station at night, lagoon at sunset, rain.
3. **Flicker test**: a short sequence at 80, 160 and 320 km/h, then a measurement of unstable pixels on the rails and catenary.
4. **Material test**: a white sphere under uniform lighting must disappear into the background. Otherwise, the material creates or loses light.
5. **Benchmark run**: same trip, same time of day, time per pass recorded. A pass that exceeds its budget is flagged.
6. **Fast run**: the whole route at 400 km/h. No late tile, no frame beyond twice the target time, stable memory.

## Sources

- GPU-driven rendering: [Aaltonen and Haar, 2015](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf), [Nanite, 2021](https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf), [Bevy 0.16](https://bevy.org/news/bevy-0-16/), [Bevy 0.17](https://bevy.org/news/bevy-0-17/), [Solari](https://jms55.github.io/posts/2025-09-20-solari-bevy-0-17/)
- Atmosphere and fog: [Hillaire, 2020](https://diglib.eg.org/handle/10.1111/cgf14050), [Wronski, 2014](https://www.advances.realtimerendering.com/s2014/wronski/bwronski_volumetric_fog_siggraph2014.pdf)
- Crowds: [Animated Crowd Rendering, 2007](https://developer.nvidia.com/gpugems/GPUGems3/gpugems3_ch02.html), [animation at a lower rate](https://dev.epicgames.com/documentation/unreal-engine/animation-optimization-in-unreal-engine)
- Terrain: [CDLOD](https://github.com/fstrugar/CDLOD), [Hex-tiling](https://jcgt.org/published/0011/03/05/)
- Vegetation: [grass in Ghost of Tsushima](https://gdcvault.com/play/1027214)
- Shadows and occlusion: [A Sampling of Shadow Techniques](https://therealmjp.github.io/posts/shadow-maps), [XeGTAO](https://github.com/GameTechDev/XeGTAO)
- Stable reflections: [Tokuyoshi and Kaplanyan, 2021](https://www.jcgt.org/published/0010/02/02/)
- Temporal anti-aliasing: [state of the art, 2020](https://research.nvidia.com/labs/rtr/publication/yang2020survey)
- Post-processing: [Jimenez, 2014](https://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare/), [histogram exposure](https://bruop.github.io/exposure), [FSR 3.1](https://gpuopen.com/manuals/fsr_sdk/techniques/super-resolution-upscaler/), [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface)

Before reusing code from these projects, check its licence. MIT and Apache 2.0 are fine, the GPL is not.
