//! Pointing at the parts of the cab, clicking them, dragging them and turning the wheel over them.

use anyhow::{Context, anyhow, ensure};
use glam::{Vec2, Vec3};
use railer_sim::train::Train;

use super::parts::{PartFunction, PartKind, PartUse};
use super::shapes::Ray;
use super::{Cab, PlacedNode};
use crate::game::GameState;
use railer_play::cameras::View;
use railer_renderer::scene::Camera;

/// Of the travel of a part, to follow it on the screen.
const TRAVEL_SAMPLES: usize = 32;
/// Share of the height of the image. A part that moves less than that on the screen, because it comes
/// towards the driver, follows the pointer up and down instead.
const SHORTEST_VISIBLE_TRAVEL: f32 = 0.03;
/// Travels for one height of the image, when it does.
const VERTICAL_DRAG_SPEED: f64 = 3.0;
/// Share of the height of the image before a press becomes a drag.
const DRAG_START_DISTANCE: f32 = 0.004;
/// Metres. A part modelled flush with the desk is still in front of it.
const FLUSH_MARGIN: f32 = 0.003;

#[derive(Clone, Copy)]
pub struct HeldPart {
    pub part: usize,
    /// Where the pointer took it, in the axes of its node.
    grip: Vec3,
    start_pointer: Vec2,
    start_position: f64,
    /// The last position sent to the train.
    last_position: f64,
    is_dragged: bool,
}

/// What is under the pointer.
struct PartHit {
    part: usize,
    grip: Vec3,
}

/// Shown beside the part that the pointer is on.
pub struct CabLabel {
    /// Middle of the top of the part in the image, from (0, 0) at its top left corner to (1, 1).
    pub place: Vec2,
    pub title: String,
    /// Empty when there is nothing to say.
    pub state: String,
    pub kind: PartKind,
    pub is_held: bool,
}

impl PlacedNode {
    /// From the camera towards `direction`, in the axes of the node.
    fn ray(&self, camera: &Camera, direction: Vec3) -> Ray {
        let to_node = self.pose.orientation.as_quat().conjugate();
        let origin = (camera.position - self.pose.position).as_vec3();
        Ray {
            origin: to_node * origin / self.scale,
            direction: to_node * direction / self.scale,
        }
    }

    /// In the image, for a point in the axes of the node.
    fn project(&self, camera: &Camera, aspect_ratio: f32, point: Vec3) -> Option<Vec2> {
        let position = (self.pose.position - camera.position).as_vec3()
            + self.pose.orientation.as_quat() * (point * self.scale);
        camera.project(position, aspect_ratio)
    }
}

impl Cab {
    /// `direction` leaves from the camera.
    fn find_part(&self, camera: &Camera, direction: Vec3) -> Option<PartHit> {
        let nodes = || self.nodes.iter().zip(&self.placed_nodes);
        let (mut nearest_reach, mut hit) = (f32::INFINITY, None);
        for (node, placed) in nodes() {
            let (Some(part), Some(shape)) = (node.part, &node.shape) else {
                continue;
            };
            let ray = placed.ray(camera, direction);
            let is_gauge = self.parts[part].function.kind() == PartKind::Gauge;
            let reach = if is_gauge {
                shape.swept_ball_reach(&ray)
            } else {
                shape.reach(&ray)
            };
            if let Some(reach) = reach.filter(|reach| *reach < nearest_reach) {
                nearest_reach = reach;
                hit = Some(PartHit {
                    part: self.usable_part(part),
                    grip: ray.origin + ray.direction * reach,
                });
            }
        }
        // Only then, because the rest of the cab has many more triangles.
        let limit = nearest_reach - FLUSH_MARGIN / direction.length();
        let is_behind_something = hit.is_some()
            && nodes().any(|(node, placed)| {
                node.part.is_none()
                    && node.shape.as_ref().is_some_and(|shape| {
                        shape
                            .reach(&placed.ray(camera, direction))
                            .is_some_and(|reach| reach < limit)
                    })
            });
        hit.filter(|_| !is_behind_something)
    }

    /// A lamp in a button is the button for the pointer.
    pub(super) fn usable_part(&self, part: usize) -> usize {
        let kind = |part: usize| self.parts[part].function.kind();
        self.nodes[self.parts[part].node]
            .parent
            .and_then(|parent| self.nodes[parent].part)
            .filter(|&carrier| kind(part) == PartKind::Lamp && kind(carrier) == PartKind::Button)
            .unwrap_or(part)
    }

