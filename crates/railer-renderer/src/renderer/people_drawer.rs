//! Draws the persons. Their bones are computed on the processor, and their vertices follow them in the
//! vertex shader.
//!
//! What keeps a crowd cheap: all the persons share three buffers, those with the same model and level are
//! one draw, small ones have few triangles and move their bones in fewer images, each view only draws
//! those it sees, and the shadow maps never draw the full detail.

use std::collections::HashMap;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Quat, Vec3};

use super::draw_group::rows_of;
use super::frame_uniforms::GridPosition;
use super::fullscreen_pass::create_bind_group;
use super::material_textures::{
    MaterialTextures, MaterialUploader, TexturePlaces, UploadedTextures,
};
use super::painted_textures::PaintedTextures;
use super::quality::PeopleDetail;
use super::scene_drawer::FrameContent;
use super::static_mesh::Frustum;
use crate::luggage::{Carried, Luggage, LuggageMeshes};
use crate::people::{BONE_COUNT, PeopleModels, PersonPose, SkinnedVertex};
use crate::scene::PersonInstance;

/// Pixels from the feet to the head below which each reduced level is used, at High.
const DETAIL_LEVEL_SIZES: [f32; 3] = [520.0, 190.0, 65.0];
/// A person must grow this much beyond the limit before they get their details back.
const DETAIL_LEVEL_MARGIN: f32 = 1.15;
/// Pixels from the feet to the head below which the bones only move in one image out of two, four then
/// eight.
const SLOWER_POSE_SIZES: [f32; 3] = [200.0, 90.0, 40.0];
/// Levels that the shadow maps skip, from the one seen by the camera.
const SHADOW_LEVEL_SHIFT: usize = 1;
/// Metres around a person that hold their shadow too, by a low sun.
const SHADOW_RADIUS: f32 = 15.0;
/// Around the middle of a person who stands or sits, with an umbrella.
const PERSON_RADIUS: f32 = 1.5;
/// Pixels from the feet to the head below which nobody sees a telephone.
const PHONE_SIZE_LIMIT: f32 = 90.0;
const PHONE_COLOR: [f32; 4] = [0.012, 0.012, 0.014, 1.0];
/// Of what has no texture.
const PHONE_ROUGHNESS: f32 = 0.18;
const RUCKSACK_ROUGHNESS: f32 = 0.85;
const SUITCASE_ROUGHNESS: f32 = 0.38;
const UMBRELLA_ROUGHNESS: f32 = 0.45;
/// The same for what they carry.
const LUGGAGE_SIZE_LIMIT: f32 = 24.0;
/// Metres in one frame. Beyond, a person was placed somewhere else.
const LARGEST_MOVEMENT: f64 = 30.0;
/// Of those drawn, so that the buffers rarely grow.
const LEAST_CAPACITY: usize = 64;

/// Must match shaders/mesh.wgsl.
const IS_IN_SALOON: u32 = 512;

/// A transform without its last row, by rows.
type Rows = [[f32; 4]; 3];
type Bones = [Rows; BONE_COUNT];

pub const PERSON_VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 1] =
    [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<SkinnedVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32x2,
            3 => Uint8x4,
            4 => Unorm8x4,
        ],
    })];

/// Must match shaders/people.wgsl and people_shadows.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PersonRecord {
    transform: Rows,
    previous_transform: Rows,
    base_color: [f32; 4],
    outfit: [f32; 4],
    cell: [i32; 3],
    texture: u32,
    first_bone: u32,
    previous_first_bone: u32,
    surface: u32,
    lamp_illuminance: f32,
}

/// To be created again when the shaders change.
pub struct PeoplePipelines {
    pub geometry: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
}

/// The models with their textures on the graphics card, made on any thread.
pub struct UploadedPeople {
    models: PeopleModels,
    textures: Vec<UploadedTextures>,
}

#[derive(Clone)]
pub struct PeopleUploader(pub(super) MaterialUploader);

