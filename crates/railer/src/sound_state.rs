//! What can be heard, rebuilt every frame as `GameState::sound`. The audio engine only reads it, with
//! the volumes of `GameState::settings.sound`.
//!
//! World axes: X east, Y up, Z south, in metres. Everything is interpolated between two simulation
//! steps, like the image.

use glam::{DVec3, Quat};
use railer_sim::equipment::CabLamp;
use railer_sim::format::track::Side;
use railer_sim::train::{DoorState, HornTone, Train, TrainId};
use serde::Serialize;

use crate::simulation::{AxleCrossing, PlacedVehicle, Simulation};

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

#[derive(Debug, Default, Serialize)]
pub struct SoundState {
    /// In a menu, or stopped through the control API: nothing moves, and nothing should be heard.
    pub is_paused: bool,
    pub listener: Listener,
    /// Of every train, each from its front to its rear. Empty outside a trip.
    pub vehicles: Vec<VehicleSound>,
    /// Of the player's train, like the two values below.
    pub horn: Option<HornTone>,
    pub is_pantograph_raised: bool,
    pub is_line_breaker_closed: bool,
    /// Of the speed control.
    pub speed_warning: Option<SpeedWarning>,
    #[serde(skip)]
    is_signal_repeated: bool,
    #[serde(skip)]
    speed_control_display: (&'static str, &'static str),
    pub rain: RainSound,
    /// What happened since the last frame, in no particular order. Heard once.
    pub events: Vec<SoundEvent>,
    #[serde(skip)]
    simulated_seconds: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum SpeedWarning {
    /// Too fast.
    Alarm,
    /// Emergency braking.
    Braking,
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
    /// Metres per second, positive along the path of the train.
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
    /// The driver has to acknowledge a signal.
    SignalRepeated,
    /// The speed control shows something new.
    SpeedControlBeeped,
}

impl SoundState {
    pub fn update(
        &mut self,
        simulation: &Simulation,
        placed_vehicles: &[PlacedVehicle],
        axle_crossings: Vec<AxleCrossing>,
        listener: Listener,
        rain: &RainAround,
        is_paused: bool,
    ) {
        self.is_paused = is_paused;
        self.listener = listener;
        self.events.clear();
        self.events
            .extend(axle_crossings.into_iter().map(SoundEvent::AxleCrossed));

        let elapsed_seconds = simulation.elapsed_seconds() - self.simulated_seconds;
        self.simulated_seconds = simulation.elapsed_seconds();
        // What is already on when a trip starts did not just change.
        let is_first_frame = self.vehicles.is_empty();
        let mut previous_vehicles = std::mem::take(&mut self.vehicles).into_iter();
        for placed in placed_vehicles {
            let previous = previous_vehicles.next().filter(|previous| {
                previous.train == placed.train && previous.vehicle_index == placed.vehicle_index
            });
            let vehicle = describe_vehicle(simulation, placed, previous.as_ref(), elapsed_seconds);
            if let Some(previous) = previous {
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

        let controls = simulation
            .player_train()
            .map(|train| train.controls)
            .unwrap_or_default();
        if self.horn != controls.horn {
            self.horn = controls.horn;
            self.events.push(SoundEvent::HornChanged(controls.horn));
        }
        if self.is_pantograph_raised != controls.pantograph_raised {
            self.is_pantograph_raised = controls.pantograph_raised;
            self.events.push(SoundEvent::PantographChanged {
                is_raised: controls.pantograph_raised,
            });
        }
        if self.is_line_breaker_closed != controls.line_breaker_closed {
            self.is_line_breaker_closed = controls.line_breaker_closed;
            self.events.push(SoundEvent::LineBreakerChanged {
                is_closed: controls.line_breaker_closed,
            });
        }
        let wipers = simulation
            .player_train()
            .map(|train| &train.vehicles[0].moving_parts);
        let (wiper_phase, wiper_speed) = wipers.map_or((0.0, 0.0), |parts| {
            (parts.wiper_phase(), parts.wiper_speed())
        });
        if self
            .rain
            .follow(rain, wiper_phase, wiper_speed, elapsed_seconds)
        {
            self.events.push(SoundEvent::WipersTurned);
        }
        self.follow_safety_systems(simulation.player_train());
        if is_first_frame {
            self.events.clear();
        }
    }
}

impl SoundState {
    fn follow_safety_systems(&mut self, train: Option<&Train>) {
        let is_signal_repeated = train
            .and_then(Train::signal_repetition)
            .is_some_and(|state| state.lamp == CabLamp::Flashing);
        if is_signal_repeated && !self.is_signal_repeated {
            self.events.push(SoundEvent::SignalRepeated);
        }
        self.is_signal_repeated = is_signal_repeated;

        let speed_control = train.and_then(Train::speed_control);
        self.speed_warning = speed_control.and_then(|state| {
            if state.emergency_cause.is_some() {
                Some(SpeedWarning::Braking)
            } else {
                state.is_alarm_on.then_some(SpeedWarning::Alarm)
            }
        });
        let speed_control_display = speed_control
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
    let middle = train.path.pose_at(track, middle_distance);
    let curvature = train.path.curvature_at(track, middle_distance).abs();
    let status = &vehicle.status;
    let brake_cylinder_bar = status.motor_cylinder_bar.max(status.trailer_cylinder_bar);

    // Several frames can show the same simulation step: the last known rate then still holds.
    let rates = match previous {
        Some(previous) if elapsed_seconds > 0.0 => (
            (brake_cylinder_bar - previous.brake_cylinder_bar) / elapsed_seconds,
            (vehicle.brake_pipe_bar - previous.brake_pipe_bar) / elapsed_seconds,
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
        sounds: simulation.vehicle_folder(placed).to_owned(),
        position: middle.position,
        velocity: middle.forward() * vehicle.speed,
        speed: vehicle.speed,
        traction_share: status.traction_share,
        electric_brake_share: status.electric_brake_effort_share,
        brake_cylinder_bar,
        brake_cylinder_bar_per_second: rates.0,
        brake_pipe_bar: vehicle.brake_pipe_bar,
        brake_pipe_bar_per_second: rates.1,
        is_braking: brake_cylinder_bar > BRAKING_CYLINDER_BAR,
        wheel_positions: placed
            .placement
            .wheelsets
            .iter()
            .map(|wheelset| wheelset.position)
            .collect(),
        curve_radius: (curvature > 1.0 / LARGEST_CURVE_RADIUS).then_some(1.0 / curvature),
        left_doors: vehicle.doors.as_ref().map(|doors| doors.state(Side::Left)),
        right_doors: vehicle.doors.as_ref().map(|doors| doors.state(Side::Right)),
    }
}