    fn press(&mut self, hit: &PartHit, pointer: Vec2, train: &Train) -> PartUse {
        let position = self.parts[hit.part].position(train, false);
        self.parts[hit.part].go_to_next_place();
        let function = self.parts[hit.part].function.clone();
        self.held_part = Some(HeldPart {
            part: hit.part,
            grip: hit.grip,
            start_pointer: pointer,
            start_position: position,
            last_position: position,
            is_dragged: false,
        });
        function.click(train)
    }

    /// The part follows the pointer, as far as it can move.
    fn drag(&mut self, camera: &Camera, pointer: Vec2, aspect_ratio: f32) -> PartUse {
        let Some(mut held) = self.held_part else {
            return PartUse::Nothing;
        };
        let part = &self.parts[held.part];
        let function = &part.function;
        let is_draggable =
            function.kind() == PartKind::Lever || function.represents == PartFunction::Horn;
        held.is_dragged |= pointer.distance(held.start_pointer) > DRAG_START_DISTANCE;
        let mut part_use = PartUse::Nothing;
        if is_draggable && held.is_dragged {
            let position = function.snap(self.position_under(&held, camera, pointer, aspect_ratio));
            if position != held.last_position {
                held.last_position = position;
                part_use = part.drag(position);
            }
        }
        self.held_part = Some(held);
        part_use
    }

    /// From 0 to 1.
    fn position_under(
        &self,
        held: &HeldPart,
        camera: &Camera,
        pointer: Vec2,
        aspect_ratio: f32,
    ) -> f64 {
        let part = &self.parts[held.part];
        let node = &self.nodes[part.node];
        let parent = node
            .parent
            .map_or(self.body, |parent| self.placed_nodes[parent].pose);
        // In heights of the image, on both axes.
        let to_heights = Vec2::new(aspect_ratio, 1.0);
        let travel: Option<Vec<Vec2>> = (0..=TRAVEL_SAMPLES)
            .map(|sample| {
                let position = sample as f64 / TRAVEL_SAMPLES as f64;
                node.placed(parent, &part.movement, position)
                    .project(camera, aspect_ratio, held.grip)
                    .map(|place| place * to_heights)
            })
            .collect();
        let travel = travel.unwrap_or_default();
        let visible_length: f32 = travel
            .windows(2)
            .map(|ends| ends[0].distance(ends[1]))
            .sum();
        if visible_length < SHORTEST_VISIBLE_TRAVEL {
            let climb = f64::from(held.start_pointer.y - pointer.y);
            return (held.start_position + climb * VERTICAL_DRAG_SPEED).clamp(0.0, 1.0);
        }

        let pointer = pointer * to_heights;
        let mut nearest = (f32::INFINITY, 0.0);
        for (index, ends) in travel.windows(2).enumerate() {
            let step = ends[1] - ends[0];
            let share = (pointer - ends[0]).dot(step) / step.length_squared().max(f32::EPSILON);
            let share = share.clamp(0.0, 1.0);
            let distance = pointer.distance(ends[0] + step * share);
            if distance < nearest.0 {
                nearest = (distance, index as f32 + share);
            }
        }
        f64::from(nearest.1) / TRAVEL_SAMPLES as f64
    }

    fn let_go(&mut self, train: &Train) -> PartUse {
        match self.held_part.take() {
            Some(held) => self.parts[held.part]
                .function
                .let_go(train, held.last_position != held.start_position),
            None => PartUse::Nothing,
        }
    }

    fn part_called(&self, node_name: &str) -> anyhow::Result<usize> {
        self.parts
            .iter()
            .position(|part| part.node_name == node_name)
            .with_context(|| {
                let names: Vec<&str> = self
                    .parts
                    .iter()
                    .map(|part| part.node_name.as_str())
                    .collect();
                format!(
                    "node: expected one of {}, got {node_name}",
                    names.join(", ")
                )
            })
    }
}

impl Cab {
    /// The mouse holds a part, or is over a lever that the wheel moves.
    pub(crate) fn takes_wheel(&self) -> bool {
        self.held_part.is_some()
            || self
                .hovered_part
                .is_some_and(|part| self.parts[part].function.kind() == PartKind::Lever)
    }
}

