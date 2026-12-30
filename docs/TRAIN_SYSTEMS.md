# Train systems: what the game still lacks

Goal: each train brings **its own simulation**, made of its own classes (battery, breakers, compressor, tanks...). The game only knows a contract. Opening the breaker of the compressor then has consequences because the machinery is simulated, not because a line of the game says so.

This page lists the work on the **game side**, from a reading of the code on 2026-12-28. Steps A to D are written, see [Order of work](#order-of-work); the "Today" paragraphs describe the code before them, and authors read [TRAIN_AUTHORING.md](TRAIN_AUTHORING.md). The systems of the Z 27500 themselves come later, in the module of that train: see [vehicles/z27500-systems.md](vehicles/z27500-systems.md). That research changed this page: several pipes, forces by group of wheels, and sand.

## Decisions

| Topic | Choice |
|---|---|
| Where the systems live | In the module of each train, never in the game |
| Between two systems of a train | Links: air, electricity, control. A system never calls another one |
| Trains made by others | Their code is loaded without recompiling the game, as WASM, within this work |
| Simple wagons | Stay plain data, without any code |
| AI trains | The game only tells the train that an AI drives it. Its author decides what to simulate, see 13 |

## Who does what

| The game | The train |
|---|---|
| Track, movement, couplers, gradient, curves, running resistance | Everything between a control and a force at the wheels |
| Grip, sand included, and wheels that slip or lock | Reading the wheel speeds, and easing the effort: slip and slide protection, sanding |
| Air pipes and wires from one vehicle to the next | Driver's brake valve, distributors, cylinders |
| Voltage of the overhead line | Pantograph, breakers, converters, motors, battery |
| Signals, balises, crocodiles: what the track says | KVB, signal repetition, vigilance: what the train makes of it |
| Drawing, sound, mouse and keys | Which lamp is lit, which sound plays, what a switch does |

## What works already

- `vehicle.ron` describes a vehicle without code: masses, resistance, shape, animations, lamps, doors.
- Each piece of equipment already has its own class behind one trait, and its own settings.
- The track sends messages to the train (`TracksideMessage`) without knowing what listens.
- The simulation runs in fixed steps of 10 ms, always in the same order.
- `z27500_performance.rs`, `freight_train.rs` and `on_board_signalling.rs` measure the current behaviour. They are the safety net of the whole move.

## What is missing

### 1. A contract between the game and a train

**Today.** `Equipment::step` lives in `railer-sim`, and the list of kinds is closed (`equipment_kinds!`). All equipment shares `VehicleStatus`, a fixed list of fields that only suits an electric train.

**Needed.** A small crate, `railer-train`, that depends on neither the game nor the simulation. Sketch, to be settled when it is written:

```rust
pub trait VehicleSimulation: Send {
    fn step(&mut self, input: &StepInput, output: &mut StepOutput);
    fn receive(&mut self, message: &TracksideMessage);
}
```

When it creates a simulation, the game gives: who drives (`Player` or `Ai`), the starting state (see 9) and speed, and the settings written in `train.ron`. Then, at each step:

| `StepInput` | `StepOutput` |
|---|---|
| Length of the step | Driving and braking efforts **asked** of the wheels, group by group |
| Speed of the vehicle, speed of the wheels and effort passed on by each group | Braking that does not go through the wheels, such as track brakes |
| Pressure of its section of each air pipe | Air put into or let out of its section of each pipe |
| | Current taken from the line, sand dropped |
| Voltage above the vehicle | Named values, see 3 |
| Positions of the controls, see 2 | Train lines sent to the other vehicles, see 5 |
| Train lines received, whether it leads | |

- **The game has the last word on grip.** A train asks for an effort, the rails pass on what they can, and the train learns it at the next step. Otherwise a badly written train could pull without any limit.
- **Everything that comes out is checked**: a number that is not finite, or beyond a sane limit, counts as a crash of the module (see 11). It must never reach the position of the train.
- **Room for later**: which cab is active (front, rear or none) and whether the vehicle is turned round in the train. Neither exists in the game today, but the two brake valves, the doors and the first motor axle depend on them.
- **Plain values only**: numbers, states, names. No reference to `World`, otherwise WASM becomes impossible.
- **A version number**, checked on load.
- **One simulation per vehicle**, not per train: a locomotive and its wagons can come from different authors. The Z 27500 is a single vehicle of four cars.
- **By group of wheels, chosen by the train.** Today the grip is split between all motor axles and all trailer axles, so a train could never lose one inverter or isolate the brake of one bogie. Each train declares its groups and the mass they carry: two for the simple simulation, as today, and five bogies for the detailed Z 27500.
- **Names are resolved once**, on load. A step only uses indices.

### 2. Controls that a train can declare

**Today.** `DriverControls` has a fixed list of fields. `ControlChange`, `PartFunction` and the control API each repeat it. A breaker or a battery switch has nowhere to go.

**Needed.** The train declares its controls: name, title, kind (lever, switch, button, held or not), notches, starting position. The game stores positions and knows nothing of their meaning.

- **The train can move a control by itself**: a breaker that trips, a latched button that is released. So a step also returns the controls that moved.
- **A short press is never lost.** The game draws faster than it simulates: a button pressed and released between two steps still counts as held for one step.
- **A control can be refused, with a reason** shown to the player, as the doors above 5 km/h today.
- **Controls outside the cab**: isolating cocks, and faults such as a broken pipe. Only the systems panel, the control API and the tests reach them.

- Common names keep the keyboard and the gamepad working on every train: `power`, `air_brake`, `direction`, `horn`, `pantograph`, `line_breaker`, `headlights`, `wipers`, `acknowledge`, `doors_left`, `doors_right`...
- The control API accepts any declared name, and lists them.

### 3. Values that a train can publish

**Today.** Gauges, lamps, sounds and panels read precise fields of `VehicleStatus`, `SpeedControlState` and `SignalRepetitionState`.

**Needed.** The train declares values (name, title, unit) and fills them at each step. A value is a number, a yes or no, a lamp (off, steady, flashing) or a short text, which the KVB needs. The game reads them by name. Common names exist here too: `main_reservoir_bar`, `line_voltage_volts`, `traction_effort_newtons`...

**Events are counted, not only shown.** One frame can hold up to 20 steps: a relay that clicks twice in between must still be heard. The train sends events by name, and the game keeps them until the next frame.

**Why the train does not move.** With real systems, a player who pushes the lever and sees nothing happen is lost. The train publishes what blocks it, in plain words: "Traction cut: doors open", "Breaker open: no line voltage". The driving display shows it.

A name that `cab.ron` or `sounds.ron` uses and that the train does not declare is an error on load, with the name of the file.

### 4. State of the machine instead of position of the button

**Today, several places read the control as if the machine had obeyed:**

| Place | What it assumes |
|---|---|
| `electric_traction.rs`, `compressor.rs` | Power is there as soon as the breaker control is closed |
| `moving_parts.rs` | The pantograph rises whenever it is asked to, even without air |
| `simulation.rs`, saloon lights | Lit from the pantograph and breaker controls |
| `simulation.rs`, `light_at_end` | Headlights need no electricity |
| `cab/parts.rs`, `LineBreakerLamp` | Shows the control, not the breaker |
| `sound_state.rs` | Pantograph and breaker sounds follow the controls |
| `audio/compressor.rs` | **Runs a second compressor of its own**, unrelated to the simulated one |

**Needed.** All of them read the values of the train. `audio/compressor.rs` disappears.

### 5. Rules of the train that are in the game

These have to move to the module of the train:

| Rule | Where it is now |
|---|---|
| Pressures and speeds of the driver's brake valve, calibrated for the Z 27500 | `modules/brake_pipe.rs` |
| Equalising reservoir | `Train` |
| Emergency braking asked for by the KVB or the signal repetition | `brake_pipe.rs`, `vehicle_forces.rs` |
| No traction while a door is open | `vehicle_forces.rs` |
| Doors: movement, and refusal to open above 5 km/h | `train/doors.rs`, `train/mod.rs` |
| Raising the pantograph also closes the breaker | `driving.rs` |
| Emergency braking puts the power lever at zero | `driving.rs` |
| Isolation of the safety systems | `Train`, `vehicle_forces.rs` |
| Reverser locked while the train moves | `driving.rs` |
| The emergency push button and the emergency position of the handle are the same control | `cab/parts.rs`, `driving.rs` |

The game keeps the wave that travels along the brake pipe. Today it only starts from the front: any vehicle must be able to empty its section, for an emergency valve or a broken pipe.

**One pipe is not enough.** The Z 27500, like most passenger trains, also couples a main reservoir pipe, which feeds the whole train. A vehicle therefore declares its pipes by name, with their volume, and the game joins those of the same name. A wagon only has `brake_pipe`. During step B, only this one exists and it keeps its present behaviour, so that the tests stay comparable. One difference comes from the contract itself: a train answers through its output, so the driver's brake valve acts on the pipe one step, 10 ms, later than before. On the recorded drive that is at most 0.32 m and 0.01 m/s.

**Ends of a pipe.** An end without a neighbour is closed. If a train splits, both ends are open to the air, and both halves brake. A vehicle without a pipe of that name interrupts it.

**Train lines** are missing too: today every vehicle receives the controls directly. Two coupled Z 27500 need wires between them: orders of the leading cab, battery preparation, emergency loop, doors closed. A vehicle publishes named lines, and the others read them at the next step.

### 6. An overhead line that belongs to the track

**Today.** The pantograph creates the voltage by itself, and every track is electrified.

**Needed.** The game gives the voltage above the vehicle, or none. A single value per route is enough at first; neutral sections and changes of voltage can wait for a line that has them.

### 7. A cab, sounds and animations open to new names

| Part | Today | Needed |
|---|---|---|
| `cab.ron` | `represents` picks from a fixed list | Also a declared control or value, by name |
| `sounds.ron` | `Signal` and `OneShotEvent` are fixed lists | Also a declared value, and a one-shot when a value goes on or off |
| `vehicle.ron`, animations | `driven_by` has 4 choices | Also a declared value |
| Cab screens | The information screen and the KVB are drawn by the game | Unchanged for now. A screen described by a train comes later |

Old names stay valid, so that the files of the Z 27500 change little.

### 8. Displays and helpers that assume one kind of train

- `driving_display.rs`: brake scale from UIC pressures, pantograph, line voltage. To be based on common values, and to leave out what a train does not have.
- `ServiceBraking` in `simulation.rs`: reads the settings of `AirBrake` for the stopping distance. The train must declare its service deceleration and its delay.
- `catalogue.rs`: a train is powered only if it has `ElectricTraction`. The launcher would leave a diesel out of its list. To be declared by the train.
- `safety_watch.rs`, `safety_alert.rs`, `safety_message.rs`: know the KVB and the signal repetition by their types. The train must publish why it brakes by itself, from a common list of causes.

### 9. State at the start of a trip

**Today.** `place_player_train` raises the pantograph and closes the breaker by hand, and `apply_service_brake` writes pressures into the train.

**Needed.** The game asks for a state, `Ready` or `Cold`, and the train sets itself up. `Ready` stays the default. The choice in the launcher needs a mockup first.

- **`Ready` must be stable**: left alone for a minute, nothing trips, starts or empties. It must also be what a cold start by hand leads to. One test covers both.
- **Starting while moving**: the control API places trains at any speed. The state then takes the speed into account, and no safety system fires in the first second.
- **Easy and manual handling.** Today `P` raises the pantograph and closes the breaker, and no key acts on the breaker. In easy handling, the default, the train does the usual sequence by itself, after a safety stop too. In manual handling, the player does it.

### 10. One folder per train

**Today**, a train is spread over four places: `content/vehicles`, `content/consists`, `content-packs/vehicles` and `content-packs/sounds`.

**Needed.** For the player and for authors, a single folder to drop in:

```
trains/<train>/
  train.ron          vehicles and consists
  cab.ron, sounds.ron
  model.glb, cab.glb, textures, sounds
  simulation.wasm    only for a train with its own systems
```

Our own trains stay in `content/` and `content-packs/`, and the game reads both places, so nothing has to be assembled. A train that cannot be read is listed with its error, as today, and never prevents the game from starting.

### 11. Loading the code of a train

- Our trains are Rust crates compiled with the game. A single list, in `railer`, names them: `railer-sim` never does.
- Those of others are WASM files with the same contract, without access to files, network or clock.
- **Speed is the author's business.** Players install what they want, and the game does not police slow trains. The control API shows the cost of each train, to help authors.
- A module that crashes or never answers is stopped, with a message that names the train. Its brakes are gone with it, so **the game itself slows the vehicle down** at a fixed rate until it stands still.
- "Never answers" means an endless loop, which would freeze the whole game. The limit is a number of instructions, far above what any real train needs, and not a time, which would depend on the computer.
- The same Z 27500 code, native and as WASM, must give the same results within a small tolerance. Exponentials and the like may differ in the last digits between the two.
- **Cost of WASM**, measured on 2026-12-28 with the simple Z 27500: 0.48 µs per step with the limit on instructions, against 0.27 µs as native code, and the same results to the last bit. A step lasts 10,000 µs.

### 12. Seeing and testing the systems

- **Control API**: list, read and set the declared controls and values. This is how breakers will be tested.
- **Systems panel**: values, links and breakers, live. Mockup in `docs/ui-mockups/` and approval first.
- **Saving a trip** (stage 10) will need the state of each train. The contract keeps room for it, but nothing is written before that stage.

### 13. Player or AI: the train decides what to simulate

**The game only says who drives**, `Player` or `Ai`, when it creates the simulation of a vehicle. The author of the train chooses what to do with it in the vehicle file, with `ai_simulation`: `Own` (the default, their own code, told that the AI drives) or `Simple` (the simple version, made from the `equipment` of the file). The game never asks for one, and makes no difference afterwards: same contract, same checks.

**A ready-made simple version.** The present equipment of `railer-sim` (traction curve, air brake, pantograph, doors) is already a simple train described by data. It moves to the shared parts, so that an author gets a light AI version in a few lines. Wagons and trains made without code use it for everything.

| Train | Driven by the player | Driven by the AI |
|---|---|---|
| Without code | Simple version | Simple version |
| With code | What its author wrote | What its author wrote, the simple version if they want it |
| Our Z 27500 | All its systems | Simple version, with the present values of `vehicle.ron` |

What the game expects from **any** simulation driven by the AI:

- **It starts `Ready`** and obeys the common controls: power, air brake, direction, doors, lights. Nobody will press a breaker or hold a pedal.
- **Its driver obeys the signals by itself**: KVB, signal repetition and VACMA should be off. A train that keeps them may stop for good, and that is its author's choice.
- **It publishes the common values** (doors, pantograph, effort, cylinders, lights), so that models and sounds work.
- **It starts and stops like the version of the player**, or timetables will be wrong. The guide for authors says so. Only our own trains have a test for it, within 5%.

Two consequences for the game:

- **WASM can run for several trains at once**, if their authors keep all the systems. The cost is theirs to watch.
- **A module that crashes on an AI train** would block the line. The game slows the train down, then removes it once it stands still and out of sight.

**Taking over an AI train** is not planned. If it comes, the simulation is created again for `Player`, as `Ready`, with the present speed and brake pressures.

### 14. Existing files

`vehicle.ron` and `cab.ron` get a new version. As `PLAN.md` asks, version 1 files stay readable: the wagon and the test trainset must not need any change.

## Order of work

**Before A**: commit the unfinished work on the editor and the renderer. Step B touches some of the same files, such as `loading.rs` and `interface/mod.rs`. Then record a scripted drive step by step (start, coast, service braking, emergency, doors, a closed signal): the present tests accept a few percent, so they would miss a small mistake of the move.

| Step | Content | Done when |
|---|---|---|
| A | Contract, declared controls and values (1, 2, 3), WASM cost test | An example vehicle of a few lines pulls and brakes through the contract, one that returns nonsense is stopped cleanly, and the cost of WASM is known |
| B | Present equipment kept as the simple version, behind the contract (13, 14). Rules of the train moved out of the game (4, 5, 8, 9). Then train lines and named pipes | The recorded drive is identical, apart from the 10 ms of the brake valve (see 5), the three existing test files pass, and the modules of `railer-sim` go through the contract only |
| C | Cab, sounds, animations by name, voltage from the track, control API (6, 7, 12) | A switch and a lamp unknown to the game work with files and train code only |
| D | Single folder and loading of WASM trains (10, 11) | A train dropped in the folder appears in the launcher and drives, without recompiling |

- **B is the risky step**: it touches the physics, the cab, the sounds and the API at once. No new system is added during it.
- The real systems of the Z 27500 (electricity, air, safety loops) can start after C, without waiting for D: steps Z1 to Z5 of [their plan](vehicles/z27500-systems.md).
- The module of the Z 27500 is born with step Z1. Until it can replace the simple simulation, the game keeps the simple one, so it stays playable all along.
- Stage 9, AI traffic, only needs the common controls and the simple version: it can start after B, without waiting for the detailed Z 27500.

## Left out for now

Random failures, wear, air temperature, a full electrical solver, cab screens drawn by a train, neutral sections.
