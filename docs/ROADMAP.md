# Railer: roadmap

What is left, in order. The [plan](PLAN.md) says why and how, and git keeps what was done.

**Now: the user drives the career, then the tweaks.** They asked on 2026-12-31 for everything to be written first.

## The career

Written: C1 to C5, see the [chart](roadmap/career_gantt.svg) and [career.json](roadmap/career.json).

Seen in the game, through the control API: menu, new company, contract with a lent train, black screen, cab, end of a service with its report and pay, back on the map, company continued, purchases, locomotive boarded, two freight contracts, route to the exit of the depot, fast forward, unstuck.

Only tested in the simulation: two rakes pulled and left for two contracts, goods in own wagons, wagons put back, a save in the middle.

**To judge by the user**, never seen or heard:

1. The map with the mouse: colours of the way under the pointer, train drawn at its arrival, popup, badges, tabs, depot.
2. Coupling and leaving wagons by hand, with the map alone.
3. Fast forward: its speed, and what stops it.
4. Prices and pay: the first purchase takes about 7 hours with lent trains.
5. Sounds of all that is new.

**Tweaks already known**:

- The texts of a contract are cut when they are long, and a move inside a yard says `0 km`.
- Wagons fill the list of trains.
- A lent contract two hours ahead keeps the screen black for a while. Escape cancels it.

## Beside the career

Independent of it, and of one another.

| Work | What is left |
|---|---|
| After v0.1 | Released on 2026-12-31. Performance on a mid-range card is still to be measured |
| Rolling stock | A small locomotive, then Corail coaches, Régio 2N, Régiolis. A data sheet and photos before each model |
| Narbonne - Port-Bou | Every model: stations, bridges, tunnel mouths, 21 level crossings |
| Rest of the line | Ordinary bridges outside Nîmes - Avignon, churches and other objects of the [surveys](survey/), more yards. Generated structures are ready to be placed |
| Depot of Nîmes | Its two turntables, and the switch of track 457 that opens on a stub |
| Traffic | Fewer departures given up at busy hours. A train at its platform that holds its way only shortly before it leaves |

## Needed from the user

| What | For |
|---|---|
| A drive, with mouse and ears. Sounds and gamepad are never checked otherwise | The career |
| The series of the small locomotive | Its model |
| A test on a mid-range graphics card | The next version |
| Permissions from SNCF, the Region and Alstom, or neutral liveries | Future releases |
| Photos: the breaker cabinet of a Z 27500, and those listed at the end of each survey | Models |
| Recordings of a real train, or permission to use some | Sounds, synthesised today |
| Agreement to delete the old terrain in `content-packs/replaced/` | Disk space |

## How we work

1. **Simulation first**, tested without the game. The game only for what must be seen, on `test_yard` or `vic_mireval_sete` rather than the whole line.
2. **Agents write, the orchestrator compiles, tests and launches.** Each agent has its own files.
3. **One big check at the end of a step**: build, tests, lints, game driven through the control API.
4. **The career goes on without waiting for the user.** What only they can judge is listed for their drive at the end.
