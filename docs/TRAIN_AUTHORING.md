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

## Equipment of the simple version

The `equipment` list of `vehicle.ron` runs in its order at each step. Each piece brings its own controls and values, listed in `crates/railer-train/src/names.rs`, and its settings are described in its file of `crates/railer-train-parts/src/simple/`. The locomotives of the game are the examples.

| Piece | What |
|---|---|
| `Pantograph` | First. Takes the voltage of the line |
| `ColdStart` | Just after it. Battery, closing of the breaker, air for the pantograph, lamps of the oil pumps |
| `ElectricTraction` | Motors with electronics. `slip_control`: `Electronic`, `Simple` or `None` |
| `ResistorTraction` | Motors on notches: two couplings, field weakening, two gears, heat of the resistors, and their electric brake |
| `DieselTraction` | Engine and generator. Needs no line |
| `AirBrake` | `direct_brake`, `freight_position` and `has_electropneumatic_valve` are optional. The game chooses the freight or passenger position when a train is made up |
| `BrakeValve` | `orders_electropneumatic_brake`, and `has_staying_handle` for a handle that does not spring back |
| `Sanding`, `TrackBrake`, `Compressor` | |
| `SetSpeed` | After the brakes. Chooses the power in place of the lever, below the position of the lever |
| `SignalRepetition`, `SpeedControl`, `Vigilance` | `has_data_panel`: the driver gives the data of the train to the speed control |

A vehicle with a traction also has the controls of the doors, for the coaches behind it.

## The cab

`cab.ron` gives the eye of the driver, the edge of the desk and what each node of `cab.glb` stands for, in the axes of the body of the cab: X left, Y up, Z forward. The same cab serves both ends, turned around, as far from the rear end as from the front one.

A cab in the middle of a locomotive, with a driving post on each side, never turns around. Give it the second post, whose driver looks towards -Z:

```ron
eye_point: (0.6, 3.1, -2.2),
desk_edge: (0.6, 2.6, -2.45),
rear_post: (eye_point: (-0.6, 3.1, -5.2), desk_edge: (-0.6, 2.6, -4.95)),
```

`desk_edge` can be left out. `hidden_exterior_nodes` are then hidden as written for both posts. The marks of a `Reverser` are the ends of the locomotive: at the rear post it shows the opposite of the direction of travel.

Rain shows on the windows of `cab_windows` in `vehicle.ron`. `rear_cab_windows`, of the same form and in the same axes of the vehicle, is used when the rear end leads, with the wiper animation driven by `RearWipers`. A cab with a `rear_post` needs it; one that turns around uses `cab_windows` when it is left out.

Besides the controls and the values that the train declares, `represents` knows:

| Name | What |
|---|---|
| `ClockHours`, `ClockMinutes`, `ClockSeconds` | Gauges, with `value_range: (0, 12)`, `(0, 60)` and `(0, 60)` |
| `DigitalSpeed` | A screen with the speed in red digits |
| `SetSpeed` | Gauge of the chosen speed, in km/h, 0 for none |
| `LampTest` | Button: while held, every lamp of the cab is lit |
| `SetSpeedUp`, `SetSpeedDown` | Buttons: 5 km/h more or less |
| `ControlAt(name: "compressor", place: 2)` | One place of a switch that has several, counted from 0: on when the switch is there, back to place 0 when used again |
| `Unused(title: "Heating", places: 3)` | Switch, button or knob without any effect, which a click moves from place to place. `places` is 2 when left out. Its label says `Inop`, after its title. Leave the title out when nobody knows what the real one is for |

A bogie with three axles names the wheelset in its middle: `middle_wheelset_node: "wheelset_2"`, beside the two of `wheelset_nodes`.

## Wagons and their loads

In the file of the vehicle, beside its masses:

```ron
code: "EAOS",
// Middle of the number painted on both long sides, 1.6 m by 0.35 m, in metres.
number_place: (across: 1.53, height: 1.9, along: 4.6),
empty_mass_kilograms: 22000,
loads: [
    (goods: Scrap, kilograms: 58000, nodes: ["load_scrap"]),
    (goods: Coal, kilograms: 55000, nodes: ["load_coal"]),
],
loaded_brake_factor: 2.6,
```

- `goods` is a name of the table in `crates/railer-sim/src/goods.rs`. One kind at a time.
- `nodes` are nodes of the model of the wagon, children of its body. They and all they carry are only drawn with these goods on board. Without `nodes`, the load is not seen, as in a closed tank. The same node may serve several goods.
- `number_place` is from the axis of the wagon, above the rails, and from its middle. Leave a flat and free place of this size. Without it, no number is painted.
- `loaded_brake_factor` multiplies the braking force once loaded.
- `payload_kilograms` is something else: what is always on board, such as passengers.

A consist says what its wagons carry, and may mix them: `vehicles: [(vehicle: "eaos_wagon", count: 4, goods: Scrap)]`. Without `goods`, they are empty.

## Passengers

`saloons` in the file of the vehicle says where passengers go. It is optional: without it, nobody gets on, and the rest works the same. One entry for each body:

```ron
saloons: [
    (
        body: 0,                                                   // in shape.bodies
        doors: [(along: 0.3, half_width: 0.7, threshold: 1.3)],    // one on each side
        aisle: [(along: 8.9, floor: 1.26), (along: -7.9, across: 0.2, floor: 0.72)],
        seat_rows: [(faces: Rear, along: 8.56, floor: 1.26, across: [1.09, 0.56, -1.08])],
    ),
],
```

- Metres, in the axes of the body: `along` from its middle towards the front, `across` from its axis towards the left, heights from the top of the rails.
- `threshold` goes from the axis to the closed doors, `aisle` from the front to the rear, with its steps and its ramps.
- `along` of a row is that of the hips, about 15 cm in front of the back of the seats. `cushion_height` is 0.44 m above the floor of the row unless given.
- A door less than 1 m wide lets one person through at a time, a wider one two. A saloon without any door keeps its passengers for the whole trip: a car that is only reached from its neighbours. Two floors are two saloons of the same body.
- Passengers go in when the doors of the side of the platform are open. They never hold the train.
- Keep the list last in the file, with its `saloons: [` and `],` at the first level: changing it does not make the saves of the players unusable.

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