impl GameState {
    /// Runs once per frame, on the image the player sees: before anything moves.
    pub fn use_cab_pointer(&mut self, (width, height): (u32, u32)) {
        let (Ok(cab), Some(train)) = (&mut self.cab, self.simulation.player_train()) else {
            return;
        };
        if width == 0 || height == 0 {
            return;
        }
        let window_size = Vec2::new(width as f32, height as f32);
        let aspect_ratio = window_size.x / window_size.y;
        let camera = &self.scene.camera;
        let input = &self.input;
        // A fade lets go of what the mouse holds.
        let is_cab_view = self.cameras.view() == View::Cab && self.cab_fade.is_none();
        let pointer = input
            .pointer_position()
            .filter(|_| is_cab_view)
            .map(|position| position / window_size);

        cab.hovered_part = None;
        let part_use = if cab.held_part.is_some() {
            if !is_cab_view || !input.is_left_button_pressed() {
                cab.let_go(train)
            } else if let Some(pointer) = pointer {
                cab.drag(camera, pointer, aspect_ratio)
            } else {
                PartUse::Nothing
            }
        } else if let Some(pointer) = pointer.filter(|_| !input.is_looking_around())
            && let Some(hit) = cab.find_part(camera, camera.ray(pointer, aspect_ratio))
        {
            cab.hovered_part = Some(hit.part);
            let part = &cab.parts[hit.part];
            let notches = input.wheel_steps().round() as i32;
            if input.is_left_button_just_pressed() {
                cab.press(&hit, pointer, train)
            } else if notches != 0 && part.function.kind() == PartKind::Lever {
                part.turn(train, notches)
            } else {
                PartUse::Nothing
            }
        } else {
            PartUse::Nothing
        };
        if let Err(error) = self.apply(part_use) {
            log::info!("{error:#}");
        }
    }

    /// What the mouse holds in the cab is let go.
    pub(crate) fn release_cab_part(&mut self) {
        let (Ok(cab), Some(train)) = (&mut self.cab, self.simulation.player_train()) else {
            return;
        };
        let part_use = cab.let_go(train);
        if let Err(error) = self.apply(part_use) {
            log::info!("{error:#}");
        }
    }

    fn apply(&mut self, part_use: PartUse) -> anyhow::Result<()> {
        match part_use {
            PartUse::Press(action) => self.press(action),
            PartUse::Change(change) => self.change_controls(change),
            PartUse::Move { control, position } => self
                .simulation
                .player_train_mut()
                .context("there is no train to drive: start a trip first")?
                .move_control(&control, position),
            PartUse::Nothing => Ok(()),
        }
    }

    /// Why there is no cab to act on, if so.
    pub fn known_cab(&self) -> anyhow::Result<&Cab> {
        self.cab.as_ref().map_err(|reason| anyhow!("{reason}"))
    }

    /// Clicks a button, or turns the wheel over a lever.
    pub fn click_cab_part(&mut self, node_name: &str, notches: Option<i32>) -> anyhow::Result<()> {
        let cab = self.known_cab()?;
        let index = cab.part_called(node_name)?;
        let part = &cab.parts[index];
        let function = part.function.clone();
        let train = self
            .simulation
            .player_train()
            .context("there is no train to drive: start a trip first")?;
        let kind = function.kind();
        ensure!(
            matches!(kind, PartKind::Lever | PartKind::Button),
            "node: {node_name} only shows something, it cannot be clicked"
        );
        let held_control = match function.represents {
            PartFunction::Horn => Some("horn"),
            PartFunction::Acknowledge => Some("acknowledge"),
            PartFunction::PassClosedSignal => Some("pass_closed_signal"),
            _ => None,
        };
        if let Some(control) = held_control {
            anyhow::bail!("node: {node_name} has to be held, use {control} in /controls");
        }
        ensure!(
            function.represents != PartFunction::LampTest,
            "node: {node_name} has to be held with the pointer"
        );
        let part_use = match (kind, notches) {
            (PartKind::Lever, Some(notches)) => part.turn(train, notches),
            (PartKind::Lever, None) => {
                anyhow::bail!("notches: expected a number for a lever, such as 1 or -1")
            }
            (_, None) => function.click(train),
            (_, Some(_)) => anyhow::bail!("notches: only for a lever, leave this field out"),
        };
        // A declared button gets a short press, which lasts one step.
        let release = matches!(function.represents, PartFunction::Control(_))
            .then(|| function.let_go(train, false));
        if let Ok(cab) = &mut self.cab {
            cab.parts[index].go_to_next_place();
        }
        self.apply(part_use)?;
        release.map_or(Ok(()), |release| self.apply(release))
    }

    /// Shows the label of a part without the pointer, until it is asked otherwise.
    pub fn hover_cab_part(&mut self, node_name: Option<&str>) -> anyhow::Result<()> {
        let part = match node_name {
            Some(node_name) => Some(self.known_cab()?.part_called(node_name)?),
            None => None,
        };
        if let Ok(cab) = &mut self.cab {
            cab.part_hovered_by_script = part;
        }
        Ok(())
    }

