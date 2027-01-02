//! `vehicle.ron`: shape, masses, resistance and equipment of a vehicle.

use anyhow::{Context, ensure};
use glam::DVec3;
use railer_train::{ValueKind, VehicleDeclaration};
use railer_train_parts::simple::{DoorSettings, EquipmentSettings, SimpleVehicleSettings};
use serde::{Deserialize, Serialize};

use super::{ContentFile, ensure_not_negative, ensure_positive, from_ron};
use crate::goods::Goods;
use crate::train::VehicleShape;
use crate::world::STEP_SECONDS;

/// Stiffness of a coupler times the square of the step, divided by the mass of the vehicle. The
/// simulation is unstable from about 0.3.
const LARGEST_STIFFNESS_RATIO: f64 = 0.25;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleFile {
    /// Left out inside `train.ron`.
    #[serde(default)]
    pub version: u32,
    pub name: String,
    /// Before the number of each wagon of this type, such as `EAOS`. Missing for what needs none.
    #[serde(default)]
    pub code: Option<String>,
    /// Missing when the number is not painted.
    #[serde(default)]
    pub number_place: Option<NumberPlace>,
    pub empty_mass_kilograms: f64,
    /// Always on board, such as the passengers.
    #[serde(default)]
    pub payload_kilograms: f64,
    /// What a wagon can carry, one at a time.
    #[serde(default)]
    pub loads: Vec<WagonLoad>,
    /// Of the braking force of the empty wagon, once loaded: the empty-loaded changeover.
    #[serde(default = "same_force")]
    pub loaded_brake_factor: f64,
    /// What it carries when it is made, from its consist.
    #[serde(skip)]
    pub goods: Option<Goods>,
    /// Rotating parts resist acceleration as if the vehicle were this many times heavier.
    pub rotating_mass_factor: f64,
    /// From 0, a wagon, to 1.
    pub motor_axle_mass_share: f64,
    pub running_resistance: RunningResistance,
    pub coupler: CouplerSettings,
    /// Ends with a cab. A train only changes ends where there is one.
    #[serde(default)]
    pub cabs: Vec<VehicleEnd>,
    /// Missing when the vehicle sets no limit of its own.
    #[serde(default)]
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    /// Missing on a vehicle without passenger doors.
    #[serde(default)]
    pub doors: Option<DoorSettings>,
    /// Native module of the game that simulates the vehicle, instead of the simple version.
    #[serde(default)]
    pub simulation: Option<String>,
    /// Who simulates the vehicle when the AI drives it.
    #[serde(default)]
    pub ai_simulation: AiSimulation,
    /// Runs in this order.
    pub equipment: Vec<EquipmentSettings>,
    pub shape: VehicleShape,
    /// Nodes of the model that move on the vehicle. The wheels turn by themselves.
    #[serde(default)]
    pub animations: Vec<NodeAnimation>,
    #[serde(default)]
    pub lamps: Vec<EndLamps>,
    /// Missing when the rain does not show on them.
    #[serde(default)]
    pub cab_windows: Option<CabWindows>,
    /// Those of the rear end, in the axes of the body as it stands, for a cab that does not turn
    /// around or differs from the front one.
    #[serde(default)]
    pub rear_cab_windows: Option<CabWindows>,
    /// Where passengers go. Without any, nobody gets on.
    #[serde(default)]
    pub saloons: Vec<Saloon>,
}

/// The inside of a body. Lengths are in metres, in the axes of the body: `along` from its middle towards
/// the front, `across` from its axis towards the left, and heights from the top of the rails.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saloon {
    /// In `shape.bodies`, counted from 0.
    pub body: usize,
    /// There is one on each side.
    pub doors: Vec<SaloonDoor>,
    /// The way that passengers walk, from the front to the rear.
    pub aisle: Vec<AislePoint>,
    pub seat_rows: Vec<SeatRow>,
    #[serde(default = "usual_cushion_height")]
    pub cushion_height: f64,
}

