//! What a train loaded as WASM and the game share: how the contract crosses the memory of the
//! module. `guest` is the side of the train.

pub mod guest;
mod layout;

pub use layout::Layout;

use railer_train::{Value, VehicleDeclaration};
use serde::{Deserialize, Serialize};

/// What `railer_create` returns, as JSON.
#[derive(Deserialize, Serialize)]
pub struct Creation {
    pub declaration: VehicleDeclaration,
    pub values: Vec<Value>,
    pub train_lines: Vec<f64>,
}
