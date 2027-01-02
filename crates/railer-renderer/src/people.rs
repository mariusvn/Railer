//! Persons of the scene: what they look like, and how their bones move. The files are made by
//! assets/people/build_people.py. Nothing here uses the graphics card, see renderer/people_drawer.rs.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use glam::{Mat4, Quat, Vec3, Vec3Swizzles};
use gltf::animation::util::ReadOutputs;
use serde::Deserialize;

use crate::luggage::{
    Carried, Luggage, LuggageBuilder, LuggageMeshes, suitcase_place, umbrella_place,
};
use crate::scene::USUAL_OUTFIT;

const PEOPLE_FOLDER: &str = "content-packs/people";
const LIST_VERSION: u32 = 1;

/// The same ones for every person, in the same order. Must match `BONES` in assets/people/skinned_glb.py.
pub const BONE_COUNT: usize = 22;
const CHEST: usize = 3;
const HEAD: usize = 5;
const LEFT_UPPER_ARM: usize = 7;
const LEFT_HAND: usize = 9;
const RIGHT_UPPER_ARM: usize = 11;
const RIGHT_HAND: usize = 13;
const LEFT_THIGH: usize = 14;
const LEFT_CALF: usize = 15;
const LEFT_FOOT: usize = 16;
/// Feet and toes: what touches the ground.
const GROUND_BONES: [usize; 4] = [16, 17, 20, 21];

/// Of the telephone, in the axes of the hand: X towards the fingers, Y out of the palm, Z towards the thumb.
const PHONE_MIDDLE: Vec3 = Vec3::new(0.088, 0.034, 0.03);
const PHONE_SIZE: Vec3 = Vec3::new(0.072, 0.009, 0.148);

/// Metres from a seat to the middle of the hips of an adult who sits on it.
const SEATED_HIP_HEIGHT: f32 = 0.10;
/// Of the arm that pulls a suitcase, in radians backwards.
const PULLING_ARM_ANGLE: f32 = 0.3;
const STANDING: GestureMoment = GestureMoment {
    gesture: Gesture::Stand1,
    progress: 0.0,
};
const CALLING: GestureMoment = GestureMoment {
    gesture: Gesture::Call,
    progress: 4.0,
};
/// The bones of a standing person never go farther from the middle than this share of their height.
const SPHERE_SHARE: f32 = 0.62;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum BodyKind {
    Female,
    Male,
}

/// A line of `people.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonDescription {
    /// Of its folder.
    pub name: String,
    pub animations: BodyKind,
    pub is_child: bool,
    /// In the yards, and never among the passengers.
    #[serde(default)]
    pub is_worker: bool,
    /// Metres from the ground to where the top of the clothes ends. 0 when they have a single colour.
    #[serde(default)]
    pub waist_height: f32,
    /// What a worker wears, as in `PersonInstance`.
    #[serde(default = "usual_outfit")]
    pub outfit: [f32; 4],
}

fn usual_outfit() -> [f32; 4] {
    USUAL_OUTFIT
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PeopleFile {
    version: u32,
    people: Vec<PersonDescription>,
}

/// What a person does. Each one is an animation for women and another for men.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Gesture {
    Walk,
    WalkSlow,
    WalkStroll,
    WalkCool,
    WalkFast,
    Run,
    Stand1,
    Stand2,
    Stand3,
    Wait1,
    Wait2,
    LookAround1,
    LookAround2,
    TouchFace,
    Stretch,
    Phone,
    Call,
    Talk1,
    Talk2,
    Listen1,
    Listen2,
    Laugh,
    Sit1,
    Sit2,
    Sit3,
    SitLookAround,
    SitWait,
    SitTouchFace,
    SitThink,
    Wave,
}

