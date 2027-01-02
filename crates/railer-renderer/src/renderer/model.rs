//! Reads glTF files into data ready for the GPU.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, ensure};
use glam::{Mat3, Mat4, Quat, Vec3};
use gltf::image::{Data as ImageData, Format as ImageFormat, Source as ImageSource};
use gltf::material::AlphaMode;
use gltf::mesh::Mode;
use serde::Serialize;

use railer_scenery::mesh::{Surface, Vertex};

/// Dimensions are in metres, in model space.
#[derive(Serialize)]
pub struct ModelSummary {
    pub identifier: String,
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
    pub size_metres: [f32; 3],
    /// Triangles drawn, without the reduced levels of detail.
    pub triangle_count: usize,
    /// Parents come before their children.
    pub nodes: Vec<NodeSummary>,
    /// Names, in the order of their numbers.
    pub materials: Vec<String>,
}

#[derive(Serialize)]
pub struct NodeSummary {
    pub name: String,
    pub parent: Option<String>,
    /// Origin of the node in model space, in metres.
    pub position: [f32; 3],
    /// Triangles of this node alone, also given for reduced levels of detail.
    pub triangle_count: usize,
    /// In `ModelSummary::nodes`.
    #[serde(skip)]
    pub parent_index: Option<usize>,
    /// From the axes of its parent.
    #[serde(skip)]
    pub translation: Vec3,
    #[serde(skip)]
    pub rotation: Quat,
    #[serde(skip)]
    pub scale: Vec3,
    /// What `ModelInstance::node` calls this node. Missing when it draws nothing by itself.
    #[serde(skip)]
    pub drawn_node: Option<usize>,
    /// Around what it draws, in its own axes: centre and radius in metres.
    #[serde(skip)]
    pub sphere: Option<(Vec3, f32)>,
}

/// Start of the names of the nodes that hold the inside of a car.
pub const INTERIOR_NODES: &str = "saloon_";
/// End of the names of the materials that take the colour of each instance, see `InstanceLight::tint`. They
/// share the painted textures of the material named without it.
pub const TINTED_MATERIALS: &str = "_tinted";
/// Further levels are never drawn.
const MOST_REDUCED_LEVELS: u32 = 8;

/// Luminance in cd/m2 of an emissive factor of 1, for materials that do not give their own through
/// the `KHR_materials_emissive_strength` extension. Bright enough to be seen in daylight.
const DEFAULT_LAMP_LUMINANCE: f32 = 20_000.0;

pub struct ModelData {
    pub summary: Arc<ModelSummary>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub drawn_nodes: Vec<DrawnNode>,
    pub materials: Vec<MaterialData>,
}

impl ModelData {
    /// A box between two corners, with an image on its two faces along Z. The rest has the colour of
    /// the corner of the image.
    pub fn plate(identifier: &str, image: ImageData, minimum: Vec3, maximum: Vec3) -> Self {
        let center = (minimum + maximum) * 0.5;
        let half_size = (maximum - minimum) * 0.5;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (right, up) in [
            (Vec3::X, Vec3::Y),
            (Vec3::NEG_X, Vec3::Y),
            (Vec3::Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y),
            (Vec3::X, Vec3::NEG_Z),
            (Vec3::X, Vec3::Z),
        ] {
            let normal = right.cross(up);
            let first = vertices.len() as u32;
            indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            for (across, upwards) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = normal + right * across + up * upwards;
                vertices.push(Vertex {
                    position: (center + half_size * corner).to_array(),
                    normal: normal.to_array(),
                    texture_coordinates: if normal.z == 0.0 {
                        [0.0, 0.0]
                    } else {
                        [0.5 + 0.5 * across, 0.5 - 0.5 * upwards]
                    },
                    axis_offset: [0.0; 3],
                    half_width: 0.0,
                });
            }
        }
        let material = Material {
            base_color: [1.0; 4],
            metallic: 0.0,
            roughness: 0.5,
            emitted_luminance: 0.0,
            double_sided: false,
            is_glass: false,
            surface: None,
        };
        Self {
            summary: Arc::new(ModelSummary {
                identifier: identifier.to_owned(),
                minimum: minimum.to_array(),
                maximum: maximum.to_array(),
                size_metres: (maximum - minimum).to_array(),
                triangle_count: indices.len() / 3,
                nodes: Vec::new(),
                materials: vec!["plate".to_owned()],
            }),
            drawn_nodes: vec![DrawnNode {
                name: "plate".to_owned(),
                transform: Mat4::IDENTITY,
                detail_levels: vec![DetailLevel {
                    primitives: vec![DrawnPrimitive {
                        index_range: 0..indices.len() as u32,
                        base_vertex: 0,
                        material: 0,
                    }],
                }],
                sphere_center: center,
                sphere_radius: half_size.length(),
                is_interior: false,
            }],
            vertices,
            indices,
            materials: vec![MaterialData {
                material,
                surface_color: material.base_color,
                base_color_image: Some(MaterialImage::Pixels(image)),
                painted: None,
                has_replaced_color: false,
            }],
        }
    }
}

