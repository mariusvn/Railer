# Railer: roadmap

What is left, in order. The [plan](PLAN.md) says why and how, and git keeps what was done.

**Now: the career by hand**, see [PLAN.md](PLAN.md#career). Nothing of it is written. The plan waits for the agreement of the user, then the work goes in a branch.

## The career

Claude writes H1 to H4 alone, in one go and in a branch. **The user drives once it is all there**, then the tweaks follow.

| Step | What the player can do at the end |
|---|---|
| H1. Switches by hand | Drive anywhere by setting the switches on the map, without any other train nor wait |
| H2. Contracts and pay | Do a freight contract and a passenger one, and lose money by driving badly |
| H3. First person | Walk, climb into a cab, couple by hand |
| H4. A second yard | Sort wagons at both ends of a trip |
| H5. Events on the line | Be surprised at speed |
| Later | Scenery trains, goods with their weight, licences, more yards |

![Gantt chart of the career](roadmap/career_gantt.svg)

<!-- generated:times -->
| Step | Starts at | Written at |
|---|---|---|
| H1. Switches by hand | 0 min | 22 min |
| H2. Contracts and pay | 0 min | 23 min |
| H3. First person | 2 min | 24 min |
| H4. A second yard | 0 min | 25 min |
| **Assembled, built and tested once** | 25 min | **45 min** |
<!-- end:times -->

Working time of Claude, an estimate from earlier work, that can be wrong by a factor of two. First person is the least certain. The drive of the user comes after.

The chart and the tables come from [career.json](roadmap/career.json), with `python docs/roadmap/build_roadmap.py`.

### What runs in parallel

<!-- generated:agents -->
| Agents at once | Lasts |
|---|---|
| 1 | 2h20 |
| 2 | 1h21 |
| 3 | 1h01 |
| 4 | 51 min |
| 5 | 45 min |
| 6 | 44 min |
| 7 | 44 min |
| 8 | 44 min |
<!-- end:agents -->

- **The four steps are one work site.** None waits for another one: a task starts as soon as what it needs is written.
- **Two tasks that change the same files follow one another.** This and the longest chain of tasks give the shortest time: past 5 agents, almost nothing is gained.
- **The orchestrator reviews and assembles all along**, and only compiles at the end: one pass of build, tests, lints and game. Building in between would only slow the agents down.
- **At any time beside**: the small locomotive, once its series is chosen, and the models of Narbonne - Port-Bou.
- **The user leaves `track.ron` and `yard.ron` alone** until the end.

What this way of working risks: a mistake at the start is only seen at the end, and the feel of the switches is not known before the first person is written.

### H1. Switches by hand

<!-- generated:H1 -->
| Task | What | Where | After | Lasts |
|---|---|---|---|---|
| 1 | The functions that the crates will call from one another, for the four steps, written empty, so that all the rest starts at once | one line in each crate |  | 4 min |
| 2 | A world without dispatcher, route nor permission to depart. A switch thrown, refused under a vehicle, moved by itself from a branch | signals/ | 1 | 4 min |
| 3 | The way by the switches as they stand, from both ends of a train | track/path.rs | 1 | 3 min |
| 4 | The five cases of the signals, with the end of a track as a new condition of the rules | signals/, format/signalling.rs, france.ron | 2 | 3 min |
| 5 | The train takes its new way while it runs, with its speed limits and what its speed control knows | world.rs, trip.rs, modules/ | 2, 3 | 5 min |
| 6 | A company without traffic, automatic ways, black screen nor fast forward. Free drive keeps them | railer-play/simulation.rs, railer-game/company.rs | 1 | 4 min |
| 7 | Switches drawn and clicked, in colour off the main line. Dead ends and lengths of the tracks | traffic_map.rs, line_map.rs | 1 | 4 min |
| 8 | The line of the way by the present switches, ahead and behind | traffic_map_route.rs | 1 | 3 min |
| 9 | Commands to read and throw a switch | control/commands.rs | 1 | 2 min |
| 10 | A switch thrown ahead, behind, under a train and from a branch. Wagons coupled past a signal | tests/switches_by_hand.rs | 4, 5 | 3 min |
<!-- end:H1 -->

Companies made before are not kept.

### H2. Contracts and pay

<!-- generated:H2 -->
| Task | What | Where | After | Lasts |
|---|---|---|---|---|
| 1 | Site, letter and number of each track, and the ones kept to run round | format/yard.rs, yard.ron |  | 2 min |
| 2 | Type and number of each wagon, for life | train/, format/vehicle.rs |  | 2 min |
| 3 | The gauge and its causes in one table: braking, shocks, curves | railer-sim/trip_report.rs |  | 4 min |
| 4 | Wagons by number to a named track, up to 60 km, several rakes in one siding, handed in by the player. No more wagons owned | mission.rs | H1.1, 1, 2 | 5 min |
| 5 | Stations in order, no timetable, any platform, handed in by the player | mission.rs | 4 | 4 min |
| 6 | The new sum and its smallest amount, first prices | economy.rs |  | 2 min |
| 7 | Lent train from Montpellier to Nîmes. A shop with only what pulls | railer-game/company.rs, shop.ron | H1.1, H1.6 | 4 min |
| 8 | A colour per contract, numbers, names of the tracks, button to hand in that says what is missing | traffic_map_contracts.rs, traffic_map.rs | H1.1, H1.7 | 5 min |
| 9 | Each loss shown with its cause, condition and pay in the report | status_bar.rs, railer-interface/trip_report.rs | 3 | 3 min |
| 10 | Commands to read the contracts, take one and hand it in | control/commands.rs | H1.1, H1.9 | 2 min |
| 11 | What served the first career only is deleted. One test per cause of damage, one that the legal speed never hurts, one contract from end to end | mission.rs, tests/ | 5, 6, 7, 12, H1.10 | 5 min |
| 12 | A train that runs into the end of its track sends a shock, as against wagons | modules/ | 3, H1.5 | 2 min |
<!-- end:H2 -->

The thresholds and prices are first guesses, to be set when the user drives.

### H3. First person

<!-- generated:H3 -->
| Task | What | Where | After | Lasts |
|---|---|---|---|---|
| 1 | What is shown on foot. Judged by the user at the end, with the rest | docs/ui-mockups/ |  | 4 min |
| 2 | Walk on the ground and the platforms, without going through vehicles | railer-play/walking.rs, cameras.rs, input.rs | H1.1 | 8 min |
| 3 | The number of each wagon on its sides | sign_painter.rs, railer-renderer | H2.2 | 5 min |
| 4 | A sign with its name at the entrance of each named track | scenery_objects.rs | H2.1 | 4 min |
| 5 | Climb in and out of any cab, the train left with its brakes applied | railer-game/on_foot.rs, railer-play/simulation.rs | 2, H1.6 | 5 min |
| 6 | Couple and uncouple between two buffers | railer-game/on_foot.rs, railer-play/simulation.rs | 5, H1.6 | 4 min |
| 7 | The approved mockup | railer-interface/on_foot.rs | 1 | 3 min |
| 8 | Commands to walk, climb and couple | control/commands.rs | H1.1, 2, H1.9, H2.10 | 2 min |
<!-- end:H3 -->

The [plan](PLAN.md#first-person) says what it leaves out.

### H4. A second yard

The **Prés-d'Arènes**, south of Montpellier: a real yard whose dozen tracks are already laid, about 55 km from the depot of Nîmes. It opens towards Sète.

<!-- generated:H4 -->
| Task | What | Where | After | Lasts |
|---|---|---|---|---|
| 1 | Its switches, signals, lengths, and how a train from Nîmes gets in | reading only |  | 3 min |
| 2 | What the look finds: switches, joins, limits, a run-round track | track.ron | 1 | 6 min |
| 3 | Names of its tracks, and wagons that stand there | yard.ron | 1, H2.1 | 2 min |
| 4 | From every yard to every other one by its switches, turns back allowed, and a run-round at each | tests/yards.rs | 2, 3, H2.11 | 3 min |
<!-- end:H4 -->

- **Run-round tracks**: one at each yard. The depot of Nîmes has none: the nearest is at its station, 2.5 km away. To be drawn by the user, after their drive.
- Other yards are drawn by the user too, real ones first: Saint-Césaire, Courtine, Perpignan.

### H5. Events on the line

To be designed with the user, after their drive. Not in the chart.

## Beside the career

Independent of it, and of one another.

| Work | What is left |
|---|---|
| After v0.1 | Released on 2026-12-31. Performance on a mid-range card is still to be measured |
| Rolling stock | A small locomotive, then Corail coaches, Régio 2N, Régiolis. A data sheet and photos before each model |
| Narbonne - Port-Bou | Every model: stations, bridges, tunnel mouths, 21 level crossings |
| Rest of the line | Ordinary bridges outside Nîmes - Avignon, churches and other objects of the [surveys](survey/). Generated structures are ready to be placed |
| Depot of Nîmes | Its two turntables, and the switch of track 457 that opens on a stub |
| Traffic of the free drive | Fewer departures given up at busy hours. A train at its platform that holds its way only shortly before it leaves |

## Needed from the user

| What | For |
|---|---|
| A yes to the plan | H1 to H4 |
| A drive once all is written, with mouse and ears | The tweaks, then H5 |
| The series of the small locomotive. BB 63500 proposed | Its model |
| Run-round tracks and yards, in the editor | H4 |
| A test on a mid-range graphics card | The next version |
| Permissions from SNCF, the Region and Alstom, or neutral liveries | Future releases |
| Photos: the breaker cabinet of a Z 27500, and those listed at the end of each survey | Models |
| Recordings of a real train, or permission to use some | Sounds, synthesised today |
| Agreement to delete the old terrain in `content-packs/replaced/` | Disk space |

## How we work

1. **Simulation first**, tested without the game. The game only for what must be seen, on `test_yard` or `vic_mireval_sete` rather than the whole line.
2. **Agents write, the orchestrator compiles, tests and launches.** Each agent has its own files.
3. **One big check at the end of the work site**: build, tests, lints, game driven through the control API.
