//! Keeps what the loading threads send to the graphics card apart from the changes of the window surface.
//!
//! wgpu waits for an idle card before it changes the surface. Anything that another thread submits
//! meanwhile makes this fail, and the game stops.

use std::sync::{PoisonError, RwLock};

static GATE: RwLock<()> = RwLock::new(());

/// The only way to submit from another thread than the one of the window.
pub fn submit_aside(queue: &wgpu::Queue, commands: Option<wgpu::CommandBuffer>) {
    let _others_may_submit_too = GATE.read().unwrap_or_else(PoisonError::into_inner);
    queue.submit(commands);
}

pub fn configure_surface(
    surface: &wgpu::Surface<'_>,
    device: &wgpu::Device,
    configuration: &wgpu::SurfaceConfiguration,
) {
    let _nobody_submits = GATE.write().unwrap_or_else(PoisonError::into_inner);
    surface.configure(device, configuration);
}