pub struct DrawnNode {
    pub name: String,
    /// From node space to model space.
    pub transform: Mat4,
    /// Full detail first, then the reduced levels. Never empty.
    pub detail_levels: Vec<DetailLevel>,
    /// Sphere around the full detail, in node space.
    pub sphere_center: Vec3,
    pub sphere_radius: f32,
    /// The inside of a car, behind its windows.
    pub is_interior: bool,
}

/// Its vertices are in node space.
#[derive(Clone)]
pub struct DetailLevel {
    pub primitives: Vec<DrawnPrimitive>,
}

#[derive(Clone)]
pub struct DrawnPrimitive {
    pub index_range: Range<u32>,
    pub base_vertex: i32,
    /// Index in the materials of the model.
    pub material: usize,
}

#[derive(Clone, Copy)]
pub struct Material {
    /// Linear colour and opacity. For an emissive material, the colour of its light.
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    /// In cd/m2, zero when the material is not emissive.
    pub emitted_luminance: f32,
    pub double_sided: bool,
    pub is_glass: bool,
    /// Not in the model file: the scene drawer finds it from the name of the material.
    pub surface: Option<Surface>,
}

pub struct MaterialData {
    pub material: Material,
    /// Linear colour and opacity of the surface, without the light it emits.
    pub surface_color: [f32; 4],
    pub base_color_image: Option<MaterialImage>,
    /// The file of the textures that take the place of the colour, of the roughness and of the metallic
    /// share.
    pub painted: Option<PathBuf>,
    /// By an image beside the model, which also replaces the painted colour.
    pub has_replaced_color: bool,
}

/// Only read when the model goes to the graphics card: the images take longer than all the rest, and some
/// models can wait for theirs.
pub enum MaterialImage {
    Pixels(ImageData),
    /// As in its file.
    Encoded(Vec<u8>),
    File(PathBuf),
}

impl MaterialImage {
    pub fn read(self) -> anyhow::Result<ImageData> {
        let decode = |bytes: &[u8]| {
            let image = image::load_from_memory(bytes)?.into_rgba8();
            anyhow::Ok(ImageData {
                width: image.width(),
                height: image.height(),
                format: ImageFormat::R8G8B8A8,
                pixels: image.into_raw(),
            })
        };
        match self {
            Self::Pixels(image) => Ok(image),
            Self::Encoded(bytes) => decode(&bytes).context("invalid texture in the model"),
            Self::File(path) => fs::read(&path)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| decode(&bytes))
                .with_context(|| format!("invalid image {}", path.display())),
        }
    }
}

impl MaterialData {
    /// The textures now give what the numbers of the model did.
    pub fn become_painted(&mut self) {
        let opacity = self.surface_color[3];
        self.surface_color = [1.0, 1.0, 1.0, opacity];
        // Otherwise the colour of its light.
        if self.material.emitted_luminance <= 0.0 {
            self.material.base_color = self.surface_color;
        }
        self.material.metallic = 1.0;
        self.material.roughness = 1.0;
    }
}

impl Material {
    /// The same material as a lamp giving this luminance in cd/m2, or switched off at zero.
    pub fn as_lamp(self, surface_color: [f32; 4], luminance: f32) -> Self {
        let base_color = if luminance <= 0.0 {
            surface_color
        } else if self.emitted_luminance > 0.0 {
            self.base_color
        } else {
            let [red, green, blue, opacity] = surface_color;
            let brightest_channel = red.max(green).max(blue).max(f32::EPSILON);
            let [red, green, blue] = [red, green, blue].map(|channel| channel / brightest_channel);
            [red, green, blue, opacity]
        };
        Self {
            base_color,
            emitted_luminance: luminance,
            ..self
        }
    }
}

