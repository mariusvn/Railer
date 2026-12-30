//! Loads the `simulation.wasm` of a train. The module gets no import, so no file, network nor
//! clock, a limited memory, and a number of instructions per call. Nothing it returns is trusted.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use anyhow::{Context, anyhow, ensure};
use railer_train::{
    CONTRACT_VERSION, CreatedVehicle, Start, StepInput, StepOutput, TracksideMessage,
    VehicleSimulation,
};
use railer_train_wasm::{Creation, Layout};
use serde::{Deserialize, Serialize};
use wasmtime::{
    Config, Engine, Instance, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, Trap,
    TypedFunc,
};

const FUEL_TO_CREATE: u64 = 1_000_000_000;
const FUEL_PER_STEP: u64 = 10_000_000;
const MOST_MEMORY_BYTES: usize = 256 << 20;
const MOST_TABLE_ELEMENTS: usize = 100_000;
const SAVE_VERSION: u8 = 1;
const OUTSIDE: &str = "a buffer left the memory of the module";

static ENGINE: LazyLock<Result<Engine, String>> = LazyLock::new(|| {
    let mut config = Config::new();
    config.consume_fuel(true);
    Engine::new(&config).map_err(|error| format!("{error:#}"))
});

/// Compiling takes long, and the vehicles of a train often share their module.
static MODULES: LazyLock<Mutex<HashMap<PathBuf, (SystemTime, CompiledModule)>>> =
    LazyLock::new(Mutex::default);

#[derive(Clone)]
struct CompiledModule {
    module: Module,
    file_hash: u64,
}

#[derive(Deserialize, Serialize)]
struct SavedModule<'a> {
    version: u8,
    module_hash: u64,
    /// Without its trailing zeros.
    memory: &'a [u8],
    failure: Option<String>,
}

struct WasmVehicle {
    /// The folder of the module, for messages.
    train_name: String,
    store: Store<StoreLimits>,
    memory: Memory,
    buffer: TypedFunc<u32, u32>,
    step: TypedFunc<(), ()>,
    receive: TypedFunc<u32, ()>,
    input_function: TypedFunc<(), u32>,
    output_function: TypedFunc<(), u32>,
    module_hash: u64,
    input_offset: usize,
    output_offset: usize,
    layout: Layout,
    input: Vec<f64>,
    output: Vec<f64>,
    /// From a message, reported at the next step.
    failure: Option<String>,
}

pub fn create(path: &Path, start: &Start) -> anyhow::Result<CreatedVehicle> {
    load(path, start).with_context(|| path.display().to_string())
}

fn load(path: &Path, start: &Start) -> anyhow::Result<CreatedVehicle> {
    let CompiledModule { module, file_hash } = compiled_module(path)?;
    let imports: Vec<String> = module
        .imports()
        .map(|import| format!("{}::{}", import.module(), import.name()))
        .collect();
    ensure!(
        imports.is_empty(),
        "a train module may import nothing, this one imports {}",
        imports.join(", ")
    );

    let limits = StoreLimitsBuilder::new()
        .memory_size(MOST_MEMORY_BYTES)
        .table_elements(MOST_TABLE_ELEMENTS)
        .instances(1)
        .memories(1)
        .tables(1)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(module.engine(), limits);
    store.limiter(|limits| limits);
    // A module can run code as soon as it is instantiated.
    store.set_fuel(FUEL_TO_CREATE).map_err(explain)?;
    let instance = Instance::new(&mut store, &module, &[]).map_err(explain)?;
    let memory = instance
        .get_memory(&mut store, "memory")
        .context("the module exports no memory")?;

    let version = instance
        .get_typed_func::<(), u32>(&mut store, "railer_contract_version")
        .map_err(explain)?
        .call(&mut store, ())
        .map_err(explain)?;
    ensure!(
        version == CONTRACT_VERSION,
        "the module has contract version {version} instead of {CONTRACT_VERSION}"
    );
    let buffer = instance
        .get_typed_func::<u32, u32>(&mut store, "railer_buffer")
        .map_err(explain)?;
    let create = instance
        .get_typed_func::<u32, u64>(&mut store, "railer_create")
        .map_err(explain)?;
    let step = instance
        .get_typed_func::<(), ()>(&mut store, "railer_step")
        .map_err(explain)?;
    let receive = instance
        .get_typed_func::<u32, ()>(&mut store, "railer_receive")
        .map_err(explain)?;

    store.set_fuel(FUEL_TO_CREATE).map_err(explain)?;
    let length = write_json(&mut store, memory, &buffer, start)?;
    store.set_fuel(FUEL_TO_CREATE).map_err(explain)?;
    let answer = create.call(&mut store, length).map_err(explain)?;
    let (offset, length) = ((answer >> 32) as usize, (answer & 0xffff_ffff) as usize);
    let json = offset
        .checked_add(length)
        .and_then(|end| memory.data(&store).get(offset..end))
        .context("the declaration is outside the memory of the module")?;
    let creation: Creation = serde_json::from_slice(json).context("unreadable declaration")?;

    let layout = Layout::new(&creation.declaration);
    let mut function = |name: &str| {
        instance
            .get_typed_func::<(), u32>(&mut store, name)
            .map_err(explain)
    };
    let input_function = function("railer_input")?;
    let output_function = function("railer_output")?;
    let input_offset = buffer_offset(
        &mut store,
        memory,
        &input_function,
        "railer_input",
        layout.input_length(),
    )?;
    let output_offset = buffer_offset(
        &mut store,
        memory,
        &output_function,
        "railer_output",
        layout.output_length(),
    )?;

    let train_name = path
        .parent()
        .and_then(Path::file_name)
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    Ok(CreatedVehicle {
        simulation: Box::new(WasmVehicle {
            train_name,
            store,
            memory,
            buffer,
            step,
            receive,
            input_function,
            output_function,
            module_hash: file_hash,
            input_offset,
            output_offset,
            layout,
            input: vec![0.0; layout.input_length()],
            output: vec![0.0; layout.output_length()],
            failure: None,
        }),
        declaration: creation.declaration,
        values: creation.values,
        train_lines: creation.train_lines,
    })
}