impl Gesture {
    pub const ALL: [Self; 30] = [
        Self::Walk,
        Self::WalkSlow,
        Self::WalkStroll,
        Self::WalkCool,
        Self::WalkFast,
        Self::Run,
        Self::Stand1,
        Self::Stand2,
        Self::Stand3,
        Self::Wait1,
        Self::Wait2,
        Self::LookAround1,
        Self::LookAround2,
        Self::TouchFace,
        Self::Stretch,
        Self::Phone,
        Self::Call,
        Self::Talk1,
        Self::Talk2,
        Self::Listen1,
        Self::Listen2,
        Self::Laugh,
        Self::Sit1,
        Self::Sit2,
        Self::Sit3,
        Self::SitLookAround,
        Self::SitWait,
        Self::SitTouchFace,
        Self::SitThink,
        Self::Wave,
    ];
    /// Of those who wait on their own, the most frequent first.
    pub const STANDING: [Self; 10] = [
        Self::Stand1,
        Self::Phone,
        Self::Stand2,
        Self::Stand3,
        Self::Wait1,
        Self::LookAround1,
        Self::Call,
        Self::Wait2,
        Self::LookAround2,
        Self::TouchFace,
    ];
    /// Of two persons together, each one in turn.
    pub const TALKING: [Self; 3] = [Self::Talk1, Self::Talk2, Self::Laugh];
    pub const LISTENING: [Self; 3] = [Self::Listen1, Self::Listen2, Self::Stand2];
    pub const SEATED: [Self; 7] = [
        Self::Sit1,
        Self::Sit2,
        Self::Sit3,
        Self::SitWait,
        Self::SitLookAround,
        Self::SitTouchFace,
        Self::SitThink,
    ];

    fn file_name(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::WalkSlow => "walk_slow",
            Self::WalkStroll => "walk_stroll",
            Self::WalkCool => "walk_cool",
            Self::WalkFast => "walk_fast",
            Self::Run => "run",
            Self::Stand1 => "stand_1",
            Self::Stand2 => "stand_2",
            Self::Stand3 => "stand_3",
            Self::Wait1 => "wait_1",
            Self::Wait2 => "wait_2",
            Self::LookAround1 => "look_around_1",
            Self::LookAround2 => "look_around_2",
            Self::TouchFace => "touch_face",
            Self::Stretch => "stretch",
            Self::Phone => "phone",
            Self::Call => "call",
            Self::Talk1 => "talk_1",
            Self::Talk2 => "talk_2",
            Self::Listen1 => "listen_1",
            Self::Listen2 => "listen_2",
            Self::Laugh => "laugh",
            Self::Sit1 => "sit_1",
            Self::Sit2 => "sit_2",
            Self::Sit3 => "sit_3",
            Self::SitLookAround => "sit_look_around",
            Self::SitWait => "sit_wait",
            Self::SitTouchFace => "sit_touch_face",
            Self::SitThink => "sit_think",
            Self::Wave => "wave",
        }
    }

    pub fn is_seated(self) -> bool {
        Self::SEATED.contains(&self)
    }

    /// Goes forward.
    pub fn is_walk(self) -> bool {
        matches!(
            self,
            Self::Walk
                | Self::WalkSlow
                | Self::WalkStroll
                | Self::WalkCool
                | Self::WalkFast
                | Self::Run
        )
    }

    /// With a telephone in the right hand.
    fn holds_phone(self) -> bool {
        matches!(self, Self::Phone | Self::Call)
    }
}

/// A moment of a gesture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureMoment {
    pub gesture: Gesture,
    /// Seconds since any fixed moment. For a walk, metres walked instead: the feet then never slide.
    pub progress: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PersonPose {
    pub now: GestureMoment,
    /// The gesture that ends, and the share of it that is left, from 1 to 0.
    pub before: Option<(GestureMoment, f32)>,
    /// How far the head turns from the gesture, in radians: to the left, then up.
    pub look: [f32; 2],
}

impl PersonPose {
    pub fn holds_phone(&self) -> bool {
        self.now.gesture.holds_phone()
    }

    /// For someone who holds something else: nobody telephones with an umbrella in the same hand.
    pub fn free_right_hand(&mut self) {
        let moments = [
            Some(&mut self.now),
            self.before.as_mut().map(|(before, _)| before),
        ];
        for moment in moments.into_iter().flatten() {
            if moment.gesture.holds_phone() {
                moment.gesture = Gesture::Stand2;
            }
        }
    }

