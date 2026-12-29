//! The commands on terrain layers and their groups. The first layer of the list is on top, and the
//! layers of a group follow each other.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Context, ensure};
use glam::DVec2;
use railer_sim::format::scenery::{SceneryFile, SceneryId};
use railer_sim::format::terrain_layers::{
    HeightChange, TerrainEffect, TerrainEffectKind, TerrainGroup, TerrainGroupId, TerrainLayer,
    TerrainShape,
};

use super::commands::next_scenery_id;
use super::layers::Layers;
use railer_scenery::terrain::{TerrainLayers, outline, path_curve};

/// Those that neither they nor their group hide.
pub fn visible_layers(scenery: &SceneryFile) -> impl Iterator<Item = &TerrainLayer> {
    let layers = scenery.terrain_layers.iter().map(Arc::as_ref);
    let groups = &scenery.terrain_groups;
    layers.filter(move |layer| {
        let is_shown = |id| {
            groups
                .iter()
                .any(|group| group.id == id && group.is_visible)
        };
        layer.is_visible && layer.group.is_none_or(is_shown)
    })
}

/// East and north: the corners of an area, or the axis of a path.
pub fn footprint(shape: &TerrainShape) -> Vec<[f64; 2]> {
    let places = match shape {
        TerrainShape::Path { points } => {
            let (curve, _) = path_curve(points);
            curve.into_iter().map(|place| place.position).collect()
        }
        _ => outline(shape),
    };
    places
        .into_iter()
        .map(|place| [place.x, -place.y])
        .collect()
}

/// The size of the outline of a layer that is not open.
pub fn main_size(layer: &TerrainLayer) -> f64 {
    if !layer.shape.is_path() {
        return 0.0;
    }
    let mut effects = layer.effects.iter();
    effects
        .find(|effect| !matches!(effect.kind, TerrainEffectKind::Clear { .. }))
        .map_or(1.0, |effect| effect.size.max(1.0))
}

/// Whether the ground takes the heights of its path.
pub fn follows_path(layer: &TerrainLayer) -> bool {
    layer.effects.iter().any(|effect| {
        matches!(
            effect.kind,
            TerrainEffectKind::Height {
                change: HeightChange::FollowPath,
                ..
            }
        )
    })
}

/// Those under a layer, ready to be applied.
pub fn layers_below(scenery: &SceneryFile, id: SceneryId) -> TerrainLayers {
    let layers = &scenery.terrain_layers;
    let under = layers
        .iter()
        .position(|layer| layer.id == id)
        .map_or(layers.len(), |index| index + 1);
    TerrainLayers::new(&SceneryFile {
        terrain_layers: layers[under..].to_vec(),
        terrain_groups: scenery.terrain_groups.clone(),
        ..SceneryFile::empty()
    })
}

/// On top of the list, or of its group.
pub fn add(
    scenery: &mut SceneryFile,
    ground: &Layers,
    name: &str,
    mut shape: TerrainShape,
    effects: Vec<TerrainEffect>,
    group: Option<TerrainGroupId>,
) -> anyhow::Result<SceneryId> {
    let place = match group {
        Some(group) => scenery
            .terrain_layers
            .iter()
            .position(|layer| layer.group == Some(group))
            .with_context(|| format!("group: terrain group {} does not exist", group.0))?,
        None => 0,
    };
    put_on_ground(&mut shape, ground);
    let id = next_scenery_id(scenery);
    let layer = TerrainLayer {
        id,
        name: name.trim().to_owned(),
        is_visible: true,
        group,
        shape,
        effects,
    };
    scenery.terrain_layers.insert(place, Arc::new(layer));
    Ok(id)
}

pub fn change(
    scenery: &mut SceneryFile,
    ground: &Layers,
    id: SceneryId,
    name: Option<&str>,
    is_visible: Option<bool>,
    shape: Option<&TerrainShape>,
    effects: Option<&[TerrainEffect]>,
) -> anyhow::Result<()> {
    let layer = scenery
        .terrain_layers
        .iter_mut()
        .find(|layer| layer.id == id)
        .with_context(|| format!("layer: terrain layer {} does not exist", id.0))?;
    let layer = Arc::make_mut(layer);
    if let Some(name) = name {
        name.trim().clone_into(&mut layer.name);
    }
    if let Some(is_visible) = is_visible {
        layer.is_visible = is_visible;
    }
    if let Some(shape) = shape {
        layer.shape = shape.clone();
        put_on_ground(&mut layer.shape, ground);
    }
    if let Some(effects) = effects {
        layer.effects = effects.to_vec();
    }
    Ok(())
}