/// Above the floor of its row.
fn usual_cushion_height() -> f64 {
    0.44
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaloonDoor {
    /// Of the middle of the opening.
    pub along: f64,
    /// Of the free way, once open.
    pub half_width: f64,
    /// From the axis of the body to the closed doors.
    pub threshold: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AislePoint {
    pub along: f64,
    #[serde(default)]
    pub across: f64,
    pub floor: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatRow {
    pub faces: VehicleEnd,
    /// Of the hips of those who sit there.
    pub along: f64,
    pub floor: f64,
    /// Of the middle of each seat.
    pub across: Vec<f64>,
}

fn same_force() -> f64 {
    1.0
}

/// The middle of the number painted on both long sides, 1.6 m by 0.35 m. In metres.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberPlace {
    /// From the axis of the wagon.
    pub across: f64,
    /// Above the rails.
    pub height: f64,
    /// From the middle of the wagon, towards the front on its left side and the rear on the other.
    pub along: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WagonLoad {
    pub goods: Goods,
    pub kilograms: f64,
    /// Of the model of the wagon, with all they carry: only drawn with these goods on board.
    #[serde(default)]
    pub nodes: Vec<String>,
}

/// What simulates the vehicle when the AI drives it.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
pub enum AiSimulation {
    /// The simulation of the vehicle, which is told that the AI drives.
    #[default]
    Own,
    /// The simple version, made from the `equipment` of the file.
    Simple,
}

/// Those that the driver sees through. In metres, in the axes of the leading body: X left, Y up, Z
/// forward. Each one can be a little wider than its glass, since its frame hides the rest.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabWindows {
    pub windscreen: WindowPane,
    pub side_windows: [WindowPane; 2],
    pub wiper: WiperBlade,
}

/// `across` and `up` start from the corner, at a right angle. Their cross product points outside.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowPane {
    pub corner: [f64; 3],
    pub across: [f64; 3],
    pub up: [f64; 3],
}

/// Turns as the animation driven by `Wipers` says.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WiperBlade {
    pub pivot: [f64; 3],
    /// Both ends of the parked blade, the nearest to the pivot first.
    pub blade: [[f64; 3]; 2],
}

/// Several nodes that move in the same way.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeAnimation {
    pub nodes: Vec<String>,
    pub driven_by: AnimationDriver,
    pub movement: NodeMovement,
}

/// Gives the value that `NodeMovement` starts from.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub enum AnimationDriver {
    /// From 0, closed, to 1, open.
    LeftDoors,
    RightDoors,
    /// Height of the contact strips above the rails, in metres. The first key is the lowered
    /// pantograph.
    Pantograph,
    /// From 0, parked, to 1, the other side of the glass.
    Wipers,
    /// The same at the rear end: only the wipers of the active cab move.
    RearWipers,
    /// A number that the train declares, or a flag as 0 or 1.
    Value(String),
}

/// From the place of the node in the model, in its own axes. The keys are pairs of a value of the
/// driver and a movement, joined by straight lines, and constant beyond the first and the last.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum NodeMovement {
    /// Metres.
    Translation { keys: Vec<(f64, [f64; 3])> },
    /// Degrees.
    Rotation {
        axis: [f64; 3],
        keys: Vec<(f64, f64)>,
    },
}

/// The lamps of one end of the vehicle, lit at the ends of a train.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndLamps {
    pub end: VehicleEnd,
    pub node: String,
    /// Names of materials of the model.
    pub headlight_material: String,
    pub tail_light_material: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum VehicleEnd {
    Front,
    Rear,
}

/// On straight and level track, with the speed in km/h.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningResistance {
    /// N per tonne.
    pub constant_per_tonne: f64,
    /// N per tonne, per km/h.
    pub linear_per_tonne: f64,
    /// N per (km/h)², whatever the mass.
    pub quadratic: f64,
}

/// One end of the vehicle, the same at the front and at the rear.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CouplerSettings {
    /// Free movement that this end adds between pushing and pulling.
    pub slack_metres: f64,
    /// N per metre. Buffers only push, the draw gear only pulls.
    pub buffer_stiffness: f64,
    pub draw_stiffness: f64,
}

impl ContentFile for VehicleFile {
    /// Version 2 drops the voltage of the pantograph, which belongs to the line. Version 1 reads the
    /// same way, and ignores it.
    const VERSION: u32 = 2;