    /// A rucksack is off the back of someone who sits.
    pub fn is_seated(&self) -> bool {
        self.now.gesture.is_seated()
    }

    /// From 0 to 1 when they start to walk, and back.
    fn walking_share(&self) -> f32 {
        let share_of = |gesture: Gesture| f32::from(u8::from(gesture.is_walk()));
        let now = share_of(self.now.gesture);
        let (before, left) = self.before.map_or((now, 0.0), |(before, left)| {
            (share_of(before.gesture), left)
        });
        now + (before - now) * left.clamp(0.0, 1.0)
    }
}

/// Vertex of a person, in the pose that its file was made in. Must match shaders/people.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkinnedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub texture_coordinates: [f32; 2],
    pub bones: [u8; 4],
    /// Of 255 in all.
    pub weights: [u8; 4],
}

/// The axes of a person: X to their left, Y up, Z forward, from the ground between their feet.
pub struct PersonModel {
    pub description: PersonDescription,
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u32>,
    /// Ranges of the indices: full detail first. Never empty.
    pub detail_levels: Vec<Range<u32>>,
    /// The telephone in the right hand, only drawn with some gestures.
    pub phone: Range<u32>,
    pub luggage: LuggageMeshes,
    pub height: f32,
    skeleton: Skeleton,
    /// Metres to add to the height of each gesture, in the order of `Gesture::ALL`, for the feet to touch
    /// the ground and for the hips to touch the seat.
    lifts: [f32; Gesture::ALL.len()],
}

struct Skeleton {
    /// From the parent, which comes before.
    offsets: [Vec3; BONE_COUNT],
    parents: [Option<usize>; BONE_COUNT],
    inverse_binds: [Mat4; BONE_COUNT],
    /// In the pose of the file.
    bind_heights: [f32; BONE_COUNT],
    leg_length: f32,
}

struct Animation {
    steps_per_second: f64,
    /// From the axes of the parent.
    turns: Vec<[Quat; BONE_COUNT]>,
    hips: Vec<Vec3>,
    /// Of the whole animation, for the person it was recorded with.
    walked_metres: f64,
    leg_length: f32,
}

pub struct PeopleModels {
    pub models: Vec<PersonModel>,
    /// For women then men, in the order of `Gesture::ALL`.
    animations: [Vec<Animation>; 2],
}

impl PeopleModels {
    pub fn read() -> anyhow::Result<Self> {
        Self::read_folder(Path::new(PEOPLE_FOLDER))
    }

