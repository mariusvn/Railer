# Coupling, save and missions

Stage 10 of the [plan](PLAN.md), approved and written on 2026-12-30, see [what was checked](#what-was-checked). A drive by the user is left. It builds on the [persistent world](PERSISTENT_WORLD.md) and the [AI traffic](TRAFFIC.md). The four mockups were not seen by the user before the screens were written: [shunting](ui-mockups/shunting.html), [saves](ui-mockups/saves.html), [report](ui-mockups/trip-report.html), [missions](ui-mockups/missions.html).

*Done when*: on `test_yard`, the player takes a train of the timetable from where they stand, drives it among the others, saves in the middle, quits the game, resumes at the same place with the same trains around, arrives, reads how it went, then takes another mission **in the same world**, with a coupling this time.

## Missions, not scenarios

The first version of this plan had scenarios: a written start, with its own time, train and traffic. The user refused them on 2026-12-30, because they do not lead to the [career](IDEAS.md#career): each one makes a new world, then throws it away. Here the world goes on, and a mission is taken inside it.

| | Scenario, given up | Mission |
|---|---|---|
| World | Its own, made for it | The one that already runs |
| Start | Written | Where the player's train stands |
| Content | Written by hand, one by one | Made by the game, from the services and the wagons that are there |
| Other trains | Placed for it | Never placed nor removed because of it |
| Afterwards | Back to the menu | The next mission |

`Activity` already names what a train does by itself, in the contract of the trains, so the code does not use that word for this.

## Rules

1. **A save holds facts, never what can be computed from them.** Paths are lists of segments, the signals are lit again from the trains and the switches.
2. **A save never needs work from the author of a train.** What a train does not save is started again, ready and at the same speed.
3. **A save that no longer fits the route is refused, with its reason.** A train is never put somewhere else without a word.
4. **A mission never makes, moves or removes a train.** It is a list of tasks for a train that is there, and its marks only read the world.
5. **The interlocking stays the only judge of safety**, for shunting too.

## Where the code stands

| Need | Today |
|---|---|
| State of the world | All in `World`, but its types cannot be written to a file: only the file formats derive `Serialize` |
| State inside a train | Behind `Box<dyn VehicleSimulation>`, which can only step and receive messages |
| Judging a trip | `Trip::assess_stop`, `SafetyWatch` and `Traffic::timetables` give most of it. Nothing keeps it |
| Couplers | Forces between vehicles of one train are simulated. The list of vehicles is fixed when the train is created |
| Two trains that touch | Nothing: they go through one another |
| Destination of a trip | A platform only |
| Way to an occupied track | Refused: a route is only given when its first block is free |
| Rolling stock to couple | Z 27500, BB 26000 with its cab, and Eaos wagons, all with models |

## What the audit changed

Read in the code by two reviewers, then the main points checked again. Nothing was run.

1. **Free departures are almost never near.** An AI train is placed 10 minutes before its departure, and one that rests takes its next one up to 25 minutes ahead. Offering only free departures would show an empty list. So the player may take the departure of an AI train that has not left.
2. **A wagon cut off would release its brakes.** The first vehicle of any train feeds the brake pipe from its own handle, wagons included, and nothing empties a pipe that is cut.
3. **A train without a driver would keep signals and level crossings.** It asks for its way like the others, and its reverser says forward.
4. **The active cab must be at an end of the train.** A locomotive that drives into wagons gets them ahead of its cab, and a wagon would become the leading vehicle.
5. **No wagon exists in a world**, since the traffic only makes the trains of the services.
6. **Lateness has no source without traffic**, and the safety watch forgets everything at each new trip.
7. **The list of what a save holds was too short**, and asking a pending search again could leave an AI train waiting for ever.
8. **The AI driver cannot make a bad trip, nor shunt.** The gates need a scripted driver.
9. **Sète is good enough to shunt.** Tracks A and B make a loop with 565 m of track behind, and an unused dead end of 276 m can hold wagons.

## Design

### Coupling

1. **Contact.** Each train looks a few metres ahead and behind along its own path, for a place of the track under another train. The two branches of a switch count as one place near it. Buffers that meet push back like those inside a train. Above 1.5 m/s, the report counts a shock. A real collision only stops both trains: no damage.
2. **Coupling** joins the vehicles of both trains into that of the player, whose number stays. One new path goes under both, and all distances are moved onto it. Pipes and lines are joined again as at its creation. The driver stays in their cab. A trip the other way takes them to the cab that looks there, that of their own vehicle when there are wagons at that end: they then push them.
3. **Uncoupling** cuts the train after a chosen vehicle, at a stand. The part without the active cab becomes a train without a driver. The cut pipe goes to 0 bar on that side, so its brakes hold it.
4. **A train without a driver** has no leading vehicle. It holds only the sections under it, asks for no way, and says nothing to the level crossings.
5. **Routes.** A trip may end at a train that stands, or at a track named by the route file. The last route may then enter an occupied section, under the `Manœuvre` aspect that exists already. Nothing makes a train run on sight there today: a limit of 30 km/h up to the stop is added.
6. **Orientation.** Vehicles of a train all look the same way along its body. Wagons that look the other way are turned in the list, since nobody can tell on a symmetric one. Two trainsets that look opposite ways are refused, with the reason.
7. **In the game**, all that is known by vehicle number follows the change: models, breakers, cab, sounds, panels, highest speed and braking of the whole train.

**Where it is tried.** `test_yard`, cut out of the big route by `tools/cut_test_yard.py`: the real depot of Nîmes, its station, Saint-Césaire, and an invented halt at the east end for trains to come from. 128 segments, 73 switches, 37 dead ends and 38 signals, without scenery nor terrain. The sidings open to the east, so a train from Nîmes has to turn back to enter them. Four hours of traffic run there without the game: no closed signal passed, nobody removed.

The risky part is 5: it changes the interlocking, the dispatcher and the speed control together. So it starts with a throwaway trial, like the dispatcher did.

### Save and resume

One file per save, in the folder of the settings, written through a temporary file as these are.

| Part | What is written |
|---|---|
| Header | Version, date, route, train, station nearby, clock: all that the list shows |
| Files | Hashes of the track without its structures, of the signalling and of the vehicles, and a copy of the services |
| Clock | Start time and step count |
| Each train | Vehicles by folder, present and previous positions, speeds, slip of the wheels, pipes, lines between vehicles, controls and presses, last output, failure, active cab, path, trip |
| Inside each vehicle | How it was created, and what its simulation gives, see below |
| AI drivers | Trip followed, stop, phase, times of departure, emergency |
| Signals | Switches and how far they have moved, permission to depart, routes with their lock, order and times of the trains on each section, run of each train |
| Traffic | Departures of the day and the state of each, trains of the services, timetables, waits, next number, answers not read yet |
| Level crossings | Lights and arms |
| Game | Request of the trip, weather and since when, wet and dirty rails, handling, tripped breakers, view, mission, reports of those done |

Aspects, blocks and lengths are computed again.

**Inside a vehicle.** `VehicleSimulation` gets two methods with a default that does nothing: `save` gives bytes, `restore` takes them back.

- The simple version and the Z 27500 write their fields.
- For a WASM train, the game copies the memory of the module, so its author has nothing to do. The vehicle is first created as it was the first time, then its memory grows, is filled, and the places of its buffers are asked again. Only in the same module, checked by its hash. This holds for modules written in Rust with our crate: the globals of another language cannot be read.
- These bytes are never JSON, which has no infinity.
- When nothing was saved, or when it no longer fits, the vehicle is created ready, at its speed, with its controls where they were. A Z 27500 created at 140 km/h goes on without a jolt, as seen in the [audit of the traffic](TRAFFIC.md#a-train-created-at-speed).

**Searches under way.** The thread that plans may have a question pending. The question is saved with the order of the trains and the clock it was asked with, so that it gives the same answer at the same step. An answer that came and was not read yet is saved too.

**When.** From the pause menu at any time, even while moving, and by itself at each stop at a platform. The last three automatic saves are kept.

**Resuming** goes through the loading screen of a trip. The world comes from the file instead of a new departure.

### Report of a trip

Kept with every mission, the free ones included, and shown at the end:

| Measure | From |
|---|---|
| Lateness at each stop | Times kept when the trip starts: those of the dispatcher, or of `timetable.rs` without traffic |
| Distance to the stop board, doors on the right side, long enough at the platform | `assess_stop`, doors |
| Seconds above the limit, and by how much | Limits of the trip |
| Emergency brakings and their reason | Counted as they come: `SafetyWatch` only knows the last one |
| Closed signals passed | `Event::SignalPassed`, which also works with the safety systems isolated |
| Smoothness: hard brakings and jolts | Speeds |
| Energy used and given back | Line current and voltage |

The report is closed when the train has stopped at its last platform with its doors open, or when the trip is given up, and before anything of the next trip starts.

First version: facts, with a mark out of 100 that says where each point was lost. The weights are in one table.

### Missions

**The mission is what the player does, the trip is only how a train gets there.** Decided by the user on 2026-12-30, since the career will be made of missions. So there is one system, not two:

- `Trip` stays in the simulation, for every train, AI trains included: a path, stops and limits. It knows nothing of missions.
- All that belongs to the player hangs on the mission: tasks, times, report, mark, list of those done, save. Nothing of it is kept by trip.
- Going freely to a station or a siding is a mission too, of the kind `Free`: without a service nor a reward. So is the first trip chosen in the menu.
- On screen, missions come first, and the free trip second.

A mission is a list of tasks, with times, given to the train of the player:

- stop at a platform, by a time;
- couple to wagons that stand, uncouple them;
- bring them to a place.

**Two kinds at first, beside the free one:**

1. **Drive a service.** The departures of the next hour from the station of the player are offered, for a train with the same vehicles.
   - Those of an AI train that still stands there too: it stays at its platform, and takes a later one.
   - The departure is reserved at once, but the way is only asked a few minutes before it. Otherwise the player would hold the line for nothing.
   - Its times are written in the mission when it is taken.
   - A player who has not left 5 minutes after the time gives up the way, not the mission, and is planned again. The others do not wait for ever.
   - Given back before it leaves, a departure goes to an AI train that rests there, or is given up: no train may appear in front of the player.
2. **Move wagons**, with the coupling. A file of the route says which wagons stand where. They come with the world when it is made, whether there is a mission or not, and only on tracks where no passenger train goes. A mission brings some of them to another such track.

When nothing leaves soon, the panel says when the next one does. Services start at their two ends only, so intermediate stations offer nothing at first. Without traffic, there is no service to offer: the panel says so.

**Where.** In the panel of the next trip, which already plans from where the train stands. It opens on the missions, with the free trip in its second tab.

**The end.** The report, kept with the mission in a list of those that were done. The career will pay from this list, so nothing of it has to be made again. No money, no purchase and no company now.

Running empty to where a mission starts is a free one.

## Left out

Money, purchases and the rest of the career, written scenarios, breakdowns and other incidents, missions on another line, passengers that are seen, damage, brake tests, two trains that look opposite ways, saves shared between computers with different routes, replay, taking over an AI train on its way.

## Roadmap

![Gantt chart of stage 10](roadmap/missions_gantt.svg)

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks done | 36 of 37, gates included |
| Work left, one task after the other | 0h20 |
| Work left, with 3 agents in parallel | 0h20 |
| Lower limit, with unlimited agents | 0h20 |
<!-- end:summary -->

Times are the working time of Claude, builds included, sized on what the persistent world really took. They do not count waiting for the user. Expect a factor of two either way.

**Coupling comes first**, chosen by the user on 2026-12-30. It changes what a train is: its list of vehicles, the trains without a driver, the active cab. So the save is written once, for the final shape, and the riskiest part is known early. The work can stop after gate B, D or E and leave something complete.

### What each gate checks

| Gate | Without the game | In the game |
|---|---|---|
| A | On `test_yard`, by a script: a locomotive takes wagons out of a siding, goes round them at the station of Nîmes, and leaves them in another siding. Two Z 27500 coupled then cut. Passenger trains pass meanwhile. The wagons do not roll. Forces of the couplers stay sane | Nothing |
| B | Nothing | `test_yard`: a BB 26000 fetches wagons in the depot, from the cab. The panel against its mockup |
| C | A world with traffic is saved, loaded, then both run 30 minutes: same trains at the same places. Saved again with a search pending, a level crossing moving, a Z 27500 in the middle of its start-up, wagons coupled and others cut. A route changed since is refused | Nothing |
| D | Nothing | `vic_mireval_sete`: save on the move with traffic, quit, resume. Screens against the mockup |
| E | A good trip by the AI driver, a bad one by a script: each fault is counted once. With and without traffic | The report against its mockup |
| F | Two services in a row in the same world, saved in between. One departure taken from an AI train, one given back, one left late: nobody waits for ever | One service taken from the panel, then the whole of "Done when" |

### Critical path

<!-- generated:critical -->
| Task | What | Starts | Lasts |
|---|---|---|---|
| **GF** | GATE F: the whole of "Done when" | 0h00 | 0h20 |
<!-- end:critical -->

### Tasks

<!-- generated:tasks -->
### Stage A: Coupling, simulation

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **A1** | Throwaway trial on test_yard: join, cut, occupied track | done | Orchestrator | nothing | - | - | - |
| **A2** | Cut and join trains, brakes of the cut part | done | Sonnet, sim | A1 | - | - | - |
| **A3** | Contact between trains | done | Sonnet, sim | A2 | - | - | - |
| **A4** | Shunting trips and routes, limit on sight | done | Sonnet, signals | A5 | - | - | - |
| **A5** | Trains without a driver | done | Sonnet, sim | A2 | - | - | - |
| **A6** | Wagons that stand on a route, from its file | done | Sonnet, formats | A5 | - | - | - |
| **A7** | Scripted shunting driver, for the tests | done | Sonnet, sim | A4 | - | - | - |
| **GA** | GATE A: round the wagons, no game | done | Gate | A3, A6, A7 | - | - | - |

### Stage B: Coupling, in the game

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **B1** | Mockup: couple and uncouple | done | Orchestrator | nothing | - | - | - |
| **B2** | Models, cab, sounds, breakers after a change | done | Sonnet, play | GA | - | - | - |
| **B3** | Keys and panel to couple, trips to a siding | done | Sonnet, interface | B1, B2 | - | - | - |
| **B4** | Commands to couple and uncouple | done | Haiku, API | B2 | - | - | - |
| **GB** | GATE B: wagons fetched in the game | done | Gate | B3, B4 | - | - | - |

### Stage C: Save, simulation

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **C1** | Save and restore in the contract, simple version | done | Sonnet, trains | GA | - | - | - |
| **C2** | State of the Z 27500 | done | Sonnet, trains | C1 | - | - | - |
| **C3** | Memory of the WASM trains | done | Sonnet, play | C1, B2 | - | - | - |
| **C4** | File of the world: trains, wagons, paths, trips | done | Sonnet, sim | C1 | - | - | - |
| **C5** | Signals, pending searches, drivers, day | done | Sonnet, signals | C4 | - | - | - |
| **GC** | GATE C: saved, loaded, same future | done | Gate | C2, C3, C5 | - | - | - |

### Stage D: Save, in the game

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **D1** | Mockup: saves in the menu and the pause | done | Orchestrator | nothing | - | - | - |
| **D2** | Rest of the state, files, automatic saves | done | Sonnet, play | GC, GB | - | - | - |
| **D3** | Loading a trip from a save | done | Sonnet, game | D2 | - | - | - |
| **D4** | Screens of the saves | done | Sonnet, interface | D1, D3 | - | - | - |
| **D5** | Commands to save and resume | done | Haiku, API | D3 | - | - | - |
| **GD** | GATE D: quit and resume in the game | done | Gate | D4, D5 | - | - | - |

### Stage E: Report of a trip

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **E1** | Times kept, measures of a trip, its mark | done | Sonnet, sim | GC | - | - | - |
| **E2** | Mockup: report of a trip | done | Orchestrator | nothing | - | - | - |
| **E3** | Report screen, saved with the rest | done | Sonnet, interface | E1, E2, GD | - | - | - |
| **GE** | GATE E: a good trip and a bad one | done | Gate | E3 | - | - | - |

### Stage F: Missions

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **F1** | Mission, free ones included: tasks, end, list of those done | done | Sonnet, sim | E1 | - | - | - |
| **F2** | Departures offered, taken, given back | done | Sonnet, sim | F1, D2 | - | - | - |
| **F3** | Missions that move wagons | done | Sonnet, sim | F2 | - | - | - |
| **F4** | Mission and those done in the save | done | Sonnet, play | F2, D3 | - | - | - |
| **F5** | Mockup: missions in the next trip panel, present task | done | Orchestrator | nothing | - | - | - |
| **F6** | Missions in the next trip panel | done | Sonnet, interface | F2, F5, GE | - | - | - |
| **F7** | Present task while driving | done | Sonnet, interface | F6 | - | - | - |
| **GF** | GATE F: the whole of "Done when" | **in progress** | Gate | F3, F4, F7 | 0h00 | 0h20 | **critical** |
<!-- end:tasks -->

### What is needed from the user

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U1** | Approval of the mockup of the coupling | B3, passed: still welcome | Coupling only works by the control API |
| **U2** | Approval of the mockup of the saves | D4, passed: still welcome | Saves only work by the control API |
| **U3** | Approval of the mockup of the report | E3, passed: still welcome | The report is read by the control API |
| **U4** | Approval of the mockup of the missions | F6, passed: still welcome | Missions are only taken by the control API |
| **U5** | A drive of a mission of each kind, with ears and hands | GF, at 0h00 | Sounds and mouse are only checked by the control API |
<!-- end:inputs -->

## What was checked

On 2026-12-30.

**Without the game**, by tests that stay: wagons fetched, pushed into another siding and left, on `test_yard`, with signals; a cut part held by its brakes on a slope of 20 ‰; a train at 60 km/h into standing wagons; a world with traffic and a pending search saved, loaded, and the same for 15 minutes, bit for bit; services taken one after the other, given back, or left late.

**In the game**, through the control API, on `test_yard`: a service from the panel to its report, another one in the same world, a mission that moves wagons, a save while running and the game started again, with every value of `/state`, `/signals` and `/missions` the same. The five screens against their mockups.

**Not checked**: mouse, gamepad and sounds of the new actions; a WASM train in a save; a save on `avignon_narbonne`; frame times, since another game was running.

Faults of before that this work found, and corrected:

- The air of the brake pipe only went from the front of a train to its rear. It now goes both ways from the driver's vehicle.
- A search of the dispatcher sent before a trip was cancelled gave the train its old times back. The others then waited for it for ever.
- An AI train could choose a departure that its platform does not lead to, and stay there for good. On `avignon_narbonne` from 5:00 to 13:00, 7 departures are given up instead of 11.

Known limits:

- Only `test_yard` has a `yard.ron`, so only this route has wagons to move. Real lines need one, and yards.
- Missions only start where a service starts: none at a station on its way.
- "Depot exit" of `test_yard` is on the main line: one may wait there for a train to pass.
- Buffers that overlap exactly across a joint of the track cannot be coupled.
- A changed track, signal rule or vehicle file makes the saves of a line unusable: they say so. Scenery does not.

## How we work on it

As for the [persistent world](PERSISTENT_WORLD.md#how-we-work-on-it): simulation first, the game only for what must be seen, never on `avignon_narbonne`, tests only when necessary, Sonnet and Haiku write, the orchestrator builds and checks.

## Updating this roadmap

Edit [roadmap/missions_tasks.json](roadmap/missions_tasks.json), then run `python docs/roadmap/build_roadmap.py missions_tasks.json`.
