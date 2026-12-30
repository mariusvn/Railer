//! Generated structures as models, so that they have their levels of detail, their shadows and their
//! instances like the models of files.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{Quat, Vec3};
use railer_scenery::structures::StructureNode;
use railer_scenery::structures::preview::linear_color;
use railer_scenery::structures::shape::{Shape, StructureMaterial};

use super::model::{
    DetailLevel, DrawnNode, DrawnPrimitive, Material, MaterialData, ModelData, ModelSummary,
    NodeSummary,
};

/// Sheets of weathered walls that all generated structures share.
pub(super) const SHARED_SHEETS: &str = "content-packs/materials/structures";

/// Nothing for a material without a sheet, which keeps its colour.
fn painted_file(material: &str) -> Option<PathBuf> {
    if !material.ends_with("_painted") {
        return None;
    }
    let path = Path::new(SHARED_SHEETS).join(format!("{material}.painted"));
    path.is_file().then_some(path)
}

impl ModelData {
    pub fn of_structure(identifier: &str, nodes: &[StructureNode]) -> Self {
        let mut materials: Vec<&'static StructureMaterial> = Vec::new();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut drawn_nodes = Vec::new();
        let mut summaries = Vec::new();
        let (mut minimum, mut maximum) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for node in nodes {
            let mut add_level = |shape: &Shape| {
                let base_vertex = vertices.len() as i32;
                vertices.extend_from_slice(&shape.vertices);
                let primitives = shape.parts.iter().map(|(material, part)| {
                    let known = materials.iter().position(|known| known == material);
                    let start = indices.len() as u32;
                    indices.extend_from_slice(part);
                    DrawnPrimitive {
                        index_range: start..indices.len() as u32,
                        base_vertex,
                        material: known.unwrap_or_else(|| {
                            materials.push(material);
                            materials.len() - 1
                        }),
                    }
                });
                DetailLevel {
                    primitives: primitives.collect(),
                }
            };
            let detail_levels: Vec<DetailLevel> = node.levels.iter().map(&mut add_level).collect();
            let [low, high] = node.levels[0].bounds();
            let sphere_center = (low + high) * 0.5;
            let sphere_radius = low.distance(high) * 0.5;
            for vertex in &node.levels[0].vertices {
                let position = node.transform.transform_point3(Vec3::from(vertex.position));
                minimum = minimum.min(position);
                maximum = maximum.max(position);
            }
            let (scale, rotation, translation): (Vec3, Quat, Vec3) =
                node.transform.to_scale_rotation_translation();
            summaries.push(NodeSummary {
                name: node.name.to_owned(),
                parent: None,
                position: translation.to_array(),
                triangle_count: node.levels[0].triangle_count(),
                parent_index: None,
                translation,
                rotation,
                scale,
                drawn_node: Some(drawn_nodes.len()),
                sphere: Some((sphere_center, sphere_radius)),
            });
            drawn_nodes.push(DrawnNode {
                name: node.name.to_owned(),
                transform: node.transform,
                detail_levels,
                sphere_center,
                sphere_radius,
                is_interior: false,
            });
        }
        let material_data = |material: &&'static StructureMaterial| {
            let [red, green, blue] = linear_color(material);
            let color = [red, green, blue, 1.0];
            MaterialData {
                material: Material {
                    base_color: color,
                    metallic: material.metallic,
                    roughness: material.roughness,
                    emitted_luminance: 0.0,
                    double_sided: false,
                    is_glass: false,
                    surface: None,
                },
                surface_color: color,
                base_color_image: None,
                painted: painted_file(material.name),
                has_replaced_color: false,
            }
        };
        Self {
            summary: Arc::new(ModelSummary {
                identifier: identifier.to_owned(),
                minimum: minimum.to_array(),
                maximum: maximum.to_array(),
                size_metres: (maximum - minimum).to_array(),
                triangle_count: summaries.iter().map(|node| node.triangle_count).sum(),
                nodes: summaries,
                materials: materials
                    .iter()
                    .map(|material| material.name.to_owned())
                    .collect(),
            }),
            vertices,
            indices,
            drawn_nodes,
            materials: materials.iter().map(material_data).collect(),
        }
    }
}
