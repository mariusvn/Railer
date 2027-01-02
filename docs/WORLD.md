# The living world

How trips, traffic, coupling, saves and missions work together. All of it is in `railer-sim`, and can be tested without a window.

**This is the world of the free drive.** The [career](PLAN.md#career) runs without traffic, dispatcher nor planned ways: the player sets the switches. It shares the trains, their physics, coupling and saves, and has its own contracts.

## Rules

1. **The world outlives the trips.** It is made when a route is loaded, and dropped when the player leaves it.
2. **A trip belongs to a train**, whoever drives it. The game only keeps the number of the train that the player drives.
3. **An AI train lives by the rules of the player**: same track, signals, interlocking and speed limits.
4. **The interlocking is the only judge of safety.** A mistake of the dispatcher may cost a delay, never a collision.
5. **No train appears or vanishes in front of the player**, but to solve a deadlock.
6. **A mission reads the world, and never moves a train**, but when the player gives up: the wagons of its client go back to a siding. In free drive, it also gives the train its way.
7. **Same situation, same result.** Searches run on another thread, and their answers are used at a step known in advance.
8. **A save holds facts, never what can be computed from them.** One that no longer fits the route is refused, with its reason.

## Trips and cabs

- `Trip` is only how a train gets somewhere: a path, stops, limits. It starts from where the train stands, either way.
- A kilometre against the usual direction counts for ten. The usual direction comes from the signals.
- A departure without a protected signal before its first switch needs a permission: the way to that signal must be reserved.
- A new trip keeps the sections under the train. Switches move at their normal speed.
- A train has two directions. **The body**: order of the vehicles, couplers, 3D, never changes. **The travel**: what is ahead of the driver, for signals, limits and displays. `Train` gives distances and speed along the travel.
- **Changing cab never turns the train.** It is refused unless the train stands, with its power at zero, its reverser in neutral and its brakes applied. In easy handling the train sees to it.
- The driver may be behind wagons, and push them.

## Traffic

- **Services are written, times are computed.** `services.ron` says which trains exist and how often. Trains are placed where the timetable puts them at that hour, take their next departure when they arrive, and leave when out of sight.
- **Every section of track has an agreed order of trains.** Each train is planned through the free times left by the others and by what is held now. It gets a route only when all those due before it have left its sections. Without a loop in the order, no deadlock can come. The idea is that of the [winners of the 2020 Flatland challenge](https://par.nsf.gov/servlets/purl/10296532).
- A last platform belongs to one train. Late trains may be swapped when it costs less delay in all.
- A train holds its way 5 km ahead.
- Trains that can no longer arrive look for another platform. When some wait for one another for 5 minutes, one out of sight is removed and the reason is written down. This is a fault to fix.
- The author of a train chooses the version that the AI drives, `ai_simulation` in the vehicle file. The game measures nothing and forces nothing.
- 60 trains cost about 140 µs per step of 10,000 µs, so far ones are simulated in full.

## Coupling and shunting

- Buffers that meet push back. Above 1.5 m/s, the report counts a shock.
- Coupling joins both trains into the player's, under one path. Uncoupling needs a stand. The cut part gets its brake pipe emptied, so its brakes hold it.
- **A train without a driver** holds only the sections under it, and asks for no way.
- A shunting trip ends at a place without a platform, or against wagons that stand there. From its last signal it runs at 30 km/h, on sight.
- It goes before the trains due later on its way, which wait for it. One that holds its way already goes first.
- Two trainsets that look opposite ways cannot be coupled.
- `yard.ron` names the sidings of a route and the wagons that stand there. Every siding must lead to all the others, with turns back on the way.
- The **Yards** function of the editor (F10) writes that file. A track is for wagons, a depot, or kept clear. The Yard tool lays several parallel tracks beside a straight one, 5 m apart, with switches of 150 m, open at one or both ends: `railer-editor/src/yards.rs`. It refuses a place where another track or a platform already is, and adds an exit: a track kept clear on the line, where trains turn back. The problems tell when a locomotive with 4 wagons cannot go between a site and the others (`railer-sim/src/yard_ways.rs`). In a yard for wagons open at both ends, the first track is kept clear. On a route with signals, a shunting signal stands at both ends of each track, and a stop signal on the line before the yard when none is there. Sidings follow every change of the track, and a cut makes two of one. On a curve, start the yard from a straight track that leaves the line with the Switch tool.

## Missions

- **The mission is all that the player does**: tasks, report, list of those done. In free drive there are two kinds: a free trip, or a service of the timetable. One at a time.
- A service may be one that an AI train was about to run: that train stays, and takes a later one. Its way is only asked 4 minutes before the departure, and given back 5 minutes after it if the player has not left.
- Each vehicle has a number, kept through coupling and saves: a contract knows its own wagons.
- **The report** holds lateness, stops, doors, speed, emergency brakings, closed signals passed, smoothness, shocks and energy. The mark out of 100 comes from one table, `weights` in `trip_report.rs`.
- The contracts of the career are apart: rules in the [plan](PLAN.md#contracts), code in `contracts.rs`.

## Saves

One file per save, written through a temporary one: header, clock, trains, inside of each vehicle, AI drivers, signals, order of the trains, searches under way, day of traffic, level crossings, missions, weather and view. In the simulation, a loaded world goes on the same as the one that was saved, bit for bit.

- The inside of a vehicle comes from `save` and `restore` of its simulation. For a WASM train, the game copies the memory of the module. Without them, the vehicle is made again, ready and at its speed.
- By itself at each stop at a platform, the last three kept. From the pause menu at any time.

## Passengers and cars

They look at the world and never change it: no train waits for them, they have no weight in the pay, and nothing of them is saved. Both live in `railer-play`, in steps of a tenth of a second, from a seed: the same situation gives the same people and the same cars. Each has its thread (`background.rs`): a step starts from a copy of what they see of the world, and is always shown at the next one, even when it was ready long before, so the speed of the computer changes nothing.

- **Passengers** (`passengers/`): a platform within 450 m of the viewer fills at once, with as many people as the hour, its length and the size of its station ask for. Those who leave a train walk to the ramps, and others come from there. When a train stands, they gather beside its doors. Once these are open, those who leave go first, then the others while there are seats. When they close, everyone stays on their side.
- **Nobody moves like the next one**: each person has their own pace, time to react and way to wait. Some sit on the benches and in the shelters and stand up when the train comes in, some telephone, pairs talk together and board together, and a few only arrive at the last moment. Those who leave spread over the whole platform. Everyone keeps to their right and walks around the others, and whoever stands in the way steps aside. The same model comes back in other colours. One adult out of four has a rucksack and one out of eight a suitcase, and more than half open an umbrella once it rains enough for them, except below a roof.
- **Children** standing on a platform wave at each train that comes in or leaves near them.
- **When the area of a company changes**, people and yard workers stay where they are, by the id of their platform or siding. Cars keep the roads of the last area, which go far enough, until none is around the viewer or the camera jumps.
- **Yard workers** (`yard_staff.rs`): four sidings out of ten have one by day, one out of ten by night. They walk along their siding, stop to look around, and stand still to raise an arm when a train passes.
- **Roads** (`road_traffic/`): the imported roads within 350 m of the track, from 2.8 m wide. Two cars do not pass each other below 4.5 m, and most streets of a town are so narrow: each of these has one way, chosen so that cars can always go on, since the import does not keep it. Roads that only lead to dead ends near the track have no cars, for nobody turns back there. Those that would meet the rails without a bridge or a level crossing have no traffic.
- **Cars** drive on the right, keep their distance with the Intelligent Driver Model, slow down in bends, flash before they turn, and pass a junction together only when their ways do not cross. They avoid the dead ends in sight of the viewer, and keep coming to someone who stays at the same place. At a level crossing they stop as soon as the lights are on, and only go over when there is room beyond.
- **Parked cars** (`road_traffic/parked.rs`): the imported car parks have no bays, so rows are laid along their longest side wherever a whole bay fits. Platforms are paved areas too in OpenStreetMap: an area along a rail is never a car park, and no bay is on a platform. Two bays out of three are taken by day, one out of three by night, the same ones for a whole trip.
- Content that is missing leaves the platforms or the roads empty.

`test_crossing` has two level crossings, its roads and a car park in `roads.ron`, the text version of `paving.bin`.

## Where it is

| Part | File, in `crates/railer-sim/src` |
|---|---|
| Trips, next one | `trip.rs`, `next_trip.rs`, `track/path.rs` |
| AI driver | `ai_driver.rs` |
| Order of the trains, search of a run | `signals/dispatcher/`, `planning.rs`, `planning_thread.rs` |
| Waits, deadlocks, timetables | `traffic.rs` |
| Trains of a day | `day_traffic.rs`, `format/services.rs` |
| Coupling, contact | `train/coupling.rs`, `modules/contact.rs`, `format/yard.rs` |
| Route to a point of the map | `route_choice.rs` |
| Missions of the free drive, report | `mission.rs`, `trip_report.rs` |
| Career: contracts, goods, condition of the load, prices | `contracts.rs`, `goods.rs`, `load_condition.rs`, `economy.rs` |
| Career: paths by the switches | `hand_path.rs`, `modules/hand_paths.rs` |
| Depot: free places, trains left and boarded | `depot.rs` |
| Company | `company.rs` in `railer-play` and `railer-game` |
| Part of a network that is simulated, trains that sleep out of it | `area.rs`, squares in `format/squares.rs` |
| Saves | `saved_world.rs`, `train/saved.rs`, and `saves.rs` in `railer-play` |

A day of traffic, without the game:

```sh
cargo run --release -p railer-sim --example traffic_day -- avignon_narbonne 5 8 breakdowns
```

On 2026-12-31, from 5:00 to 21:00 without breakdowns: 1,419 stops, 16 departures given up, nobody removed and no closed signal passed. `test_yard`, cut out of the big route by `tools/cut_test_yard.py`, is where shunting is tried.

## Known limits

- **A changed track, signal rule or vehicle file makes saves unusable.** Scenery does not. A company on a route cut into squares only depends on the track under and ahead of its trains.
- Own trains are only made at the depot, and need a free track there.
- A train that waits for its departure at a platform already holds its way out.
- A player who waits at a small station holds its track: 6 departures given up instead of 3 in two hours at Milhaud or Vias.
- Departures are given up at busy hours, for want of a free platform at Montpellier, Cerbère and Port-Bou.
- From tracks 2 and A of Avignon to the south, a train runs about 17 km against the usual direction before it can cross over. To compare with the real tracks.
- Track 457 of the depot of Nîmes cannot be reached: its switch opens on a stub of 7 m.
- "Restart trip" goes back to the first trip.
- Never checked: by ear, the sounds of other trains and of coupling. With a gamepad or a mouse, most of the new actions. A WASM train in a save, nor a save of the free drive on `avignon_narbonne`.