/// They go just above `before`, or at the bottom without it, without ever splitting a group.
pub fn move_layers(
    scenery: &mut SceneryFile,
    ids: &[SceneryId],
    before: Option<SceneryId>,
    group: Option<TerrainGroupId>,
) -> anyhow::Result<()> {
    let chosen = chosen_layers(scenery, ids)?;
    if let Some(group) = group {
        find_group(scenery, group)?;
    }
    let place = match before {
        Some(before) => scenery
            .terrain_layers
            .iter()
            .position(|layer| layer.id == before)
            .with_context(|| format!("before: terrain layer {} does not exist", before.0))?,
        None => scenery.terrain_layers.len(),
    };
    gather(&mut scenery.terrain_layers, &chosen, place, group);
    Ok(())
}

/// Gathers them where the top one is, or above the whole group it was in.
pub fn group(
    scenery: &mut SceneryFile,
    ids: &[SceneryId],
    name: &str,
) -> anyhow::Result<TerrainGroupId> {
    let chosen = chosen_layers(scenery, ids)?;
    let layers = &scenery.terrain_layers;
    let top = layers
        .iter()
        .position(|layer| chosen.contains(&layer.id))
        .unwrap_or(0);
    let place = layers
        .get(top)
        .and_then(|layer| layer.group)
        .and_then(|old| layers.iter().position(|layer| layer.group == Some(old)))
        .unwrap_or(top);
    let id = next_group_id(scenery);
    scenery.terrain_groups.push(TerrainGroup {
        id,
        name: name.trim().to_owned(),
        is_visible: true,
    });
    gather(&mut scenery.terrain_layers, &chosen, place, Some(id));
    Ok(id)
}

pub fn ungroup(scenery: &mut SceneryFile, id: TerrainGroupId) -> anyhow::Result<()> {
    find_group(scenery, id)?;
    for layer in &mut scenery.terrain_layers {
        if layer.group == Some(id) {
            Arc::make_mut(layer).group = None;
        }
    }
    Ok(())
}

pub fn change_group(
    scenery: &mut SceneryFile,
    id: TerrainGroupId,
    name: Option<&str>,
    is_visible: Option<bool>,
) -> anyhow::Result<()> {
    let group = find_group(scenery, id)?;
    if let Some(name) = name {
        name.trim().clone_into(&mut group.name);
    }
    if let Some(is_visible) = is_visible {
        group.is_visible = is_visible;
    }
    Ok(())
}

/// Its layers go with it.
pub fn delete_group(scenery: &mut SceneryFile, id: TerrainGroupId) -> anyhow::Result<()> {
    find_group(scenery, id)?;
    scenery
        .terrain_layers
        .retain(|layer| layer.group != Some(id));
    Ok(())
}

/// The copies go just above the top one. Gives the new group when a whole group is copied, the new
/// layers otherwise.
pub fn copy(
    scenery: &mut SceneryFile,
    ids: &[SceneryId],
    [east, north]: [f64; 2],
) -> anyhow::Result<(Option<TerrainGroupId>, Vec<SceneryId>)> {
    let chosen = chosen_layers(scenery, ids)?;
    let top = scenery
        .terrain_layers
        .iter()
        .position(|layer| chosen.contains(&layer.id))
        .unwrap_or(0);
    let originals: Vec<Arc<TerrainLayer>> = scenery
        .terrain_layers
        .iter()
        .filter(|layer| chosen.contains(&layer.id))
        .cloned()
        .collect();
    let top_group = originals.first().and_then(|layer| layer.group);
    let is_whole_group = top_group.is_some()
        && scenery
            .terrain_layers
            .iter()
            .all(|layer| chosen.contains(&layer.id) == (layer.group == top_group));
    let mut new_group = None;
    if is_whole_group && let Some(old) = top_group {
        let id = next_group_id(scenery);
        let mut group = find_group(scenery, old)?.clone();
        group.id = id;
        group.name.push_str(" 2");
        scenery.terrain_groups.push(group);
        new_group = Some(id);
    }

    let mut next_id = next_scenery_id(scenery);
    let mut new_ids = Vec::with_capacity(originals.len());
    let copies: Vec<Arc<TerrainLayer>> = originals
        .iter()
        .map(|original| {
            let mut layer = TerrainLayer::clone(original);
            layer.id = next_id;
            new_ids.push(next_id);
            next_id.0 += 1;
            layer.group = new_group.or(top_group);
            if new_group.is_none() {
                layer.name.push_str(" 2");
            }
            shift(&mut layer.shape, DVec2::new(east, north));
            Arc::new(layer)
        })
        .collect();
    scenery.terrain_layers.splice(top..top, copies);
    Ok((new_group, new_ids))
}

