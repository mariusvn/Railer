# Changelog

## Unreleased

Companies and saves of 0.1.0 cannot be read.

- The career is now done by hand: the player sets each switch on the map, while the train runs too, and the train goes where they lead. No other train, no timetable, no waiting. Free drive keeps the traffic and the automatic ways.
- The map shows the way of the train by the present switches, the names of the tracks, and the wagons in the colour of their contract.
- Contracts name their wagons and their track, and are handed in on the map. Passenger ones have no timetable.
- The load is damaged by hard and emergency braking, shocks, and curves taken too fast. It sets the pay, never under 10 %.
- Driving display: an orange curve shows where the speed goes with the present effort and brakes, over the limits ahead.
- On foot: leave the cab, walk, couple and uncouple by hand. The player steps over the rails and is stopped by trains, buildings and objects.
- Numbers on the wagons, and a sign at each track of the yards.
- The yard of the Prés-d'Arènes, in Montpellier, is joined to the line.

## 0.1.0 - 2026-12-31

A version to try the work in progress, more than a real release. **Everything is still being developed**: the line, the trains, the career and its prices. Nothing is in its final state.

- Free driving of a Z 27500 between Vic-Mireval, Frontignan and Sète, with a clickable cab, a keyboard or a gamepad.
- Physics of the train: traction, electric and air brakes, couplers, gradients, curves, adhesion on dry and wet rails.
- Renderer: atmosphere, clouds, fog, rain, night, reflections, plants moved by the wind, four quality levels and an upscaler.
- Systems of the Z 27500 simulated one by one: battery, breakers, air, brakes by bogie, vigilance device, sanding, with a cold start, easy or manual handling, and a panel of systems.
- Trains made by others, dropped in a folder, with their own simulation as WASM: see docs/TRAIN_AUTHORING.md.
- Route editor with import of real data, track laying, profile, scenery and test drives.
- Terrain layers in the route editor: areas and 3D paths that change the heights, paint the ground and clear grass, plants, buildings, objects or roads, in groups, without ever changing the imported ground.
- Editor: a height effect can go over the earthworks of the track, heights have an arrow in the 3D view, numbers change by dragging them, and paths lie on the ground that is shown and are selected over their whole width.
- The route editor works by tiles and only loads a few kilometres around the camera: on 196 km with 356,000 buildings, no tool freezes the screen any more.
- Editor: buildings, objects and paths stand on the ground everywhere on a route made of several imports, not only in the last one.
- Contour lines of the editor are thin, grey and hidden behind the relief.
- Real walls on bridges, retaining walls, tunnels and their mouths, from free scans: cast or sprayed concrete, cut stone, rubble, rock blocks, red or dark brick, bare rock. No repetition is seen along a tunnel, and the lining of a mouth can differ from its face.
- Bridges over the line in the route editor: each end and the middle of the road go up and down by themselves, with arrows in the 3D view, and each pier slides along the deck. They turn with a handle, R or an angle, while their piers stay along the tracks.
- Level crossings turn in the route editor, with a handle, R or an angle, while their panels and barriers stay on the rails. Each end of their road goes up and down.
- Road bridges anywhere with Ctrl in the route editor: from one end of a cut road to the other, or over the road that is there, with their piers along it.
- Tunnels drawn along the track in the route editor, as a vault or square, with their own width, height and middle at regular points. They join the lining of the tunnel mouths, and follow them when they change.
- The 3D view of the editor comes up to 2 m from what the pointer shows, bridges included.
- Real signals of the line: block sections, routes, interlocked switches, signal repetition and KVB speed control.
- Change cab at the end of a trip and leave for the next one, without loading again: the clock, the signals and the train stay as they are.
- Other trains on the line: they follow the services of the route, stop, meet, wait for one another and turn back, under a dispatcher that plans them so that none blocks another. The menu offers no traffic, light, normal or heavy.
- Career: a company starts on the map with a lent train, is paid for its contracts, then buys locomotives, trainsets and wagons. Its world goes on from one session to the next.
- Contracts on the map, by station: passenger services, wagons of clients, goods in own wagons. Several at once, each with its report and pay.
- The map sets the route: point at any track to see the way and where the train would stop, click to go there.
- Waypoints on the map: "Pass here" makes the way go through a track, such as a loop or another platform. The map tells when the train would arrive and the minutes lost behind other trains.
- Fast forward for the waits, and a way out when stuck.
- Held at a closed signal, the driver reads which train goes first, where it is and when it leaves. The map says the same.
- One speed limit to follow at any moment: it falls by itself before a slower part, a closed signal or the end of the trip, with a warning when the train is above it.
- Debug panel (F3), also over the map: money, contract finished at once, time skipped or up to 10 times faster, weather and safety systems off.
- New main menu. The former one is in Free drive.
- Short services Nîmes - Lunel and Narbonne - Béziers.
- Missions, taken in the world that runs: drive a service of the timetable, even one that another train was about to run or from a station on its way, or move wagons in a yard or to another one. On the line Avignon - Port-Bou, wagons stand at Nîmes, Lunel, Sète, Port-la-Nouvelle and Perpignan. Each one ends with a report and a mark out of 100.
- Trips are saved at any time, even while moving, and by themselves at each stop. Everything comes back as it was: trains, signals, traffic and clock.
- Couple and uncouple: fetch wagons in a siding, pull or push them, and leave them elsewhere. Trains no longer go through one another.
- Test yard: the depot of Nîmes with its many switches, to shunt.
- Map of the trains on the line, live, with their timetable, how late they are and what they wait for.
- Photo mode.
- One Windows installer, which downloads the game while it installs it.
- Full-screen dark menu: choice of the line, then of the trip on a map that pans and zooms, with the track, the platform and the door side of every station.
- Detailed Z 27500, about 919,000 triangles outside and in the saloon, and a cab of about 225,000, with textures painted for it.
- Tracks of the Nîmes-Courbessac depot on the line Avignon - Port-Bou, with two places to start or end a trip.
- BB 26000 locomotive with its cab, alone or in front of 20 wagons. Its bolts, joints and markings are baked in its textures: about 113,000 triangles outside.
- Surfaces of 37 materials (plastic, leather, fabric, metals, stone, tiles...) on trains, stations and buildings.
- Real roads, car parks and forecourts along the line, from IGN and OpenStreetMap.
- Light of the cab through its windows, shade under trees and roofs, darker nights with lit dials.
- Sharper reflections at High and Ultra, without false contacts around thin things.
- Loading a trip no longer freezes the other programs, and the game keeps to the performance cores of the processor.
- Much faster route editor: a whole line stays smooth with every layer shown, dragging the track no longer freezes, and routes open twice as fast.
- Imports of the editor about nine times faster, which no longer stop at one slow answer. Far from the track, the ground, the photos and the woods are coarser, so routes are lighter.
- The check of a route in the editor takes seconds on long lines, not minutes.
- New route Avignon - Narbonne, 196 km: Avignon, Tarascon, Nîmes, Montpellier, Sète, Béziers and Narbonne, with its platforms, signals, landscape and models. The tool that lays lines takes sections of any length.
- Bridges under and over the line, level crossings, retaining walls and tunnel mouths computed from a few sizes, at any angle, straight or curved: concrete, beams, steel girders, trough, truss or arches, with walls weathered by the rain. The route editor places them with a click where a road meets the track, changes them with handles and a panel, and lists the ones that a route misses.
- The line goes on from Narbonne to Port-Bou, 108 km more: the lagoons, Perpignan, Collioure, the Vermilion Coast and the tunnel under the border, with platforms and signals. No models yet: stations have no building, and bridges are plain decks.
- The window opens at once and always answers: the start of the game and the loading of a trip are done in the background.
- Fields, meadows, vineyards and woods where they really are, from a land cover map, and the real trees and hedges with their heights, from LiDAR. Without such data, in other countries, the aerial photo decides. On the whole line from Avignon to Port-Bou.
- New grounds seen from close by: ploughed fields with their furrows, stubble in rows, green and dry grass, litter under the trees, with relief, small shadows and soft limits between them.
- Models no longer stay partly white on long routes.
- Trips load several times faster on long lines, and start as soon as the surroundings of the platform are there. The rest arrives while the train leaves.
- Choosing a long line in the menu no longer freezes it.
- Models of Sète - Narbonne: seven stations, the bridges over the Hérault, the Orb and the Aude, the Malpas tunnel, the cathedral of Béziers and the top of Mont Saint-Clair.
- Models of Baillargues - Nîmes: Nîmes station with its shed and viaduct, six other stations, the viaducts of Saint-Brès, the Vidourle and La Cubelle, and both crossings of the high-speed line.
