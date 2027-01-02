//! Sounds played once, found in the events of a frame.

use std::collections::HashSet;

use glam::DVec3;
use railer_sim::train::{DoorState, TrainId};

use super::EQUIPMENT_HEIGHT;
use super::sounds_file::OneShotEvent;
use railer_play::sound_state::{SoundEvent, SoundState, VehicleSound};

/// Bar per second in the brake pipe. A service braking stays far below.
const EMERGENCY_VENTING: f64 = 1.0;
const VENTING_OVER: f64 = 0.1;

pub struct OneShot<'a> {
    pub event: OneShotEvent,
    pub vehicle: &'a VehicleSound,
    pub position: DVec3,
    /// How long ago it happened. Negative when the image is late on the simulation.
    pub age_seconds: f64,
}

/// `venting_vehicles` are those whose brake pipe is being emptied by an emergency braking.
pub fn find_one_shots<'a>(
    state: &'a SoundState,
    venting_vehicles: &mut HashSet<(TrainId, usize)>,
) -> Vec<OneShot<'a>> {
    let at_vehicle = |event, vehicle: &'a VehicleSound| OneShot {
        event,
        vehicle,
        position: vehicle.position + DVec3::Y * EQUIPMENT_HEIGHT,
        age_seconds: 0.0,
    };
    let find_vehicle = |train: TrainId, vehicle_index: usize| {
        state
            .vehicles
            .iter()
            .find(|vehicle| vehicle.train == train && vehicle.vehicle_index == vehicle_index)
    };
    let own_train = state.vehicles.first().map(|vehicle| vehicle.train);
    // A sound missing from the set of a vehicle is not played: a wagon has no pantograph.
    let on_own_train = |event: OneShotEvent| {
        state
            .vehicles
            .iter()
            .filter(move |vehicle| Some(vehicle.train) == own_train)
            .map(move |vehicle| at_vehicle(event.clone(), vehicle))
    };
    let in_cab = |event| {
        let leading = state.vehicles.first();
        leading.map(|vehicle| at_vehicle(event, vehicle))
    };
    let mut one_shots = Vec::new();
    for event in &state.events {
        match event {
            SoundEvent::PantographChanged { is_raised } => {
                one_shots.extend(on_own_train(if *is_raised {
                    OneShotEvent::PantographRaise
                } else {
                    OneShotEvent::PantographLower
                }));
            }
            SoundEvent::LineBreakerChanged { .. } => {
                one_shots.extend(on_own_train(OneShotEvent::LineBreaker));
            }
            SoundEvent::CompressorStopped {
                train,
                vehicle_index,
            } => {
                let vehicle = find_vehicle(*train, *vehicle_index)
                    .filter(|vehicle| Some(vehicle.train) == own_train);
                one_shots.extend(
                    vehicle.map(|vehicle| at_vehicle(OneShotEvent::CompressorStop, vehicle)),
                );
            }
            SoundEvent::Coupled(place) => {
                let nearest = state
                    .vehicles
                    .iter()
                    .filter(|vehicle| Some(vehicle.train) == own_train)
                    .min_by(|first, second| {
                        let distance = |vehicle: &VehicleSound| vehicle.position.distance(*place);
                        distance(first).total_cmp(&distance(second))
                    });
                one_shots.extend(nearest.map(|vehicle| OneShot {
                    position: *place + DVec3::Y * EQUIPMENT_HEIGHT,
                    ..at_vehicle(OneShotEvent::Coupling, vehicle)
                }));
            }
            SoundEvent::WipersTurned => one_shots.extend(in_cab(OneShotEvent::WiperTurn)),
            SoundEvent::SignalRepeated => {
                one_shots.extend(in_cab(OneShotEvent::SignalRepetition));
            }
            SoundEvent::SpeedControlBeeped => {
                one_shots.extend(in_cab(OneShotEvent::SpeedControlBeep));
            }
            // Heard for as long as `SoundState::horn` lasts.
            SoundEvent::HornChanged(_) => {}
            SoundEvent::AxleCrossed(crossing) => {
                let Some(vehicle) = find_vehicle(crossing.train, crossing.vehicle_index) else {
                    continue;
                };
                one_shots.push(OneShot {
                    event: if crossing.is_switch {
                        OneShotEvent::Switch
                    } else {
                        OneShotEvent::Joint
                    },
                    vehicle,
                    position: crossing.position,
                    age_seconds: seconds_since_crossing(vehicle, crossing.position),
                });
            }
            SoundEvent::DoorsChanged {
                train,
                vehicle_index,
                state: door_state,
                ..
            } => {
                let event = match door_state {
                    DoorState::Opening => OneShotEvent::DoorsOpen,
                    DoorState::Closing => OneShotEvent::DoorsClose,
                    DoorState::Closed => OneShotEvent::DoorsLock,
                    DoorState::Open => continue,
                };
                one_shots.extend(
                    find_vehicle(*train, *vehicle_index).map(|vehicle| at_vehicle(event, vehicle)),
                );
            }
        }
    }
    for vehicle in &state.vehicles {
        let sent = vehicle
            .events
            .iter()
            .map(|name| OneShotEvent::Event(name.clone()));
        let switched = vehicle.switched.iter().map(|(name, is_on)| {
            if *is_on {
                OneShotEvent::ValueOn(name.clone())
            } else {
                OneShotEvent::ValueOff(name.clone())
            }
        });
        let stepped = vehicle
            .stepped
            .iter()
            .map(|name| OneShotEvent::ValueStep(name.clone()));
        let events = sent.chain(switched).chain(stepped);
        one_shots.extend(events.map(|event| at_vehicle(event, vehicle)));
        let key = (vehicle.train, vehicle.vehicle_index);
        let venting = -vehicle.brake_pipe_bar_per_second;
        if venting > EMERGENCY_VENTING {
            if venting_vehicles.insert(key) {
                one_shots.push(at_vehicle(OneShotEvent::EmergencyVent, vehicle));
            }
        } else if venting < VENTING_OVER {
            venting_vehicles.remove(&key);
        }
    }
    one_shots
}

/// From how far the axle has gone past the node since, in the image shown now.
fn seconds_since_crossing(vehicle: &VehicleSound, node_position: DVec3) -> f64 {
    let squared_speed = vehicle.velocity.length_squared();
    vehicle
        .wheel_positions
        .iter()
        .map(|&wheel| wheel - node_position)
        .min_by(|first, second| first.length_squared().total_cmp(&second.length_squared()))
        .filter(|_| squared_speed > 0.01)
        .map_or(0.0, |offset| offset.dot(vehicle.velocity) / squared_speed)
        .clamp(-0.05, 0.25)
}