    fn read_folder(folder: &Path) -> anyhow::Result<Self> {
        let list_path = folder.join("people.ron");
        let list: PeopleFile = fs::read_to_string(&list_path)
            .map_err(anyhow::Error::from)
            .and_then(|text| Ok(ron::from_str(&text)?))
            .with_context(|| format!("invalid file {}", list_path.display()))?;
        ensure!(
            list.version == LIST_VERSION,
            "{} has version {}, this game reads version {LIST_VERSION}",
            list_path.display(),
            list.version
        );
        let animations_path = folder.join("animations.glb");
        let animations = read_animations(&animations_path)
            .with_context(|| format!("invalid file {}", animations_path.display()))?;
        let models = list
            .people
            .into_iter()
            .map(|description| {
                let path = folder.join(&description.name).join("model.glb");
                let animations = &animations[description.animations as usize];
                PersonModel::read(description, &path, animations)
                    .with_context(|| format!("invalid file {}", path.display()))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        ensure!(!models.is_empty(), "{} names nobody", list_path.display());
        Ok(Self { models, animations })
    }

    /// From the axes of the file to those of the person, for each bone, and where the suitcase
    /// and the umbrella are.
    pub fn pose(
        &self,
        model: usize,
        pose: &PersonPose,
        carried: Carried,
    ) -> ([Mat4; BONE_COUNT], [Mat4; 2]) {
        let person = &self.models[model];
        let skeleton = &person.skeleton;
        let (mut turns, mut hips) = self.sample(person, pose.now);
        if let Some((before, share)) = pose.before.filter(|(_, share)| *share > 0.0) {
            let (old_turns, old_hips) = self.sample(person, before);
            // Starts and ends gently.
            let share = share * share * (3.0 - 2.0 * share);
            for (turn, old_turn) in turns.iter_mut().zip(old_turns) {
                *turn = turn.lerp(old_turn, share);
            }
            hips = hips.lerp(old_hips, share);
        }
        let pulled = if carried.luggage == Luggage::Suitcase {
            pose.walking_share()
        } else {
            0.0
        };
        if pulled > 0.0 {
            // The arm that pulls does not swing: it hangs, a little behind.
            let (still, _) = self.sample(person, STANDING);
            for bone in RIGHT_UPPER_ARM..=RIGHT_HAND {
                turns[bone] = turns[bone].lerp(still[bone], pulled);
            }
        }
        if carried.umbrella > 0.0 {
            // As to hold a telephone at the ear.
            let (raised, _) = self.sample(person, CALLING);
            for bone in RIGHT_UPPER_ARM..=RIGHT_HAND {
                turns[bone] = turns[bone].lerp(raised[bone], carried.umbrella.min(1.0));
            }
        }
        let mut places = skeleton.places(&turns, hips);
        if pulled > 0.0 {
            let (shoulder, _) = places[RIGHT_UPPER_ARM];
            let back = Quat::from_rotation_x(PULLING_ARM_ANGLE * pulled);
            for (place, turn) in &mut places[RIGHT_UPPER_ARM..=RIGHT_HAND] {
                *place = shoulder + back * (*place - shoulder);
                *turn = back * *turn;
            }
        }
        let suitcase = suitcase_place(places[RIGHT_HAND].0, pulled);
        let [yaw, pitch] = pose.look;
        let bones = std::array::from_fn(|bone| {
            let (place, mut turn) = places[bone];
            if bone == HEAD {
                turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * turn;
            }
            Mat4::from_rotation_translation(turn, place) * skeleton.inverse_binds[bone]
        });
        let umbrella = umbrella_place(places[RIGHT_HAND].0, carried.umbrella);
        (bones, [suitcase, umbrella])
    }

    fn sample(&self, person: &PersonModel, moment: GestureMoment) -> ([Quat; BONE_COUNT], Vec3) {
        let index = moment.gesture as usize;
        let animation = &self.animations[person.description.animations as usize][index];
        let size_share = person.skeleton.leg_length / animation.leg_length;
        let (turns, hips) = animation.sample(animation.step_at(moment, size_share));
        (turns, hips * size_share + Vec3::Y * person.lifts[index])
    }
}

impl PersonModel {
    pub fn painted_path(&self) -> PathBuf {
        Path::new(PEOPLE_FOLDER)
            .join(&self.description.name)
            .join("person.painted")
    }

    /// Around the person whatever they do, from the place they stand or sit at.
    pub fn sphere(&self) -> (Vec3, f32) {
        (
            Vec3::Y * self.height * 0.5,
            self.height.max(1.0) * SPHERE_SHARE,
        )
    }

    fn read(
        description: PersonDescription,
        path: &Path,
        animations: &[Animation],
    ) -> anyhow::Result<Self> {
        let gltf::Gltf { document, blob } = gltf::Gltf::open(path)?;
        let buffers = gltf::import_buffers(&document, path.parent(), blob)?;
        let skeleton = Skeleton::read(&document, &buffers)?;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut detail_levels = Vec::new();
        for mesh in document.meshes() {
            let first_index = indices.len() as u32;
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                let first_vertex = vertices.len() as u32;
                let positions = reader.read_positions().context("no positions")?;
                let normals = reader.read_normals().context("no normals")?;
                let coordinates = reader.read_tex_coords(0).context("no coordinates")?;
                let bones = reader.read_joints(0).context("no bones")?.into_u16();
                let weights = reader.read_weights(0).context("no weights")?.into_u8();
                for ((((position, normal), texture_coordinates), bones), weights) in positions
                    .zip(normals)
                    .zip(coordinates.into_f32())
                    .zip(bones)
                    .zip(weights)
                {
                    ensure!(
                        bones.iter().all(|bone| usize::from(*bone) < BONE_COUNT),
                        "a vertex follows a bone that does not exist"
                    );
                    vertices.push(SkinnedVertex {
                        position,
                        normal,
                        texture_coordinates,
                        bones: bones.map(|bone| bone as u8),
                        weights,
                    });
                }
                for index in reader.read_indices().context("no indices")?.into_u32() {
                    ensure!(
                        first_vertex + index < vertices.len() as u32,
                        "an index points outside the vertices"
                    );
                    indices.push(first_vertex + index);
                }
            }
            detail_levels.push(first_index..indices.len() as u32);
        }
        ensure!(!detail_levels.is_empty(), "the file contains no mesh");
        let first_index = indices.len() as u32;
        add_phone(&skeleton, &mut vertices, &mut indices);
        let phone = first_index..indices.len() as u32;
        let height = vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(0.0, f32::max);
        let finest = detail_levels[0].clone();
        let body = detail_vertices(
            &vertices,
            &indices[finest.start as usize..finest.end as usize],
        );
        let mut builder = LuggageBuilder {
            vertices: &mut vertices,
            indices: &mut indices,
            bone: CHEST,
        };
        let start = builder.indices.len() as u32;
        builder.rucksack(&body, skeleton.bind_heights[CHEST], height);
        let middle = builder.indices.len() as u32;
        builder.bone = 0;
        builder.suitcase();
        let suitcase = middle..builder.indices.len() as u32;
        builder.umbrella();
        let umbrella = suitcase.end..builder.indices.len() as u32;
        let luggage = LuggageMeshes {
            rucksack: start..middle,
            suitcase,
            umbrella,
        };
        let lifts = std::array::from_fn(|index| {
            skeleton.lift(&animations[index], Gesture::ALL[index].is_seated())
        });
        Ok(Self {
            description,
            vertices,
            indices,
            detail_levels,
            phone,
            luggage,
            height,
            skeleton,
            lifts,
        })
    }
}

/// Those of one detail level that follow the trunk: arms hide the back.
fn detail_vertices(vertices: &[SkinnedVertex], indices: &[u32]) -> Vec<SkinnedVertex> {
    let mut used: Vec<u32> = indices.to_vec();
    used.sort_unstable();
    used.dedup();
    used.into_iter()
        .map(|index| vertices[index as usize])
        .filter(|vertex| {
            let is_of_arm = |bone: u8| {
                (LEFT_UPPER_ARM..=LEFT_HAND).contains(&usize::from(bone))
                    || (RIGHT_UPPER_ARM..=RIGHT_HAND).contains(&usize::from(bone))
            };
            !is_of_arm(vertex.bones[0]) && usize::from(vertex.bones[0]) != HEAD
        })
        .collect()
}

/// A thin box that follows the right hand.
fn add_phone(skeleton: &Skeleton, vertices: &mut Vec<SkinnedVertex>, indices: &mut Vec<u32>) {
    let hand = skeleton.inverse_binds[RIGHT_HAND].inverse();
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            let mut normal = Vec3::ZERO;
            normal[axis] = side;
            let (across, along) = (normal.zxy() * side, normal.yzx());
            let first = vertices.len() as u32;
            for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = (normal + across * u + along * v) * PHONE_SIZE * 0.5;
                vertices.push(SkinnedVertex {
                    position: hand.transform_point3(PHONE_MIDDLE + corner).to_array(),
                    normal: hand.transform_vector3(normal).to_array(),
                    texture_coordinates: [0.0; 2],
                    bones: [RIGHT_HAND as u8; 4],
                    weights: [255, 0, 0, 0],
                });
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
    }
}

