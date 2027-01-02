# Signals

What the game does with signals: import, block sections, routes, interlocking, speeds and on-board speed control. This page is the contract between the simulation, the import, the models, the rendering and the interface.

Everything here is our own implementation from public descriptions. No code is copied from GPL or AGPL projects.

## What the line has

This is the first section, Vic-Mireval - Sète, on which it was all written. The other routes have their signals too, laid the same way.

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
    (id: 40, kind: SpeedAnnounced(90), segment: 14, distance: 9120.0, direction: Forward, mount: Left),
],
```

- `kind` of a signal: `Block` (S), `ProtectedStop` (CARRE), `Shunting` (CV).
- `direction`: that of the trains that obey it, along the segment (`Forward` from its start to its end, or `Backward`).
- `mount`: `Left`, `Right` or `Above`, seen by the driver.
- `shows_reduced_speed: Some(30)` or `Some(60)`: the signal has the lamps for R 30 or R 60 and their reminder. Missing: it does not.
- `kind` of a sign: `SpeedAnnounced(90)`, `SpeedStarts(90)`, `ZoneStarts` (Z), `ZoneEnds` (R), `StopBoard` (GA), or `Plate(text)`, which is only shown. The list belongs to `railer-sim/src/format/track.rs`.

## Rules of a country

`content/signalling/france.ron` holds what depends on the country, so that another one is another file (`railer-sim/src/format/signalling.rs`):

- the **aspects**: name, lamps lit, steady or flashing, and what they ask of the driver: `stop` (`Absolute` or `ThenOnSight`), speed at the signal, speed to reach at the next one, whether the next one may be closed, whether the cab repeats it;
- the **rules** that choose an aspect, tried in order. Each has conditions, all needed: `kinds` of signal, `route` (`Closed`, `Set`), `block` (`Free`, `Occupied`), `next` (names of aspects of the next signal), `next_is_short` (the next block is shorter than the braking distance, from the fastest speed that the limits in it leave possible at its entrance), `diverging_speed` (the route takes a switch by its diverging branch, limited to this speed at most), `shows_reduced_speed` (the signal has the lamps for this speed). Each kind of signal needs a last rule without conditions;
- `switch_seconds`, the time a switch takes to move; `warning_deceleration`, which gives the braking distance; `usual_side`, where the signals of the usual direction stand. A signal above the track takes its direction from the nearest ones that stand beside it.

The speed of a diverging branch is the lowest speed limit of `track.ron` on it, near the switch. Without a limit there, the route does not count as diverging.

### French aspects

| Aspect | Lamps | Asks for | Repeated in the cab |
|---|---|---|---|
| Carré | `red_1`, `red_2` | stop, never pass | yes |
| Carré violet | `violet` | stop, never pass | yes |
| Sémaphore | `red_1`, `eyelet` | stop, then on sight | yes |
| Manœuvre | `white` | 30 km/h, on sight; nothing from a train that runs past it | yes, unless run past |
| Avertissement | `yellow_1`, `eyelet` | be able to stop at the next signal | yes |
| Jaune clignotant | `yellow_1` flashing, `eyelet` | the same, for the signal after the next one | yes |
| Ralentissement 30 or 60 | `slow_1`, `slow_2` (flashing for 60), `eyelet` | this speed at the next signal | yes |
| Rappel 30 or 60 | `reminder_1`, `reminder_2` (flashing for 60), `eyelet` | this speed through the switches | no, sounds like an open signal |
| Rappel with avertissement or jaune clignotant | both | both | yes |
| Ralentissement 60 with jaune clignotant | both | both | yes |
| Voie libre | `green`, `eyelet` | nothing | no |

- The **eyelet** (œilleton, bluish white) tells a sémaphore from a carré that has lost a lamp: one red lamp with the eyelet is a sémaphore, without it the driver treats it as a carré. It is lit for everything but a carré. That it also stays lit with open aspects is deduced from article 112, not stated.
- An avertissement stands 1,500 m before a signal on a level line at 160 km/h, hence 0.66 m/s². The jaune clignotant only shows when the next block is shorter than that.
- A diverging route limited to 70 km/h at most shows the speed that the signal has lamps for: 30 for switches at 40, and also for a route at 60 from a signal that only has the lamps for 30, such as C771 (estimated).
- Low violet signals on the main tracks (Cv755, Cv779, Cv781, Cv796, Cv798) are there for trains that are pushed back, and do not concern the drivers of the others (article 222). They open with the route of a train that runs past them, white, but no signal announces them, no event is sent and `next_signal` leaves them out.
- A signal without the lamps for the rappel that follows it shows an avertissement (our choice: the real line has speed signs there).
- Two rappels in a row: the first one also shows an avertissement (our choice, the rules do not describe it).
- Green flashing only exists above 160 km/h and is left out. So are the flashing red and flashing white lamps.
- In reality, most signals for the wrong direction of an IPCS track are dark until trains run that way. Here they show their closed aspect.

Sources, read in December 2026: [SNCF regulation S1A, signals on the ground (2005)](https://www.jonroma.net/media/rail/opdocs/world/france/S%201%20A%20I-%20Signalisation%20au%20sol.pdf), articles 112, 201 to 221, 302 and 303; [SNCF regulation S1C, repetition of signals (2003)](https://www.jonroma.net/media/rail/opdocs/world/france/S%201%20C%E2%80%93%20Re%CC%81pe%CC%81tition%20des%20signaux%20-%20Contro%CC%82les%20de%20vitesse%20et%20de%20franchissment.pdf), article 302.1; [Roger Rétiveau, La signalisation ferroviaire (1987)](https://lafibre.info/images/doc/198710_la_signalisation_ferroviaire_roger_retiveau.pdf), chapters 1, 8 and 9; [Wikipedia, French railway signalling](https://en.wikipedia.org/wiki/French_railway_signalling).

## Simulation (`railer-sim`, folder `signals/`)

`World::with_signalling(track, rules)` runs all this. `World::new(track)`, or a track without signals, runs none of it: no route, no aspect, no switch to show.

1. **Detection sections** are computed when the track loads: the track is cut at each signal and around each switch, up to its fouling point. That is where the middles of the two branches are 3.5 m apart, plus 4 m for the longest overhang, or a signal if one comes first. Two switches that share a short crossover keep half of it each. A section is occupied from the first axle of a train to its rear buffers: a signal must not close before the first axle meets it. Occupation comes from the position of the trains at each step.
2. **Block**: from a signal to the next one of the same direction, by the switches as they stand. A block signal works alone. It is closed when the track is kept for a train that runs the other way. If it is not for the usual direction of the track, it only opens for a train whose route leads to it.
3. **Routes** go from one `ProtectedStop` or `Shunting` signal to the next `ProtectedStop`, or to the signal that ends the trip, along the path of the train. They go past the shunting signals in between. A route can be set when its first block is free and kept for no other train. Past the first block, trains may follow one another in the same direction, never in the other one.
4. **Interlocking**: setting a route moves its switches (`switch_seconds`), then locks them. An occupied or locked switch never moves. Once the first axle has passed the signal, it closes, and the train keeps what lies from its rear to the next protected signal: sections are released one by one behind it. A switch that a train runs onto without a route, after passing a closed signal or going back, follows its path at once if no other train holds it.
5. **Aspects** are computed from the farthest signal back to the nearest, only when a train changes section, a switch arrives or a route is asked. The way that each signal protects is kept, and followed again only when a switch or a signal it met changes.
6. **Dispatcher**: the routes along the path of each train are asked 5 km ahead and for four signals at least. A train that has just been placed finds them set. A train stops 5 m before (estimated) a `ProtectedStop` signal that stands inside its platform, as at Montpellier Saint-Roch, when it has room there between the entrance of the platform and the signal, or else at the end of the platform: `Trip::find` gives this place to every stop, from the origin to the destination. The first `ProtectedStop` or `Shunting` signal after the last stop stays closed, and all those after it. An intermediate stop does not close anything. A train that goes back before a signal gets its route again. A train given a new trip where it stands (`World::give_trip`) keeps the routes that go the same way on its new path, and its switches move at their normal speed. It holds only what is under it, and gets no new route, until it has the permission to depart: every section up to its first protected signal is free, by the rule of a route. A train that changes cab (`World::change_cab`) is the same train, led from its other end: its routes are dropped, and it gets no permission while it has no trip further than where it stands. With AI traffic (`World::start_dispatching`), a train also waits for its turn on every section of a route: see [WORLD.md](WORLD.md).
7. **Events**, sent like the others when an axle crosses the place: `SignalPassed { train, signal, aspect }` with the aspect seen by the first axle, `SignPassed { train, sign }`, `SwitchMoved { node, position }` when a switch arrives, `RouteSet { train, signal }` when a route is locked. The first two are only sent to a train that moves forward: pushed back, it reads nothing.

Limits of this version: a fouling point is not followed past the end of the shorter branch, and tracks that cross without a switch do not protect each other (there are none on the route).

### Switches set by the player

For the [career](PLAN.md#career): `World::set_by_hand`, then `World::throw_switch`. The signals, their aspects and the rules of the country stay the same: only what feeds them changes.

- **No route is asked.** A `ProtectedStop` or `Shunting` signal counts as set as long as its block leads somewhere, and so does a `Block` signal, in both directions of the track: there is no train to protect it from.
- **A switch met from a branch is read as set for that branch.** Its speed counts too when it is the diverging one.
- **An occupied block** then gives what the rules already say: sémaphore, or the white light of a shunting signal. Wagons can be reached at low speed without passing a closed carré.
- **A block that ends at the end of the track** shows an avertissement: the condition `track_ends` of the rules, which never holds in free drive.
- **A shunting signal on a track above 40 km/h** is run past, for good: it says nothing to the trains of the line.
- **A switch refuses to move** while a vehicle stands on its section, up to its fouling point. It is not locked for anything else.
- **The path of the train** keeps the segments under it. The rest is made again when a switch on it moves, ahead and behind, since a train may be pushed back without changing cab. See `hand_path.rs`. A path then only ends where the track does.
- **A switch moved between a signal and the train that has just passed it** changes the way without any warning. This is accepted: the player did it.

### On board

Two pieces of equipment in `vehicle.ron`, independent from the country rules except for the meaning of the aspects:

- `SignalRepetition`: passing a signal that is not clear lights the lamp LS(SF) and sounds; the driver has a few seconds to press the acknowledge button (it already exists), otherwise emergency braking.
- `SpeedControl` (KVB): knows only what it read at the last balises, that is when passing signals and speed signs. Keeps the current speed limit, the next target and its distance, and a braking curve for the train. Above the limit by a small margin: alarm. By a larger one, or a closed carré passed: emergency braking until the train stops. Its display is that of the real console.

**No signal, sign or speed control of the game ever asks for a speed under 30 km/h**, except for a stop. The real speed control asks for 10 km/h before some signals: the game does not.

Both can be isolated by a trip option, for a relaxed game.

### API for the others

```
world.signalling: Signalling
Signalling::aspect(SignalId) -> &Aspect            // name, lamps, meaning; no lamp without rules
Signalling::aspect_at(AspectIndex) -> &Aspect      // of an event
Signalling::switch_position(NodeId) -> Option<SwitchState> // position, moved_share from 0 to 1, is_locked; None without rules
SwitchState::diverging_share() -> f64              // from 0, through, to 1, diverging
Signalling::block(&Track, SignalId) -> Option<SignalBlock> // stretches, switches, end_signal
Signalling::routes() -> iterator of RouteState     // train, entry and exit signals, is_locked
Signalling::next_signal(path, front_distance) -> Option<(SignalId, metres)>
Train: signal_repetition(), speed_control()        // states to show and to hear
```

## Models, light, sound

- Models from photos of the real signals: targets with 3, 5, 7 or 9 lamps, violet dwarf signals, masts, gantries over 2 to 4 tracks, plates (Nf, F, PR, A, number), speed signs, crocodile and balises in the track.
- Each lamp is a node or a material `lamp_<name>`, switched by the aspect. Names of the lamps, from the rules file: `red_1`, `red_2`, `yellow_1`, `slow_1`, `slow_2`, `reminder_1`, `reminder_2`, `green`, `white`, `violet`, `eyelet` (see the table of French aspects). A model without one of these lamps ignores it.
- A signal lamp must be read from 1 km by day and from farther by night: it never gets smaller than about a pixel and a half on screen, and dims slowly as real ones do when a filament warms up. Flashing: about one second.
- Sounds: repetition of a closed signal, alarm and beeps of the speed control.

## Interface

New screens and panels start with a mockup in `docs/ui-mockups/`, approved by the user: next signal in the driving display, screen of the speed control in the cab, message after passing a closed signal, tool and panel of the editor.

## Import

`sncf_signals_2018` already exists as a source. Points are put on the right track with `nom_voie` (V1, V2, A, D), the kilometre point and the position, then written in `signals` and `signs`. What was checked on photos or on OpenStreetMap since 2018 can be corrected in the editor.
