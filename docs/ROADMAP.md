# Railer: roadmap

What is left, in order. The [plan](PLAN.md) says why and how, and git keeps what was done.

**Now: the user drives the career by hand**, then the tweaks. All that is written is in `main`: the career (H1 to H4), the seven trains, the [passengers and the road traffic](roadmap/living_line.md), and the network up to N4.

## The career

Written: H1 switches by hand, H2 contracts and pay, H3 first person, H4 the yard of the Prés-d'Arènes. See the [plan](PLAN.md#career), and [career.json](roadmap/career.json) for the tasks.

Seen in the game, through the control API: new company in its lent train, map with the present way, locomotive boarded, two contracts taken, a switch thrown while the train runs, leaving a cab, numbers on the wagons, signs and tracks of the new yard.

Only tested in the simulation: wagons coupled past a signal, end of the track, switch met from a branch, each cause of damage, a freight contract from end to end.

**To judge by the user**, never tried:

1. A whole contract with mouse and keys: Nîmes to the Prés-d'Arènes, with the run-round at the station of Nîmes.
2. Walking, climbing in, coupling by hand.
3. The map: size of the switches, colours, names.
4. Thresholds of damage, prices and goods, all first guesses. They are at the top of `load_condition.rs`, `economy.rs` and `goods.rs`.
5. The passenger contract from Montpellier to Nîmes, with its stops.

**Goods**, added on 2027-01-01: weight, price, weakness, and a load that changes where it is handed in. Ten wagons, for the eleven kinds of goods, stand in the yards of the line. A new one brings its own `loads`, see [TRAIN_AUTHORING.md](TRAIN_AUTHORING.md#wagons-and-their-loads), then a consist and a place in `yard.ron`.

**Known limits**:

- The depot of Nîmes has no run-round track: the nearest is at its station, 2.5 km away. To be drawn in the editor.
- The Prés-d'Arènes only opens to the north, and has no signals in its throat. Its loop C1 is the run-round.
- The locomotive bought or boarded at the depot may face a dead end: change cab first.
- Without a company, on foot, only the train of the trip can be boarded.
- The world of a company saved before 2027-01-02 starts again: its money, its trains and its finished contracts stay, and the old file is kept beside the new one.
- What the goods fear is not written in the contract yet.

### H5. Events on the line

The next step, to be designed with the user after their drive.

## The network

Why and how: [plan](PLAN.md#network). In this order, the career before the free drive.

| Step | State |
|---|---|
| N1. Route files cut into squares | Done. `cargo run -p railer-editor --example cut_route -- <route>` cuts a route. The editor still opens all of it, and only writes the files that changed |
| N2. Blocks of track follow the camera, as the ground and the buildings do | Done. Same images, and 1.15 GB of graphics memory instead of 1.64 on the line to Port-Bou, without its content packs |
| N3. Simulation on a moving area | Done. Over 105 km, a train runs the same, step by step, as on the whole track |
| N4. Career on the moving area, map of the network | Done. On the PC, 50 km driven from Narbonne through two changes of area, 15 to 17 ms each. To be tried by the user |
| N5. Free drive: the squares of the trip stay loaded, other trains enter and leave at the edge | To do |
| N6. Editor and content packs by region | To do |

**What N4 does.** A company only reads the area around its train, and the next one behind the game, in a few seconds. Seen in the game: start, save and return, lent train at Narbonne then back in the locomotive of Nîmes, map, search, a switch of Perpignan thrown from Nîmes. The same views with two different areas do not differ more than two images of the same scene. Still whole for each area: the paving, the terrain layers and the list of the ground tiles.

`cut_route` ran on 2027-01-02 on the computer of the user: 523,324 buildings and 59,092 areas of vegetation, the same as before the cut. The passengers and the cars stay through a change of area.

Not in these steps: the voltage is the same for a whole route. It has to be given by section before a line at 25 kV, which also gives tracks without wires.

## Beside the career

Independent of it, and of one another.

| Work | What is left |
|---|---|
| Next release | v0.1.0 came out on 2026-12-31. Before the next one: split the pack of the vehicles, which is over 2 GiB, and pack the route again, since it is now cut. Performance on a mid-range card is still to be measured |
| Passengers and cars | What is not done or not checked is in [living_line.md](roadmap/living_line.md#not-done-or-not-checked) |
| Rolling stock | The range of [PLAN.md](PLAN.md#rolling-stock) is modelled and for sale. Left: pay by the number of seats, tracks without wires, and prices set on real trips |
| Narbonne - Port-Bou | Every model: stations, bridges, tunnel mouths, 21 level crossings |
| Rest of the line | Ordinary bridges outside Nîmes - Avignon, churches and other objects of the [surveys](survey/). Generated structures are ready to be placed |
| Depot of Nîmes | Its two turntables, and the switch of track 457 that opens on a stub |
| Traffic of the free drive | Fewer departures given up at busy hours. A train at its platform that holds its way only shortly before it leaves |

## Needed from the user

| What | For |
|---|---|
| A drive of the career, with mouse and ears | The tweaks, then H5 |
| Run-round tracks and more yards, in the editor | The career |
| A test on a mid-range graphics card | The next version |
| Permissions from SNCF, the Region and Alstom, or neutral liveries | Future releases |
| Photos: the breaker cabinet of a Z 27500, and those listed at the end of each survey | Models |
| Recordings of the real CC 6500, Z 7300, BB 26000 and Z 56300 | Their motors, which come from similar trains |
| Agreement to delete the old terrain in `content-packs/replaced/` | Disk space |

## How we work

1. **Simulation first**, tested without the game. The game only for what must be seen, on `test_yard` or `vic_mireval_sete` rather than the whole line.
2. **Agents write, the orchestrator compiles, tests and launches.** Each agent has its own files.
3. **One big check at the end of the work site**: build, tests, lints, game driven through the control API.