impl Skeleton {
    fn read(document: &gltf::Document, buffers: &[gltf::buffer::Data]) -> anyhow::Result<Self> {
        let nodes: Vec<gltf::Node<'_>> = document.nodes().take(BONE_COUNT).collect();
        ensure!(nodes.len() == BONE_COUNT, "the file has too few bones");
        let mut parents = [None; BONE_COUNT];
        for node in &nodes {
            for child in node.children() {
                ensure!(
                    child.index() > node.index() && child.index() < BONE_COUNT,
                    "the bones are not in order"
                );
                parents[child.index()] = Some(node.index());
            }
        }
        let offsets =
            std::array::from_fn(|bone| Vec3::from(nodes[bone].transform().decomposed().0));
        // Animations have no skin, and do not need this.
        let mut inverse_binds = [Mat4::IDENTITY; BONE_COUNT];
        if let Some(skin) = document.skins().next() {
            let matrices = skin
                .reader(|buffer| Some(&buffers[buffer.index()]))
                .read_inverse_bind_matrices()
                .context("the skin has no matrices")?;
            for (place, matrix) in inverse_binds.iter_mut().zip(matrices) {
                *place = Mat4::from_cols_array_2d(&matrix);
            }
        }
        let leg_length = offsets[LEFT_CALF].length() + offsets[LEFT_FOOT].length();
        ensure!(
            leg_length > 0.1 && parents[LEFT_CALF] == Some(LEFT_THIGH),
            "the legs are not where they are expected"
        );
        Ok(Self {
            bind_heights: inverse_binds.map(|matrix| matrix.inverse().w_axis.y),
            offsets,
            parents,
            inverse_binds,
            leg_length,
        })
    }

