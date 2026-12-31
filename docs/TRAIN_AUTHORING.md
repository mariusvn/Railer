# Making a train

A train is a folder in `trains/`, beside `content/`. It can be:

- **Data only.** The game simulates it with its simple version: traction curve, air brake, pantograph, doors, as described by the `equipment` of each vehicle.
- **With code.** A `simulation.wasm` in the folder replaces the simple version for the vehicles of the folder. It declares its own controls and values, and decides what each does.

Write code in Rust. `examples/example_train/` is a complete small diesel railcar: copy it and change it.

## Who does what

| The game | The train |
|---|---|
| Track, movement, couplers, gradient, curves, running resistance | Everything between a control and a force at the wheels |
| Grip, sand included, and wheels that slip or lock. **It has the last word**: a train asks for an effort, and learns at the next step what the rails passed on | Reading the wheel speeds, and easing the effort |
| Air pipes and wires from one vehicle to the next | Driver's brake valve, distributors, cylinders |
| Voltage of the overhead line | Pantograph, breakers, converters, motors, battery |
| Signals, balises, crocodiles: what the track says | Speed control, signal repetition, vigilance: what the train makes of it |
| Drawing, sound, mouse and keys | Which lamp is lit, which sound plays, what a switch does |

## The folder

```
trains/my_train/
  train.ron          vehicles and consists
  <model>.glb        one per vehicle, named by `shape.model`
  cab.ron, cab.glb   optional
  sounds.ron         optional, with its sound files
  simulation.wasm    only for a train with code
```

Folder, vehicle and model names use lowercase letters, digits and underscores. A train that cannot be read is listed in the launcher with its error.

## Building the example

From the root of the repository:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown --manifest-path examples/example_train/Cargo.toml
mkdir -p trains/example_train
cp examples/example_train/train.ron trains/example_train/
cp examples/example_train/target/wasm32-unknown-unknown/release/example_train.wasm trains/example_train/simulation.wasm
```

Start the game: "Example railcar" is in the list of trains. It has no model, so it is not drawn until you add `example_railcar.glb`.

`cabs` in `vehicle.ron` lists the ends of a vehicle that have a cab (`Front`, `Rear`): a train only changes ends where there is one. Speeds and forces of a train module are always in the direction of travel, so a module never knows which end leads.

## The contract

Your crate is a `cdylib` for `wasm32-unknown-unknown` that depends on `railer-train` and `railer-train-wasm`. It has one function and one line:

```rust
pub fn create(start: &Start) -> CreatedVehicle { ... }
railer_train_wasm::export_train!(create);
```

One simulation exists per vehicle. `create` returns the **declaration** (controls, values, wheel groups, pipes, train lines, events, reasons), the initial values and train lines, and your `VehicleSimulation`. Its `step` runs every 10 ms. Everything is an index into the lists of the declaration.

**Input**, read only: the duration of the step, speed (m/s, positive along the path), line voltage (V, 0 without a line), whether this vehicle leads, train length (m), control positions, what each wheel group did during the previous step (slip speed, driving and braking forces), pipe pressures (bar), and the train lines published by the other vehicles.

**Output**, what you ask of the game:

| Field | Meaning | Between steps |
|---|---|---|
| `wheels` | Driving force in N, positive along the path; braking force in N, never negative, against the movement | cleared |
| `track_brake_newtons` | Never negative | cleared |
| `pipe_flows` | A source pressure and a rate per second, for each pipe. Rate 0 is closed, source 0 is the open air | cleared |
| `line_current_amperes`, `is_sanding` | | cleared |
| `moved_controls` | Controls that your train moved itself. At most 32 | cleared |
| `refusal`, `events` | A reason for a control you just refused; events for sounds. At most 64 events | cleared |
| `values`, `train_lines` | One per declared entry | kept |
| `blocked_by` | One flag per reason: why the train does not pull now | kept |
| `safety_stop`, `activity` | Why the train brakes by itself; what it is doing by itself | kept |

A control is a `Lever` (any number between two bounds), a `Switch` (the position is the index of a name) or a `Button` (1 while held, and at least for one step). The game stores the position and knows nothing of its meaning.

A value is a `Number` with a unit, a `Flag`, a `Lamp` or a `Text` of at most 8 ASCII characters. `Value::Missing` is always allowed.

## Common names

The keyboard, the gamepad, the gauges and the models find controls and values by the names in `railer_train::names`: `power`, `air_brake`, `direction`, `horn`, `headlights`, `brake_pipe_bar`, and so on. Use them with the usual positions, shown in the example, and your train works with them without more work. Any other name is yours: it appears in the systems panel and the control API, and cab and animation files can use it.

`Start` also gives `speed` and `is_service_brake_applied`: start in that state.

## Pipes and train lines

- A **pipe** holds air and is joined from vehicle to vehicle by its name. `brake_pipe` is the brake pipe: 5 bar released, 3.5 bar at full service. The leading vehicle fills and empties it, every vehicle brakes according to its pressure. The game computes the pressures from your flows.
- A **train line** is a number wired from vehicle to vehicle by its name. The leading vehicle publishes the orders of its cab, the others follow them when `is_leading` is false. The example has none, so a second railcar coupled to it would brake but not pull.

## Reasons and activity

When your train does not pull or refuses something, say why: put the text in `reasons`, then set its flag in `blocked_by`, or give its index as `refusal`. For a sequence that takes time, such as starting an engine, set `activity` with a reason and a step number counted from 1.

## Player, AI, Ready, Cold

The game says once, in `Start`, who drives (`Player` or `Ai`) and in which state (`Ready` or `Cold`), and whether the player wants `Easy` handling. What you simulate is your choice. For `Ai`:

- Start `Ready`, and obey power, air brake, direction, doors and lights. Nobody will press your own buttons.
- With `Own`, keep safety systems off: the driver already obeys the signals, and a stopped AI train blocks the line.
- Publish the common values, so that models and sounds work.
- Start and stop like the version of the player, or timetables will be wrong.

`ai_simulation` in `vehicle.ron` chooses what simulates the vehicle when the AI drives it:

- `Own` (default): your code, which is told that the AI drives. A heavy train left on `Own` slows the game when many run at once.
- `Simple`: the simple version of the game, made from the `equipment` of the file. Signal repetition and speed control are left out, since the AI obeys the signals itself. Animations driven by your own values stay still, because only the simple values are published.

A `Ready` train pulls as soon as the player asks. A `Cold` one needs its start-up, which `Easy` handling may do by itself.

## Limits

- A module imports nothing: no file, no network, no clock. Time is `step_seconds`.
- 10 million instructions per step and per message, 1 billion to create. Beyond that, the module "never answered".
- 256 MB of memory.
- Every output is checked: numbers must be finite and in range, indices must exist, a value must match its declared kind, a control must get a position it allows.
- A trap (a panic is one, and its message is lost) or a failed check stops the simulation for good. The message box shows why, the game brakes the vehicle itself and empties its brake pipe.
- The native code and the WASM of one train can differ in the last digits.
- A saved game holds the memory of your module, so you have nothing to do for it. Its mutable globals are not saved, which is fine for Rust between two calls, but a module written in another language may not come back right.

## Testing your train

- Test the logic natively: the crate is also an `rlib`, so `cargo test` can call `create` and `step` directly.
- Start the game, choose your train and drive it.
- `GET /train/systems` of the control API lists the declared controls and values with their present state, and `step_microseconds`, the average cost of a step of each vehicle. `POST /train/systems/change` moves a control.
- A module is compiled again when its file changes, at the next load of a trip.
