//! What can be heard, rebuilt every frame as `GameState::sound`. The audio engine only reads it, with
//! the volumes of `GameState::settings.sound`.
//!
//! World axes: X east, Y up, Z south, in metres. Everything is interpolated between two simulation
//! steps, like the image.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{DVec3, Quat};
use railer_sim::format::track::Side;
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::train::{CabLamp, DoorState, HornTone, ShortText, Train, TrainId, Vehicle};
use railer_train::Value;
use railer_train::names::{controls, values};
use serde::Serialize;

use crate::simulation::{AxleCrossing, PlacedVehicle, Simulation, SimulationNews};

/// Bar, in the brake cylinders: enough to press the brakes.
const BRAKING_CYLINDER_BAR: f64 = 0.2;
/// Beyond this radius in metres, a track is straight.
const LARGEST_CURVE_RADIUS: f64 = 10_000.0;
/// Shares of the sky below which no rain reaches the train, and above which all of it does.
const SHELTERED_SKY: f64 = 0.6;
const OPEN_SKY: f64 = 0.9;
/// For the windscreen to lose about two thirds of its water, wiped or not. Estimated.
const WIPED_DRYING_SECONDS: f64 = 5.0;
const DRYING_SECONDS: f64 = 60.0;
/// Of wipers that turn round, in sweeps per second: only parked ones have none.
const LEAST_WIPER_SPEED: f64 = 0.01;
/// Metres from the listener, beyond which another train than the player's is not heard.
pub const SOUNDING_TRAIN_DISTANCE: f64 = 1_500.0;
/// Besides the player's.
const MOST_OTHER_SOUNDING_TRAINS: usize = 3;