impl PeopleUploader {
    /// Reads the files, and sends the textures.
    pub fn load(&self) -> anyhow::Result<UploadedPeople> {
        let models = PeopleModels::read()?;
        let textures = models
            .models
            .iter()
            .map(|model| {
                let painted = PaintedTextures::read(&model.painted_path())?;
                Ok(UploadedTextures {
                    painted: Some(self.0.upload_painted(&painted)?),
                    color: None,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(UploadedPeople { models, textures })
    }
}

impl UploadedPeople {
    pub fn models(&self) -> &PeopleModels {
        &self.models
    }
}

/// On the graphics card.
struct ShownPeople {
    models: PeopleModels,
    places: Vec<TexturePlaces>,
    /// Of each model, in the shared buffers.
    meshes: Vec<PersonMesh>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
}

struct PersonMesh {
    first_vertex: i32,
    detail_levels: Vec<Range<u32>>,
    phone: Range<u32>,
    luggage: LuggageMeshes,
}

/// Someone in the last image shown in the window.
#[derive(Clone)]
struct KnownPerson {
    model: usize,
    placement: Placement,
    pose: PersonPose,
    bones: Box<Bones>,
    carried: Carried,
    /// Places of the suitcase and of the umbrella.
    objects: [Rows; 2],
    detail_level: usize,
}

#[derive(Clone, Copy)]
struct Placement {
    position: glam::DVec3,
    orientation: Quat,
    scale: f32,
}

/// The persons in the order of the records.
#[derive(Clone, Copy)]
struct DrawnPerson {
    model: usize,
    part: Part,
    /// From the camera.
    sphere_center: Vec3,
    sphere_radius: f32,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Part {
    Body { detail_level: usize },
    Phone,
    Rucksack,
    Suitcase,
    Umbrella,
}

struct Buffers {
    capacity: usize,
    records: wgpu::Buffer,
    bones: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

pub struct PeopleDrawer {
    pub detail: PeopleDetail,
    layout: wgpu::BindGroupLayout,
    people: Option<ShownPeople>,
    buffers: Buffers,
    known: HashMap<u64, KnownPerson>,
    drawn: Vec<DrawnPerson>,
    camera_frustum: Option<Frustum>,
    frame_number: u64,
}

impl Placement {
    fn rows_from(&self, origin: glam::DVec3) -> Rows {
        rows_of(Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            self.orientation,
            (self.position - origin).as_vec3(),
        ))
    }
}

impl Buffers {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, capacity: usize) -> Self {
        let create_buffer = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let records = create_buffer("people", capacity * size_of::<PersonRecord>());
        // Of this image and of the previous one.
        let bones = create_buffer("bones", capacity * 2 * size_of::<Bones>());
        Self {
            bind_group: create_bind_group(
                device,
                "people",
                layout,
                &[records.as_entire_binding(), bones.as_entire_binding()],
            ),
            capacity,
            records,
            bones,
        }
    }
}

impl PeopleDrawer {
    pub fn new(device: &wgpu::Device, detail: PeopleDetail) -> Self {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("people"),
            entries: &[entry(0), entry(1)],
        });
        Self {
            buffers: Buffers::new(device, &layout, LEAST_CAPACITY),
            layout,
            detail,
            people: None,
            known: HashMap::new(),
            drawn: Vec::new(),
            camera_frustum: None,
            frame_number: 0,
        }
    }

    /// Group 1 of both pipelines.
    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    pub fn models(&self) -> Option<&PeopleModels> {
        self.people.as_ref().map(|people| &people.models)
    }

    /// Replaces those already there.
    pub fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        textures: &mut MaterialTextures,
        uploaded: UploadedPeople,
    ) {
        if let Some(replaced) = self.people.take() {
            for places in replaced.places {
                textures.remove_all(places);
            }
        }
        let mut vertices: Vec<SkinnedVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut meshes = Vec::new();
        for model in &uploaded.models.models {
            let first_index = indices.len() as u32;
            let shifted = |range: &Range<u32>| first_index + range.start..first_index + range.end;
            meshes.push(PersonMesh {
                first_vertex: vertices.len() as i32,
                detail_levels: model.detail_levels.iter().map(shifted).collect(),
                phone: shifted(&model.phone),
                luggage: LuggageMeshes {
                    rucksack: shifted(&model.luggage.rucksack),
                    suitcase: shifted(&model.luggage.suitcase),
                    umbrella: shifted(&model.luggage.umbrella),
                },
            });
            vertices.extend(&model.vertices);
            indices.extend(&model.indices);
        }
        let create_buffer = |label, content: &[u8], usage| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: content.len() as wgpu::BufferAddress,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, content);
            buffer
        };
        self.known.clear();
        self.people = Some(ShownPeople {
            vertex_buffer: create_buffer(
                "vertices of the people",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            index_buffer: create_buffer(
                "indices of the people",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            places: uploaded
                .textures
                .iter()
                .map(|uploaded| textures.add_uploaded(uploaded))
                .collect(),
            models: uploaded.models,
            meshes,
        });
    }

    /// Chooses who is drawn, and moves their bones.
    pub fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        textures: &MaterialTextures,
        content: &FrameContent<'_>,
    ) {
        self.drawn.clear();
        let Some(people) = &self.people else {
            return;
        };
        let scene = content.scene;
        let camera = &scene.camera;
        let frustum = Frustum::new(
            camera.orientation(),
            camera.vertical_field_of_view,
            content.resolution.x / content.resolution.y,
        );
        self.frame_number += 1;
        let pixels_per_metre_at_one_metre =
            content.resolution.y / (2.0 * (camera.vertical_field_of_view * 0.5).tan());

        let mut records = Vec::new();
        let mut bones: Vec<Bones> = Vec::new();
        let mut known_now = HashMap::new();
        let chosen = chosen_people(
            &scene.people,
            camera.position,
            &frustum,
            &self.detail,
            people.models.models.len(),
        );
        self.camera_frustum = Some(frustum);
        for (distance, person) in chosen {
            let model = &people.models.models[person.model];
            let size_in_pixels =
                model.height * person.scale * pixels_per_metre_at_one_metre / distance.max(0.5);
            let placement = Placement {
                position: person.position,
                orientation: person.orientation,
                scale: person.scale,
            };
            let known = self.known.get(&person.instance_id).filter(|known| {
                known.model == person.model
                    && known.placement.position.distance(person.position) < LARGEST_MOVEMENT
            });
            let detail_level = choose_detail_level(
                known.map(|known| known.detail_level),
                size_in_pixels * self.detail.detail_share,
                model.detail_levels.len(),
            );
            let is_pose_kept = known.is_some_and(|known| {
                (known.pose, known.carried) == (person.pose, person.carried)
                    || (content.is_remembered
                        && !is_pose_due(size_in_pixels, person.instance_id, self.frame_number))
            });
            let (new_bones, objects) = match known.filter(|_| is_pose_kept) {
                Some(known) => (known.bones.clone(), known.objects),
                None => {
                    let models = &people.models;
                    let (bones, objects) = models.pose(person.model, &person.pose, person.carried);
                    (Box::new(bones.map(rows_of)), objects.map(rows_of))
                }
            };

            let origin = GridPosition::new(person.position).cell.as_dvec3();
            let first_bone = bones.len() * BONE_COUNT;
            let mut previous_first_bone = first_bone;
            bones.push(*new_bones);
            if let Some(known) = known.filter(|_| !is_pose_kept) {
                previous_first_bone = bones.len() * BONE_COUNT;
                bones.push(*known.bones);
            }
            let [texture, occlusion] = textures.record(people.places[person.model]);
            let (sphere_center, sphere_radius) = model.sphere();
            let center = person.orientation * (sphere_center * person.scale);
            let record = PersonRecord {
                transform: placement.rows_from(origin),
                previous_transform: known
                    .map_or(placement, |known| known.placement)
                    .rows_from(origin),
                base_color: [model.description.waist_height, 1.0, 1.0, 1.0],
                outfit: person.outfit,
                cell: origin.as_ivec3().to_array(),
                texture,
                first_bone: first_bone as u32,
                previous_first_bone: previous_first_bone as u32,
                surface: occlusion | if person.is_in_saloon { IS_IN_SALOON } else { 0 },
                lamp_illuminance: person.lamp_illuminance,
            };
            let drawn = DrawnPerson {
                model: person.model,
                part: Part::Body { detail_level },
                sphere_center: (person.position - camera.position).as_vec3() + center,
                sphere_radius: sphere_radius * person.scale,
            };
            records.push((record, drawn));
            if person.pose.holds_phone() && size_in_pixels > PHONE_SIZE_LIMIT {
                let phone = PersonRecord {
                    base_color: PHONE_COLOR,
                    outfit: [PHONE_ROUGHNESS; 4],
                    texture: 0,
                    surface: record.surface & IS_IN_SALOON,
                    ..record
                };
                let part = Part::Phone;
                records.push((phone, DrawnPerson { part, ..drawn }));
            }
            // A suitcase goes on the rack of the train, and a rucksack on the knees.
            let is_luggage_seen = !person.pose.is_seated() && size_in_pixels > LUGGAGE_SIZE_LIMIT;
            let object = |color: [f32; 3], roughness: f32| PersonRecord {
                base_color: [color[0], color[1], color[2], 1.0],
                outfit: [roughness; 4],
                texture: 0,
                surface: record.surface & IS_IN_SALOON,
                ..record
            };
            let [luggage_color, umbrella_color] = person.carried_colors;
            if person.carried.luggage == Luggage::Rucksack && is_luggage_seen {
                let part = Part::Rucksack;
                let object = object(luggage_color, RUCKSACK_ROUGHNESS);
                records.push((object, DrawnPerson { part, ..drawn }));
            }
            let has_suitcase = person.carried.luggage == Luggage::Suitcase;
            let has_umbrella = person.carried.umbrella > 0.0;
            for (index, (is_there, part, color, roughness)) in [
                (
                    has_suitcase,
                    Part::Suitcase,
                    luggage_color,
                    SUITCASE_ROUGHNESS,
                ),
                (
                    has_umbrella,
                    Part::Umbrella,
                    umbrella_color,
                    UMBRELLA_ROUGHNESS,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                if !is_there || !is_luggage_seen {
                    continue;
                }
                // These follow a place of their own, and not a bone.
                let first_bone = (bones.len() * BONE_COUNT) as u32;
                bones.push([objects[index]; BONE_COUNT]);
                let mut previous_first_bone = first_bone;
                if let Some(known) = known.filter(|_| !is_pose_kept) {
                    previous_first_bone = (bones.len() * BONE_COUNT) as u32;
                    bones.push([known.objects[index]; BONE_COUNT]);
                }
                let object = PersonRecord {
                    first_bone,
                    previous_first_bone,
                    ..object(color, roughness)
                };
                records.push((object, DrawnPerson { part, ..drawn }));
            }
            known_now.insert(
                person.instance_id,
                KnownPerson {
                    model: person.model,
                    placement,
                    pose: if is_pose_kept {
                        known.map_or(person.pose, |known| known.pose)
                    } else {
                        person.pose
                    },
                    bones: new_bones,
                    carried: if is_pose_kept {
                        known.map_or(person.carried, |known| known.carried)
                    } else {
                        person.carried
                    },
                    objects,
                    detail_level,
                },
            );
        }
        if content.is_remembered {
            self.known = known_now;
        }
        if records.is_empty() {
            return;
        }
        records.sort_by_key(|(_, person)| (person.model, person.part));
        let (records, drawn): (Vec<PersonRecord>, Vec<DrawnPerson>) = records.into_iter().unzip();
        if records.len() > self.buffers.capacity {
            let capacity = records.len().next_power_of_two();
            self.buffers = Buffers::new(device, &self.layout, capacity);
        }
        queue.write_buffer(&self.buffers.records, 0, bytemuck::cast_slice(&records));
        queue.write_buffer(&self.buffers.bones, 0, bytemuck::cast_slice(&bones));
        self.drawn = drawn;
    }

    /// The caller sets the frame in group 0.
    pub fn draw_geometry(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &PeoplePipelines,
        textures: &MaterialTextures,
    ) {
        let (Some(people), Some(frustum)) = (&self.people, &self.camera_frustum) else {
            return;
        };
        if self.drawn.is_empty() {
            return;
        }
        render_pass.set_pipeline(&pipelines.geometry);
        // Persons need every texture to be bound at once, like all that is painted.
        render_pass.set_bind_group(3, textures.bind_group(0), &[]);
        self.draw(render_pass, people, frustum, None);
    }

    /// The caller sets the projection of the cascade in group 0.
    pub fn draw_depth_only(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &PeoplePipelines,
        cascade: usize,
        volume: &Frustum,
    ) {
        let Some(people) = &self.people else {
            return;
        };
        if self.drawn.is_empty() || cascade >= self.detail.shadow_cascades {
            return;
        }
        render_pass.set_pipeline(&pipelines.shadow);
        let level_shift = SHADOW_LEVEL_SHIFT + cascade;
        self.draw(render_pass, people, volume, Some(level_shift));
    }

    /// One draw for each run of persons side by side in the records, with the same model and level. The
    /// shadow maps give how many levels they skip.
    fn draw(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        people: &ShownPeople,
        volume: &Frustum,
        level_shift: Option<usize>,
    ) {
        render_pass.set_bind_group(1, &self.buffers.bind_group, &[]);
        render_pass.set_vertex_buffer(0, people.vertex_buffer.slice(..));
        render_pass.set_index_buffer(people.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        let mut run: Option<(usize, Part, Range<u32>)> = None;
        let mut draw_run = |run: Option<(usize, Part, Range<u32>)>| {
            if let Some((model, part, persons)) = run {
                let mesh = &people.meshes[model];
                let indices = match part {
                    Part::Body { detail_level } => &mesh.detail_levels[detail_level],
                    Part::Phone => &mesh.phone,
                    Part::Rucksack => &mesh.luggage.rucksack,
                    Part::Suitcase => &mesh.luggage.suitcase,
                    Part::Umbrella => &mesh.luggage.umbrella,
                };
                render_pass.draw_indexed(indices.clone(), mesh.first_vertex, persons);
            }
        };
        for (index, person) in (0..).zip(&self.drawn) {
            if !volume.touches_sphere(person.sphere_center, person.sphere_radius) {
                continue;
            }
            let part = match (person.part, level_shift) {
                (Part::Body { detail_level }, Some(shift)) => {
                    let last_level = people.meshes[person.model].detail_levels.len() - 1;
                    Part::Body {
                        detail_level: (detail_level + shift).min(last_level),
                    }
                }
                (Part::Phone, Some(_)) => continue,
                (part, _) => part,
            };
            match &mut run {
                Some((model, known_part, persons))
                    if (*model, *known_part, persons.end) == (person.model, part, index) =>
                {
                    persons.end += 1;
                }
                _ => draw_run(run.replace((person.model, part, index..index + 1))),
            }
        }
        draw_run(run);
    }
}

/// The nearest ones, with their distance to the camera. Those out of the image only count when their shadow
/// may be in it: a full train behind the cab would otherwise empty the platform ahead.
fn chosen_people<'a>(
    people: &'a [PersonInstance],
    camera: DVec3,
    frustum: &Frustum,
    detail: &PeopleDetail,
    model_count: usize,
) -> Vec<(f32, &'a PersonInstance)> {
    let mut chosen: Vec<(f32, &PersonInstance)> = people
        .iter()
        .filter(|person| person.model < model_count)
        .filter_map(|person| {
            let offset = (person.position - camera).as_vec3();
            let distance = offset.length();
            // In a train, nobody sees their shadow.
            let radius = if person.is_in_saloon {
                PERSON_RADIUS
            } else {
                SHADOW_RADIUS
            };
            let is_drawn =
                distance < detail.visible_range && frustum.touches_sphere(offset + Vec3::Y, radius);
            is_drawn.then_some((distance, person))
        })
        .collect();
    if chosen.len() > detail.most_drawn {
        chosen.select_nth_unstable_by(detail.most_drawn, |(first, _), (second, _)| {
            first.total_cmp(second)
        });
        chosen.truncate(detail.most_drawn);
    }
    chosen
}

fn choose_detail_level(previous: Option<usize>, size_in_pixels: f32, level_count: usize) -> usize {
    let level_for = |margin: f32| {
        DETAIL_LEVEL_SIZES
            .iter()
            .filter(|limit| size_in_pixels < **limit * margin)
            .count()
            .min(level_count - 1)
    };
    let finest = level_for(1.0);
    previous.map_or(finest, |level| {
        level.clamp(finest, level_for(DETAIL_LEVEL_MARGIN))
    })
}

/// Not in the same image for everybody, which would make some images slower.
fn is_pose_due(size_in_pixels: f32, instance_id: u64, frame_number: u64) -> bool {
    let slower_steps = SLOWER_POSE_SIZES
        .iter()
        .filter(|limit| size_in_pixels < **limit)
        .count();
    let period = 1_u64 << slower_steps;
    (frame_number + instance_id).is_multiple_of(period)
}

#[cfg(test)]
mod tests {
    use glam::{Quat, dvec3};