pub fn read_model_file(identifier: &str, path: &Path) -> anyhow::Result<ModelData> {
    gltf::Gltf::open(path)
        .map_err(anyhow::Error::from)
        .and_then(|gltf| read_model(identifier, gltf, path.parent()))
        .with_context(|| format!("invalid model file {}", path.display()))
}

fn read_model(
    identifier: &str,
    gltf: gltf::Gltf,
    base_directory: Option<&Path>,
) -> anyhow::Result<ModelData> {
    let gltf::Gltf { document, blob } = gltf;
    let buffers = gltf::import_buffers(&document, base_directory, blob)?;
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .context("the file contains no scene")?;

    let mut materials = document
        .materials()
        .map(|material| read_material(identifier, &material, base_directory, &buffers))
        .collect::<anyhow::Result<Vec<MaterialData>>>()?;
    // For the primitives without a material.
    materials.push(MaterialData {
        material: Material {
            base_color: [1.0; 4],
            metallic: 1.0,
            roughness: 1.0,
            emitted_luminance: 0.0,
            double_sided: false,
            is_glass: false,
            surface: None,
        },
        surface_color: [1.0; 4],
        base_color_image: None,
        painted: None,
        has_replaced_color: false,
    });

    let mut reader = ModelReader {
        buffers: &buffers,
        materials: &materials,
        vertices: Vec::new(),
        indices: Vec::new(),
        drawn_nodes: Vec::new(),
        reduced_nodes: Vec::new(),
        node_summaries: Vec::new(),
        minimum: Vec3::INFINITY,
        maximum: Vec3::NEG_INFINITY,
        triangle_count: 0,
    };
    for node in scene.nodes() {
        reader.read_node(&node, None, Mat4::IDENTITY, false)?;
    }
    ensure!(reader.triangle_count > 0, "the file contains no triangle");
    reader.attach_reduced_nodes(identifier);

    Ok(ModelData {
        summary: Arc::new(ModelSummary {
            identifier: identifier.to_owned(),
            minimum: reader.minimum.to_array(),
            maximum: reader.maximum.to_array(),
            size_metres: (reader.maximum - reader.minimum).to_array(),
            triangle_count: reader.triangle_count,
            nodes: reader.node_summaries,
            materials: document
                .materials()
                .map(|material| material.name().unwrap_or("(unnamed)").to_owned())
                .collect(),
        }),
        vertices: reader.vertices,
        indices: reader.indices,
        drawn_nodes: reader.drawn_nodes,
        materials,
    })
}

fn read_material(
    identifier: &str,
    material: &gltf::Material<'_>,
    base_directory: Option<&Path>,
    buffers: &[gltf::buffer::Data],
) -> anyhow::Result<MaterialData> {
    let name = material.name().unwrap_or("(unnamed)");
    let surface = material.pbr_metallic_roughness();
    if surface.metallic_roughness_texture().is_some()
        || material.normal_texture().is_some()
        || material.occlusion_texture().is_some()
        || material.emissive_texture().is_some()
    {
        log::warn!("{identifier}: only the base colour texture of material {name} is used");
    }
    if material.alpha_mode() == AlphaMode::Mask {
        log::warn!("{identifier}: the cut-out of material {name} is ignored");
    }

    let embedded_texture = surface.base_color_texture();
    if let Some(texture) = &embedded_texture {
        ensure!(
            texture.tex_coord() == 0,
            "material {name} uses a second set of texture coordinates"
        );
    }
    let replacement_image = file_beside(name, "png", base_directory);
    let has_replaced_color = replacement_image.is_some();
    let sheet = name.strip_suffix(TINTED_MATERIALS).unwrap_or(name);
    let painted = file_beside(sheet, "painted", base_directory)
        .map(|(directory, file_name)| directory.join(file_name));
    let base_color_image = match replacement_image {
        Some((directory, file_name)) => {
            log::info!("{identifier}: material {name} uses {file_name}");
            Some(MaterialImage::File(directory.join(file_name)))
        }
        None => embedded_texture
            .map(|texture| match texture.texture().source().source() {
                ImageSource::View { view, .. } => {
                    let buffer = &buffers[view.buffer().index()];
                    let bytes = buffer.get(view.offset()..view.offset() + view.length());
                    let bytes = bytes.with_context(|| format!("the texture of {name} is cut"))?;
                    Ok(MaterialImage::Encoded(bytes.to_vec()))
                }
                source @ ImageSource::Uri { .. } => {
                    ImageData::from_source(source, base_directory, buffers)
                        .map(MaterialImage::Pixels)
                        .with_context(|| format!("invalid texture of material {name}"))
                }
            })
            .transpose()?,
    };

    let surface_color = surface.base_color_factor();
    let mut base_color = surface_color;
    let emission =
        Vec3::from(material.emissive_factor()) * material.emissive_strength().unwrap_or(1.0);
    let brightest_channel = emission.max_element();
    let mut emitted_luminance = 0.0;
    if brightest_channel > 0.0 {
        let [red, green, blue] = (emission / brightest_channel).to_array();
        base_color = [red, green, blue, base_color[3]];
        // The strength of the extension is already in cd/m2.
        emitted_luminance = if material.emissive_strength().is_some() {
            brightest_channel
        } else {
            brightest_channel * DEFAULT_LAMP_LUMINANCE
        };
    }
    Ok(MaterialData {
        material: Material {
            base_color,
            metallic: surface.metallic_factor(),
            roughness: surface.roughness_factor(),
            emitted_luminance,
            double_sided: material.double_sided(),
            is_glass: material.alpha_mode() == AlphaMode::Blend,
            surface: None,
        },
        surface_color,
        base_color_image,
        painted,
        has_replaced_color,
    })
}

