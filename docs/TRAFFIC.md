# AI traffic

Stage 9 of the [plan](PLAN.md), approved on 2026-12-30. The simulation and the trains in the game are done and checked: see [what was checked](#what-was-checked). The choice in the launcher and the live map follow their mockups, [menu.html](ui-mockups/menu.html) and [traffic-map.html](ui-mockups/traffic-map.html). A drive by the user is left. It builds on the [persistent world](PERSISTENT_WORLD.md).

*Done when*: on `vic_mireval_sete`, the player meets, follows and waits for other trains that keep a timetable. Without the game, a whole day of traffic runs on `avignon_narbonne` and no train had to be removed.

## Rules

1. **An AI train lives by the rules of the player**: same track, signals, interlocking and speed limits.
2. **One simulation from start to end.** A train never changes to another version on the way, so it cannot stop because of such a change.
3. **The author of a train chooses its AI version**, in the file of the train. The game measures nothing and forces nothing.
4. **Services are written, times are computed.** A file says which trains exist and how often. The planner makes the timetable.
5. **No train appears or vanishes in front of the player**, but for the removal of a deadlock, see below. That is a stopgap, and the goal is none at all.
6. **The interlocking stays the only judge of safety.** A mistake of the dispatcher may cost a delay, never a collision.

## Scope

In: passenger trains, all with the Z 27500, the only one ready today. They go there and back by changing cab.

Left out: freight, which comes with its rolling stock, TGV, depots, breakdowns, passengers, and taking over an AI train.

## Audit

The state before this work. Measured on 2026-12-30 with a throwaway program, on the 304 km of `avignon_narbonne`, in a release build.

### Cost of many trains

One step of 10,000 µs, signals included:

| Trains | AI version of the Z 27500 | All its systems |
|---|---|---|
| 1 | 2.8 µs | 3.1 µs |
| 10 | 21 µs | 24 µs |
| 30 | 70 µs | 79 µs |
| 60 | 138 µs | 162 µs |

- 60 trains take 1.4 % of a core. **A third, even simpler version for far trains is not worth it.** To look at again with hundreds of trains or long freight trains.
- **The signals are what costs.** Each time a train changes section, the aspects of the whole line are computed again: steps of 1 to 3 ms. Only those near the change should be.
- Drawing and sounds of many trains were not measured. Every vehicle is placed and lit today, however far.

### Deadlocks

Trains that go at random from one big station to another for 4 hours, given their way as today, in the order of their numbers. Harder than a real timetable, on purpose.

| Trains | Platform | Stuck at the end |
|---|---|---|
| 1 | any | 0, in 2 runs |
| 10 | any | 7 and 8 |
| 10 | a free one | 8 and 8 |
| 14 and 16 | a free one | 7 and 13 |
| 20 | any | 19 and 19 |

**A free platform at the end is not enough.** Trains also block one another on the way and at the entrance of stations. The dispatcher is the heart of this stage.

### The method, tried before the plan starts

Tried on 2026-12-30 in a throwaway copy of the simulation, about 165 lines, on the same runs as the deadlocks above: random trips between big stations, 4 hours, real interlocking.

| Trains | Stuck, as today | Stuck, with the order kept | Arrivals, as today | Arrivals, with the order kept |
|---|---|---|---|---|
| 10, 2 runs | 8 and 8 | 0 and 0 | 17 and 18 | 46 and 55 |
| 14 | 7 | 0 | 28 | 81 |
| 16 | 13 | 0 | 25 | 102 |

- **16 more runs with breakdowns**, 10 to 17 trains, one of them stopped for 15 minutes every 20 minutes: no deadlock. One train still waited at the end of its run, and left when the run went on.
- **A plan takes 2 to 5 ms**, all the platforms of the destination included, and 30 ms at most on a busy computer.
- **20 trains could not all be placed**, 17 at most. The real driver, the player, stops at small stations and a real timetable were not tried.

What the real version must do, learnt there:

1. **Look at what is held now, not only at the plan.** A train ahead of its times takes its way early. Planned as if it had not, another train is put before it, and both wait for ever.
2. **A last platform belongs to one train.** Two trains that end at the same one lock everything behind them.
3. **Say who waits for whom.** One line per train that waits, with the section and the train it waits for, found each fault in one run. To keep, for the control API and the map.
4. **Swap late trains.** Without it nobody is stuck, but some trains waited up to 95 minutes behind a late one.
5. **Trains with no free platform at their destination** ask again and again. The timetable has to give them one, or a place to wait.

### A train created at speed

A Z 27500 created at 60 or 140 km/h goes on without a jolt, with both versions: no safety braking, full effort after 1 to 2 s. So the trains of the timetable can be placed on the move when a trip starts. Not tried with a WASM train.

## Design

### AI driver

It moves the common controls (power, brake, direction, doors, lights), like a player. It looks at the next signals, the limits ahead and the next stop, and keeps a braking curve for the nearest of them. It drives a little slower than the timetable allows, to have time to make up.

The timetable comes from the same accelerations as today in `timetable.rs`. Gate A compares both.

### The AI version of a train

Each vehicle file with code gets one more entry:

| `ai_simulation` | Who simulates the vehicle when the AI drives |
|---|---|
| `Own`, the default | The code of the author, told that the AI drives: it can leave out what it wants |
| `Simple` | The simple version of the game, from the `equipment` of the file |

- `Simple` without `equipment` is an error of the train, shown in the launcher.
- A heavy train left on `Own` slows the game down. The guide for authors says so, and how to read the cost of a train.
- With `Simple`, the common animations and sounds work. An animation driven by a value of the author stays still.
- The Z 27500 uses `Simple`, and its own code no longer has to choose.

### Dispatcher

Today a train takes its way as soon as it is free, whatever comes after. From now on, **every section of track has an agreed order of trains, and nobody jumps the queue**.

1. **The plan gives the order.** Trains are planned one after the other. Each one looks for the earliest way through the free time slots of the sections, around those already planned **and what every train holds at that moment**. So a complete solution exists before anything moves.
2. **A train gets a route only when its turn has come on all its sections**: every train due there before it has left them. A late train delays others, but cannot lock them, since the order itself has no loop.
3. **Late trains**: the dispatcher may swap two trains, or give another platform. It keeps the change only if the new order still has no loop and costs less delay in all. Only the trains that share a section with the late one are planned again.
4. **Where a train stops for good counts too.** Its last platform is for it alone, and the others are planned around it.
5. **Who goes first**: the choice that costs the least delay in all. The player counts like the others.

Points to watch:

- A route holds several sections at once. The search for loops works on whole routes, not on single sections.
- A new trip of the player is one more train in the plan. A player who passes a closed signal or stops for long forces a new plan from where the trains stand, and one may not exist.
- Trains that follow one another on the same track only need their order, and stay apart by the signals.

**When a deadlock still happens**: trains that wait for one another for 5 minutes. The dispatcher writes down who, where and why, then removes one train: never that of the player, and one out of sight. If the player sees them all, it waits until one is out of sight. Each removal counts as a fault to fix, and gate B wants none.

### Where these ideas come from

Searched on 2026-12-30. Ideas only: no code was read or copied.

| Source | What it gives | For us |
|---|---|---|
| [Li and others, winners of the 2020 Flatland challenge](https://par.nsf.gov/servlets/purl/10296532), main parts read | Trains planned one after the other in free time slots. Then the order in which they visit each place is kept, whatever the delays, so that no deadlock can come. Only the trains touched by a breakdown are planned again, within 3 s. Up to 3,256 trains | **The base of the dispatcher.** Differences: their trains fill one cell and vanish on arrival, ours are long and stay |
| [Doshi and others, 2024](https://www.ijcai.org/proceedings/2024/641), main parts read | An exact and very fast test: no deadlock is coming when every full place leads, from next stop to next stop, to a place with room | Not as it is: it takes the tracks of a place as interchangeable, and at least two everywhere. Ours have a usual direction, and each train its own track. Possible second check |
| [OSRD, by SNCF Réseau](https://github.com/OpenRailAssociation/osrd), project page read | A last-minute train is added without moving the others | The journey asked for by the player |
| [Factorio](https://wiki.factorio.com/Rail_chain_signal) and [OpenTTD](https://wiki.openttd.org/en/Manual/Signals), manuals read | Do not enter unless you can leave. A train never waits on a junction | Kept: routes end at places where a train can wait |
| [Open Rails manual](https://github.com/openrails/openrails/blob/1.5.1/Source/Documentation/Manual/operation.rst), read in part | Looks for trains that meet head-on, two by two, and makes them cross at a passing loop | Not enough for loops of three trains or more |

Not found: the French rules on who goes first between kinds of trains. All ours are of one kind for now.

### Timetable

- A file of services per route: stations served, frequency, hours. For example one stopping train per hour between Avignon and Narbonne.
- The planner of the dispatcher places them one by one: times, platforms, and the next departure of each arriving train.
- The same date and settings always give the same timetable.
- When a trip starts, each train is put where its timetable says for that hour, moving or at a platform.
- A journey asked for by the player goes through the same planner. The screen for it comes later.

First target: about one train per hour in each direction, to adjust.

### Threads

| Part | Where | Why |
|---|---|---|
| Planner and dispatcher | Their own thread, on a copy of the state | A long search must never hold a frame. Their answers are applied at a step known in advance, so that the same situation gives the same result |
| Interlocking and signals | In the simulation step | They must be right at once. They get cheaper instead, see the audit |
| Trains | One after the other, for now | 60 trains cost 138 µs: waking a pool each step would eat much of the gain |

A pool of threads for the trains is easy to add later, since each one is simulated apart from the others. It becomes useful with heavy trains made by others.

### Drawing and sound

Vehicles are placed and drawn only near the camera. Sounds come from the nearest trains only. Distances to be chosen on measures.

## Where it is

| Part | File |
|---|---|
| AI driver | `railer-sim/src/ai_driver.rs` |
| Order of the trains, search of a run, times worked out again | `railer-sim/src/signals/dispatcher/` |
| Searches on a copy of the world, and their thread | `planning.rs`, `planning_thread.rs` |
| Waits, deadlocks, timetables | `traffic.rs` |
| Services of a route | `format/services.rs`, `content/routes/<route>/services.ron` |
| Trains of a day: placed, given their next departure, taken away | `day_traffic.rs` |

Two tools run it without the game, at about a thousand times the speed of the clock:

```sh
cargo run --release -p railer-sim --example traffic_day -- avignon_narbonne 5 20 breakdowns
cargo run --release -p railer-sim --example traffic_run -- 20 4 1 breakdowns bad_player
```

## What was checked

On 2026-12-30, in the simulation:

- **Random trips**, 36 runs of 4 hours with 10 or 20 trains, breakdowns and a bad player: no train stuck nor removed without the bad player. With one who passes closed signals and stops nose to nose with others, a few trains had to be removed.
- **Whole days** of `avignon_narbonne`, 5:00 to 1:00, up to 17 trains: nobody removed, no closed signal passed, 1 to 2 minutes late on average, 3 to 4 with breakdowns.
- The same situation gives the same result twice.
- A step costs 12 to 17 µs with 15 trains.

In the game, on `vic_mireval_sete`: a train placed on the move, that arrives on time at the other platform, seen from outside, from the cab and from close by. On `avignon_narbonne`, the map with twelve trains, and 0.2 to 0.3 ms per frame for the whole simulation with them, in a development build.

Known limits:

- **About one departure in ten is given up at busy hours**, for want of a free platform at Montpellier, Cerbère and Port-Bou.
- A player without a trip who stands on the line keeps everybody waiting: nobody is removed for that.
- A late train may keep another one waiting for more than 30 minutes with random trips. Not seen with the services.
- Only one service has a sourced frequency, see `services.ron`.
- Not checked: the sounds of the other trains, by ear.

## How we work on it

As for the [persistent world](PERSISTENT_WORLD.md#how-we-work-on-it): simulation first, the game only for what must be seen, never on `avignon_narbonne`, tests only when necessary, Sonnet and Haiku write, the orchestrator builds and checks.

## Roadmap

![Gantt chart of the AI traffic](roadmap/traffic_gantt.svg)

<!-- generated:summary -->
| Measure | Value |
|---|---|
| Tasks done | 25 of 26, gates included |
| Work left, one task after the other | 0h09 |
| Work left, with 3 agents in parallel | 0h09 |
| Lower limit, with unlimited agents | 0h09 |
<!-- end:summary -->

Times are the working time of Claude, builds included, and do not count waiting for the user. The dispatcher (stage B) is the least certain: expect several rounds.

### What each gate checks

| Gate | Without the game | In the game |
|---|---|---|
| A | One train there and back on `vic_mireval_sete`: right stops, no closed signal passed, times within 5 % of the timetable | Nothing |
| B | The deadlock runs again with the real driver, 20 trains, breakdowns, and a player who stops, passes a closed signal or changes trip: nobody stuck, nobody removed. No wait over 30 minutes behind a late train. Cost of a step | Nothing |
| C | A whole day on `avignon_narbonne`, then again with delays given on purpose | Nothing |
| D | Nothing | `vic_mireval_sete`: meet a train, follow one, find one at a platform. Frame times with and without traffic |
| E | Nothing | The map against its mockup, then the whole of "Done when" |

### Critical path

<!-- generated:critical -->
| Task | What | Starts | Lasts |
|---|---|---|---|
| **GE** | GATE E: everything together | 0h00 | 0h09 |
<!-- end:critical -->

### Tasks

<!-- generated:tasks -->
### Stage A: One AI train

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **A1** | AI driver: signals, limits, stops, doors | done | Sonnet, sim | nothing | - | - | - |
| **A2** | AI version chosen in the train file | done | Haiku, formats | nothing | - | - | - |
| **A3** | One trip after the other, there and back | done | Sonnet, sim | A1 | - | - | - |
| **GA** | GATE A: one AI train alone, no game | done | Gate | A2, A3 | - | - | - |

### Stage B: Dispatcher

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **B1** | Free time slots of each section and platform | done | Sonnet, sim | GA | - | - | - |
| **B2** | Aspects computed again only near a change | done | Sonnet, signals | GA | - | - | - |
| **B3** | Planner: around the plan and what is held now | done | Sonnet, sim | B1 | - | - | - |
| **B4** | Order of trains kept, route given at its turn | done | Sonnet, signals | B3 | - | - | - |
| **B5** | Who waits for whom, one train removed at worst | done | Sonnet, sim | B4 | - | - | - |
| **B6** | Late trains: swap order or change platform | done | Sonnet, sim | B4 | - | - | - |
| **GB** | GATE B: breakdowns and a bad player, none stuck | done | Gate | B2, B5, B6 | - | - | - |

### Stage C: Timetable

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **C1** | Real frequencies of the line | done | Haiku, research | nothing | - | - | - |
| **C2** | File of services, one per line | done | Sonnet, sim | GA | - | - | - |
| **C3** | Day of traffic, a last platform for each train | done | Sonnet, sim | C2, GB | - | - | - |
| **C4** | Trains in place at the hour of the start | done | Sonnet, sim | C3 | - | - | - |
| **C5** | Dispatcher and planner on their own thread | done | Sonnet, sim | C3 | - | - | - |
| **GC** | GATE C: a whole day, no game | done | Gate | C1, C4, C5 | - | - | - |

### Stage D: In the game

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **D1** | Traffic in the simulation of the game | done | Sonnet, play | GC | - | - | - |
| **D2** | Far trains not drawn, sounds of near ones | done | Sonnet, play | GC | - | - | - |
| **D3** | Commands to read and set the traffic | done | Haiku, API | D1 | - | - | - |
| **D4** | Mockup: traffic choice in the launcher | done | Orchestrator | nothing | - | - | - |
| **D5** | Traffic choice in the launcher | done | Sonnet, interface | D4, D1 | - | - | - |
| **GD** | GATE D: meet, follow and wait for trains | done | Gate | D2, D3, D5 | - | - | - |

### Stage E: Live map

| Task | What | Status | Stream | After | Starts | Lasts | Can wait |
|---|---|---|---|---|---|---|---|
| **E1** | Mockup: live map of the trains | done | Orchestrator | GB | - | - | - |
| **E2** | Live map | done | Sonnet, interface | E1, D1 | - | - | - |
| **GE** | GATE E: everything together | **in progress** | Gate | E2, GD | 0h00 | 0h09 | **critical** |
<!-- end:tasks -->

### What is needed from the user

<!-- generated:inputs -->
| Input | What | Needed by | Without it |
|---|---|---|---|
| **U1** | Approval of the launcher mockup | D5, passed: still welcome | The traffic is only set by the control API |
| **U2** | Approval of the map mockup | E2, passed: still welcome | No map: the traffic is read by the control API |
<!-- end:inputs -->

## Updating this roadmap

Edit [roadmap/traffic_tasks.json](roadmap/traffic_tasks.json), then run `python docs/roadmap/build_roadmap.py traffic_tasks.json`.