    use super::*;
    use crate::luggage::Carried;
    use crate::people::{Gesture, GestureMoment, PersonPose};
    use crate::renderer::quality::QUALITY_LEVELS;
    use crate::scene::USUAL_OUTFIT;

    #[test]
    fn a_full_train_behind_does_not_empty_the_platform_ahead() {
        let person = |instance_id: u64, position, is_in_saloon| PersonInstance {
            instance_id,
            model: 0,
            position,
            orientation: Quat::IDENTITY,
            scale: 1.0,
            pose: PersonPose {
                now: GestureMoment {
                    gesture: Gesture::Stand1,
                    progress: 0.0,
                },
                before: None,
                look: [0.0; 2],
            },
            outfit: USUAL_OUTFIT,
            carried: Carried::default(),
            carried_colors: [[0.0; 3]; 2],
            lamp_illuminance: 0.0,
            is_in_saloon,
        };
        let seated = (0..400_u32).map(|index| {
            let place = dvec3(0.5, 0.0, 5.0 + 0.3 * f64::from(index));
            person(u64::from(index), place, true)
        });
        let waiting = (0..40_u32).map(|index| {
            let place = dvec3(-4.0, 0.0, -60.0 - f64::from(index));
            person(1000 + u64::from(index), place, false)
        });
        let people: Vec<PersonInstance> = seated.chain(waiting).collect();
        let frustum = Frustum::new(Quat::IDENTITY, 1.0, 1.6);
        for level in &QUALITY_LEVELS {
            let chosen = chosen_people(&people, DVec3::Y * 2.0, &frustum, &level.people, 1);
            assert_eq!(chosen.len(), 40, "{}", level.title);
        }
    }
}