/// A file `<material>.png` beside the model replaces the base colour of this material: this is how a
/// livery is changed without touching the model. A file `<material>.painted` replaces everything else,
/// see painted_textures.rs. Returns its folder and its name.
fn file_beside<'a>(
    material_name: &str,
    extension: &str,
    base_directory: Option<&'a Path>,
) -> Option<(&'a Path, String)> {
    let is_plain_name = material_name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    let directory = base_directory.filter(|_| is_plain_name)?;
    let file_name = format!("{material_name}.{extension}");
    directory
        .join(&file_name)
        .is_file()
        .then_some((directory, file_name))
}

/// Splits `<part>_LOD1`, `<part>_LOD2` and so on into the name of the part and the level.
fn split_detail_level(node_name: &str) -> Option<(&str, u32)> {
    let (part_name, level) = node_name.rsplit_once("_LOD")?;
    let level = level.parse::<u32>().ok()?;
    (level > 0).then_some((part_name, level))
}

struct ReducedNode {
    part_name: String,
    level: u32,
    /// From node space to model space.
    transform: Mat4,
    vertices: Range<usize>,
    primitives: Vec<DrawnPrimitive>,
}

struct ModelReader<'a> {
    buffers: &'a [gltf::buffer::Data],
    materials: &'a [MaterialData],
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    drawn_nodes: Vec<DrawnNode>,
    reduced_nodes: Vec<ReducedNode>,
    node_summaries: Vec<NodeSummary>,
    // Of the full detail only.
    minimum: Vec3,
    maximum: Vec3,
    triangle_count: usize,
}

