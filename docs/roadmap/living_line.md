# The living line: passengers and road traffic

Work site opened on 2027-01-02, on the branch `claude/zen-bohr-ay32cv` (the environment imposed this name in
place of `living-line`). Enough to go on after an interruption.

## State

| Part | State |
|---|---|
| Conversion of the persons | Done: `assets/people/build_people.py`, 22 passengers, 2 yard workers, 30 gestures |
| Skeletal animation in the renderer | Done: `people.rs`, `renderer/people_drawer.rs`, `shaders/people.wgsl`. Seen in the game on a platform |
| Crowd on the platforms | Done: `railer-play/src/passengers/`. Seen by day and at dusk |
| Boarding, alighting, seats | Done for the Z 27500, and on the polish branch for the Corail B11tu and A10tu, the Z 7300 and the Z 56300: `saloons` in their `vehicle.ron`. Seen with its doors open |
| Conversion of the cars | Done: `assets/cars/build_cars.py`, 4 vehicles |
| Road traffic, level crossings | Done: `railer-play/src/road_traffic/`. Seen on `test_crossing`, with a closed crossing |
| Polish | On the branch `claude/zen-bohr-ay32cv-polish`: benches, telephones, pairs, late ones, own paces, clothes of other colours. Seen in the game, except a late one who runs |
| Luggage, umbrellas, parked cars, flowers, plane trees | Done on the polish branch, and seen in the game. The plants have to be built again for the bark: see `assets/plants/README.md` |
| Seasons of the grass, the vines and the planes | Done on the polish branch, and seen in the four seasons on `test_route` |
| Yard workers | Done on the polish branch: `railer-play/src/yard_staff.rs`. Seen on `test_yard`, walking and standing. Seen too while they greet a train, like a child on a platform |
| Yards in the editor | Done on the polish branch: F10, `railer-editor/src/yards.rs`. Built, saved, then seen in a trip with its wagons and signs |

To try it, see [PACKAGING.md](../PACKAGING.md#passengers-and-cars) for the models, then `/people`, `/cars` and
`test_crossing` in the control API.

## Choices

- **Skinning in the vertex shader**, bones computed on the processor. Crowd engines with thousands of persons
  bake the animations in textures, but a platform has a hundred at most, and this allows blending and
  persons of different sizes. What keeps it cheap: shared buffers and instances, four levels of detail,
  bones that move in one image out of 2, 4 or 8 for those who are small on the screen, shadows one level
  lower and only in the first cascades, and each view draws only what it sees. Limits by quality level:
  `PeopleDetail` in `renderer/quality.rs`.
- Rocketbox announces four levels of detail, but its FBX files only hold the finest one, about 8,000
  triangles. Blender makes the others: 3,500, 1,300 and 450.
- One texture of 1024 x 1024 per person, in the format of the painted materials, compressed by
  `assets/materials/bc7.py` so that the NVIDIA tools are not needed.
- The height of the feet is corrected for each person and each animation when the files are read, and a walk
  follows the metres walked: feet neither float nor slide.

- **Passengers and cars live in `railer-play`**, in steps of 0.1 s counted in steps of the world: pause, fast
  forward and `/time` need nothing more. They are made again around the viewer, never saved.
- The hash of a vehicle in the saves skips `saloons`, so the saves made before are still read. A test checks it.
- Parents of the thighs: the pelvis and not the spine as in Rocketbox, which would stretch the legs.
- The waist, where the colours of the clothes change, is where the colour of the texture changes most at the
  height of the hips. Persons in a dress or a suit have none and keep one colour change for all.
- Doors: one place on each side for two persons at once, 1.1 s between two of them in a lane.
- In a company, people ride only during a passenger contract.
- Roads that meet the rails without a known bridge or level crossing have no traffic, so that no car ever goes
  through a train. Gravel roads and paths neither, nor the dead ends near the track.
- Narrow streets have one way each, chosen by a depth first search (Robbins): the import does not keep the real one.
- The windows of the cars are opaque: cheaper, and it hides that they drive on the left in Japan.

- Yard workers keep to one side of a siding, 2.15 m from its axis, and never cross a track. They stop while a train
  moves near them, and greet it from less than 38 m.
- Yards: the run-round is the first track beside the line, and the turnout is always the tightest one. A whole
  yard is only laid beside a straight track, since parallels of a curve would need other radii.

## Not done, or not checked

- On the real line, a simulation without images had trains of four kinds stop at each of its 105 platforms: people get
  on and off at all of them, and nobody gets stuck. Eight of its stations were seen with their
  passengers, by day and by night, on a flat ground, and two hours of dense traffic ran without an error or more memory: the roads, bridges, models of stations and photos of the line are not in this environment. To look at first:
  cars on the road bridges, and roads wrongly left empty.
- Passengers have no umbrella in the hand that pulls a suitcase, and luggage is out of sight inside the trains.
- The `saloons` of the Corail coaches, the Z 7300 and the Z 56300 come from the layouts of their CAD scripts. Look at
  them once in the game. The couchettes have none: nobody can sit under their berths. In the Z 56300, people do not go
  from one car to the next, and the aisle of the upper floor of the rear car goes down its stairs: those who sit in its
  last two rows walk through the stairwell.
- Who turns on the spot takes the steps of a slow walk, for want of an animation of its own.

- The real streets of ten towns (IGN, fetched for a test, not kept in the project) ran half an hour each around eleven
  stations, without any lasting jam. The two carriageways of a large road still count as two roads with both ways.

## Problems met

- First test on the PC: people walked twice as fast then jumped back, since the hips of each walk also went forward
  in the file. Screenshots do not show this: compare several images a tenth of a second apart.
- They also trembled, since each one chose a side again at each step to avoid the others, and piled up behind the doors
  of the trains. `passengers/steering.rs` replaces this: one choice among a fan of directions, kept from one step to the
  next, lines at the doors, and those who stand in the way step aside.
- Cars were parked on platforms, and towns had empty streets: 85 % of those around Montpellier have a single lane of 3 m.

- Made-up towns of 150 roads, over one hour each, showed two jams for ever that `test_crossing` is too simple to
  show: junctions too close to both sides of a level crossing, now crossed in one go with it, and dead ends near the
  viewer, where cars stopped one behind the other. No car goes there any more when it has another way.
- The same towns showed a car stopped on the rails, whose junction beyond had been given to one that waited for too
  long, and roads that ran dry after a few minutes when the viewer did not move. Both are fixed.
- Without a graphics card, `/wait` takes more than two minutes during a test drive of the editor, whose 511 tiles load
  a few per image: take the screenshots without it.
- First measures on the PC, on 2027-01-02: images of up to 230 ms while driving through Montpellier, and of 197 ms when
  the doors open. Two causes. The height of each piece of road went through every triangle of the stations and walls
  around: `FloorIndex` now gives those below the road. And `find_way` tried a straight line to every cell left, from
  each corner: it now starts from the farthest one and gives up as soon as a line costs too much, for the same ways.
  The worst image is then 27 ms at 300 km/h, and 14 ms when the doors open. Parked cars, yard workers, the filling of platforms and trains, and the steps of the
  cars were never above 1.1 ms. What is left of `find_way`, up to 46 ms in a tick when many get off, is on the thread of the passengers.
- To measure the cost on the graphics card: `cargo run --release -p railer -- --control`, stop at a busy platform, then
  `python tools/measure_life.py`. Each image is measured by `/fast_run`.
