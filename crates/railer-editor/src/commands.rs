//! Every change of a route, as plain data: the interface and the control API send the same ones.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, bail, ensure};
use glam::DVec2;
use railer_import::laying::edit::{
    TURNOUTS, add_parallel_track, cut_segment, insert_switch, join_segments, move_control_point,
    set_arc_radius, set_gradient, set_transition_length,
};
use railer_import::laying::{
    DEFAULT_RAIL_HEIGHT_ABOVE_GROUND, LayingOptions, LayingSources, add_signals, lay_tracks,
    select_line_tracks,
};
use railer_import::{Area, ImportedFeatures, Track as SourceTrack};
use railer_scenery::structures::fitting::tunnel::{mouth_joint, tunnel_after_mouth};
use railer_scenery::structures::fitting::{Fitted, model_name};
use railer_sim::format::imported_scenery::rounded;
use railer_sim::format::route::SourceCredit;
use railer_sim::format::scenery::{
    CatenaryRange, Earthworks, GeneratedBuilding, ImportedElement, MastKind, ObjectHeight,
    PlacedObject, SceneryFile, SceneryId, SourceReference, VegetationArea,
};
use railer_sim::format::structure::Structure;
use railer_sim::format::terrain_layers::{TerrainEffect, TerrainGroupId, TerrainShape};
use railer_sim::format::track::{
    CantPoint, Node, NodeId, NodeKind, Platform, PlatformId, Segment, SegmentEnd, SegmentId, Side,
    Sign, SignId, SignKind, Signal, SignalId, SignalKind, SignalMount, SpeedLimit, StructureKind,
    StructureSection, TrackFile, TravelDirection,
};
use railer_sim::format::yard::{Siding, SidingId, StandingTrainEntry};
use railer_sim::track::Track;
use serde::{Deserialize, Serialize};

use super::document::RouteContent;
use super::elements::ElementId;
use super::layers::Layers;
use super::survey::{Survey, plan};
use super::terrain_layers;
use super::yards::{self, SidingUse, YardPlan, next_name, next_siding_id, site_near};

/// Shorter pieces of a speed limit or of a bridge are left out when another one replaces it.
const SHORTEST_SECTION: f64 = 0.01;
/// Around the points of a drawn track, in metres.
const DRAWING_MARGIN: f64 = 50.0;
/// Between an object and the footprint it is moved to, in metres.
const LARGEST_FOOTPRINT_DISTANCE: f64 = 20.0;
/// Buildings without a height in the source.
const USUAL_BUILDING_HEIGHT: f64 = 6.0;
/// From the tracks to the areas of vegetation that are imported, in metres: trees are drawn up to
/// there.
const LARGEST_VEGETATION_DISTANCE: f64 = 5000.0;
/// Farther than this from the track, woods and hedges keep their outline with fewer plants.
const DENSE_VEGETATION_DISTANCE: f64 = 1000.0;
const DISTANT_PLANT_SHARE: f64 = 0.35;
/// Between two places from which this distance is measured, in metres.
const TRACK_STEP: f64 = 100.0;
/// Start the station of the platforms that carry the catenary and the sidings. See `edit_track`.
const CATENARY_CARRIER: &str = "\u{1}catenary ";
const SIDING_CARRIER: &str = "\u{1}siding ";