pub fn drop_empty_groups(scenery: &mut Arc<SceneryFile>) {
    let is_used = |layers: &[Arc<TerrainLayer>], group: &TerrainGroup| {
        layers.iter().any(|layer| layer.group == Some(group.id))
    };
    let mut groups = scenery.terrain_groups.iter();
    if groups.all(|group| is_used(&scenery.terrain_layers, group)) {
        return;
    }
    let SceneryFile {
        terrain_layers,
        terrain_groups,
        ..
    } = Arc::make_mut(scenery);
    terrain_groups.retain(|group| is_used(terrain_layers, group));
}

/// Takes the chosen layers out and puts them back together, in their order, before the layer that
/// was at `place`, moved as little as needed to keep every group whole.
fn gather(
    layers: &mut Vec<Arc<TerrainLayer>>,
    chosen: &HashSet<SceneryId>,
    place: usize,
    group: Option<TerrainGroupId>,
) {
    let mut index = layers[..place]
        .iter()
        .filter(|layer| !chosen.contains(&layer.id))
        .count();
    let (mut moved, mut kept): (Vec<_>, Vec<_>) = std::mem::take(layers)
        .into_iter()
        .partition(|layer| chosen.contains(&layer.id));
    for layer in &mut moved {
        if layer.group != group {
            Arc::make_mut(layer).group = group;
        }
    }
    let is_member = |layer: &Arc<TerrainLayer>| group.is_some() && layer.group == group;
    if let Some(first) = kept.iter().position(is_member) {
        let last = kept.iter().rposition(is_member).unwrap_or(first);
        index = index.clamp(first, last + 1);
    } else {
        while index > 0
            && index < kept.len()
            && kept[index].group.is_some()
            && kept[index - 1].group == kept[index].group
        {
            index -= 1;
        }
    }
    kept.splice(index..index, moved);
    *layers = kept;
}

fn chosen_layers(scenery: &SceneryFile, ids: &[SceneryId]) -> anyhow::Result<HashSet<SceneryId>> {
    ensure!(!ids.is_empty(), "layers: expected at least one");
    for id in ids {
        ensure!(
            scenery.terrain_layers.iter().any(|layer| layer.id == *id),
            "layers: terrain layer {} does not exist",
            id.0
        );
    }
    Ok(ids.iter().copied().collect())
}

fn find_group(scenery: &mut SceneryFile, id: TerrainGroupId) -> anyhow::Result<&mut TerrainGroup> {
    scenery
        .terrain_groups
        .iter_mut()
        .find(|group| group.id == id)
        .with_context(|| format!("group: terrain group {} does not exist", id.0))
}

fn next_group_id(scenery: &SceneryFile) -> TerrainGroupId {
    let last = scenery.terrain_groups.iter().map(|group| group.id.0).max();
    TerrainGroupId(last.unwrap_or(0) + 1)
}

/// The points of a path that have no height take that of the ground.
fn put_on_ground(shape: &mut TerrainShape, ground: &Layers) {
    if let TerrainShape::Path { points } = shape {
        for point in points {
            point.height.get_or_insert_with(|| {
                let position = DVec2::from_array(point.position);
                ground.shown_ground_height(position).unwrap_or(0.0)
            });
        }
    }
}

/// Heights stay as they are.
fn shift(shape: &mut TerrainShape, offset: DVec2) {
    let moved = |position: &mut [f64; 2]| {
        *position = (DVec2::from_array(*position) + offset).to_array();
    };
    match shape {
        TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => moved(&mut area.centre),
        TerrainShape::Polygon { points, .. } => points.iter_mut().for_each(moved),
        TerrainShape::Path { points } => {
            points
                .iter_mut()
                .for_each(|point| moved(&mut point.position));
        }
    }
}