    /// Of each bone, in the axes of the person.
    fn places(&self, turns: &[Quat; BONE_COUNT], hips: Vec3) -> [(Vec3, Quat); BONE_COUNT] {
        let mut places = [(hips, turns[0]); BONE_COUNT];
        for bone in 1..BONE_COUNT {
            let (parent_place, parent_turn) = places[self.parents[bone].unwrap_or(0)];
            places[bone] = (
                parent_place + parent_turn * self.offsets[bone],
                parent_turn * turns[bone],
            );
        }
        places
    }

    fn lift(&self, animation: &Animation, is_seated: bool) -> f32 {
        let size_share = self.leg_length / animation.leg_length;
        if is_seated {
            let hips: f32 = animation.hips.iter().map(|hips| hips.y).sum();
            return (SEATED_HIP_HEIGHT - hips / animation.hips.len() as f32) * size_share;
        }
        let lowest = animation
            .turns
            .iter()
            .zip(&animation.hips)
            .flat_map(|(turns, hips)| {
                let places = self.places(turns, *hips * size_share);
                GROUND_BONES.map(|bone| places[bone].0.y - self.bind_heights[bone])
            })
            .fold(f32::INFINITY, f32::min);
        -lowest
    }
}

impl Animation {
    fn step_at(&self, moment: GestureMoment, size_share: f32) -> f64 {
        let step_count = (self.turns.len() - 1) as f64;
        let step = if moment.gesture.is_walk() {
            let metres = self.walked_metres * f64::from(size_share);
            moment.progress / metres * step_count
        } else {
            moment.progress * self.steps_per_second
        };
        step.rem_euclid(step_count)
    }

    /// The last step is the first one again.
    fn sample(&self, step: f64) -> ([Quat; BONE_COUNT], Vec3) {
        let index = (step as usize).min(self.turns.len() - 2);
        let share = (step - index as f64) as f32;
        let (from, to) = (&self.turns[index], &self.turns[index + 1]);
        (
            std::array::from_fn(|bone| from[bone].lerp(to[bone], share)),
            self.hips[index].lerp(self.hips[index + 1], share),
        )
    }