    fn parse_version(version: u32, text: &str) -> anyhow::Result<Self> {
        let file: Self = from_ron(text)?;
        ensure!(
            version >= 2 || file.simulation.is_none(),
            "simulation: needs version 2"
        );
        Ok(file)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        ensure_positive("empty_mass_kilograms", self.empty_mass_kilograms)?;
        ensure_not_negative("payload_kilograms", self.payload_kilograms)?;
        for (index, load) in self.loads.iter().enumerate() {
            ensure_positive("kilograms", load.kilograms)
                .with_context(|| format!("load {}", index + 1))?;
            ensure!(
                self.loads[..index].iter().all(|l| l.goods != load.goods),
                "loads: {:?} is there twice",
                load.goods
            );
        }
        ensure_positive("loaded_brake_factor", self.loaded_brake_factor)?;
        if let Some(place) = self.number_place {
            ensure_positive("number_place: across", place.across)?;
            ensure_positive("number_place: height", place.height)?;
            ensure!(
                place.along.is_finite(),
                "number_place: along: expected a number"
            );
        }
        ensure!(
            self.rotating_mass_factor.is_finite() && self.rotating_mass_factor >= 1.0,
            "rotating_mass_factor: expected 1 or a number above it, got {}",
            self.rotating_mass_factor
        );
        ensure!(
            (0.0..=1.0).contains(&self.motor_axle_mass_share),
            "motor_axle_mass_share: expected a number from 0 to 1, got {}",
            self.motor_axle_mass_share
        );
        self.running_resistance
            .validate()
            .context("running_resistance")?;
        for (index, saloon) in self.saloons.iter().enumerate() {
            saloon
                .validate(self.shape.bodies.len())
                .with_context(|| format!("saloon {}", index + 1))?;
        }
        self.coupler
            .validate(self.empty_mass_kilograms)
            .context("coupler")?;
        ensure!(
            self.cabs
                .iter()
                .enumerate()
                .all(|(index, end)| !self.cabs[..index].contains(end)),
            "cabs: expected each end once"
        );
        if let Some(maximum_speed) = self.maximum_speed_kilometres_per_hour {
            ensure_positive("maximum_speed_kilometres_per_hour", maximum_speed)?;
        }
        if let Some(doors) = &self.doors {
            doors.validate().context("doors")?;
        }
        for (index, equipment) in self.equipment.iter().enumerate() {
            equipment
                .validate()
                .with_context(|| format!("equipment {}", index + 1))?;
        }
        ensure!(
            self.ai_simulation == AiSimulation::Own || !self.equipment.is_empty(),
            "ai_simulation: Simple needs equipment"
        );
        self.shape.validate().context("shape")?;
        for (index, animation) in self.animations.iter().enumerate() {
            animation
                .validate()
                .with_context(|| format!("animation {}", index + 1))?;
        }
        if let Some(windows) = &self.cab_windows {
            windows.validate().context("cab_windows")?;
        }
        if let Some(windows) = &self.rear_cab_windows {
            windows.validate().context("rear_cab_windows")?;
        }
        Ok(())
    }
}

impl VehicleFile {
    pub fn simple_settings(&self) -> SimpleVehicleSettings<'_> {
        SimpleVehicleSettings {
            length: self.shape.length,
            motor_axle_mass_share: self.motor_axle_mass_share,
            doors: self.doors,
            equipment: &self.equipment,
        }
    }

    /// For when the simulation of the vehicle has declared its values.
    pub fn check_animation_values(&self, declaration: &VehicleDeclaration) -> anyhow::Result<()> {
        for animation in &self.animations {
            let AnimationDriver::Value(name) = &animation.driven_by else {
                continue;
            };
            let is_usable = declaration.values.iter().any(|value| {
                value.name == *name
                    && matches!(value.kind, ValueKind::Number { .. } | ValueKind::Flag)
            });
            ensure!(
                is_usable,
                "vehicle.ron: driven_by: the train declares no number or flag named {name}"
            );
        }
        Ok(())
    }
}

impl CabWindows {
    fn validate(&self) -> anyhow::Result<()> {
        for (name, pane) in [
            ("windscreen", &self.windscreen),
            ("side_windows", &self.side_windows[0]),
            ("side_windows", &self.side_windows[1]),
        ] {
            let (across, up) = (DVec3::from(pane.across), DVec3::from(pane.up));
            ensure!(
                DVec3::from(pane.corner).is_finite()
                    && across.cross(up).length() > 0.0
                    && across.normalize().dot(up.normalize()).abs() < 0.01,
                "{name}: expected a corner and two sides at a right angle"
            );
        }
        let [near_end, far_end] = self
            .wiper
            .blade
            .map(|end| DVec3::from(end).distance(DVec3::from(self.wiper.pivot)));
        ensure!(
            near_end < far_end && far_end.is_finite(),
            "wiper: blade: expected the end that is nearest to the pivot, then the other one"
        );
        Ok(())
    }
}

impl Saloon {
    fn validate(&self, body_count: usize) -> anyhow::Result<()> {
        ensure!(self.body < body_count, "body: there are {body_count}");
        ensure!(!self.doors.is_empty(), "doors: expected at least one");
        for door in &self.doors {
            ensure!(door.along.is_finite(), "doors: along: expected a number");
            ensure_positive("doors: half_width", door.half_width)?;
            ensure_positive("doors: threshold", door.threshold)?;
        }
        ensure!(
            self.aisle.len() > 1
                && self
                    .aisle
                    .windows(2)
                    .all(|points| points[0].along > points[1].along),
            "aisle: expected at least two points, from the front to the rear"
        );
        ensure_positive("cushion_height", self.cushion_height)?;
        let has_only_numbers = self
            .aisle
            .iter()
            .flat_map(|point| [point.across, point.floor])
            .chain(self.seat_rows.iter().flat_map(|row| {
                let across = row.across.iter().copied();
                across.chain([row.along, row.floor])
            }))
            .all(f64::is_finite);
        ensure!(has_only_numbers, "expected finite numbers");
        Ok(())
    }
}

