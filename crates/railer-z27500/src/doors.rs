//! Passenger doors, driven by the prepared 72 V, and the door loop.

use railer_train_parts::simple::DoorSettings;
use railer_train_parts::simple::doors::{Doors, DoorsMemory};

use crate::controls::{Control, Positions};
use crate::vehicle::Links;

pub(crate) struct PassengerDoors(Option<Doors>);

impl PassengerDoors {
    pub fn new(settings: Option<DoorSettings>) -> Self {
        Self(settings.map(Doors::new))
    }

    pub fn memory(&self) -> Option<DoorsMemory> {
        self.0.as_ref().map(Doors::memory)
    }

    pub fn restore_memory(&mut self, memory: Option<DoorsMemory>) {
        if let (Some(doors), Some(memory)) = (&mut self.0, memory) {
            doors.restore_memory(memory);
        }
    }

    pub fn are_closed(&self) -> bool {
        self.0.as_ref().is_none_or(Doors::are_closed)
    }

    pub fn step(
        &mut self,
        positions: &Positions,
        are_others_open: bool,
        step_seconds: f64,
        links: &mut Links,
    ) {
        links.moving_door_sides = 0;
        // Without supply they do not move.
        let is_fed = links.is_prepared && positions.is_on(Control::BreakerDoors);
        if let Some(doors) = &mut self.0 {
            if is_fed {
                doors.ask([
                    positions.is_on(Control::DoorsLeft),
                    positions.is_on(Control::DoorsRight),
                ]);
                doors.step(step_seconds);
                links.moving_door_sides = doors.moving_sides();
            }
            links.door_openness = doors.openness;
        }
        links.is_door_loop_closed = links.is_prepared && !are_others_open && self.are_closed();
    }
}