impl ModelReader<'_> {
    fn read_node(
        &mut self,
        node: &gltf::Node<'_>,
        parent_index: Option<usize>,
        parent_transform: Mat4,
        parent_is_reduced: bool,
    ) -> anyhow::Result<()> {
        let name = node
            .name()
            .map_or_else(|| format!("node {}", node.index()), str::to_owned);
        let transform = parent_transform * Mat4::from_cols_array_2d(&node.transform().matrix());
        let reduced_level = split_detail_level(&name);
        let first_vertex = self.vertices.len();

        let mut triangle_count = 0;
        let mut primitives = Vec::new();
        for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
            ensure!(
                primitive.mode() == Mode::Triangles,
                "node {name} contains {:?}, only Triangles are supported",
                primitive.mode()
            );
            triangle_count += primitive
                .indices()
                .or_else(|| primitive.get(&gltf::Semantic::Positions))
                .map_or(0, |accessor| accessor.count() / 3);
            if !parent_is_reduced {
                primitives.push(
                    self.read_primitive(&primitive, transform)
                        .with_context(|| format!("invalid mesh in node {name}"))?,
                );
            }
        }
        let mut drawn_node = None;
        if !primitives.is_empty() {
            if let Some((part_name, level)) = reduced_level {
                self.reduced_nodes.push(ReducedNode {
                    part_name: part_name.to_owned(),
                    level,
                    transform,
                    vertices: first_vertex..self.vertices.len(),
                    primitives,
                });
            } else {
                self.triangle_count += triangle_count;
                drawn_node = Some(self.drawn_nodes.len());
                self.add_drawn_node(&name, transform, primitives, first_vertex);
            }
        }
        let is_reduced = parent_is_reduced || reduced_level.is_some();
        let node_index = self.node_summaries.len();
        let (translation, rotation, scale) = node.transform().decomposed();
        self.node_summaries.push(NodeSummary {
            name,
            parent: parent_index.map(|parent| self.node_summaries[parent].name.clone()),
            position: transform.w_axis.truncate().to_array(),
            triangle_count,
            parent_index,
            translation: Vec3::from(translation),
            rotation: Quat::from_array(rotation),
            scale: Vec3::from(scale),
            drawn_node,
            sphere: drawn_node.map(|index| {
                let drawn = &self.drawn_nodes[index];
                (drawn.sphere_center, drawn.sphere_radius)
            }),
        });

        for child in node.children() {
            self.read_node(&child, Some(node_index), transform, is_reduced)?;
        }
        Ok(())
    }

    /// The node owns every vertex from `first_vertex` on.
    fn add_drawn_node(
        &mut self,
        name: &str,
        transform: Mat4,
        primitives: Vec<DrawnPrimitive>,
        first_vertex: usize,
    ) {
        let positions = || {
            self.vertices[first_vertex..]
                .iter()
                .map(|vertex| Vec3::from(vertex.position))
        };
        let (minimum, maximum) = positions().fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(minimum, maximum), position| (minimum.min(position), maximum.max(position)),
        );
        let sphere_center = (minimum + maximum) * 0.5;
        let sphere_radius = positions()
            .map(|position| position.distance(sphere_center))
            .fold(0.0, f32::max);
        for position in positions() {
            let position = transform.transform_point3(position);
            self.minimum = self.minimum.min(position);
            self.maximum = self.maximum.max(position);
        }
        self.drawn_nodes.push(DrawnNode {
            name: name.to_owned(),
            transform,
            detail_levels: vec![DetailLevel { primitives }],
            sphere_center,
            sphere_radius,
            is_interior: name.starts_with(INTERIOR_NODES),
        });
    }

    fn attach_reduced_nodes(&mut self, identifier: &str) {
        self.reduced_nodes.sort_by_key(|node| node.level);
        for reduced_node in self.reduced_nodes.drain(..) {
            let part_name = &reduced_node.part_name;
            match self
                .drawn_nodes
                .iter_mut()
                .find(|node| node.name == *part_name)
            {
                Some(node) => {
                    // The surface would move with the level if each one had its own axes.
                    let to_part = node.transform.inverse() * reduced_node.transform;
                    let normals_to_part = Mat3::from_mat4(to_part).inverse().transpose();
                    for vertex in &mut self.vertices[reduced_node.vertices] {
                        let position = to_part.transform_point3(Vec3::from(vertex.position));
                        let normal = normals_to_part * Vec3::from(vertex.normal);
                        vertex.position = position.to_array();
                        vertex.normal = normal.normalize_or(Vec3::Y).to_array();
                    }
                    // A level that the model does not have looks like the one before.
                    let missing_levels = reduced_node.level.min(MOST_REDUCED_LEVELS) as usize;
                    for _ in node.detail_levels.len()..missing_levels {
                        node.detail_levels
                            .extend(node.detail_levels.last().cloned());
                    }
                    node.detail_levels.push(DetailLevel {
                        primitives: reduced_node.primitives,
                    });
                }
                None => log::warn!(
                    "{identifier}: {part_name}_LOD{} is ignored, {part_name} has no mesh",
                    reduced_node.level
                ),
            }
        }
    }

    // shortcut: a mesh shared by several nodes is stored once per node, share it when memory matters.
    fn read_primitive(
        &mut self,
        primitive: &gltf::Primitive<'_>,
        transform: Mat4,
    ) -> anyhow::Result<DrawnPrimitive> {
        let buffers = self.buffers;
        let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
        let positions: Vec<Vec3> = reader
            .read_positions()
            .context("the mesh has no vertex positions")?
            .map(Vec3::from)
            .collect();
        let mut indices: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..positions.len() as u32).collect(),
        };
        ensure!(
            indices
                .iter()
                .all(|&index| (index as usize) < positions.len()),
            "an index points outside the vertices"
        );
        let material = primitive
            .material()
            .index()
            .unwrap_or(self.materials.len() - 1);
        let texture_coordinates: Vec<[f32; 2]> = match reader.read_tex_coords(0) {
            Some(coordinates) => coordinates.into_f32().collect(),
            None => vec![[0.0; 2]; positions.len()],
        };
        ensure!(
            self.materials[material].base_color_image.is_none()
                || reader.read_tex_coords(0).is_some(),
            "the material has a texture, but the mesh has no texture coordinates"
        );
        if self.materials[material].painted.is_some() && reader.read_tex_coords(0).is_none() {
            log::warn!("a mesh with a painted material has no texture coordinates");
        }
        ensure!(
            texture_coordinates.len() == positions.len(),
            "the mesh does not have one texture coordinate per vertex"
        );
        let vertex = |index: usize, normal: Vec3| Vertex {
            position: positions[index].to_array(),
            normal: normal.normalize_or(Vec3::Y).to_array(),
            texture_coordinates: texture_coordinates[index],
            axis_offset: [0.0; 3],
            half_width: 0.0,
        };

        let first_vertex = self.vertices.len();
        if let Some(normals) = reader.read_normals() {
            ensure!(
                normals.len() == positions.len(),
                "the mesh does not have one normal per vertex"
            );
            self.vertices.extend(
                normals
                    .enumerate()
                    .map(|(index, normal)| vertex(index, Vec3::from(normal))),
            );
        } else {
            for triangle in indices.as_chunks::<3>().0 {
                let corners = triangle.map(|index| positions[index as usize]);
                let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                self.vertices
                    .extend(triangle.map(|index| vertex(index as usize, normal)));
            }
            indices = (0..(self.vertices.len() - first_vertex) as u32).collect();
        }

        // Mirroring turns triangles inside out, which back-face culling would hide.
        if transform.determinant() < 0.0 {
            for triangle in indices.as_chunks_mut::<3>().0 {
                triangle.swap(1, 2);
            }
        }

        let first_index = self.indices.len() as u32;
        self.indices.extend(indices);
        Ok(DrawnPrimitive {
            index_range: first_index..self.indices.len() as u32,
            base_vertex: i32::try_from(first_vertex).context("the model has too many vertices")?,
            material,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One triangle, used by a mirrored part and by its reduced level of detail.
    const MIRRORED_PART: &str = r#"{
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [
            { "name": "Wagon", "translation": [0, 0, 10], "children": [1, 2] },
            { "name": "Body", "scale": [-1, 1, 1], "mesh": 0 },
            { "name": "Body_LOD2", "scale": [50, 50, 50], "mesh": 0 }
        ],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "accessors": [{
            "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
            "min": [0, 0, 0], "max": [1, 1, 0]
        }],
        "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
        "buffers": [{
            "byteLength": 36,
            "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"
        }]
    }"#;

    #[test]
    fn mirrored_nodes_and_levels_of_detail_are_read_correctly() {
        let gltf = gltf::Gltf::from_slice(MIRRORED_PART.as_bytes()).unwrap();
        let model = read_model("test", gltf, None).unwrap();

        assert_eq!(model.summary.minimum, [-1.0, 0.0, 10.0]);
        assert_eq!(model.summary.maximum, [0.0, 1.0, 10.0]);
        assert_eq!(model.summary.triangle_count, 1);
        assert_eq!(model.drawn_nodes.len(), 1);
        assert_eq!(model.indices, [0, 2, 1, 0, 1, 2]);

        // The missing first level is the full detail. The second one takes the place of the part,
        // wherever the part is.
        let levels = &model.drawn_nodes[0].detail_levels;
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[1].primitives[0].index_range, 0..3);
        let corner = levels[2].primitives[0].base_vertex as usize + 1;
        let corner = Vec3::from(model.vertices[corner].position);
        assert!(corner.distance(Vec3::new(-50.0, 0.0, 0.0)) < 1e-4);
        assert_eq!(model.vertices[0].normal, [0.0, 0.0, 1.0]);

        let node_names: Vec<&str> = model
            .summary
            .nodes
            .iter()
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(node_names, ["Wagon", "Body", "Body_LOD2"]);
        assert_eq!(model.summary.nodes[2].parent.as_deref(), Some("Wagon"));
        assert_eq!(model.summary.nodes[1].drawn_node, Some(0));
        assert_eq!(model.summary.nodes[2].drawn_node, None);
        assert_eq!(model.summary.nodes[2].position, [0.0, 0.0, 10.0]);
    }
}
