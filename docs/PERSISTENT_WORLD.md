# Persistent world and cab change

Done and checked on 2026-12-29, but for a drive by the user: see [what was checked](#what-was-checked). The plan was audited against the code and the track files, then approved with the mockup [next-trip.html](ui-mockups/next-trip.html). Stage 9 of the [plan](PLAN.md), [AI traffic](TRAFFIC.md), was built on it since. The audit below describes the code before this work.

*Done when*: on `vic_mireval_sete`, a trip from one station to another, a cab change, then a trip back, without a loading screen. The train stays where it stopped, the clock goes on, and the signals never start again from nothing. The same there and back also passes without the game on `avignon_narbonne`.

## Rules

1. **The world outlives the trips.** It is made when a route is loaded, and dropped when the player leaves the route.
2. **A trip belongs to a train**, whoever drives it. Each train has its own, or none.
3. **The player drives a train, and is not one.** The game only keeps the number of the train driven now.
4. **Changing cab never turns the train.** No vehicle moves, is replaced or changes its number. Only the active cab changes, and with it the direction that counts as forward.
5. **Trips, cab changes and routes live in `railer-sim`**, never in the game: the AI needs them, and they can be tested without a window.

## How we work on it

- **No game when it can be avoided.** Everything is tested in `railer-sim` first, on the small tracks written in its tests, or on the real track files read without scenery.
- **The game only for what must be seen**: cab, cameras, lamps, sounds, screens. On `test_route`, or `vic_mireval_sete` when signals are needed, since `test_route` has none. Never on `avignon_narbonne`.
- **Tests only when necessary**: one pass per gate, and automated tests only for what can break silently.
- **The orchestrator** splits the work, reviews, compiles, tests and launches. Subagents only write code, and never compile, test or launch. Each one has its own files.
- **Sonnet** writes the code, **Haiku** the simple and repetitive changes. No Opus agent: there is nothing to model in 3D.

## Audit

### Can it be done?

Yes. What was checked in the code:

| Question | Answer |
|---|---|
| Can the world be kept between two trips? | Yes. The ground, track and objects of a route already stay loaded when the next trip is on the same route. Only `World` and `Signalling` are made again |
| Can the travel direction be split from the body? | Yes. Tracks, signals and paths already work in both directions, and forces go through a single place, `vehicle_forces.rs` |
| Must the contract of the trains change? | **No**, the first version of this plan was wrong. If speeds and forces are given in the direction of travel, a train never knows which end leads. The WASM trains stay valid |
| Can the KVB forget what it read in the other cab? | Yes, without any new code in the trains: the control `safety_isolation`, held during the change, already resets KVB, signal repetition and VACMA |
| Does the cab fit the other end of the Z 27500? | By its dimensions, yes: the end bogies are both 4.6 m from their buffers. To confirm on an image at gate 4 |

### What the audit found

1. **A train going back would run on the wrong track.** The path search only adds the equivalent of 1 km for a change of track, and does not know the usual direction. From tracks A and 1 of Narbonne to Avignon, the shortest way does 171 of its 196 km against the traffic. Counting such kilometres ten times brings it down to 1 km. The worst case left is 18 km, from tracks 2 and A of Avignon, to look at.
   Measured by a script that copies the path search, with the shortest destination platform.
2. **Many departures have no signal to wait at.** For 45 of the 146 platform and direction pairs of `avignon_narbonne`, a switch comes before any protected signal. Alone, a train is not bothered. With traffic, two trains could meet there. So a departure needs a **permission**: the way to the first protected signal must be reserved, or the train waits and says why.
3. **A train whose path changes loses its routes**, and its switches jump into place (`is_same` and `is_new` in `followed_train.rs`). Already in the plan, confirmed.
4. **`test_route` has no signals**, so it cannot prove a trip back. The small track of the signal tests and `vic_mireval_sete` can.

### Does it fit a career on a network?

| Need of the career | With this plan | Still missing, and where |
|---|---|---|
| Ask for any journey, even empty | Yes: a trip from where the train stands | Places without a platform, such as yards and depots: not planned |
| Trains that never vanish | Yes: the world goes on | AI trains enter and leave out of sight. Real places for it, such as depots: not planned |
| Timetable made on request, that fits the trains already there | The permission and the reserved ways are the base | Done for the AI trains, see [TRAFFIC.md](TRAFFIC.md). For the player, its screen |
| Turn back at a terminus | Yes, player and AI alike | - |
| Drive another train | Ready in the simulation: a number to change | Its screen, later |
| A network rather than a line | Tracks already are a graph | The whole track is on the graphics card today: it will have to be loaded by areas. Content of each branch |
| **Freight** | A locomotive can change cab | **It cannot go round its wagons without coupling and uncoupling**, planned at stage 10. To do before freight missions |
| Save a career | All the state is in the world, in plain data | The file itself: stage 10 |

The simulation of a simple train costs 0.27 µs per vehicle and per step of 10,000 µs, without the track part. So all the trains of the network can be simulated in full, with no simplified mode for those far away: measured since, see [TRAFFIC.md](TRAFFIC.md#cost-of-many-trains).

## Design

### Trips

- `World` holds the trip of each train, and the clock. `Simulation` keeps the number of the player's train.
- `Trip::find` also starts from where a train stands, in its direction of travel.
- Path search: a kilometre against the usual direction counts for ten. The usual direction comes from the signals, as in the interlocking today. A track without known direction costs the same both ways.
- A new trip keeps the sections under the train. Routes ahead are released only when the new way does not use them. Switches move at their normal speed: only a train placed from outside finds them in place.
- A departure without a protected signal before the first switch asks for a permission.
- Each trip gets its times at each station, from the limits of the line and the speed of the train. The AI traffic uses the same ones.
- The clock and the weather go on. Another train, or another route, still goes through the launcher and makes a new world.

### Active cab

A train has two directions, which are the same today:

- **The body**: order of the vehicles, positions, couplers, wheels and 3D placement. It never changes.
- **The travel**: what is ahead of the driver. Signals, KVB, trip, speed limits, level crossings and displays only look at this one.

`Train` keeps its path for the body, and gets its active cab and a travel path, the same way in the other direction when this cab looks to the rear. `front_distance()`, `rear_distance()` and `speed()` are measured along the travel path. Code that reads `vehicles[0]` for the driver goes through the active cab, code that reads it for the body does not change.

- `is_leading` is given to the vehicle that holds the active cab.
- Speeds given to the systems, and forces that they return, change sign in `vehicle_forces.rs` and nowhere else.
- The doors move on the side of the driver, so left and right swap for the body.
- **Controls**: both cabs of a vehicle share one set. The change is only allowed with everything in a neutral position, so nobody can see it. In a train of several vehicles with cabs, each has its own, as today.
- A vehicle file says at which ends it has a cab. Without one at the other end, the change is refused with its reason.

**The change** is refused, with its reason, unless the train stands still, the reverser is in neutral, the power is at zero and the brakes are applied. In easy handling the train does this by itself. The brakes hold all along. Then a short fade, and the player sits in the other cab. The AI uses the same call.

## Roadmap

![Gantt chart of the persistent world](roadmap/world_gantt.svg)

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks done | 20 of 21, gates included |
| Work left, one task after the other | 0h26 |
| Work left, with 2 agents in parallel | 0h26 |
| Lower limit, with unlimited agents | 0h26 |
<!-- end:summary -->

Times are the working time of Claude, builds included, not calendar time, and do not count waiting for the user. Expect a factor of two either way: the order is more reliable than the durations.

The risky stage is C: it touches the physics border and the signals together. No other feature goes in with it.

### What each gate checks

| Gate | Without the game | In the game |
|---|---|---|
| A | A trip still reaches its destination. No long way against the traffic from the big stations of `avignon_narbonne` | A trip starts on `test_route` |
| B | Two trips in a row in the same direction: no switch jumps, no route is lost, a departure without permission waits | Nothing |
| C | There and back with signals. The vehicles do not move during the change. The KVB has forgotten the first trip | Nothing |
| D | Nothing | There and back on `vic_mireval_sete`: cab, cameras, lamps, doors, sounds |
| E | There and back on `avignon_narbonne` | The screen against its mockup, then the whole of "Done when" |

### Critical path

<!-- generated:critical -->
| Task | What | Starts | Lasts |
|---|---|---|---|
| **GE** | GATE E: everything together | 0h00 | 0h26 |
<!-- end:critical -->

### Tasks

<!-- generated:tasks -->
### Stage A: World that lasts

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **A1** | Trips and clock held by the world | done | Sonnet, sim | nothing | - | - | - |
| **A2** | Path search that avoids the wrong direction | done | Sonnet, sim | nothing | - | - | - |
| **A3** | Player's train as a number, world kept | done | Sonnet, play and game | A1 | - | - | - |
| **A4** | Displays and API read the new trip | done | Haiku, screens and API | A1 | - | - | - |
| **GA** | GATE A: the game plays as before | done | Gate | A2, A3, A4 | - | - | - |

### Stage B: Next trip

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **B1** | Trip from where the train stands | done | Sonnet, sim | GA | - | - | - |
| **B2** | Routes kept, permission to depart | done | Sonnet, signals | GA | - | - | - |
| **B3** | Times at each station | done | Sonnet, sim | GA | - | - | - |
| **GB** | GATE B: two trips in a row, no game | done | Gate | B1, B2, B3 | - | - | - |

### Stage C: Active cab, simulation

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **C1** | Active cab, travel path, signs of forces | done | Sonnet, sim | GB | - | - | - |
| **C2** | Cabs declared in the vehicle files | done | Haiku, formats | GB | - | - | - |
| **C3** | Signals, KVB, crossings, doors follow it | done | Sonnet, signals | C1 | - | - | - |
| **C4** | Cab change: conditions, easy handling | done | Sonnet, sim | C1, C2 | - | - | - |
| **GC** | GATE C: there and back, no game | done | Gate | C3, C4 | - | - | - |

### Stage D: Active cab, in the game

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **D1** | Cab model, cameras, mouse, rain | done | Sonnet, game | GC | - | - | - |
| **D2** | Lamps at both ends, sounds | done | Sonnet, play | GC | - | - | - |
| **D3** | Key, fade and API commands | done | Sonnet, game and API | D1 | - | - | - |
| **GD** | GATE D: there and back from the cab | done | Gate | D2, D3 | - | - | - |

### Stage E: Screen of the next trip

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **E1** | Mockup of the screen | done | Orchestrator | nothing | - | - | - |
| **E2** | Native screen | done | Sonnet, interface | E1, GD | - | - | - |
| **GE** | GATE E: everything together | **in progress** | Gate | E2 | 0h00 | 0h26 | **critical** |
<!-- end:tasks -->

### What is needed from the user

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U3** | A drive there and back, with ears and hands | GE, at 0h00 | Sounds and mouse are only checked by the control API |
<!-- end:inputs -->

## What was checked

- **Without the game**: there and back between Frontignan, Sète and Vic-Mireval, the train pulling with its own motors, and 25 times there and back between the big stations of `avignon_narbonne`. No closed signal, no dead end, and no vehicle that moves during a cab change.
- **In the game**, on `vic_mireval_sete`: both cabs, by day and on a rainy night, lamps, wiper, fade, a refusal while moving, then the screen against its mockup, with clicks and keys.
- **Not checked**: the sounds, the gamepad, manual handling, two trains that wait for each other in the game, and a train with cabs in several vehicles.

Known limits:

- "Restart trip" goes back to the first trip, the one chosen in the menu.
- From tracks 2 and A of Avignon to the south, a train runs about 17 km against the usual direction before it can cross over. To compare with the real tracks.

## Left out for now

Walking, leaving the train, saving to disk, coupling and uncoupling, driving another train of the world, money and missions. AI trains came since, see [TRAFFIC.md](TRAFFIC.md).

## Updating this roadmap

Edit [roadmap/world_tasks.json](roadmap/world_tasks.json), then run `python docs/roadmap/build_roadmap.py world_tasks.json`.