    fn read(
        animation: &gltf::Animation<'_>,
        buffers: &[gltf::buffer::Data],
        leg_length: f32,
    ) -> anyhow::Result<Self> {
        let mut turns = Vec::new();
        let mut hips = Vec::new();
        let mut walked_metres = 0.0;
        let mut seconds = 0.0;
        for channel in animation.channels() {
            let reader = channel.reader(|buffer| Some(&buffers[buffer.index()]));
            seconds = reader
                .read_inputs()
                .context("a channel has no times")?
                .last()
                .unwrap_or(0.0);
            let bone = channel.target().node().index();
            match reader.read_outputs().context("a channel has no values")? {
                ReadOutputs::Rotations(values) if bone < BONE_COUNT => {
                    let values: Vec<Quat> = values.into_f32().map(Quat::from_array).collect();
                    turns.resize(values.len(), [Quat::IDENTITY; BONE_COUNT]);
                    for (step, value) in turns.iter_mut().zip(values) {
                        step[bone] = value;
                    }
                }
                ReadOutputs::Translations(values) if bone == 0 => {
                    hips = values.map(Vec3::from).collect();
                }
                ReadOutputs::Translations(values) => {
                    walked_metres = values.last().map_or(0.0, |place| f64::from(place[2]));
                }
                _ => anyhow::bail!(
                    "a channel moves the {:?} of node {bone}",
                    channel.target().property()
                ),
            }
        }
        ensure!(
            turns.len() > 1 && hips.len() == turns.len() && seconds > 0.0,
            "it has too few steps"
        );
        if walked_metres > 0.0 {
            stay_in_place(&mut hips);
        }
        Ok(Self {
            steps_per_second: (turns.len() - 1) as f64 / f64::from(seconds),
            turns,
            hips,
            walked_metres,
            leg_length,
        })
    }
}

/// Whoever draws a person moves them: hips that go forward too would walk twice as fast, then jump back at
/// each new start of the animation. What is left is how they sway.
fn stay_in_place(hips: &mut [Vec3]) {
    let (Some(first), Some(last)) = (hips.first(), hips.last()) else {
        return;
    };
    let walked = (*last - *first) * Vec3::new(1.0, 0.0, 1.0);
    let step_count = (hips.len() - 1).max(1) as f32;
    for (index, place) in hips.iter_mut().enumerate() {
        *place -= walked * (index as f32 / step_count);
    }
}

fn read_animations(path: &Path) -> anyhow::Result<[Vec<Animation>; 2]> {
    let gltf::Gltf { document, blob } = gltf::Gltf::open(path)?;
    let buffers = gltf::import_buffers(&document, path.parent(), blob)?;
    let skeleton = Skeleton::read(&document, &buffers)?;
    let read = |prefix: &str| {
        Gesture::ALL
            .iter()
            .map(|gesture| {
                let name = format!("{prefix}_{}", gesture.file_name());
                let find = |name: &str| {
                    let mut animations = document.animations();
                    animations.find(|animation| animation.name() == Some(name))
                };
                // The persons made before this gesture existed only miss the gesture.
                let former = (*gesture == Gesture::Wave).then(|| format!("{prefix}_stand_1"));
                let animation = find(&name).or_else(|| find(&former?)).with_context(|| {
                    format!("there is no animation {name}: run assets/people/build_people.py again")
                })?;
                let animation = Animation::read(&animation, &buffers, skeleton.leg_length)
                    .with_context(|| format!("invalid animation {name}"))?;
                ensure!(
                    !gesture.is_walk() || animation.walked_metres > 0.1,
                    "{name} does not go forward"
                );
                Ok(animation)
            })
            .collect::<anyhow::Result<Vec<_>>>()
    };
    Ok([read("f")?, read("m")?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hips_of_a_walk_stay_over_the_person() {
        let mut hips: Vec<Vec3> = (0..=10_u8)
            .map(|step| Vec3::new(0.0, 0.9, 0.15 * f32::from(step)))
            .collect();
        hips[5].x = 0.02;
        stay_in_place(&mut hips);
        for (index, place) in hips.iter().enumerate() {
            let sway = if index == 5 { 0.02 } else { 0.0 };
            assert!(
                place.abs_diff_eq(Vec3::new(sway, 0.9, 0.0), 1e-5),
                "{place}"
            );
        }
    }
}