impl NodeAnimation {
    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.nodes.is_empty(), "nodes: expected at least one");
        match &self.movement {
            NodeMovement::Translation { keys } => {
                ensure_ordered_keys(keys)?;
                ensure!(
                    keys.iter()
                        .all(|(_, offset)| offset.iter().all(|metres| metres.is_finite())),
                    "keys: expected finite numbers"
                );
            }
            NodeMovement::Rotation { axis, keys } => {
                ensure_ordered_keys(keys)?;
                ensure!(
                    keys.iter().all(|(_, degrees)| degrees.is_finite()),
                    "keys: expected finite numbers"
                );
                let squared_length: f64 = axis.iter().map(|component| component * component).sum();
                ensure_positive("axis: length", squared_length)?;
            }
        }
        Ok(())
    }
}

fn ensure_ordered_keys<T>(keys: &[(f64, T)]) -> anyhow::Result<()> {
    ensure!(
        keys.len() >= 2
            && keys.iter().all(|(value, _)| value.is_finite())
            && keys.is_sorted_by(|(first, _), (second, _)| first < second),
        "keys: expected at least two, in increasing order"
    );
    Ok(())
}

impl RunningResistance {
    fn validate(&self) -> anyhow::Result<()> {
        ensure_not_negative("constant_per_tonne", self.constant_per_tonne)?;
        ensure_not_negative("linear_per_tonne", self.linear_per_tonne)?;
        ensure_not_negative("quadratic", self.quadratic)
    }
}

impl CouplerSettings {
    fn validate(&self, vehicle_mass_kilograms: f64) -> anyhow::Result<()> {
        ensure_not_negative("slack_metres", self.slack_metres)?;
        let largest_stiffness =
            LARGEST_STIFFNESS_RATIO * vehicle_mass_kilograms / STEP_SECONDS.powi(2);
        for (name, stiffness) in [
            ("buffer_stiffness", self.buffer_stiffness),
            ("draw_stiffness", self.draw_stiffness),
        ] {
            ensure_positive(name, stiffness)?;
            ensure!(
                stiffness <= largest_stiffness,
                "{name}: expected at most {largest_stiffness:.0} for a vehicle of this mass, got {stiffness}"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    #[test]
    fn faulty_vehicles_are_refused_with_the_faulty_field() {
        let valid_vehicle = include_str!("../../../../content/vehicles/z27500/vehicle.ron");
        parse::<VehicleFile>(valid_vehicle).unwrap();

        for (valid_text, faulty_text, expected_message) in [
            (
                "payload_kilograms: 12400",
                "payload_kilograms: -1",
                "payload_kilograms",
            ),
            (
                "rotating_mass_factor: 1.06",
                "rotating_mass_factor: 0.06",
                "rotating_mass_factor",
            ),
            (
                "motor_axle_mass_share: 0.4",
                "motor_axle_mass_share: 40",
                "motor_axle_mass_share",
            ),
            (
                "quadratic: 0.45",
                "quadratic: NaN",
                "running_resistance: quadratic",
            ),
            (
                "buffer_stiffness: 3e7",
                "buffer_stiffness: 3e9",
                "coupler: buffer_stiffness: expected at most 381500000",
            ),
            (
                "efficiency: 0.85",
                "efficiency: 85",
                "equipment 2: ElectricTraction: efficiency",
            ),
            (
                "full_above_kilometres_per_hour: 20",
                "full_above_kilometres_per_hour: 15",
                "electric_brake: full_above_kilometres_per_hour",
            ),
            (
                "fill_seconds: 4",
                "fill_seconds: 0",
                "equipment 3: AirBrake: fill_seconds",
            ),
            ("TrackBrake(", "TrackBrakes(", "TrackBrakes"),
            (
                "(5.0, -18.21)",
                "(3.0, -18.21)",
                "animation 5: keys: expected at least two, in increasing order",
            ),
            (
                "across: (1.44, 0, 0)",
                "across: (0, 0, 0)",
                "cab_windows: windscreen",
            ),
        ] {
            assert!(valid_vehicle.contains(valid_text), "{valid_text}");
            let error = parse::<VehicleFile>(&valid_vehicle.replacen(valid_text, faulty_text, 1))
                .expect_err(faulty_text);
            let message = format!("{error:#}");
            assert!(message.contains(expected_message), "{message}");
        }
    }
}
