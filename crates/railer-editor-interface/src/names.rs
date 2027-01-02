//! What each element is called, in the panels and on the map.

use egui::Color32;
use railer_sim::format::scenery::SceneryId;
use railer_sim::format::terrain_layers::GroundMaterial;
use railer_sim::format::track::{
    LayoutElement, NodeKind, Platform, ProfileElement, Segment, SegmentId, Sign, SignId, SignKind,
    Signal, SignalId, StructureKind,
};

use super::tool_row::{PLANT_MIXES, model_title, sign_kind_title};
use railer_sim::format::yard::{Siding, SidingId};

use railer_editor::Editor;
use railer_editor::elements::ElementId;
use railer_editor::overlay::thousands;
use railer_editor::signals::signal_name;
use railer_editor::structures::structure_title;

/// Those that can be painted, in the order of the list to choose from.
pub const GROUND_MATERIALS: [GroundMaterial; 11] = [
    GroundMaterial::DryGrass,
    GroundMaterial::GarrigueSoil,
    GroundMaterial::Limestone,
    GroundMaterial::Sand,
    GroundMaterial::SaltMarsh,
    GroundMaterial::FieldSoil,
    GroundMaterial::Gravel,
    GroundMaterial::Asphalt,
    GroundMaterial::OldAsphalt,
    GroundMaterial::ConcreteSlabs,
    GroundMaterial::PavingStones,
];

/// Name and average colour, as in renderer/ground_materials.rs.
pub fn material_look(material: GroundMaterial) -> (&'static str, Color32) {
    let (name, [red, green, blue]) = match material {
        GroundMaterial::DryGrass => ("Dry grass", [113, 107, 82]),
        GroundMaterial::GarrigueSoil => ("Garrigue soil", [142, 121, 101]),
        GroundMaterial::Limestone => ("Limestone", [155, 151, 143]),
        GroundMaterial::Sand => ("Sand", [170, 158, 137]),
        GroundMaterial::SaltMarsh => ("Salt marsh", [110, 105, 92]),
        GroundMaterial::FieldSoil => ("Field soil", [141, 125, 106]),
        GroundMaterial::Gravel => ("Gravel", [142, 136, 125]),
        GroundMaterial::Asphalt => ("Asphalt", [99, 98, 96]),
        GroundMaterial::OldAsphalt => ("Old asphalt", [126, 123, 117]),
        GroundMaterial::ConcreteSlabs => ("Concrete slabs", [164, 159, 149]),
        GroundMaterial::PavingStones => ("Paving stones", [150, 143, 132]),
    };
    (name, Color32::from_rgb(red, green, blue))
}

pub fn find_segment(editor: &Editor, id: SegmentId) -> Option<&Segment> {
    let track = &editor.content().track;
    track.segments.iter().find(|segment| segment.id == id)
}

pub fn find_signal(editor: &Editor, id: SignalId) -> Option<&Signal> {
    let track = &editor.content().track;
    track.signals.iter().find(|signal| signal.id == id)
}

pub fn find_sign(editor: &Editor, id: SignId) -> Option<&Sign> {
    let track = &editor.content().track;
    track.signs.iter().find(|sign| sign.id == id)
}

pub fn find_siding(editor: &Editor, id: SidingId) -> Option<&Siding> {
    let yard = &editor.content().yard;
    yard.sidings.iter().find(|siding| siding.id == id)
}

/// Such as `Frontignan, V2`.
pub fn platform_name(platform: &Platform) -> String {
    format!("{}, {}", platform.station, platform.track)
}

/// Such as `Reeds and tamarisks`, or the plants themselves for another mix.
pub fn plants_name(plants: &[String]) -> String {
    PLANT_MIXES
        .iter()
        .find(|mix| mix.plants == plants)
        .map_or_else(|| plants.join(", "), |mix| mix.title.to_owned())
}

pub fn structure_name(kind: StructureKind) -> &'static str {
    match kind {
        StructureKind::Bridge => "Bridge",
        StructureKind::Tunnel => "Tunnel",
        StructureKind::Covered => "Covered section",
    }
}

