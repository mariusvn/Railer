//! Where the loops come from, and what drives them.

use glam::DVec3;
use railer_sim::train::{DoorState, HornTone, TrainId};

use super::EQUIPMENT_HEIGHT;
use super::acoustics::Ear;
use super::library::Library;
use super::sounds_file::{LoopPlace, Signal};
use crate::sound_state::{RainSound, SoundState, SpeedWarning, VehicleSound};

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EmitterKey {
    pub is_own_train: bool,
    pub sound_set: usize,
    /// Missing for the voice shared by the far sources.
    pub source: Option<SourceKey>,
}

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SourceKey {
    train: TrainId,
    vehicle_index: usize,
    place: SourcePlace,
}

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SourcePlace {
    Bogie(usize),
    Body,
    TrainFront,
}

pub struct Source<'a> {
    pub key: EmitterKey,
    pub place: SourcePlace,
    pub vehicle: &'a VehicleSound,
    pub position: DVec3,
    pub distance: f64,
}

/// What only the player's train has, and the rain around it.
#[derive(Clone, Copy)]
pub struct OwnTrain {
    pub train: TrainId,
    pub horn: Option<HornTone>,
    pub is_powered: bool,
    pub is_compressor_running: bool,
    pub rain: RainSound,
    pub speed_warning: Option<SpeedWarning>,
}

impl SourcePlace {
    pub fn has_loop(self, place: &LoopPlace) -> bool {
        match (self, place) {
            (Self::Bogie(_), LoopPlace::EachBogie)
            | (Self::Body, LoopPlace::Body)
            | (Self::TrainFront, LoopPlace::TrainFront) => true,
            (Self::Bogie(index), LoopPlace::Bogies(bogies)) => bogies.contains(&index),
            _ => false,
        }
    }
}

/// Everywhere a loop can come from, except the cab and the surroundings.
pub fn find_sources<'a>(
    library: &Library,
    state: &'a SoundState,
    own_train: Option<OwnTrain>,
    ear: &Ear,
) -> Vec<Source<'a>> {
    let mut sources = Vec::new();
    let rain_set = library
        .rain_set()
        .filter(|_| state.rain.track_wetness > 0.0);
    for vehicle in &state.vehicles {
        let roof = DVec3::Y * EQUIPMENT_HEIGHT;
        let bogies = vehicle
            .wheel_positions
            .chunks(2)
            .enumerate()
            .map(|(index, wheels)| {
                let middle = wheels.iter().sum::<DVec3>() / wheels.len() as f64;
                (SourcePlace::Bogie(index), middle)
            });
        let body = (SourcePlace::Body, vehicle.position + roof);
        let front = (vehicle.vehicle_index == 0)
            .then(|| vehicle.wheel_positions.first())
            .flatten()
            .map(|&first_wheel| (SourcePlace::TrainFront, first_wheel + roof));
        let vehicle_set = library.set_of_vehicle(&vehicle.sounds);
        for (place, position) in bogies.chain([body]).chain(front) {
            for sound_set in [vehicle_set, rain_set].into_iter().flatten() {
                let loops = &library.sets[sound_set].loops;
                if !loops
                    .iter()
                    .any(|(settings, _)| place.has_loop(&settings.place))
                {
                    continue;
                }
                sources.push(Source {
                    key: EmitterKey {
                        is_own_train: own_train
                            .is_some_and(|own_train| own_train.train == vehicle.train),
                        sound_set,
                        source: Some(SourceKey {
                            train: vehicle.train,
                            vehicle_index: vehicle.vehicle_index,
                            place,
                        }),
                    },
                    place,
                    vehicle,
                    position,
                    distance: position.distance(ear.position),
                });
            }
        }
    }
    sources
}

pub fn signal_value(signal: Signal, vehicle: &VehicleSound, own_train: Option<OwnTrain>) -> f64 {
    let rain = own_train
        .map(|own_train| own_train.rain)
        .unwrap_or_default();
    let own_train = own_train.filter(|own_train| own_train.train == vehicle.train);
    let horn = own_train.and_then(|own_train| own_train.horn);
    let speed_warning = own_train.and_then(|own_train| own_train.speed_warning);
    let as_number = |is_true: bool| f64::from(is_true);
    match signal {
        Signal::Speed => vehicle.speed.abs() * 3.6,
        Signal::MotorEffort => vehicle.traction_share.max(vehicle.electric_brake_share),
        Signal::CylinderBar => vehicle.brake_cylinder_bar,
        Signal::CylinderFilling => vehicle.brake_cylinder_bar_per_second.max(0.0),
        Signal::CylinderVenting => (-vehicle.brake_cylinder_bar_per_second).max(0.0),
        Signal::PipeVenting => (-vehicle.brake_pipe_bar_per_second).max(0.0),
        Signal::Curvature => vehicle.curve_radius.map_or(0.0, |radius| 1000.0 / radius),
        Signal::Powered => as_number(own_train.is_none_or(|own_train| own_train.is_powered)),
        Signal::Compressor => {
            as_number(own_train.is_some_and(|own_train| own_train.is_compressor_running))
        }
        Signal::HornLow => as_number(horn == Some(HornTone::Low)),
        Signal::HornHigh => as_number(horn == Some(HornTone::High)),
        Signal::DoorsClosing => {
            as_number([vehicle.left_doors, vehicle.right_doors].contains(&Some(DoorState::Closing)))
        }
        Signal::Rain => rain.around_listener,
        Signal::RainOnTrain => rain.on_train,
        Signal::TrackWetness => rain.track_wetness,
        Signal::WindscreenWater => rain.windscreen_water,
        Signal::WiperSpeed => rain.wiper_speed,
        Signal::SpeedAlarm => as_number(speed_warning == Some(SpeedWarning::Alarm)),
        Signal::SpeedControlBraking => as_number(speed_warning == Some(SpeedWarning::Braking)),
    }
}