    /// For an image with these proportions.
    pub fn cab_label(&self, aspect_ratio: f32) -> Option<CabLabel> {
        if self.cameras.view() != View::Cab {
            return None;
        }
        let cab = self.cab.as_ref().ok()?;
        let train = self.simulation.player_train()?;
        let part = &cab.parts[cab.pointed_part()?];
        let placed = cab.placed_nodes.get(part.node)?;
        let shape = cab.nodes[part.node].shape.as_ref()?;
        let (mut minimum, mut maximum) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for corner in shape.corners() {
            let place = placed.project(&self.scene.camera, aspect_ratio, corner)?;
            minimum = minimum.min(place);
            maximum = maximum.max(place);
        }
        Some(CabLabel {
            place: Vec2::new((minimum.x + maximum.x) / 2.0, minimum.y),
            title: part.function.title(train).to_owned(),
            state: part.function.describe(train),
            kind: part.function.kind(),
            is_held: cab.held_part.is_some(),
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{DQuat, DVec3, Quat};
    use railer_sim::track::TrackPose;
    use railer_sim::train::Reverser;

    use super::*;
    use crate::cab::cab_file::Movement;
    use crate::cab::{CabNode, CabPart};
    use railer_renderer::scene::ModelId;

    #[test]
    fn a_dragged_lever_goes_where_the_pointer_shows_it() {
        let body = TrackPose {
            position: DVec3::new(700_000.0, 10.0, -4_800_000.0),
            orientation: DQuat::from_rotation_y(0.7),
        };
        let eye = DVec3::new(0.0, 2.5, 11.0);
        let mut cab = Cab {
            desk_edge: None,
            rear_post: None,
            folder: String::new(),
            model: ModelId(0),
            eye_point: eye,
            hidden_exterior_nodes: Vec::new(),
            nodes: vec![CabNode {
                drawn_node: None,
                parent: None,
                translation: DVec3::new(-0.2, 2.0, 11.7),
                rotation: Quat::IDENTITY,
                part: Some(0),
                shape: None,
                lamp_materials: Vec::new(),
            }],
            parts: vec![CabPart {
                node_name: "lever_power".to_owned(),
                node: 0,
                function: PartFunction::PowerLever.into(),
                movement: Movement::Rotation {
                    axis: Vec3::X,
                    start_degrees: -30.0,
                    end_degrees: 30.0,
                },
                value_range: None,
                shown_position: 0.0,
                image_size: [0; 2],
                day_seconds: 0.0,
                is_flipped: false,
                place: 0,
            }],
            body,
            placed_nodes: Vec::new(),
            hovered_part: None,
            part_hovered_by_script: None,
            held_part: None,
        };
        // The reverser of a rear post shows and gives the opposite direction.
        cab.parts[0].function = PartFunction::Reverser.into();
        cab.parts[0].is_flipped = true;
        let PartUse::Change(change) = cab.parts[0].drag(0.0) else {
            panic!("the reverser does nothing");
        };
        assert_eq!(change.direction, Some(Reverser::Forward));
        cab.parts[0].function = PartFunction::PowerLever.into();
        cab.parts[0].is_flipped = false;

        let mut camera = Camera {
            position: body.position + body.orientation * eye,
            yaw: 0.0,
            pitch: 0.0,
            vertical_field_of_view: 1.0,
        };
        camera.look_at(body.position + body.orientation * DVec3::new(0.0, 2.2, 12.5));

        let grip = Vec3::new(0.0, 0.12, 0.0);
        let held = HeldPart {
            part: 0,
            grip,
            start_pointer: Vec2::ZERO,
            start_position: 0.0,
            last_position: 0.0,
            is_dragged: true,
        };
        for power in [-1.0, -0.4, 0.0, 0.25, 1.0] {
            let position = (power + 1.0) / 2.0;
            let pointer = cab.nodes[0]
                .placed(body, &cab.parts[0].movement, position)
                .project(&camera, 1.6, grip)
                .unwrap();
            let found = cab.position_under(&held, &camera, pointer, 1.6);
            assert!((found - position).abs() < 0.005, "{found} for {position}");
            let PartUse::Change(change) = PartFunction::PowerLever.drag(found) else {
                panic!("the lever does nothing");
            };
            assert!((change.power.unwrap() - power).abs() < 0.011);
        }
    }
}