/// The title of the panel of properties.
pub fn title(editor: &Editor, element: &ElementId) -> String {
    let track = &editor.content().track;
    match element {
        ElementId::Segment(id) => format!("Segment {}", id.0),
        ElementId::LayoutElement { segment, index } => {
            let element = find_segment(editor, *segment).and_then(|found| found.layout.get(*index));
            let name = match element {
                Some(LayoutElement::Arc { .. }) => "Curve",
                Some(LayoutElement::Clothoid { .. }) => "Transition curve",
                _ => "Straight",
            };
            format!("{name}, segment {}", segment.0)
        }
        ElementId::ProfileElement { segment, .. } => format!("Gradient, segment {}", segment.0),
        ElementId::Handle { segment, .. } => format!("Segment {}", segment.0),
        ElementId::Node(id) => {
            let node = track.nodes.iter().find(|node| node.id == *id);
            match node.map(|node| node.kind) {
                Some(NodeKind::Switch { .. }) => format!("Switch {}", id.0),
                Some(NodeKind::Joint(..)) => format!("Joint {}", id.0),
                _ => format!("End of track {}", id.0),
            }
        }
        ElementId::Platform(id) => track
            .platforms
            .iter()
            .find(|platform| platform.id == *id)
            .map_or_else(String::new, |platform| {
                format!("Platform, {}", platform_name(platform))
            }),
        ElementId::Siding(id) => find_siding(editor, *id)
            .map_or_else(String::new, |siding| format!("Yard track, {}", siding.name)),
        ElementId::Signal(id) => match find_signal(editor, *id) {
            Some(signal) if !signal.name.is_empty() => format!("Signal {}", signal.name),
            _ => format!("Signal {}", id.0),
        },
        ElementId::Sign(id) => {
            find_sign(editor, *id).map_or_else(String::new, |sign| match sign.kind {
                SignKind::SpeedAnnounced(speed) | SignKind::SpeedStarts(speed) => {
                    format!("Sign, {speed} km/h")
                }
                _ => format!("Sign, {}", sign_kind_title(&sign.kind)),
            })
        }
        ElementId::Structure(index) => {
            track
                .structures
                .get(*index)
                .map_or_else(String::new, |structure| {
                    let name = structure_name(structure.kind);
                    format!("{name}, segment {}", structure.segment.0)
                })
        }
        ElementId::Scenery(id) => scenery_title(editor, *id),
        ElementId::TerrainGroup(id) => {
            let mut groups = editor.content().scenery.terrain_groups.iter();
            groups
                .find(|group| group.id == *id)
                .map_or_else(String::new, |group| group.name.clone())
        }
        ElementId::SourceFeature { feature, .. } => feature.clone(),
    }
}

fn scenery_title(editor: &Editor, id: SceneryId) -> String {
    let scenery = &editor.content().scenery;
    if let Some(layer) = scenery.terrain_layers.iter().find(|layer| layer.id == id) {
        return layer.name.clone();
    }
    if let Some(object) = scenery.objects.iter().find(|object| object.id == id) {
        return match &object.structure {
            Some(structure) => structure_title(structure).to_owned(),
            None => model_title(&object.model),
        };
    }
    if let Some(area) = scenery.vegetation.iter().find(|area| area.id == id) {
        return format!("Vegetation, {}", plants_name(&area.plants).to_lowercase());
    }
    if let Some(range) = scenery.catenary.iter().find(|range| range.id == id) {
        return format!("Catenary, segment {}", range.segment.0);
    }
    format!("Building {}", id.0)
}

/// Shorter, for the map.
pub fn label(editor: &Editor, element: &ElementId) -> String {
    match element {
        ElementId::LayoutElement { segment, index } => {
            let element = find_segment(editor, *segment).and_then(|found| found.layout.get(*index));
            match element {
                Some(LayoutElement::Arc { radius, .. }) => {
                    format!("{} m", thousands(radius.abs(), 0))
                }
                Some(LayoutElement::Clothoid { .. }) => "Transition curve".to_owned(),
                _ => "Straight".to_owned(),
            }
        }
        ElementId::ProfileElement { segment, index } => find_segment(editor, *segment)
            .and_then(|found| found.profile.get(*index))
            .map_or_else(String::new, |element: &ProfileElement| {
                let (gradient, _) = element.gradients_per_mille();
                format!("{gradient:.1} ‰")
            }),
        ElementId::Platform(id) => editor
            .content()
            .track
            .platforms
            .iter()
            .find(|platform| platform.id == *id)
            .map_or_else(String::new, platform_name),
        ElementId::Siding(id) => {
            find_siding(editor, *id).map_or_else(String::new, |siding| siding.name.clone())
        }
        ElementId::Signal(id) => find_signal(editor, *id).map_or_else(String::new, signal_name),
        ElementId::Sign(id) => find_sign(editor, *id)
            .map_or_else(String::new, |sign| sign_kind_title(&sign.kind).to_owned()),
        ElementId::Structure(index) => editor
            .content()
            .track
            .structures
            .get(*index)
            .map_or_else(String::new, |structure| {
                structure_name(structure.kind).to_owned()
            }),
        _ => title(editor, element),
    }
}
