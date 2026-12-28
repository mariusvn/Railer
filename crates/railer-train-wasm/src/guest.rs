//! The side of the train: `export_train!` gives a module the functions that the game calls.

use std::cell::RefCell;

use railer_train::{
    CreatedVehicle, Start, StepOutput, TracksideMessage, VehicleSimulation, WheelState,
};

use crate::{Creation, Layout};

/// Exports `create`, a `fn(&Start) -> CreatedVehicle`, as the simulation of this module. Does
/// nothing outside WASM, so that the same crate can be tested natively.
#[macro_export]
macro_rules! export_train {
    ($create:path) => {
        // `no_mangle` is unsafe because two symbols of one name would clash: the names below start
        // with `railer_`, and a module exports one train.
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            #[unsafe(no_mangle)]
            pub extern "C" fn railer_contract_version() -> u32 {
                $crate::guest::contract_version()
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn railer_buffer(length: u32) -> *mut u8 {
                $crate::guest::buffer(length)
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn railer_create(length: u32) -> u64 {
                $crate::guest::create(length, $create)
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn railer_input() -> *mut f64 {
                $crate::guest::input()
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn railer_output() -> *const f64 {
                $crate::guest::output()
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn railer_step() {
                $crate::guest::step()
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn railer_receive(length: u32) {
                $crate::guest::receive(length)
            }
        };
    };
}

struct Vehicle {
    layout: Layout,
    simulation: Box<dyn VehicleSimulation>,
    step_output: StepOutput,
    wheels: Vec<WheelState>,
    input: Vec<f64>,
    output: Vec<f64>,
}

thread_local! {
    /// Where the game writes and reads JSON.
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static VEHICLE: RefCell<Option<Vehicle>> = const { RefCell::new(None) };
}

// A panic ends in a trap, which the game reports: the game calls these in the right order, with JSON
// that it wrote itself.

fn with_vehicle<R>(use_vehicle: impl FnOnce(&mut Vehicle) -> R) -> R {
    VEHICLE.with_borrow_mut(|vehicle| {
        use_vehicle(vehicle.as_mut().expect("railer_create was not called"))
    })
}

pub fn contract_version() -> u32 {
    railer_train::CONTRACT_VERSION
}

pub fn buffer(length: u32) -> *mut u8 {
    BUFFER.with_borrow_mut(|buffer| {
        buffer.resize(length as usize, 0);
        buffer.as_mut_ptr()
    })
}

/// Returns the pointer of the JSON of `Creation` in the high half, its length in the low half.
pub fn create(length: u32, create: fn(&Start) -> CreatedVehicle) -> u64 {
    let start: Start = BUFFER.with_borrow(|buffer| {
        serde_json::from_slice(&buffer[..length as usize]).expect("unreadable Start")
    });
    let CreatedVehicle {
        declaration,
        simulation,
        values,
        train_lines,
    } = create(&start);
    let layout = Layout::new(&declaration);
    let mut step_output = StepOutput::new(&declaration);
    step_output.values.clone_from(&values);
    step_output.train_lines.clone_from(&train_lines);
    let creation = Creation {
        declaration,
        values,
        train_lines,
    };
    VEHICLE.set(Some(Vehicle {
        layout,
        simulation,
        step_output,
        wheels: Vec::with_capacity(creation.declaration.wheel_groups.len()),
        input: vec![0.0; layout.input_length()],
        output: vec![0.0; layout.output_length()],
    }));
    BUFFER.with_borrow_mut(|buffer| {
        *buffer = serde_json::to_vec(&creation).expect("unwritable declaration");
        (buffer.as_ptr() as u64) << 32 | buffer.len() as u64
    })
}

pub fn input() -> *mut f64 {
    with_vehicle(|vehicle| vehicle.input.as_mut_ptr())
}

pub fn output() -> *const f64 {
    with_vehicle(|vehicle| vehicle.output.as_ptr())
}

pub fn step() {
    with_vehicle(|vehicle| {
        let input = vehicle
            .layout
            .read_input(&vehicle.input, &mut vehicle.wheels);
        vehicle.step_output.clear_for_step();
        vehicle.simulation.step(&input, &mut vehicle.step_output);
        vehicle
            .layout
            .write_output(&vehicle.step_output, &mut vehicle.output);
    });
}

pub fn receive(length: u32) {
    let message: TracksideMessage = BUFFER.with_borrow(|buffer| {
        serde_json::from_slice(&buffer[..length as usize]).expect("unreadable message")
    });
    with_vehicle(|vehicle| vehicle.simulation.receive(&message));
}