/// Asks the module for one of its buffers, and checks that it lies in its memory.
fn buffer_offset(
    store: &mut Store<StoreLimits>,
    memory: Memory,
    function: &TypedFunc<(), u32>,
    name: &str,
    length: usize,
) -> anyhow::Result<usize> {
    store.set_fuel(FUEL_TO_CREATE).map_err(explain)?;
    let offset = function.call(&mut *store, ()).map_err(explain)? as usize;
    let size = memory.data_size(&*store);
    ensure!(
        offset.is_multiple_of(align_of::<f64>())
            && offset <= size
            && length <= (size - offset) / size_of::<f64>(),
        "{name} returns a buffer that is not {length} numbers of the memory of the module"
    );
    Ok(offset)
}

/// FNV-1a: a save outlives the build of the game, unlike the hashes of the standard library.
fn hash_of(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn compiled_module(path: &Path) -> anyhow::Result<CompiledModule> {
    let engine = ENGINE.as_ref().map_err(|error| anyhow!("{error}"))?;
    let modified = fs::metadata(path)?.modified()?;
    // Held while compiling, so that no module is compiled twice.
    let mut modules = MODULES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((compiled_at, module)) = modules.get(path)
        && *compiled_at == modified
    {
        return Ok(module.clone());
    }
    let bytes = fs::read(path)?;
    let module = CompiledModule {
        module: Module::new(engine, &bytes).map_err(explain)?,
        file_hash: hash_of(&bytes),
    };
    modules.insert(path.to_owned(), (modified, module.clone()));
    Ok(module)
}

fn explain(error: wasmtime::Error) -> anyhow::Error {
    if error.downcast_ref::<Trap>() == Some(&Trap::OutOfFuel) {
        anyhow!("the simulation never answered")
    } else {
        anyhow!("{error:#}")
    }
}

/// Into the buffer that the module gives. Returns the length.
fn write_json(
    store: &mut Store<StoreLimits>,
    memory: Memory,
    buffer: &TypedFunc<u32, u32>,
    content: &impl serde::Serialize,
) -> anyhow::Result<u32> {
    let json = serde_json::to_vec(content)?;
    let length = u32::try_from(json.len())?;
    let offset = buffer.call(&mut *store, length).map_err(explain)? as usize;
    memory
        .write(store, offset, &json)
        .context("railer_buffer returns a place outside the memory of the module")?;
    Ok(length)
}

impl WasmVehicle {
    fn try_step(&mut self, input: &StepInput, output: &mut StepOutput) -> anyhow::Result<()> {
        self.layout.write_input(input, &mut self.input);
        let bytes = self
            .memory
            .data_mut(&mut self.store)
            .get_mut(self.input_offset..)
            .context(OUTSIDE)?;
        for (slot, number) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(&self.input) {
            slot.copy_from_slice(&number.to_le_bytes());
        }
        self.store.set_fuel(FUEL_PER_STEP).map_err(explain)?;
        self.step.call(&mut self.store, ()).map_err(explain)?;
        let bytes = self
            .memory
            .data(&self.store)
            .get(self.output_offset..)
            .context(OUTSIDE)?;
        for (number, slot) in self.output.iter_mut().zip(bytes.as_chunks::<8>().0) {
            *number = f64::from_le_bytes(*slot);
        }
        self.layout
            .read_output(&self.output, output)
            .map_err(|error| anyhow!("{error}"))
    }

    /// Once the saved memory is in place.
    fn find_buffers(&mut self) -> anyhow::Result<()> {
        self.input_offset = buffer_offset(
            &mut self.store,
            self.memory,
            &self.input_function,
            "railer_input",
            self.layout.input_length(),
        )?;
        self.output_offset = buffer_offset(
            &mut self.store,
            self.memory,
            &self.output_function,
            "railer_output",
            self.layout.output_length(),
        )?;
        Ok(())
    }

    fn try_receive(&mut self, message: &TracksideMessage) -> anyhow::Result<()> {
        self.store.set_fuel(FUEL_PER_STEP).map_err(explain)?;
        let length = write_json(&mut self.store, self.memory, &self.buffer, message)?;
        self.store.set_fuel(FUEL_PER_STEP).map_err(explain)?;
        self.receive.call(&mut self.store, length).map_err(explain)
    }
}

impl VehicleSimulation for WasmVehicle {
    fn step(&mut self, input: &StepInput, output: &mut StepOutput) {
        if self.failure.is_none()
            && let Err(error) = self.try_step(input, output)
        {
            self.failure = Some(format!("{}: {error:#}", self.train_name));
        }
        if let Some(failure) = &self.failure {
            output.failure = Some(failure.clone());
        }
    }

    fn receive(&mut self, message: &TracksideMessage) {
        if self.failure.is_none()
            && let Err(error) = self.try_receive(message)
        {
            self.failure = Some(format!("{}: {error:#}", self.train_name));
        }
    }

    fn save(&self) -> Option<Vec<u8>> {
        let memory = self.memory.data(&self.store);
        let used_length = memory
            .iter()
            .rposition(|&byte| byte != 0)
            .map_or(0, |last| last + 1);
        postcard::to_allocvec(&SavedModule {
            version: SAVE_VERSION,
            module_hash: self.module_hash,
            memory: &memory[..used_length],
            failure: self.failure.clone(),
        })
        .ok()
    }

    fn restore(&mut self, state: &[u8]) -> Result<(), String> {
        let saved: SavedModule = postcard::from_bytes(state)
            .map_err(|error| format!("{}: unreadable saved state: {error}", self.train_name))?;
        if saved.version != SAVE_VERSION || saved.module_hash != self.module_hash {
            return Err(format!(
                "{}: the module has changed since the save",
                self.train_name
            ));
        }
        let missing_bytes = saved
            .memory
            .len()
            .saturating_sub(self.memory.data_size(&self.store));
        if missing_bytes > 0 {
            let pages = (missing_bytes as u64).div_ceil(self.memory.page_size(&self.store));
            // The limiter of the store refuses a memory that is too large, and changes nothing.
            self.memory
                .grow(&mut self.store, pages)
                .map_err(|error| format!("{}: {error:#}", self.train_name))?;
        }
        let (used, rest) = self
            .memory
            .data_mut(&mut self.store)
            .split_at_mut(saved.memory.len());
        used.copy_from_slice(saved.memory);
        rest.fill(0);
        self.failure = saved.failure;
        // The memory is already replaced: a vehicle whose buffers are wrong must not run on it.
        if let Err(error) = self.find_buffers() {
            let failure = format!("{}: {error:#}", self.train_name);
            self.failure = Some(failure.clone());
            return Err(failure);
        }
        Ok(())
    }
}

/// Also checks that the example of the authors still compiles.
#[cfg(test)]
#[path = "../../../../examples/example_train/src/lib.rs"]
mod example_train;

#[cfg(test)]
mod tests {
    use railer_train::{DrivenBy, Handling, StartState, WheelState};

    use super::*;

    #[test]
    #[ignore = "needs examples/example_train built as wasm"]
    fn example_module_runs_like_its_native_code() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../trains/example_train/simulation.wasm");
        let start = Start {
            driven_by: DrivenBy::Player,
            state: StartState::Ready,
            speed: 0.0,
            is_service_brake_applied: false,
            is_leading: true,
            handling: Handling::Easy,
        };
        let native = example_train::create(&start);
        let mut wasm = create(&path, &start).unwrap();
        assert_eq!(
            serde_json::to_string(&wasm.declaration).unwrap(),
            serde_json::to_string(&native.declaration).unwrap()
        );

        let declaration = &wasm.declaration;
        let controls: Vec<f64> = declaration
            .controls
            .iter()
            .map(|control| control.start_position)
            .collect();
        let wheels = vec![WheelState::default(); declaration.wheel_groups.len()];
        let pipes_bar = vec![5.0; declaration.pipes.len()];
        let mut output = StepOutput::new(declaration);
        let input = StepInput {
            step_seconds: 0.01,
            speed: 10.0,
            line_voltage_volts: 0.0,
            is_leading: true,
            train_length: 20.0,
            controls: &controls,
            wheels: &wheels,
            pipes_bar: &pipes_bar,
            train_lines: &[],
        };
        for _ in 0..1000 {
            output.clear_for_step();
            wasm.simulation.step(&input, &mut output);
            assert_eq!(output.failure, None);
        }

        let saved = wasm.simulation.save().unwrap();
        let mut restored = create(&path, &start).unwrap();
        restored.simulation.restore(&saved).unwrap();
        let mut restored_output = output.clone();
        for _ in 0..1000 {
            output.clear_for_step();
            wasm.simulation.step(&input, &mut output);
            restored_output.clear_for_step();
            restored.simulation.step(&input, &mut restored_output);
            assert_eq!(format!("{restored_output:?}"), format!("{output:?}"));
        }
    }
}
