//! Reads glTF files into data ready for the GPU.

use std::ops::Range;
use std::path::Path;

use anyhow::{Context, ensure};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use gltf::mesh::Mode;
use serde::Serialize;

/// Dimensions are in metres, in model space.
#[derive(Serialize)]
pub struct ModelSummary {
    pub identifier: String,
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
    pub size_metres: [f32; 3],
    /// Triangles drawn, without the reduced levels of detail.
    pub triangle_count: usize,
    pub nodes: Vec<NodeSummary>,
}

#[derive(Serialize)]
pub struct NodeSummary {
    pub name: String,
    pub parent: Option<String>,
    /// Origin of the node in model space, in metres.
    pub position: [f32; 3],
    /// Triangles of this node alone, also given for reduced levels of detail.
    pub triangle_count: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

pub struct ModelData {
    pub summary: ModelSummary,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub drawn_nodes: Vec<DrawnNode>,
}

pub struct DrawnNode {
    pub name: String,
    /// From node space to model space.
    pub transform: Mat4,
    pub primitives: Vec<DrawnPrimitive>,
}

pub struct DrawnPrimitive {
    pub index_range: Range<u32>,
    pub base_vertex: i32,
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub double_sided: bool,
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

    for material in document.materials() {
        if has_texture(&material) {
            log::warn!(
                "{identifier}: textures of material {} are ignored, they are not supported yet",
                material.name().unwrap_or("(unnamed)")
            );
        }
    }

    let mut reader = ModelReader {
        buffers: &buffers,
        vertices: Vec::new(),
        indices: Vec::new(),
        drawn_nodes: Vec::new(),
        node_summaries: Vec::new(),
        minimum: Vec3::INFINITY,
        maximum: Vec3::NEG_INFINITY,
    };
    for node in scene.nodes() {
        reader.read_node(&node, None, Mat4::IDENTITY, false)?;
    }
    ensure!(!reader.indices.is_empty(), "the file contains no triangle");

    Ok(ModelData {
        summary: ModelSummary {
            identifier: identifier.to_owned(),
            minimum: reader.minimum.to_array(),
            maximum: reader.maximum.to_array(),
            size_metres: (reader.maximum - reader.minimum).to_array(),
            triangle_count: reader.indices.len() / 3,
            nodes: reader.node_summaries,
        },
        vertices: reader.vertices,
        indices: reader.indices,
        drawn_nodes: reader.drawn_nodes,
    })
}

fn has_texture(material: &gltf::Material<'_>) -> bool {
    let surface = material.pbr_metallic_roughness();
    surface.base_color_texture().is_some()
        || surface.metallic_roughness_texture().is_some()
        || material.normal_texture().is_some()
        || material.occlusion_texture().is_some()
        || material.emissive_texture().is_some()
}

/// Matches `<part>_LOD1`, `<part>_LOD2` and so on.
fn is_reduced_detail(node_name: &str) -> bool {
    node_name
        .rsplit_once("_LOD")
        .and_then(|(_, level)| level.parse::<u32>().ok())
        .is_some_and(|level| level > 0)
}

struct ModelReader<'a> {
    buffers: &'a [gltf::buffer::Data],
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    drawn_nodes: Vec<DrawnNode>,
    node_summaries: Vec<NodeSummary>,
    minimum: Vec3,
    maximum: Vec3,
}

impl ModelReader<'_> {
    fn read_node(
        &mut self,
        node: &gltf::Node<'_>,
        parent_name: Option<&str>,
        parent_transform: Mat4,
        parent_is_reduced_detail: bool,
    ) -> anyhow::Result<()> {
        let name = node
            .name()
            .map_or_else(|| format!("node {}", node.index()), str::to_owned);
        let transform = parent_transform * Mat4::from_cols_array_2d(&node.transform().matrix());
        let is_reduced_detail = parent_is_reduced_detail || is_reduced_detail(&name);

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
            if !is_reduced_detail {
                primitives.push(
                    self.read_primitive(&primitive, transform)
                        .with_context(|| format!("invalid mesh in node {name}"))?,
                );
            }
        }
        if !primitives.is_empty() {
            self.drawn_nodes.push(DrawnNode {
                name: name.clone(),
                transform,
                primitives,
            });
        }
        self.node_summaries.push(NodeSummary {
            name: name.clone(),
            parent: parent_name.map(str::to_owned),
            position: transform.w_axis.truncate().to_array(),
            triangle_count,
        });

        for child in node.children() {
            self.read_node(&child, Some(&name), transform, is_reduced_detail)?;
        }
        Ok(())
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
        for &index in &indices {
            let position = transform.transform_point3(positions[index as usize]);
            self.minimum = self.minimum.min(position);
            self.maximum = self.maximum.max(position);
        }

        let first_vertex = self.vertices.len();
        if let Some(normals) = reader.read_normals() {
            ensure!(
                normals.len() == positions.len(),
                "the mesh does not have one normal per vertex"
            );
            self.vertices.extend(
                positions
                    .iter()
                    .zip(normals)
                    .map(|(position, normal)| Vertex {
                        position: position.to_array(),
                        normal: Vec3::from(normal).normalize_or(Vec3::Y).to_array(),
                    }),
            );
        } else {
            for triangle in indices.as_chunks::<3>().0 {
                let corners = triangle.map(|index| positions[index as usize]);
                let normal = (corners[1] - corners[0])
                    .cross(corners[2] - corners[0])
                    .normalize_or(Vec3::Y)
                    .to_array();
                self.vertices.extend(corners.map(|position| Vertex {
                    position: position.to_array(),
                    normal,
                }));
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
        let material = primitive.material();
        let surface = material.pbr_metallic_roughness();
        let [red, green, blue, _] = surface.base_color_factor();
        Ok(DrawnPrimitive {
            index_range: first_index..self.indices.len() as u32,
            base_vertex: i32::try_from(first_vertex).context("the model has too many vertices")?,
            base_color: [red, green, blue],
            metallic: surface.metallic_factor(),
            roughness: surface.roughness_factor(),
            double_sided: material.double_sided(),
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
            { "name": "Body_LOD1", "scale": [50, 50, 50], "mesh": 0 }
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
        assert_eq!(model.indices, [0, 2, 1]);
        assert_eq!(model.vertices[0].normal, [0.0, 0.0, 1.0]);

        let node_names: Vec<&str> = model
            .summary
            .nodes
            .iter()
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(node_names, ["Wagon", "Body", "Body_LOD1"]);
        assert_eq!(model.summary.nodes[2].parent.as_deref(), Some("Wagon"));
        assert_eq!(model.summary.nodes[2].position, [0.0, 0.0, 10.0]);
    }
}