#[derive(Debug, Default, Serialize)]
pub struct SoundState {
    /// In a menu, or stopped through the control API: nothing moves, and nothing should be heard.
    pub is_paused: bool,
    pub listener: Listener,
    /// Of the player's train first, then of the nearest ones, each from its front to its rear. Empty
    /// outside a trip.
    pub vehicles: Vec<VehicleSound>,
    /// Of the player's train, like the two values below.
    pub horn: Option<HornTone>,
    pub is_pantograph_raised: bool,
    pub is_line_breaker_closed: bool,
    /// Of the speed control.
    pub speed_warning: Option<SpeedWarning>,
    #[serde(skip)]
    speed_control_display: (ShortText, ShortText),
    /// Those of the level crossings that ring now.
    pub bells: Vec<Bell>,
    pub rain: RainSound,
    /// What happened since the last frame, in no particular order. Heard once.
    pub events: Vec<SoundEvent>,
    #[serde(skip)]
    simulated_seconds: f64,
    /// Of the player's train, in the previous frame.
    #[serde(skip)]
    leading_end: Option<VehicleEnd>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum SpeedWarning {
    /// Too fast.
    Alarm,
    /// Emergency braking.
    Braking,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Bell {
    pub crossing: u32,
    pub position: DVec3,
}

/// What the weather does around the train, from 0 to 1.
pub struct RainAround {
    pub rain: f64,
    pub track_wetness: f64,
    /// Share of the sky that can be seen: little under a roof, almost none in a tunnel.
    pub sky_above_listener: f64,
    pub sky_above_train: f64,
}

/// From 0 to 1, except the speed.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct RainSound {
    pub around_listener: f64,
    /// On the cab of the player's train.
    pub on_train: f64,
    pub track_wetness: f64,
    pub windscreen_water: f64,
    /// In sweeps per second. Zero only when the wipers are parked.
    pub wiper_speed: f64,
    #[serde(skip)]
    wiper_phase: f64,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Listener {
    pub position: DVec3,
    /// Of the camera: X right, Y up, -Z forward.
    pub orientation: Quat,
    pub is_in_cab: bool,
    /// Changes when the camera jumps: its movement is then not a speed.
    pub camera_cut_count: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct VehicleSound {
    pub train: TrainId,
    /// Counted from the front of the train.
    pub vehicle_index: usize,
    /// Folder of the vehicle in `content/vehicles`, such as `z27500`: it chooses the sounds.
    pub sounds: String,
    /// Middle of the vehicle, at the top of the rails.
    pub position: DVec3,
    /// Metres per second.
    pub velocity: DVec3,
    /// Metres per second, positive towards the front of the train.
    pub speed: f64,
    /// From 0 to 1, the starting effort.
    pub traction_share: f64,
    /// From 0 to 1, the full electric brake.
    pub electric_brake_share: f64,
    /// The highest of the vehicle.
    pub brake_cylinder_bar: f64,
    /// Positive when filling, negative when venting.
    pub brake_cylinder_bar_per_second: f64,
    pub brake_pipe_bar: f64,
    /// Negative when the pipe is being emptied.
    pub brake_pipe_bar_per_second: f64,
    /// The brakes press on the wheels.
    pub is_braking: bool,
    /// One per axle, from the front, at the top of the rails.
    pub wheel_positions: Vec<DVec3>,
    /// In metres, never negative. Missing on straight track.
    pub curve_radius: Option<f64>,
    /// Missing on a vehicle without doors.
    pub left_doors: Option<DoorState>,
    pub right_doors: Option<DoorState>,
    pub is_compressor_running: bool,
    #[serde(skip)]
    pub names: Arc<TrainNames>,
    /// In the order of `names.values`: flags and lamps count as 0 or 1, what is missing as 0.
    #[serde(skip)]
    pub values: Vec<f64>,
    /// Events that the train sent since the last frame.
    pub events: Vec<String>,
    /// Values that went on, or off, since the last frame.
    pub switched: Vec<(String, bool)>,
    /// Values that went from a whole number to another one since the last frame, such as a notch.
    pub stepped: Vec<String>,
}

/// What a vehicle declares and the sounds can use.
#[derive(Debug, Default)]
pub struct TrainNames {
    pub values: Vec<String>,
    pub events: Vec<String>,
}

impl VehicleSound {
    pub fn value(&self, name: &str) -> f64 {
        let index = self.names.values.iter().position(|known| known == name);
        index.map_or(0.0, |index| self.values[index])
    }
}

#[derive(Clone, Debug, Serialize)]
pub enum SoundEvent {
    /// An axle went over a joint or a switch.
    AxleCrossed(AxleCrossing),
    DoorsChanged {
        train: TrainId,
        vehicle_index: usize,
        side: Side,
        state: DoorState,
    },
    /// Missing when the horn stops.
    HornChanged(Option<HornTone>),
    PantographChanged {
        is_raised: bool,
    },
    LineBreakerChanged {
        is_closed: bool,
    },
    /// At either end of their sweep.
    WipersTurned,
    CompressorStopped {
        train: TrainId,
        vehicle_index: usize,
    },
    /// The driver has to acknowledge a signal.
    SignalRepeated,
    /// The speed control shows something new.
    SpeedControlBeeped,
    /// The player's train met another one, here.
    Coupled(DVec3),
}

impl SoundState {
    pub fn update(
        &mut self,
        simulation: &mut Simulation,
        placed_vehicles: &[PlacedVehicle],
        news: SimulationNews,
        listener: Listener,
        rain: &RainAround,
        is_paused: bool,
    ) {
        self.is_paused = is_paused;
        self.listener = listener;
        self.events.clear();

        let elapsed_seconds = simulation.elapsed_seconds() - self.simulated_seconds;
        self.simulated_seconds = simulation.elapsed_seconds();
        let player = simulation.player_train_id();
        // What the other cab reads did not just change.
        let leading_end = simulation.player_train().map(Train::leading_end);
        if self.leading_end != leading_end {
            self.leading_end = leading_end;
            self.vehicles
                .retain(|vehicle| Some(vehicle.train) != player);
        }
        // What is already on when a trip starts did not just change.
        let is_first_frame = !self
            .vehicles
            .iter()
            .any(|vehicle| Some(vehicle.train) == player);
        let mut previous_vehicles: BTreeMap<(TrainId, usize), VehicleSound> =
            std::mem::take(&mut self.vehicles)
                .into_iter()
                .map(|vehicle| ((vehicle.train, vehicle.vehicle_index), vehicle))
                .collect();
        let sounding_trains = sounding_trains(simulation, placed_vehicles, listener.position);
        for placed in placed_vehicles {
            if !sounding_trains.contains(&placed.train) {
                continue;
            }
            let previous = previous_vehicles.remove(&(placed.train, placed.vehicle_index));
            let sent_events = simulation
                .world
                .trains
                .get_mut(&placed.train)
                .map(|train| train.vehicles[placed.vehicle_index].systems.take_events())
                .unwrap_or_default();
            let mut vehicle =
                describe_vehicle(simulation, placed, previous.as_ref(), elapsed_seconds);
            // What a train sent before it could be heard is not heard.
            if previous.is_some() {
                vehicle.events = sent_events
                    .into_iter()
                    .filter_map(|event| vehicle.names.events.get(event).cloned())
                    .collect();
            }
            if let Some(previous) = previous {
                vehicle.switched = previous
                    .values
                    .iter()
                    .zip(&vehicle.values)
                    .zip(&vehicle.names.values)
                    .filter(|((before, now), _)| (**before > 0.0) != (**now > 0.0))
                    .map(|((_, now), name)| (name.clone(), *now > 0.0))
                    .collect();
                vehicle.stepped = previous
                    .values
                    .iter()
                    .zip(&vehicle.values)
                    .zip(&vehicle.names.values)
                    .filter(|((before, now), _)| {
                        before != now && before.fract() == 0.0 && now.fract() == 0.0
                    })
                    .map(|(_, name)| name.clone())
                    .collect();
                if previous.is_compressor_running && !vehicle.is_compressor_running {
                    self.events.push(SoundEvent::CompressorStopped {
                        train: placed.train,
                        vehicle_index: placed.vehicle_index,
                    });
                }
                for (side, before, now) in [
                    (Side::Left, previous.left_doors, vehicle.left_doors),
                    (Side::Right, previous.right_doors, vehicle.right_doors),
                ] {
                    if let Some(state) = now
                        && now != before
                    {
                        self.events.push(SoundEvent::DoorsChanged {
                            train: placed.train,
                            vehicle_index: placed.vehicle_index,
                            side,
                            state,
                        });
                    }
                }
            }
            self.vehicles.push(vehicle);
        }

        let heard_crossings = news
            .axle_crossings
            .into_iter()
            .filter(|crossing| sounding_trains.contains(&crossing.train));
        self.events
            .extend(heard_crossings.map(SoundEvent::AxleCrossed));
        self.events
            .extend(news.coupling_place.map(SoundEvent::Coupled));

        let first_own_event = self.events.len();
        let horn = simulation
            .player_train()
            .and_then(|train| train.controls().horn);
        if self.horn != horn {
            self.horn = horn;
            self.events.push(SoundEvent::HornChanged(horn));
        }
        let leading = simulation.player_train().map(Train::leading_vehicle);
        let is_raised = leading.is_some_and(|vehicle| vehicle.flag(values::PANTOGRAPH_RAISED));
        if self.is_pantograph_raised != is_raised {
            self.is_pantograph_raised = is_raised;
            self.events
                .push(SoundEvent::PantographChanged { is_raised });
        }
        let is_closed = leading.is_some_and(|vehicle| vehicle.flag(values::LINE_BREAKER_CLOSED));
        if self.is_line_breaker_closed != is_closed {
            self.is_line_breaker_closed = is_closed;
            self.events
                .push(SoundEvent::LineBreakerChanged { is_closed });
        }
        let wipers = simulation
            .player_train()
            .map(|train| &train.leading_vehicle().moving_parts);
        let (wiper_phase, wiper_speed) = wipers.map_or((0.0, 0.0), |parts| {
            (parts.wiper_phase(), parts.wiper_speed())
        });
        if self
            .rain
            .follow(rain, wiper_phase, wiper_speed, elapsed_seconds)
        {
            self.events.push(SoundEvent::WipersTurned);
        }
        self.follow_safety_systems(simulation.player_train(), news.is_signal_repeated);
        if is_first_frame {
            self.events.truncate(first_own_event);
        }
    }
}

impl SoundState {
    fn follow_safety_systems(&mut self, train: Option<&Train>, is_signal_repeated: bool) {
        if is_signal_repeated && train.and_then(Train::signal_repetition).is_some() {
            self.events.push(SoundEvent::SignalRepeated);
        }

        let speed_control = train.and_then(Train::speed_control);
        self.speed_warning = speed_control.as_ref().and_then(|state| {
            if state.is_emergency_braking {
                Some(SpeedWarning::Braking)
            } else {
                state.is_alarm_on.then_some(SpeedWarning::Alarm)
            }
        });
        let speed_control_display = speed_control
            .as_ref()
            .map(|state| (state.auxiliary_display, state.main_display))
            .unwrap_or_default();
        if speed_control_display != self.speed_control_display {
            self.speed_control_display = speed_control_display;
            self.events.push(SoundEvent::SpeedControlBeeped);
        }
    }
}

impl RainSound {
    /// Returns true when the wipers have just turned round.
    fn follow(
        &mut self,
        around: &RainAround,
        wiper_phase: f64,
        wiper_speed: f64,
        elapsed_seconds: f64,
    ) -> bool {
        let exposure = (around.sky_above_train - SHELTERED_SKY) / (OPEN_SKY - SHELTERED_SKY);
        self.around_listener = around.rain * around.sky_above_listener;
        self.on_train = around.rain * exposure.clamp(0.0, 1.0);
        self.track_wetness = around.track_wetness;

        let has_turned =
            wiper_phase < self.wiper_phase || (self.wiper_phase < 0.5 && wiper_phase >= 0.5);
        self.wiper_phase = wiper_phase;
        let is_wiping = wiper_phase > 0.0;
        self.wiper_speed = if is_wiping {
            wiper_speed.max(LEAST_WIPER_SPEED)
        } else {
            0.0
        };

        let drying_seconds = if is_wiping {
            WIPED_DRYING_SECONDS
        } else {
            DRYING_SECONDS
        };
        let water_left = (-elapsed_seconds.max(0.0) / drying_seconds).exp();
        self.windscreen_water = (self.windscreen_water * water_left).max(self.on_train);
        has_turned
    }
}

/// The player's train, then the nearest ones within hearing.
fn sounding_trains(
    simulation: &Simulation,
    placed_vehicles: &[PlacedVehicle],
    listener: DVec3,
) -> Vec<TrainId> {
    let player = simulation.player_train_id();
    let mut others: Vec<(f64, TrainId)> = placed_vehicles
        .chunk_by(|first, second| first.train == second.train)
        .map(|vehicles| vehicles[0].train)
        .filter(|&id| Some(id) != player)
        .filter_map(|id| {
            let train = simulation.world.trains.get(&id)?;
            Some((simulation.distance_to_train(train, listener), id))
        })
        .filter(|&(distance, _)| distance <= SOUNDING_TRAIN_DISTANCE)
        .collect();
    others.sort_by(|first, second| first.0.total_cmp(&second.0));
    others.truncate(MOST_OTHER_SOUNDING_TRAINS);
    player
        .into_iter()
        .chain(others.into_iter().map(|(_, id)| id))
        .collect()
}

fn describe_vehicle(
    simulation: &Simulation,
    placed: &PlacedVehicle,
    previous: Option<&VehicleSound>,
    elapsed_seconds: f64,
) -> VehicleSound {
    let track = &simulation.world.track;
    let train = &simulation.world.trains[&placed.train];
    let vehicle = &train.vehicles[placed.vehicle_index];
    let middle_distance = placed.front_distance - vehicle.shape.length / 2.0;
    let middle = train.body_path().pose_at(track, middle_distance);
    let curvature = train.body_path().curvature_at(track, middle_distance).abs();
    let number = |name: &str| vehicle.number(name).unwrap_or(0.0);
    let sounds = simulation.sound_set(placed).to_owned();
    let declaration = vehicle.systems.declaration();
    let names = previous
        .filter(|previous| {
            previous.sounds == sounds && previous.names.values.len() == declaration.values.len()
        })
        .map_or_else(
            || {
                Arc::new(TrainNames {
                    values: declaration
                        .values
                        .iter()
                        .map(|value| value.name.clone())
                        .collect(),
                    events: declaration.events.clone(),
                })
            },
            |previous| previous.names.clone(),
        );
    let brake_cylinder_bar =
        number(values::MOTOR_CYLINDER_BAR).max(number(values::TRAILER_CYLINDER_BAR));

    // Several frames can show the same simulation step: the last known rate then still holds.
    let rates = match previous {
        Some(previous) if elapsed_seconds > 0.0 => (
            (brake_cylinder_bar - previous.brake_cylinder_bar) / elapsed_seconds,
            (vehicle.brake_pipe_bar() - previous.brake_pipe_bar) / elapsed_seconds,
        ),
        Some(previous) if elapsed_seconds == 0.0 => (
            previous.brake_cylinder_bar_per_second,
            previous.brake_pipe_bar_per_second,
        ),
        _ => (0.0, 0.0),
    };
    VehicleSound {
        train: placed.train,
        vehicle_index: placed.vehicle_index,
        sounds,
        position: middle.position,
        velocity: middle.forward() * vehicle.speed,
        speed: vehicle.speed,
        traction_share: number(values::TRACTION_SHARE),
        electric_brake_share: number(values::ELECTRIC_BRAKE_EFFORT_SHARE),
        brake_cylinder_bar,
        brake_cylinder_bar_per_second: rates.0,
        brake_pipe_bar: vehicle.brake_pipe_bar(),
        brake_pipe_bar_per_second: rates.1,
        is_braking: brake_cylinder_bar > BRAKING_CYLINDER_BAR,
        wheel_positions: placed
            .placement
            .wheelsets
            .iter()
            .map(|wheelset| wheelset.position)
            .collect(),
        curve_radius: (curvature > 1.0 / LARGEST_CURVE_RADIUS).then_some(1.0 / curvature),
        left_doors: door_state(vehicle, controls::DOORS_LEFT, values::LEFT_DOORS),
        right_doors: door_state(vehicle, controls::DOORS_RIGHT, values::RIGHT_DOORS),
        is_compressor_running: vehicle.flag(values::COMPRESSOR_RUNNING),
        values: (0..names.values.len())
            .map(|index| as_number(vehicle.systems.read(index)))
            .collect(),
        names,
        events: Vec::new(),
        switched: Vec::new(),
        stepped: Vec::new(),
    }
}

fn as_number(value: Value) -> f64 {
    match value {
        Value::Number(number) => number,
        Value::Flag(is_on) => f64::from(is_on),
        Value::Lamp(lamp) => f64::from(lamp != CabLamp::Off),
        Value::Text(_) | Value::Missing => 0.0,
    }
}

/// Missing on a vehicle without doors.
fn door_state(vehicle: &Vehicle, control: &str, value: &str) -> Option<DoorState> {
    let systems = &vehicle.systems;
    let is_asked_open = systems.position(systems.control(control)?) == 1.0;
    let openness = vehicle.number(value)?;
    Some(match is_asked_open {
        true if openness >= 1.0 => DoorState::Open,
        true => DoorState::Opening,
        false if openness <= 0.0 => DoorState::Closed,
        false => DoorState::Closing,
    })
}
