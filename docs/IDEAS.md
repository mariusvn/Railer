# Ideas for the future

What the game could become after the classic simulator. Nothing here is decided or scheduled: the work agreed on is in [PLAN.md](PLAN.md). The point of this page is to remember the ideas, and to avoid choices that would block them.

## Why

Most train simulators have no progression. You choose a trip, you drive it, and nothing is left of it. Derail Valley has one, but in a style of its own that is not the one wanted here. The model is Euro Truck Simulator 2: drive, earn, buy, go farther.

## Career

- Missions, passengers or freight, that pay.
- Money buys rolling stock.
- The pay could depend on the driving: on time, smooth, few safety stops, little energy.
- A mission is a train of the timetable that the player drives instead of the AI.
- A career is saved, with the state of the world.

## A network instead of a line

- Several lines that meet, with stations, yards and depots, rather than one way from A to B.
- The player chooses where to go from where the train stands.
- Any movement is asked for, even running empty: the game has to know the way to set the switches.

## Living traffic

- The timetable is worked out on request, around the trains that already run.
- No train appears or vanishes in front of the player. They enter and leave at the edges of the network, or in depots.
- A delay spreads to the other trains.
- Frequencies by line and by kind of train, such as one regional train per hour and freight at night, with fixed timetables for scenarios.

## Out of the cab

- Leave the seat, walk through the train, step down on the platform.
- Change cab on foot instead of the present fade.
- Take another train.

## Rolling stock

- Many different trains, for passengers and freight: without them, buying makes no sense and the traffic all looks the same.

## What it needs first

| Need | For | State |
|---|---|---|
| World that outlives the trips, next trip, cab change | Everything | Done, see [PERSISTENT_WORLD.md](PERSISTENT_WORLD.md) |
| AI driver, dispatcher, generated timetables | Living traffic, missions | Done, see [TRAFFIC.md](TRAFFIC.md) |
| Missions taken in the world that runs, and the list of those done | Career | Done, see [MISSIONS.md](MISSIONS.md). No money yet |
| Depots, and edges where trains enter | Living traffic | Not planned. For now trains appear and leave out of sight of the player |
| Coupling and uncoupling | Freight: a locomotive has to go round its wagons | Done, see [MISSIONS.md](MISSIONS.md) |
| Save and resume | Career | Done, see [MISSIONS.md](MISSIONS.md) |
| More rolling stock | Career, varied traffic | Stage 11 |
| Track loaded by areas, not the whole route at once | Large network | Not planned |
| Interiors, collisions, a walking character | Out of the cab | Not planned |

## Open questions

- Where does the network grow first from Avignon - Port-Bou?
- Real distances take real time: does a long mission need a way to skip or speed up a part of it?
- Is there a free mode beside the career, with every train available?