/// Distances are in metres from the start of the segment. A field left out of a `change_...`
/// command keeps its value.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum EditCommand {
    RenameRoute {
        name: String,
    },

    /// Replaces the track by a proposal. Segments that stay at their place keep their identifier.
    LayFromSources {
        /// Code of the only line to lay, such as `810000`. Every track of the source otherwise.
        #[serde(default)]
        line: Option<String>,
    },
    /// A track fitted along these points, connected to nothing.
    DrawTrack {
        points: Vec<[f64; 2]>,
    },
    AddParallelTrack {
        segment: SegmentId,
        /// Between the middles of the tracks, positive to the right.
        spacing: f64,
    },
    /// The segment is cut there. The new track stops after `length`.
    InsertSwitch {
        segment: SegmentId,
        distance: f64,
        /// Whether trains choose while going towards the end of the segment.
        is_forward: bool,
        side: Side,
        /// One of the usual ones: 150, 245, 460, 1000 or 2200.
        turnout_radius: f64,
        length: f64,
    },
    SwapSwitchBranches {
        node: NodeId,
    },
    CutSegment {
        segment: SegmentId,
        distance: f64,
    },
    JoinSegments {
        first: SegmentId,
        second: SegmentId,
    },
    /// Moves the track sideways, so that it passes there.
    MoveTrackPoint {
        segment: SegmentId,
        distance: f64,
        position: [f64; 2],
    },
    /// Positive to the right.
    SetArcRadius {
        segment: SegmentId,
        element: usize,
        radius: f64,
    },
    SetTransitionLength {
        segment: SegmentId,
        element: usize,
        length: f64,
    },
    /// Positive uphill, towards the end of the segment.
    SetGradient {
        segment: SegmentId,
        start_distance: f64,
        end_distance: f64,
        per_mille: f64,
    },
    /// Of the whole segment.
    SetCant {
        segment: SegmentId,
        points: Vec<CantPoint>,
    },
    /// `null` removes the limits there.
    SetSpeedLimit {
        segment: SegmentId,
        start_distance: f64,
        end_distance: f64,
        kilometres_per_hour: Option<f64>,
    },
    /// `null` puts the track back on the ground.
    SetStructure {
        segment: SegmentId,
        start_distance: f64,
        end_distance: f64,
        kind: Option<StructureKind>,
    },
    AddPlatform {
        segment: SegmentId,
        start_distance: f64,
        end_distance: f64,
        side: Side,
        station: String,
        track: String,
        height: f64,
    },
    ChangePlatform {
        platform: PlatformId,
        #[serde(default)]
        start_distance: Option<f64>,
        #[serde(default)]
        end_distance: Option<f64>,
        #[serde(default)]
        side: Option<Side>,
        #[serde(default)]
        station: Option<String>,
        #[serde(default)]
        track: Option<String>,
        #[serde(default)]
        height: Option<f64>,
        #[serde(default)]
        is_furnished: Option<bool>,
    },
    AddSignal {
        /// As written on its plate. May be empty.
        #[serde(default)]
        name: String,
        kind: SignalKind,
        segment: SegmentId,
        distance: f64,
        direction: TravelDirection,
        mount: SignalMount,
        /// Kilometres per hour.
        #[serde(default)]
        shows_reduced_speed: Option<u32>,
    },
    ChangeSignal {
        signal: SignalId,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        kind: Option<SignalKind>,
        #[serde(default)]
        distance: Option<f64>,
        #[serde(default)]
        direction: Option<TravelDirection>,
        #[serde(default)]
        mount: Option<SignalMount>,
        /// 0 removes its lamps for reduced speeds.
        #[serde(default)]
        shows_reduced_speed: Option<u32>,
    },
    AddSign {
        kind: SignKind,
        segment: SegmentId,
        distance: f64,
        direction: TravelDirection,
        mount: SignalMount,
    },
    ChangeSign {
        sign: SignId,
        #[serde(default)]
        kind: Option<SignKind>,
        #[serde(default)]
        distance: Option<f64>,
        #[serde(default)]
        direction: Option<TravelDirection>,
        #[serde(default)]
        mount: Option<SignalMount>,
    },

    SetEarthworks {
        earthworks: Earthworks,
    },
    AddObject {
        model: String,
        position: [f64; 2],
        height: ObjectHeight,
        heading_degrees: f64,
    },
    ChangeObject {
        object: SceneryId,
        #[serde(default)]
        model: Option<String>,
        #[serde(default)]
        position: Option<[f64; 2]>,
        #[serde(default)]
        height: Option<ObjectHeight>,
        #[serde(default)]
        heading_degrees: Option<f64>,
        /// Even where a terrain layer clears the objects.
        #[serde(default)]
        is_always_shown: Option<bool>,
    },
    /// Bridges, level crossings and all that is computed from a few sizes.
    AddStructures {
        structures: Vec<NewStructure>,
    },
    ChangeStructure {
        object: SceneryId,
        structure: Box<Structure>,
        /// The place too, when it is fitted again.
        #[serde(default)]
        position: Option<[f64; 2]>,
        #[serde(default)]
        altitude: Option<f64>,
        #[serde(default)]
        heading_degrees: Option<f64>,
    },
    /// To the middle of the nearest imported building.
    MoveObjectToFootprint {
        object: SceneryId,
    },
    /// Adds new buildings, updates the ones the author did not touch, and leaves out the ones the
    /// author deleted.
    ImportBuildings {},
    /// The same for areas of vegetation, around the track.
    ImportVegetation {},
    /// Adds the signals and signs of the sources that are not on the tracks yet.
    ImportSignals {},
    AddBuilding {
        footprint: Vec<[f64; 2]>,
        height: f64,
    },
    ChangeBuilding {
        building: SceneryId,
        #[serde(default)]
        footprint: Option<Vec<[f64; 2]>>,
        #[serde(default)]
        height: Option<f64>,
    },
    AddVegetation {
        outline: Vec<[f64; 2]>,
        plants: Vec<String>,
        plants_per_hectare: f64,
    },
    ChangeVegetation {
        area: SceneryId,
        #[serde(default)]
        outline: Option<Vec<[f64; 2]>>,
        #[serde(default)]
        plants: Option<Vec<String>>,
        #[serde(default)]
        plants_per_hectare: Option<f64>,
    },
    AddCatenary {
        segment: SegmentId,
        start_distance: f64,
        end_distance: f64,
        masts: MastKind,
    },
    ChangeCatenary {
        catenary: SceneryId,
        #[serde(default)]
        start_distance: Option<f64>,
        #[serde(default)]
        end_distance: Option<f64>,
        #[serde(default)]
        masts: Option<MastKind>,
    },

    /// A track of a depot or of a yard, where vehicles may stand.
    AddSiding {
        segment: SegmentId,
        start_distance: f64,
        end_distance: f64,
        #[serde(default)]
        usage: SidingUse,
        /// Name of the yard, where the track gets the next number. That of the nearest yard or station
        /// when missing.
        #[serde(default)]
        site: Option<String>,
    },
    ChangeSiding {
        siding: SidingId,
        #[serde(default)]
        start_distance: Option<f64>,
        #[serde(default)]
        end_distance: Option<f64>,
        #[serde(default)]
        usage: Option<SidingUse>,
        #[serde(default)]
        name: Option<String>,
    },
    /// Lays several parallel tracks that leave a straight one, with their switches, and their signals when
    /// the route has any, and makes sidings of them.
    BuildYard {
        segment: SegmentId,
        /// Of the first switch.
        distance: f64,
        /// Whether the yard goes towards the end of the segment.
        is_forward: bool,
        /// Seen from the first switch, towards the yard.
        side: Side,
        track_count: usize,
        /// Of the shortest track, where vehicles can stand.
        length: f64,
        #[serde(default)]
        is_open_at_both_ends: bool,
        #[serde(default)]
        usage: SidingUse,
        /// As for `AddSiding`.
        #[serde(default)]
        site: Option<String>,
    },
    /// Left there at the start of each session. `distance` is from the start of the siding, and the first
    /// free place when missing.
    AddStandingTrain {
        /// A file of `content/consists`.
        train: String,
        siding: SidingId,
        #[serde(default)]
        distance: Option<f64>,
        #[serde(default)]
        is_backward: bool,
    },
    /// Counted from 0 in the file.
    ChangeStandingTrain {
        index: usize,
        #[serde(default)]
        train: Option<String>,
        #[serde(default)]
        distance: Option<f64>,
        #[serde(default)]
        is_forward: Option<bool>,
    },
    DeleteStandingTrain {
        index: usize,
    },

    /// On top of the list, or of its group. Path points without a height are put on the ground.
    AddTerrainLayer {
        name: String,
        shape: TerrainShape,
        effects: Vec<TerrainEffect>,
        #[serde(default)]
        group: Option<TerrainGroupId>,
    },
    ChangeTerrainLayer {
        layer: SceneryId,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        is_visible: Option<bool>,
        #[serde(default)]
        shape: Option<TerrainShape>,
        #[serde(default)]
        effects: Option<Vec<TerrainEffect>>,
    },
    /// Just above `before`, or at the bottom without it. `group` is their group afterwards.
    MoveTerrainLayers {
        layers: Vec<SceneryId>,
        #[serde(default)]
        before: Option<SceneryId>,
        #[serde(default)]
        group: Option<TerrainGroupId>,
    },
    GroupTerrainLayers {
        layers: Vec<SceneryId>,
        name: String,
    },
    UngroupTerrainLayers {
        group: TerrainGroupId,
    },
    ChangeTerrainGroup {
        group: TerrainGroupId,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        is_visible: Option<bool>,
    },
    /// Above the top one of them, `offset` metres east and north of the originals.
    CopyTerrainLayers {
        layers: Vec<SceneryId>,
        offset: [f64; 2],
    },

    /// Segments (with what stands on them), switches (the diverging track is disconnected),
    /// platforms, sidings, signals, signs, structures, scenery and terrain groups with their layers.
    Delete {
        elements: Vec<ElementId>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NewStructure {
    /// East and north.
    pub position: [f64; 2],
    /// Of its axes: the rails, for all that meets the track.
    pub altitude: f64,
    pub heading_degrees: f64,
    pub structure: Structure,
}

impl From<&Fitted> for NewStructure {
    fn from(fitted: &Fitted) -> Self {
        Self {
            position: fitted.position,
            altitude: fitted.altitude,
            heading_degrees: fitted.heading_degrees,
            structure: fitted.structure.clone(),
        }
    }
}

/// What the author should know after a change.
#[derive(Clone, Debug, Default, Serialize)]
pub struct EditOutcome {
    pub created: Vec<ElementId>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    /// East and north.
    pub position: Option<[f64; 2]>,
    pub text: String,
}

impl EditCommand {
    /// For the undo button.
    pub fn needs_sources(&self) -> bool {
        matches!(
            self,
            Self::LayFromSources { .. } | Self::ImportBuildings {} | Self::ImportSignals {}
        )
    }

    pub fn name(&self) -> String {
        let name = match self {
            Self::RenameRoute { .. } => "Route renamed",
            Self::LayFromSources { .. } => "Track laid from the sources",
            Self::DrawTrack { .. } => "Track drawn",
            Self::AddParallelTrack { .. } => "Parallel track added",
            Self::InsertSwitch { .. } => "Switch added",
            Self::SwapSwitchBranches { .. } => "Switch branches swapped",
            Self::CutSegment { .. } => "Segment cut",
            Self::JoinSegments { .. } => "Segments joined",
            Self::MoveTrackPoint { .. } => "Track moved",
            Self::SetArcRadius { .. } => "Radius changed",
            Self::SetTransitionLength { .. } => "Transition length changed",
            Self::SetGradient { .. } => "Gradient changed",
            Self::SetCant { .. } => "Cant changed",
            Self::SetSpeedLimit { .. } => "Speed limit changed",
            Self::SetStructure { kind, .. } => match kind {
                Some(StructureKind::Bridge) => "Bridge added",
                Some(StructureKind::Tunnel) => "Tunnel added",
                Some(StructureKind::Covered) => "Covered section added",
                None => "Track put on the ground",
            },
            Self::AddPlatform { .. } => "Platform added",
            Self::ChangePlatform { .. } => "Platform changed",
            Self::AddSignal { .. } => "Signal placed",
            Self::ChangeSignal { .. } => "Signal changed",
            Self::AddSign { .. } => "Sign placed",
            Self::ChangeSign { .. } => "Sign changed",
            Self::SetEarthworks { .. } => "Terrain under the track changed",
            Self::AddObject { .. } => "Object placed",
            Self::ChangeObject { .. } => "Object changed",
            Self::AddStructures { structures } if structures.len() > 1 => {
                return format!("{} structures placed", structures.len());
            }
            Self::AddStructures { .. } => "Structure placed",
            Self::ChangeStructure { .. } => "Structure changed",
            Self::MoveObjectToFootprint { .. } => "Object moved to its footprint",
            Self::ImportBuildings {} => "Buildings imported",
            Self::ImportVegetation {} => "Vegetation imported",
            Self::ImportSignals {} => "Signals imported",
            Self::AddBuilding { .. } => "Building added",
            Self::ChangeBuilding { .. } => "Building changed",
            Self::AddVegetation { .. } => "Vegetation added",
            Self::ChangeVegetation { .. } => "Vegetation changed",
            Self::AddCatenary { .. } => "Catenary added",
            Self::ChangeCatenary { .. } => "Catenary changed",
            Self::AddSiding { .. } => "Yard track added",
            Self::ChangeSiding { .. } => "Yard track changed",
            Self::BuildYard { .. } => "Yard built",
            Self::AddStandingTrain { .. } => "Train added",
            Self::ChangeStandingTrain { .. } => "Train changed",
            Self::DeleteStandingTrain { .. } => "Train removed",
            Self::AddTerrainLayer { .. } => "Terrain layer added",
            Self::ChangeTerrainLayer { .. } => "Terrain layer changed",
            Self::MoveTerrainLayers { .. } => "Terrain layers moved",
            Self::GroupTerrainLayers { .. } => "Terrain layers grouped",
            Self::UngroupTerrainLayers { .. } => "Terrain group removed",
            Self::ChangeTerrainGroup { .. } => "Terrain group changed",
            Self::CopyTerrainLayers { .. } => "Terrain layers copied",
            Self::Delete { elements } => return format!("{} deleted", elements.len()),
        };
        name.to_owned()
    }

    /// May leave `content` half changed when it fails: `Document::change` then drops it.
    pub fn apply(
        &self,
        content: &mut RouteContent,
        layers: &Layers,
        outcome: &mut EditOutcome,
    ) -> anyhow::Result<()> {
        match self {
            Self::RenameRoute { name } => {
                Arc::make_mut(&mut content.route).name = name.trim().to_owned();
            }
            Self::LayFromSources { line } => {
                lay_from_sources(content, layers, line.as_deref(), outcome)?;
            }
            Self::DrawTrack { points } => draw_track(content, layers, points, outcome)?,
            Self::ImportSignals {} => import_signals(content, layers, outcome)?,
            Self::AddParallelTrack { segment, spacing } => edit_track(content, |track| {
                let (track, added) = add_parallel_track(track, *segment, *spacing)?;
                outcome.created.push(ElementId::Segment(added));
                Ok(track)
            })?,
            Self::InsertSwitch {
                segment,
                distance,
                is_forward,
                side,
                turnout_radius,
                length,
            } => edit_track(content, |track| {
                let turnout = TURNOUTS
                    .into_iter()
                    .find(|turnout| turnout.radius == *turnout_radius)
                    .with_context(|| {
                        let radii = TURNOUTS.map(|turnout| turnout.radius.to_string());
                        format!(
                            "turnout_radius: expected one of {}, got {turnout_radius}",
                            radii.join(", ")
                        )
                    })?;
                let (track, added) = insert_switch(
                    track,
                    *segment,
                    *distance,
                    *is_forward,
                    *side,
                    turnout,
                    *length,
                )?;
                outcome.created.push(ElementId::Segment(added));
                Ok(track)
            })?,
            Self::SwapSwitchBranches { node } => {
                let track = Arc::make_mut(&mut content.track);
                let kind = track
                    .nodes
                    .iter_mut()
                    .find(|known| known.id == *node)
                    .map(|known| &mut known.kind);
                let Some(NodeKind::Switch {
                    through, diverging, ..
                }) = kind
                else {
                    bail!("node {}: expected a switch", node.0);
                };
                std::mem::swap(through, diverging);
            }
            Self::CutSegment { segment, distance } => edit_track(content, |track| {
                let (track, added) = cut_segment(track, *segment, *distance)?;
                outcome.created.push(ElementId::Segment(added));
                Ok(track)
            })?,
            Self::JoinSegments { first, second } => {
                edit_track(content, |track| join_segments(track, *first, *second))?;
            }
            Self::MoveTrackPoint {
                segment,
                distance,
                position,
            } => edit_track(content, |track| {
                move_control_point(track, *segment, *distance, DVec2::from_array(*position))
            })?,
            Self::SetArcRadius {
                segment,
                element,
                radius,
            } => edit_track(content, |track| {
                set_arc_radius(track, *segment, *element, *radius)
            })?,
            Self::SetTransitionLength {
                segment,
                element,
                length,
            } => edit_track(content, |track| {
                set_transition_length(track, *segment, *element, *length)
            })?,
            Self::SetGradient {
                segment,
                start_distance,
                end_distance,
                per_mille,
            } => edit_track(content, |track| {
                set_gradient(track, *segment, *start_distance, *end_distance, *per_mille)
            })?,
            Self::SetCant { segment, points } => {
                let track = Arc::make_mut(&mut content.track);
                find_segment(track, *segment)?.cant.clone_from(points);
                Track::new(track)
                    .context("the cant must stay the same at both ends of the segment")?;
            }
            Self::SetSpeedLimit {
                segment,
                start_distance,
                end_distance,
                kilometres_per_hour,
            } => {
                ensure_order(*start_distance, *end_distance)?;
                let track = Arc::make_mut(&mut content.track);
                find_segment(track, *segment)?;
                let new = kilometres_per_hour.map(|kilometres_per_hour| SpeedLimit {
                    segment: *segment,
                    start_distance: *start_distance,
                    end_distance: *end_distance,
                    kilometres_per_hour,
                });
                replace_sections(
                    &mut track.speed_limits,
                    (*segment, *start_distance, *end_distance),
                    |limit| (limit.segment, limit.start_distance, limit.end_distance),
                    |limit, start_distance, end_distance| SpeedLimit {
                        start_distance,
                        end_distance,
                        ..*limit
                    },
                    new,
                );
            }
            Self::SetStructure {
                segment,
                start_distance,
                end_distance,
                kind,
            } => {
                ensure_order(*start_distance, *end_distance)?;
                let track = Arc::make_mut(&mut content.track);
                find_segment(track, *segment)?;
                let new = kind.map(|kind| StructureSection {
                    segment: *segment,
                    start_distance: *start_distance,
                    end_distance: *end_distance,
                    kind,
                });
                replace_sections(
                    &mut track.structures,
                    (*segment, *start_distance, *end_distance),
                    |section| {
                        (
                            section.segment,
                            section.start_distance,
                            section.end_distance,
                        )
                    },
                    |section, start_distance, end_distance| StructureSection {
                        start_distance,
                        end_distance,
                        ..*section
                    },
                    new,
                );
            }
            Self::AddPlatform {
                segment,
                start_distance,
                end_distance,
                side,
                station,
                track: track_name,
                height,
            } => {
                let track = Arc::make_mut(&mut content.track);
                let id = next_platform_id(track);
                track.platforms.push(Platform {
                    id,
                    station: station.trim().to_owned(),
                    track: track_name.trim().to_owned(),
                    segment: *segment,
                    start_distance: *start_distance,
                    end_distance: *end_distance,
                    side: *side,
                    height: *height,
                    is_furnished: true,
                });
                outcome.created.push(ElementId::Platform(id));
            }
            Self::ChangePlatform {
                platform: id,
                start_distance,
                end_distance,
                side,
                station,
                track: track_name,
                height,
                is_furnished,
            } => {
                let platform = Arc::make_mut(&mut content.track)
                    .platforms
                    .iter_mut()
                    .find(|platform| platform.id == *id)
                    .with_context(|| format!("platform {} does not exist", id.0))?;
                replace(&mut platform.start_distance, start_distance);
                replace(&mut platform.end_distance, end_distance);
                replace(&mut platform.side, side);
                replace(&mut platform.station, station);
                replace(&mut platform.track, track_name);
                replace(&mut platform.height, height);
                replace(&mut platform.is_furnished, is_furnished);
            }
            Self::AddSignal {
                name,
                kind,
                segment,
                distance,
                direction,
                mount,
                shows_reduced_speed,
            } => {
                let track = Arc::make_mut(&mut content.track);
                let last_id = track.signals.iter().map(|signal| signal.id.0).max();
                let id = SignalId(last_id.unwrap_or(0) + 1);
                track.signals.push(Signal {
                    id,
                    name: name.trim().to_owned(),
                    kind: *kind,
                    segment: *segment,
                    distance: *distance,
                    direction: *direction,
                    mount: *mount,
                    shows_reduced_speed: *shows_reduced_speed,
                });
                outcome.created.push(ElementId::Signal(id));
            }
            Self::ChangeSignal {
                signal: id,
                name,
                kind,
                distance,
                direction,
                mount,
                shows_reduced_speed,
            } => {
                let signal = Arc::make_mut(&mut content.track)
                    .signals
                    .iter_mut()
                    .find(|signal| signal.id == *id)
                    .with_context(|| format!("signal {} does not exist", id.0))?;
                if let Some(name) = name {
                    name.trim().clone_into(&mut signal.name);
                }
                replace(&mut signal.kind, kind);
                replace(&mut signal.distance, distance);
                replace(&mut signal.direction, direction);
                replace(&mut signal.mount, mount);
                if let Some(speed) = *shows_reduced_speed {
                    signal.shows_reduced_speed = Some(speed).filter(|speed| *speed > 0);
                }
            }
            Self::AddSign {
                kind,
                segment,
                distance,
                direction,
                mount,
            } => {
                let track = Arc::make_mut(&mut content.track);
                let last_id = track.signs.iter().map(|sign| sign.id.0).max();
                let id = SignId(last_id.unwrap_or(0) + 1);
                track.signs.push(Sign {
                    id,
                    kind: kind.clone(),
                    segment: *segment,
                    distance: *distance,
                    direction: *direction,
                    mount: *mount,
                });
                outcome.created.push(ElementId::Sign(id));
            }
            Self::ChangeSign {
                sign: id,
                kind,
                distance,
                direction,
                mount,
            } => {
                let sign = Arc::make_mut(&mut content.track)
                    .signs
                    .iter_mut()
                    .find(|sign| sign.id == *id)
                    .with_context(|| format!("sign {} does not exist", id.0))?;
                replace(&mut sign.kind, kind);
                replace(&mut sign.distance, distance);
                replace(&mut sign.direction, direction);
                replace(&mut sign.mount, mount);
            }
            Self::AddTerrainLayer {
                name,
                shape,
                effects,
                group,
            } => {
                let id = terrain_layers::add(
                    Arc::make_mut(&mut content.scenery),
                    layers,
                    name,
                    shape.clone(),
                    effects.clone(),
                    *group,
                )?;
                outcome.created.push(ElementId::Scenery(id));
            }
            Self::ChangeTerrainLayer {
                layer,
                name,
                is_visible,
                shape,
                effects,
            } => terrain_layers::change(
                Arc::make_mut(&mut content.scenery),
                layers,
                *layer,
                name.as_deref(),
                *is_visible,
                shape.as_ref(),
                effects.as_deref(),
            )?,
            Self::MoveTerrainLayers {
                layers: moved,
                before,
                group,
            } => terrain_layers::move_layers(
                Arc::make_mut(&mut content.scenery),
                moved,
                *before,
                *group,
            )?,
            Self::GroupTerrainLayers {
                layers: grouped,
                name,
            } => {
                let scenery = Arc::make_mut(&mut content.scenery);
                let id = terrain_layers::group(scenery, grouped, name)?;
                outcome.created.push(ElementId::TerrainGroup(id));
            }
            Self::UngroupTerrainLayers { group } => {
                terrain_layers::ungroup(Arc::make_mut(&mut content.scenery), *group)?;
            }
            Self::ChangeTerrainGroup {
                group,
                name,
                is_visible,
            } => terrain_layers::change_group(
                Arc::make_mut(&mut content.scenery),
                *group,
                name.as_deref(),
                *is_visible,
            )?,
            Self::CopyTerrainLayers {
                layers: copied,
                offset,
            } => {
                let scenery = Arc::make_mut(&mut content.scenery);
                match terrain_layers::copy(scenery, copied, *offset)? {
                    (Some(group), _) => outcome.created.push(ElementId::TerrainGroup(group)),
                    (None, ids) => {
                        outcome
                            .created
                            .extend(ids.into_iter().map(ElementId::Scenery));
                    }
                }
            }
            Self::Delete { elements } => delete(content, elements)?,
            Self::AddSiding { .. }
            | Self::ChangeSiding { .. }
            | Self::BuildYard { .. }
            | Self::AddStandingTrain { .. }
            | Self::ChangeStandingTrain { .. }
            | Self::DeleteStandingTrain { .. } => self.apply_to_yard(content, outcome)?,
            _ => self.apply_to_scenery(content, layers, outcome)?,
        }
        terrain_layers::drop_empty_groups(&mut content.scenery);
        Ok(())
    }

    fn apply_to_yard(
        &self,
        content: &mut RouteContent,
        outcome: &mut EditOutcome,
    ) -> anyhow::Result<()> {
        // An empty name would hide the track from the lists.
        let given = |site: &Option<String>| {
            let site = site.as_deref().map(str::trim);
            site.filter(|site| !site.is_empty()).map(str::to_owned)
        };
        match self {
            Self::AddSiding {
                segment,
                start_distance,
                end_distance,
                usage,
                site,
            } => {
                let middle = f64::midpoint(*start_distance, *end_distance);
                let site = match given(site) {
                    Some(site) => site,
                    None => site_near(content, *segment, middle)?,
                };
                let yard = Arc::make_mut(&mut content.yard);
                let id = next_siding_id(yard);
                let mut siding = Siding {
                    id,
                    name: next_name(yard, &site),
                    segment: *segment,
                    start_distance: *start_distance,
                    end_distance: *end_distance,
                    is_depot: false,
                    is_kept_clear: false,
                };
                usage.apply(&mut siding);
                yard.sidings.push(siding);
                outcome.created.push(ElementId::Siding(id));
            }
            Self::ChangeSiding {
                siding: id,
                start_distance,
                end_distance,
                usage,
                name,
            } => {
                let yard = Arc::make_mut(&mut content.yard);
                let siding = yard.sidings.iter_mut().find(|siding| siding.id == *id);
                let siding = siding.with_context(|| format!("siding {} does not exist", id.0))?;
                let old_start = siding.start_distance;
                replace(&mut siding.start_distance, start_distance);
                replace(&mut siding.end_distance, end_distance);
                if let Some(usage) = usage {
                    usage.apply(siding);
                }
                if let Some(name) = name {
                    name.trim().clone_into(&mut siding.name);
                }
                // The trains stay where they are.
                let (moved, length) = (old_start - siding.start_distance, siding.length());
                let trains = yard.standing_trains.iter_mut();
                for entry in trains.filter(|entry| entry.siding == *id) {
                    entry.distance = yards::distance_within(entry.distance + moved, length);
                }
            }
            Self::BuildYard {
                segment,
                distance,
                is_forward,
                side,
                track_count,
                length,
                is_open_at_both_ends,
                usage,
                site,
            } => {
                let site = match given(site) {
                    Some(site) => site,
                    None => site_near(content, *segment, *distance)?,
                };
                let plan = YardPlan {
                    segment: *segment,
                    distance: *distance,
                    is_forward: *is_forward,
                    side: *side,
                    track_count: *track_count,
                    length: *length,
                    is_open_at_both_ends: *is_open_at_both_ends,
                };
                let mut tracks = Vec::new();
                let before = Arc::clone(&content.track);
                edit_track(content, |known_track| {
                    let track;
                    (track, tracks) = yards::build_yard(known_track, &plan)?;
                    Ok(track)
                })?;
                let yard = Arc::make_mut(&mut content.yard);
                let sidings =
                    yards::register_yard(yard, &site, *usage, *is_open_at_both_ends, &tracks);
                let first = yard.sidings.len() - sidings.len();
                let track = Arc::make_mut(&mut content.track);
                yards::add_signals(track, &yard.sidings[first..], &before);
                let objects = content.scenery.objects.iter();
                let crossings: Vec<DVec2> = objects
                    .filter(|object| object.model.ends_with("level_crossing"))
                    .map(|object| DVec2::from(object.position))
                    .collect();
                let exit = yards::exit_of_yard(&before, track, yard, &plan, &crossings);
                if let Some(exit) = exit {
                    yards::register_exit(yard, &site, &exit);
                }
                outcome
                    .created
                    .extend(sidings.into_iter().map(ElementId::Siding));
            }
            Self::AddStandingTrain {
                train,
                siding: id,
                distance,
                is_backward,
            } => {
                let yard = Arc::make_mut(&mut content.yard);
                let siding = yard.sidings.iter().find(|siding| siding.id == *id);
                let siding = siding.with_context(|| format!("siding {} does not exist", id.0))?;
                let length = known_train_length(train)?;
                let distance = match distance {
                    Some(distance) => *distance,
                    None => yards::free_place(yard, siding, length).with_context(|| {
                        format!("{} has no room for {length:.0} m", siding.name)
                    })?,
                };
                yard.standing_trains.push(StandingTrainEntry {
                    train: train.clone(),
                    siding: *id,
                    distance: yards::distance_within(distance, siding.length()),
                    is_forward: !is_backward,
                });
            }
            Self::ChangeStandingTrain {
                index,
                train,
                distance,
                is_forward,
            } => {
                if let Some(train) = train {
                    known_train_length(train)?;
                }
                let yard = Arc::make_mut(&mut content.yard);
                let entry = yard
                    .standing_trains
                    .get_mut(*index)
                    .with_context(|| format!("standing train {index} does not exist"))?;
                replace(&mut entry.train, train);
                let mut sidings = yard.sidings.iter();
                if let Some(distance) = distance
                    && let Some(siding) = sidings.find(|siding| siding.id == entry.siding)
                {
                    entry.distance = yards::distance_within(*distance, siding.length());
                }
                replace(&mut entry.is_forward, is_forward);
            }
            Self::DeleteStandingTrain { index } => {
                let trains = &mut Arc::make_mut(&mut content.yard).standing_trains;
                ensure!(
                    *index < trains.len(),
                    "standing train {index} does not exist"
                );
                trains.remove(*index);
            }
            _ => unreachable!("`apply` handles the other changes"),
        }
        Ok(())
    }

    fn apply_to_scenery(
        &self,
        content: &mut RouteContent,
        layers: &Layers,
        outcome: &mut EditOutcome,
    ) -> anyhow::Result<()> {
        let scenery = Arc::make_mut(&mut content.scenery);
        let id = next_scenery_id(scenery);
        let mut is_created = true;
        match self {
            Self::AddObject {
                model,
                position,
                height,
                heading_degrees,
            } => scenery.objects.push(Arc::new(PlacedObject {
                id,
                model: model.clone(),
                position: *position,
                height: *height,
                heading_degrees: *heading_degrees,
                is_always_shown: false,
                structure: None,
            })),
            Self::AddStructures { structures } => {
                ensure!(!structures.is_empty(), "structures: expected at least one");
                for (index, new) in (0..).zip(structures) {
                    let id = SceneryId(id.0 + index);
                    outcome.created.push(ElementId::Scenery(id));
                    scenery.objects.push(Arc::new(PlacedObject {
                        id,
                        model: model_name(id, &new.structure),
                        position: new.position,
                        height: ObjectHeight::Absolute {
                            metres: new.altitude,
                        },
                        heading_degrees: new.heading_degrees,
                        is_always_shown: false,
                        structure: Some(Arc::new(new.structure.clone())),
                    }));
                }
                return Ok(());
            }
            Self::AddBuilding { footprint, height } => {
                scenery.buildings.push(Arc::new(GeneratedBuilding {
                    id,
                    footprint: footprint.clone(),
                    holes: Vec::new(),
                    height: *height,
                    source: None,
                    is_edited: false,
                    usage: None,
                }));
            }
            Self::AddVegetation {
                outline,
                plants,
                plants_per_hectare,
            } => scenery.vegetation.push(Arc::new(VegetationArea {
                id,
                outline: outline.clone(),
                holes: Vec::new(),
                plants: plants.clone(),
                plants_per_hectare: *plants_per_hectare,
                source: None,
                is_edited: false,
                priority: 0,
            })),
            Self::AddCatenary {
                segment,
                start_distance,
                end_distance,
                masts,
            } => scenery.catenary.push(CatenaryRange {
                id,
                segment: *segment,
                start_distance: *start_distance,
                end_distance: *end_distance,
                masts: *masts,
            }),
            _ => is_created = false,
        }
        if is_created {
            outcome.created.push(ElementId::Scenery(id));
            return Ok(());
        }

        match self {
            Self::SetEarthworks { earthworks } => scenery.earthworks = *earthworks,
            Self::ChangeObject {
                object,
                model,
                position,
                height,
                heading_degrees,
                is_always_shown,
            } => {
                let object = find_object(scenery, *object)?;
                replace(&mut object.model, model);
                replace(&mut object.position, position);
                replace(&mut object.height, height);
                replace(&mut object.heading_degrees, heading_degrees);
                replace(&mut object.is_always_shown, is_always_shown);
            }
            Self::ChangeStructure {
                object,
                structure,
                position,
                altitude,
                heading_degrees,
            } => {
                let object = find_object(scenery, *object)?;
                let mouth = mouth_joint(object);
                ensure!(
                    object.structure.is_some(),
                    "object {}: expected a structure",
                    object.id.0
                );
                object.model = model_name(object.id, structure);
                object.structure = Some(Arc::new(structure.as_ref().clone()));
                replace(&mut object.position, position);
                replace(&mut object.heading_degrees, heading_degrees);
                if let Some(metres) = *altitude {
                    object.height = ObjectHeight::Absolute { metres };
                }
                // The tunnel behind a mouth stays joined to it.
                if let Some((before, after)) = mouth.zip(mouth_joint(object)) {
                    for object in &mut scenery.objects {
                        if let Some(tunnel) = tunnel_after_mouth(object, &before, &after) {
                            let object = Arc::make_mut(object);
                            object.structure = Some(Arc::new(Structure::Tunnel(tunnel)));
                        }
                    }
                }
            }
            Self::MoveObjectToFootprint { object } => {
                let object = find_object(scenery, *object)?;
                let position = DVec2::from_array(object.position);
                let (distance, centre) = layers
                    .features()
                    .flat_map(|(_, features)| &features.buildings)
                    .map(|building| centre_of(&building.footprint))
                    .map(|centre| (centre.distance(position), centre))
                    .min_by(|first, second| first.0.total_cmp(&second.0))
                    .context("no building was imported")?;
                ensure!(
                    distance <= LARGEST_FOOTPRINT_DISTANCE,
                    "no imported building within {LARGEST_FOOTPRINT_DISTANCE} m"
                );
                object.position = centre.to_array();
            }
            Self::ImportBuildings {} => {
                import_buildings(scenery, layers, outcome)?;
                add_credits(content, layers);
            }
            Self::ImportVegetation {} => {
                import_vegetation(scenery, &content.track, layers, outcome)?;
                add_credits(content, layers);
            }
            Self::ChangeBuilding {
                building,
                footprint,
                height,
            } => {
                let building = scenery
                    .buildings
                    .iter_mut()
                    .find(|known| known.id == *building)
                    .with_context(|| format!("building {} does not exist", building.0))?;
                let building = Arc::make_mut(building);
                replace(&mut building.footprint, footprint);
                replace(&mut building.height, height);
                building.is_edited = true;
            }
            Self::ChangeVegetation {
                area,
                outline,
                plants,
                plants_per_hectare,
            } => {
                let area = scenery
                    .vegetation
                    .iter_mut()
                    .find(|known| known.id == *area)
                    .with_context(|| format!("vegetation {} does not exist", area.0))?;
                let area = Arc::make_mut(area);
                replace(&mut area.outline, outline);
                replace(&mut area.plants, plants);
                replace(&mut area.plants_per_hectare, plants_per_hectare);
                area.is_edited = true;
            }
            Self::ChangeCatenary {
                catenary,
                start_distance,
                end_distance,
                masts,
            } => {
                let range = scenery
                    .catenary
                    .iter_mut()
                    .find(|known| known.id == *catenary)
                    .with_context(|| format!("catenary {} does not exist", catenary.0))?;
                replace(&mut range.start_distance, start_distance);
                replace(&mut range.end_distance, end_distance);
                replace(&mut range.masts, masts);
            }
            _ => unreachable!("`apply` handles the changes of the track"),
        }
        Ok(())
    }
}

fn ensure_order(start_distance: f64, end_distance: f64) -> anyhow::Result<()> {
    ensure!(
        start_distance < end_distance,
        "end_distance: expected a number above start_distance"
    );
    Ok(())
}

fn replace<T: Clone>(value: &mut T, new: &Option<T>) {
    if let Some(new) = new {
        value.clone_from(new);
    }
}

fn find_segment(track: &mut TrackFile, id: SegmentId) -> anyhow::Result<&mut Segment> {
    track
        .segments
        .iter_mut()
        .find(|segment| segment.id == id)
        .with_context(|| format!("segment {} does not exist", id.0))
}

fn find_object(scenery: &mut SceneryFile, id: SceneryId) -> anyhow::Result<&mut PlacedObject> {
    scenery
        .objects
        .iter_mut()
        .find(|object| object.id == id)
        .map(Arc::make_mut)
        .with_context(|| format!("object {} does not exist", id.0))
}

pub(super) fn next_scenery_id(scenery: &SceneryFile) -> SceneryId {
    SceneryId(scenery.ids().map(|id| id.0).max().unwrap_or(0) + 1)
}

fn next_platform_id(track: &TrackFile) -> PlatformId {
    let last = track.platforms.iter().map(|platform| platform.id.0).max();
    PlatformId(last.unwrap_or(0) + 1)
}

/// Runs a change of `railer_import::laying` without leaving the catenary and the sidings behind. They are
/// attached to segments too, but kept in other files: they travel as platforms, which these functions
/// cut, turn around and move with the track.
fn edit_track(
    content: &mut RouteContent,
    edit: impl FnOnce(&TrackFile) -> anyhow::Result<TrackFile>,
) -> anyhow::Result<()> {
    if content.scenery.catenary.is_empty() && content.yard.sidings.is_empty() {
        content.track = Arc::new(edit(&content.track)?);
        return Ok(());
    }
    let mut track = content.track.as_ref().clone();
    let first_carrier = next_platform_id(&track).0;
    let catenary = content.scenery.catenary.iter().map(|range| {
        let station = format!("{CATENARY_CARRIER}{}", range.id.0);
        (
            station,
            range.segment,
            range.start_distance,
            range.end_distance,
        )
    });
    let sidings = content.yard.sidings.iter().map(|siding| {
        let station = format!("{SIDING_CARRIER}{}", siding.id.0);
        (
            station,
            siding.segment,
            siding.start_distance,
            siding.end_distance,
        )
    });
    let carriers = (first_carrier..).zip(catenary.chain(sidings)).map(
        |(id, (station, segment, start_distance, end_distance))| Platform {
            id: PlatformId(id),
            station,
            track: "1".to_owned(),
            segment,
            start_distance,
            end_distance,
            side: Side::Left,
            height: 0.0,
            is_furnished: false,
        },
    );
    track.platforms.extend(carriers);
    let mut track = edit(&track)?;

    let mut siding_pieces = Vec::new();
    track.platforms.retain(|platform| {
        let Some(id) = carried_id(platform, SIDING_CARRIER) else {
            return true;
        };
        siding_pieces.push((SidingId(id), platform.clone()));
        false
    });
    if !content.yard.sidings.is_empty() {
        yards::follow_track(Arc::make_mut(&mut content.yard), &siding_pieces);
    }
    if content.scenery.catenary.is_empty() {
        content.track = Arc::new(track);
        return Ok(());
    }

    let scenery = Arc::make_mut(&mut content.scenery);
    let masts: HashMap<SceneryId, MastKind> = scenery
        .catenary
        .iter()
        .map(|range| (range.id, range.masts))
        .collect();
    let mut next_id = next_scenery_id(scenery);
    let mut used_ids = HashSet::new();
    scenery.catenary.clear();
    track.platforms.retain(|platform| {
        let Some(id) = carried_id(platform, CATENARY_CARRIER).map(SceneryId) else {
            return true;
        };
        // A cut makes two of one.
        let new_id = if used_ids.insert(id) {
            id
        } else {
            let new_id = next_id;
            next_id.0 += 1;
            new_id
        };
        scenery.catenary.push(CatenaryRange {
            id: new_id,
            segment: platform.segment,
            start_distance: platform.start_distance,
            end_distance: platform.end_distance,
            masts: masts[&id],
        });
        false
    });
    merge_catenary(&mut scenery.catenary);
    content.track = Arc::new(track);
    Ok(())
}

/// A route that names a train without its files would not load.
fn known_train_length(train: &str) -> anyhow::Result<f64> {
    yards::train_length(train).with_context(|| format!("train: {train:?} cannot be read"))
}

fn carried_id(platform: &Platform, carrier: &str) -> Option<u32> {
    platform.station.strip_prefix(carrier)?.parse().ok()
}

/// Two stretches of the same catenary that meet become one, as when a cut is undone by joining.
fn merge_catenary(ranges: &mut Vec<CatenaryRange>) {
    let mut index = 0;
    while index < ranges.len() {
        let range = ranges[index];
        let next = ranges.iter().position(|other| {
            other.id != range.id
                && other.segment == range.segment
                && other.masts == range.masts
                && (other.start_distance - range.end_distance).abs() < SHORTEST_SECTION
        });
        let Some(next) = next else {
            index += 1;
            continue;
        };
        ranges[index].end_distance = ranges[next].end_distance;
        ranges.remove(next);
        if next < index {
            index -= 1;
        }
    }
}

/// `new` takes the place of what was between two distances. What sticks out is kept.
fn replace_sections<T>(
    sections: &mut Vec<T>,
    (segment, start, end): (SegmentId, f64, f64),
    place: impl Fn(&T) -> (SegmentId, f64, f64),
    part: impl Fn(&T, f64, f64) -> T,
    new: Option<T>,
) {
    let mut kept = Vec::with_capacity(sections.len() + 2);
    for section in sections.drain(..) {
        let (section_segment, section_start, section_end) = place(&section);
        if section_segment != segment || section_end <= start || section_start >= end {
            kept.push(section);
            continue;
        }
        for (part_start, part_end) in [(section_start, start), (end, section_end)] {
            if part_end - part_start > SHORTEST_SECTION {
                kept.push(part(&section, part_start, part_end));
            }
        }
    }
    kept.extend(new);
    *sections = kept;
}

fn delete(content: &mut RouteContent, elements: &[ElementId]) -> anyhow::Result<()> {
    ensure!(!elements.is_empty(), "elements: expected at least one");
    // Structures are counted in the file: they go before anything that removes one, from the last.
    let mut structures: Vec<usize> = elements
        .iter()
        .filter_map(|element| match element {
            ElementId::Structure(index) => Some(*index),
            _ => None,
        })
        .collect();
    structures.sort_unstable();
    structures.dedup();
    for index in structures.into_iter().rev() {
        let track = Arc::make_mut(&mut content.track);
        ensure!(
            index < track.structures.len(),
            "structure {index} does not exist"
        );
        track.structures.remove(index);
    }
    for element in elements {
        match element {
            ElementId::Segment(id) => delete_segment(content, *id)?,
            ElementId::Node(id) => {
                let track = Arc::make_mut(&mut content.track);
                let kind = track
                    .nodes
                    .iter()
                    .find(|node| node.id == *id)
                    .map(|node| node.kind);
                let Some(NodeKind::Switch { diverging, .. }) = kind else {
                    bail!("node {}: expected a switch", id.0);
                };
                detach(track, diverging);
                add_node(track, NodeKind::TrackEnd(diverging));
            }
            ElementId::Platform(id) => {
                let platforms = &mut Arc::make_mut(&mut content.track).platforms;
                let index = platforms
                    .iter()
                    .position(|platform| platform.id == *id)
                    .with_context(|| format!("platform {} does not exist", id.0))?;
                platforms.remove(index);
            }
            ElementId::Signal(id) => {
                let signals = &mut Arc::make_mut(&mut content.track).signals;
                let index = signals
                    .iter()
                    .position(|signal| signal.id == *id)
                    .with_context(|| format!("signal {} does not exist", id.0))?;
                signals.remove(index);
            }
            ElementId::Sign(id) => {
                let signs = &mut Arc::make_mut(&mut content.track).signs;
                let index = signs
                    .iter()
                    .position(|sign| sign.id == *id)
                    .with_context(|| format!("sign {} does not exist", id.0))?;
                signs.remove(index);
            }
            ElementId::Siding(id) => {
                let yard = Arc::make_mut(&mut content.yard);
                let index = yard.sidings.iter().position(|siding| siding.id == *id);
                let index = index.with_context(|| format!("siding {} does not exist", id.0))?;
                yard.sidings.remove(index);
                yard.standing_trains.retain(|entry| entry.siding != *id);
            }
            ElementId::Structure(_) | ElementId::TerrainGroup(_) => {}
            ElementId::Scenery(id) => delete_scenery(Arc::make_mut(&mut content.scenery), *id)?,
            ElementId::LayoutElement { .. }
            | ElementId::ProfileElement { .. }
            | ElementId::Handle { .. }
            | ElementId::SourceFeature { .. } => {
                bail!("{element:?} cannot be deleted: choose the whole segment")
            }
        }
    }
    // After their layers, which can be in the same list.
    for element in elements {
        if let ElementId::TerrainGroup(id) = element {
            terrain_layers::delete_group(Arc::make_mut(&mut content.scenery), *id)?;
        }
    }
    Ok(())
}

/// With everything that stands on it in the same file.
pub(super) fn remove_segment(track: &mut TrackFile, id: SegmentId) -> anyhow::Result<()> {
    let index = track
        .segments
        .iter()
        .position(|segment| segment.id == id)
        .with_context(|| format!("segment {} does not exist", id.0))?;
    track.segments.remove(index);
    detach(track, SegmentEnd::Start(id));
    detach(track, SegmentEnd::End(id));
    track.speed_limits.retain(|limit| limit.segment != id);
    track.platforms.retain(|platform| platform.segment != id);
    track.structures.retain(|structure| structure.segment != id);
    track.signals.retain(|signal| signal.segment != id);
    track.signs.retain(|sign| sign.segment != id);
    Ok(())
}

fn delete_segment(content: &mut RouteContent, id: SegmentId) -> anyhow::Result<()> {
    remove_segment(Arc::make_mut(&mut content.track), id)?;
    let is_gone = |siding: &Siding| siding.segment == id;
    if content.yard.sidings.iter().any(is_gone) {
        let yard = Arc::make_mut(&mut content.yard);
        let gone = yard.sidings.iter().filter(|siding| is_gone(siding));
        let gone: Vec<SidingId> = gone.map(|siding| siding.id).collect();
        yard.sidings.retain(|siding| !is_gone(siding));
        let trains = &mut yard.standing_trains;
        trains.retain(|entry| !gone.contains(&entry.siding));
    }
    if content
        .scenery
        .catenary
        .iter()
        .any(|range| range.segment == id)
    {
        Arc::make_mut(&mut content.scenery)
            .catenary
            .retain(|range| range.segment != id);
    }
    Ok(())
}

/// Takes the end off its node. What a train can still go through stays connected.
fn detach(track: &mut TrackFile, end: SegmentEnd) {
    let Some(index) = track
        .nodes
        .iter()
        .position(|node| node.kind.segment_ends().contains(&end))
    else {
        return;
    };
    let left: Vec<SegmentEnd> = track.nodes[index]
        .kind
        .segment_ends()
        .into_iter()
        .filter(|other| *other != end)
        .collect();
    let is_stem = matches!(track.nodes[index].kind, NodeKind::Switch { stem, .. } if stem == end);
    match left[..] {
        [] => {
            track.nodes.remove(index);
        }
        [first, second] if !is_stem => track.nodes[index].kind = NodeKind::Joint(first, second),
        [first, ref others @ ..] => {
            track.nodes[index].kind = NodeKind::TrackEnd(first);
            for &other in others {
                add_node(track, NodeKind::TrackEnd(other));
            }
        }
    }
}

fn add_node(track: &mut TrackFile, kind: NodeKind) {
    let last_id = track.nodes.iter().map(|node| node.id.0).max().unwrap_or(0);
    track.nodes.push(Node {
        id: NodeId(last_id + 1),
        kind,
    });
}

fn delete_scenery(scenery: &mut SceneryFile, id: SceneryId) -> anyhow::Result<()> {
    let count = scenery.ids().count();
    let building = scenery.buildings.iter().find(|known| known.id == id);
    let area = scenery.vegetation.iter().find(|known| known.id == id);
    let deleted_feature = building
        .and_then(|building| building.source.clone())
        .or_else(|| area.and_then(|area| area.source.clone()));
    scenery.deleted_features.extend(deleted_feature);
    scenery.objects.retain(|object| object.id != id);
    // Changing a list copies it, even when nothing is removed.
    if scenery.buildings.iter().any(|building| building.id == id) {
        scenery.buildings.retain(|building| building.id != id);
    }
    if scenery.vegetation.iter().any(|area| area.id == id) {
        scenery.vegetation.retain(|area| area.id != id);
    }
    scenery.catenary.retain(|range| range.id != id);
    scenery.terrain_layers.retain(|layer| layer.id != id);
    ensure!(
        scenery.ids().count() < count,
        "scenery element {} does not exist",
        id.0
    );
    Ok(())
}

fn import_buildings(
    scenery: &mut SceneryFile,
    layers: &Layers,
    outcome: &mut EditOutcome,
) -> anyhow::Result<()> {
    let mut imported = Vec::new();
    for (source, features) in layers.features() {
        for feature in &features.buildings {
            imported.push(GeneratedBuilding {
                id: SceneryId(0),
                footprint: rounded_outline(&feature.footprint),
                holes: rounded_outlines(&feature.holes),
                height: feature
                    .height
                    .map(rounded)
                    .filter(|height| *height > 0.0)
                    .unwrap_or(USUAL_BUILDING_HEIGHT),
                source: Some(SourceReference {
                    source: source.to_owned(),
                    feature: feature.identifier.clone(),
                }),
                is_edited: false,
                usage: feature.usage.clone(),
            });
        }
    }
    ensure!(!imported.is_empty(), "no building was imported");
    scenery.buildings = import_elements(
        scenery,
        layers,
        &scenery.buildings,
        imported,
        "buildings",
        outcome,
    )
    .into();
    scenery.imported_buildings = None;
    forget_missing(scenery, 0);
    Ok(())
}

fn import_vegetation(
    scenery: &mut SceneryFile,
    track: &Arc<TrackFile>,
    layers: &Layers,
    outcome: &mut EditOutcome,
) -> anyhow::Result<()> {
    let survey = Survey::new(track)?;
    let track_places: Vec<DVec2> = track
        .segments
        .iter()
        .flat_map(|segment| survey.samples(segment.id, 0.0, segment.length(), TRACK_STEP))
        .map(|sample| plan(sample.pose.position))
        .collect();
    let distance_to_track = |outline: &[DVec2]| {
        let (minimum, maximum) = bounds_of(outline);
        track_places
            .iter()
            .map(|place| place.distance(place.clamp(minimum, maximum)))
            .reduce(f64::min)
            .unwrap_or(0.0)
    };
    let mut imported = Vec::new();
    for (source, features) in layers.features() {
        for feature in &features.vegetation {
            let distance = distance_to_track(&feature.outline);
            if distance > LARGEST_VEGETATION_DISTANCE {
                continue;
            }
            let share = if distance > DENSE_VEGETATION_DISTANCE {
                DISTANT_PLANT_SHARE
            } else {
                1.0
            };
            imported.push(VegetationArea {
                id: SceneryId(0),
                outline: rounded_outline(&feature.outline),
                holes: rounded_outlines(&feature.holes),
                plants: feature.planting.plants.clone(),
                plants_per_hectare: rounded(feature.planting.plants_per_hectare * share),
                source: Some(SourceReference {
                    source: source.to_owned(),
                    feature: feature.identifier.clone(),
                }),
                is_edited: false,
                priority: feature.planting.priority,
            });
        }
    }
    ensure!(
        !imported.is_empty(),
        "no vegetation was imported around the track"
    );
    scenery.vegetation = import_elements(
        scenery,
        layers,
        &scenery.vegetation,
        imported,
        "areas of vegetation",
        outcome,
    )
    .into();
    scenery.imported_vegetation = None;
    forget_missing(scenery, 1);
    Ok(())
}

/// `kind` is the place of its file in `imported_scenery::PACK_FILES`.
fn forget_missing(scenery: &mut SceneryFile, kind: usize) {
    scenery.missing_imports.retain(|_, missing| {
        missing[kind] = None;
        *missing != [None; 2]
    });
}

/// The elements of a kind after an import. Each imported one has a source, and no id yet. `name` is
/// that of several elements.
fn import_elements<T: ImportedElement>(
    scenery: &SceneryFile,
    layers: &Layers,
    placed: &[Arc<T>],
    imported: Vec<T>,
    name: &str,
    outcome: &mut EditOutcome,
) -> Vec<Arc<T>> {
    let mut known: HashMap<SourceReference, Arc<T>> = HashMap::new();
    let mut elements = Vec::new();
    {
        let sources: HashSet<&str> = imported
            .iter()
            .filter_map(|element| Some(element.source()?.source.as_str()))
            .collect();
        for element in placed {
            match element.source() {
                Some(source) if sources.contains(source.source.as_str()) => {
                    known.insert(source.clone(), Arc::clone(element));
                }
                // Drawn by hand, or from a source that is not here to update it.
                _ => elements.push(Arc::clone(element)),
            }
        }
    }

    let deleted: HashSet<&SourceReference> = scenery.deleted_features.iter().collect();
    let mut next_id = next_scenery_id(scenery);
    let (mut added_count, mut kept_count, mut deleted_count) = (0, 0, 0);
    for mut element in imported {
        let Some(source) = element.source() else {
            continue;
        };
        if deleted.contains(source) {
            deleted_count += 1;
            continue;
        }
        match known.remove(source) {
            Some(edited) if edited.is_edited() => {
                elements.push(edited);
                kept_count += 1;
                continue;
            }
            Some(previous) => element.set_id(previous.id()),
            None => {
                element.set_id(next_id);
                next_id.0 += 1;
                added_count += 1;
            }
        }
        elements.push(Arc::new(element));
    }
    // The source no longer has them. The work of the author stays, and what is outside this import.
    let is_outside = |[east, north]: [f64; 2]| {
        layers.area.is_none_or(|area| {
            !(area.west..=area.east).contains(&east) || !(area.south..=area.north).contains(&north)
        })
    };
    elements.extend(
        known
            .into_values()
            .filter(|element| element.is_edited() || is_outside(element.outline()[0])),
    );
    elements.sort_by_key(|element| element.id());
    outcome.notes.push(Note {
        position: None,
        text: format!(
            "{added_count} new {name}, {kept_count} left as you changed them, {deleted_count} left out because you deleted them"
        ),
    });
    elements
}

/// As the files of the content pack will give it back.
fn rounded_outline(outline: &[DVec2]) -> Vec<[f64; 2]> {
    outline
        .iter()
        .map(|corner| corner.to_array().map(rounded))
        .collect()
}

fn rounded_outlines(outlines: &[Vec<DVec2>]) -> Vec<Vec<[f64; 2]>> {
    outlines
        .iter()
        .map(|outline| rounded_outline(outline))
        .collect()
}

pub fn bounds_of(outline: &[DVec2]) -> (DVec2, DVec2) {
    outline.iter().fold(
        (DVec2::INFINITY, DVec2::NEG_INFINITY),
        |(minimum, maximum), corner| (minimum.min(*corner), maximum.max(*corner)),
    )
}

fn centre_of(footprint: &[DVec2]) -> DVec2 {
    let (minimum, maximum) = bounds_of(footprint);
    minimum.midpoint(maximum)
}

/// Copies the licences of the imported data into the route.
fn add_credits(content: &mut RouteContent, layers: &Layers) {
    let new_credits = layers.credits(layers.iter().map(|(id, _)| id));
    let credits: &mut Vec<SourceCredit> = &mut Arc::make_mut(&mut content.route).sources;
    credits.retain(|known| new_credits.iter().all(|new| new.name != known.name));
    credits.extend(new_credits);
}

fn lay_from_sources(
    content: &mut RouteContent,
    layers: &Layers,
    line: Option<&str>,
    outcome: &mut EditOutcome,
) -> anyhow::Result<()> {
    let area = layers.area.context("nothing was imported yet")?;
    let (_, source) = layers
        .track_source()
        .context("no track was imported: OpenStreetMap is needed")?;
    let tracks = match line {
        Some(line) => select_line_tracks(&source.tracks, line),
        None => source.tracks.clone(),
    };
    ensure!(
        !tracks.is_empty(),
        "line: no imported track belongs to {}",
        line.unwrap_or_default()
    );
    let features = layers.all_features();
    edit_track(content, |track| {
        let laying = lay_tracks(
            &LayingSources {
                tracks: &tracks,
                features: &features,
                ground: layers.ground(),
            },
            &LayingOptions {
                area,
                rail_height_above_ground: DEFAULT_RAIL_HEIGHT_ABOVE_GROUND,
            },
            Some(track),
        )?;
        outcome
            .notes
            .extend(laying.report.warnings.into_iter().map(|warning| Note {
                position: Some(warning.position.to_array()),
                text: if warning.message.contains(CATENARY_CARRIER) {
                    "catenary: its track is not there any more, place it again".to_owned()
                } else if warning.message.contains(SIDING_CARRIER) {
                    "yard track: its track is not there any more, place it again".to_owned()
                } else {
                    warning.message
                },
            }));
        Ok(laying.track)
    })?;
    add_credits(content, layers);
    Ok(())
}

fn import_signals(
    content: &mut RouteContent,
    layers: &Layers,
    outcome: &mut EditOutcome,
) -> anyhow::Result<()> {
    let import = add_signals(&content.track, &layers.all_features())?;
    outcome.notes.push(Note {
        position: None,
        text: format!(
            "{} new signals, {} new signs, {} already there",
            import.signal_count, import.sign_count, import.known_count
        ),
    });
    outcome
        .notes
        .extend(import.left_out.into_iter().map(|warning| Note {
            position: Some(warning.position.to_array()),
            text: warning.message,
        }));
    content.track = Arc::new(import.track);
    add_credits(content, layers);
    Ok(())
}

/// Fits a track with the same method as the ones of the sources.
fn draw_track(
    content: &mut RouteContent,
    layers: &Layers,
    points: &[[f64; 2]],
    outcome: &mut EditOutcome,
) -> anyhow::Result<()> {
    let shape: Vec<DVec2> = points.iter().copied().map(DVec2::from_array).collect();
    ensure!(
        shape.len() >= 2 && shape.iter().all(|point| point.is_finite()),
        "points: expected 2 points or more"
    );
    let (minimum, maximum) = shape
        .iter()
        .fold((shape[0], shape[0]), |(minimum, maximum), point| {
            (minimum.min(*point), maximum.max(*point))
        });
    let drawn = SourceTrack {
        identifier: "drawing".to_owned(),
        shape,
        name: None,
        line: None,
        track: None,
        service: None,
        gauges_millimetres: Vec::new(),
        electrification: None,
        voltages: Vec::new(),
        frequency: None,
        maximum_speed_kilometres_per_hour: None,
        structure: None,
        layer: 0,
    };
    let laying = lay_tracks(
        &LayingSources {
            tracks: &[drawn],
            features: &ImportedFeatures::default(),
            ground: layers.ground(),
        },
        &LayingOptions {
            area: Area {
                west: minimum.x - DRAWING_MARGIN,
                south: minimum.y - DRAWING_MARGIN,
                east: maximum.x + DRAWING_MARGIN,
                north: maximum.y + DRAWING_MARGIN,
            },
            rail_height_above_ground: DEFAULT_RAIL_HEIGHT_ABOVE_GROUND,
        },
        None,
    )?;

    let track = Arc::make_mut(&mut content.track);
    let last_segment = track.segments.iter().map(|segment| segment.id.0).max();
    let new_id = |id: SegmentId| SegmentId(id.0 + last_segment.unwrap_or(0));
    let new_end = |end: SegmentEnd| match end {
        SegmentEnd::Start(id) => SegmentEnd::Start(new_id(id)),
        SegmentEnd::End(id) => SegmentEnd::End(new_id(id)),
    };
    for segment in laying.track.segments {
        let id = new_id(segment.id);
        outcome.created.push(ElementId::Segment(id));
        track.segments.push(Segment { id, ..segment });
    }
    for node in laying.track.nodes {
        let kind = match node.kind {
            NodeKind::TrackEnd(end) => NodeKind::TrackEnd(new_end(end)),
            NodeKind::Joint(first, second) => NodeKind::Joint(new_end(first), new_end(second)),
            NodeKind::Switch {
                stem,
                through,
                diverging,
            } => NodeKind::Switch {
                stem: new_end(stem),
                through: new_end(through),
                diverging: new_end(diverging),
            },
        };
        add_node(track, kind);
    }
    let limits = laying.track.speed_limits.into_iter();
    track.speed_limits.extend(limits.map(|limit| SpeedLimit {
        segment: new_id(limit.segment),
        ..limit
    }));
    let structures = laying.track.structures.into_iter();
    track
        .structures
        .extend(structures.map(|structure| StructureSection {
            segment: new_id(structure.segment),
            ..structure
        }));
    Ok(())
}
