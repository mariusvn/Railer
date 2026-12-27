# Signals

Stage 8 of the [plan](PLAN.md): import, block sections, routes, interlocking, speeds and on-board speed control. This page is the contract between the simulation, the import, the models, the rendering and the interface.

Everything here is our own implementation from public descriptions. No code is copied from GPL or AGPL projects.

## What the line has

From the SNCF copy of September 2018 (`sncf_signals_2018` in `content/sources/france.ron`), between KP 90 and 106 of line 810000. Increasing kilometre points go to Sète.

| Code | Meaning | Count | In the game |
|---|---|---|---|
| `S` | Automatic block signal (semaphore) | 13 | signal |
| `CARRE` | Protected stop signal, before switches | 29 | signal |
| `CV` | Violet stop signal of the sidings | 8 | signal |
| `GA` | Stop board of the Foch bridge | 2 | sign |
| `TIV D FIXE`, `TIV D MOB`, `Z`, `R`, `TIV R MOB`, `TIVD ...` | Speed: announcement, start, end | about 60 | signs |
| `CHEVRON`, `G`, `BP ...`, `CC ...`, others | Pantograph, coasting, stopping marks | the rest | signs, those that have a known plate |

- Blocks are 1.5 to 2.4 km long in the open line. Between Vic-Mireval and KP 98 both tracks are signalled in both directions (IPCS): signals for the usual direction stand on the left, those for the other direction on the right.
- From KP 98.7 most signals are above the tracks, on gantries.
- At Sète, the entrance signals are at KP 103.522, those at the end of the platforms at KP 104.686 (towards Béziers) and 104.184 (towards Montpellier).

## In `track.ron`

Two lists, empty when missing, so that older routes load. Signals and signs are attached to a segment and a distance, like speed limits: cutting a segment moves none.

```
signals: [
    (id: 12, name: "C733", kind: ProtectedStop, segment: 14, distance: 8021.4, direction: Forward, mount: Above),
],
signs: [
    (id: 40, kind: SpeedAnnounced, value: Some(90), segment: 14, distance: 9120.0, direction: Forward, mount: Left),
],
```

- `kind` of a signal: `Block` (S), `ProtectedStop` (CARRE), `Shunting` (CV).
- `direction`: that of the trains that obey it, along the segment (`Forward` from its start to its end).
- `mount`: `Left`, `Right` or `Above`, seen by the driver.
- `shows_reduced_speed: Option<30 | 60>`: the signal has the lamps for R 30 or R 60 and their reminder. Missing: it does not.
- `kind` of a sign: `SpeedAnnounced`, `SpeedStarts`, `SpeedEnds`, `ZoneStarts` (Z), `ZoneEnds` (R), `StopBoard` (GA), `PantographDown`..., `KilometrePost`, or `Plate(text)`. The list belongs to `railer-sim/src/format/track.rs`.

## Rules of a country

`content/signalling/france.ron` holds what depends on the country, so that another one is another file:

- the **aspects**: name, lamps lit, steady or flashing, and what they ask of the driver: `stop`, speed at the signal, speed to reach at the next one, whether the next one may be closed;
- the **rules** that choose an aspect, tried in order. Each has conditions, all needed: `route` (`closed`, `set`), `block` (`free`, `occupied`), `next` (names of aspects of the next signal), `diverging_speed` (at most), `next_is_short` (the next block is shorter than the braking distance), `kind` of signal;
- the time a switch takes to move, the time a route is held after a change of mind.

French aspects of the first version: carré, violet carré, sémaphore, avertissement, avertissement clignotant, ralentissement 30 and 60, rappel 30 and 60, voie libre, manœuvre (white). Green flashing only exists above 160 km/h.

## Simulation (`railer-sim`, folder `signals/`)

1. **Detection sections** are computed when the track loads: the track is cut at each signal and around each switch, up to its fouling point. A section is occupied when any part of a train, buffers included, stands on it. Nothing depends on the frame rate: occupation comes from the position of the trains at each step.
2. **Block**: from a signal to the next stop signal of the same direction, along the route that is set.
3. **Routes** go from one `ProtectedStop` or `Shunting` signal to the next one, by a given position of each switch. A route can be set when all its sections are free, no other route holds them, and none holds a switch in the other position.
4. **Interlocking**: setting a route moves its switches (a few seconds), then locks them. An occupied or locked switch never moves. Sections are released one by one behind the train. A signal opens only once its route is locked, and closes as soon as the first axle passes it.
5. **Aspects** are computed from the farthest signal back to the nearest, with the rules of the country.
6. **Dispatcher of the player**: routes along the path of the trip are requested ahead of the train, early enough to never slow it down when the way is free. The signal at the end of the platform of the destination stays closed. An intermediate stop does not close anything.
7. **Events**, sent like the others when an axle crosses the place: `SignalPassed { train, signal, aspect }` with the aspect seen by the first axle, `SwitchMoved`, `RouteSet`.

Without signals in the file, everything behaves as before: no route, no limit, switches follow the path of the train.

### On board

Two pieces of equipment in `vehicle.ron`, independent from the country rules except for the meaning of the aspects:

- `SignalRepetition`: passing a signal that is not clear lights the lamp LS(SF) and sounds; the driver has a few seconds to press the acknowledge button (it already exists), otherwise emergency braking.
- `SpeedControl` (KVB): knows only what it read at the last balises, that is when passing signals and speed signs. Keeps the current speed limit, the next target and its distance, and a braking curve for the train. Above the limit by a small margin: alarm. By a larger one, or a closed carré passed: emergency braking until the train stops. Its display is that of the real console.

Both can be isolated by a trip option, for a relaxed game.

### API for the others

```
world.signalling: Signalling
Signalling::aspect(SignalId) -> &Aspect            // name, lamps, meaning
Signalling::switch_position(NodeId) -> SwitchState // position, moving share from 0 to 1, locked
Signalling::next_signal(path, front_distance) -> Option<(SignalId, metres)>
Train: signal_repetition(), speed_control()        // states to show and to hear
```

## Models, light, sound

- Models from photos of the real signals: targets with 3, 5, 7 or 9 lamps, violet dwarf signals, masts, gantries over 2 to 4 tracks, plates (Nf, F, PR, A, number), speed signs, crocodile and balises in the track.
- Each lamp is a node or a material `lamp_<name>`, switched by the aspect. Names of the lamps, from the rules file: `red_1`, `red_2`, `yellow_1`, `yellow_2`, `green`, `white`, `violet`, `eyelet` (small red or white lamp of a carré).
- A signal lamp must be read from 1 km by day and from farther by night: it never gets smaller than about a pixel and a half on screen, and dims slowly as real ones do when a filament warms up. Flashing: about one second.
- Sounds: repetition of a closed signal, alarm and beeps of the speed control.

## Interface

New screens and panels start with a mockup in `docs/ui-mockups/`, approved by the user: next signal in the driving display, screen of the speed control in the cab, message after passing a closed signal, tool and panel of the editor.

## Import

`sncf_signals_2018` already exists as a source. Points are put on the right track with `nom_voie` (V1, V2, A, D), the kilometre point and the position, then written in `signals` and `signs`. What was checked on photos or on OpenStreetMap since 2018 can be corrected in the editor.
