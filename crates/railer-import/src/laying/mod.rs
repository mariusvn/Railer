//! Lays tracks from imported data: a proposal in the content format, with its deviations from the
//! sources, then edited with the functions of [`edit`].

mod alignment;
mod assembly;
mod cant;
pub mod edit;
mod fit;
mod graph;
mod horizontal;
mod least_squares;
mod official;
mod partition;
mod polyline;
mod profile;
mod rules;
mod signals;
#[cfg(test)]
mod tests;
mod vertical;

use anyhow::{Context, ensure};
use glam::DVec2;
use railer_sim::format::ContentFile;
use railer_sim::format::track::{SegmentId, StructureKind, TrackFile};
use ron::extensions::Extensions;
use ron::ser::PrettyConfig;

use crate::features::{ImportedFeatures, RailwayPointKind, Track};
use crate::projection::Area;
use crate::raster::ElevationGrid;
use graph::{Chain, Graph};
use horizontal::{HorizontalSources, Identity, LaidChain};
use official::{OfficialData, track_name};
pub use signals::{SignalImport, add_signals};
use vertical::VerticalSources;

/// Usual value for `LayingOptions::rail_height_above_ground`: the bare ground of a LiDAR survey
/// is the top of the sleepers and of the ballast.
pub const DEFAULT_RAIL_HEIGHT_ABOVE_GROUND: f64 = 0.15;
/// Speeds of the lines are looked for within this distance of a track.
const LARGEST_SPEED_OFFSET: f64 = 30.0;
/// Services of the tracks used by trains in stations and between main tracks.
const STATION_SERVICES: [&str; 2] = ["crossover", "siding"];

pub struct LayingSources<'a> {
    /// The tracks to lay. They are joined where they share a point.
    pub tracks: &'a [Track],
    /// Switches, stations, official curves and gradients, line shapes, and tracks that give the
    /// speeds missing in `tracks`. Lists of several sources can be put together.
    pub features: &'a ImportedFeatures,
    /// Bare ground. The first grid with data is used at each place.
    pub ground: &'a [ElevationGrid],
}

#[derive(Clone, Copy, Debug)]
pub struct LayingOptions {
    /// Tracks are cut at its edges.
    pub area: Area,
    pub rail_height_above_ground: f64,
}

#[derive(Clone, Debug)]
pub struct Laying {
    pub track: TrackFile,
    pub report: LayingReport,
}

#[derive(Clone, Debug, Default)]
pub struct LayingReport {
    /// In the order of the segments of the track.
    pub segments: Vec<LaidSegment>,
    pub official_curves: Vec<CurveComparison>,
    /// Places where the rails are far from the ground.
    pub ground_gaps: Vec<GroundGap>,
    pub warnings: Vec<LayingWarning>,
}

#[derive(Clone, Debug)]
pub struct LaidSegment {
    pub segment: SegmentId,
    pub line: Option<String>,
    /// Name of the track on its line.
    pub track: Option<String>,
    pub service: Option<String>,
    /// Identifiers of the source tracks.
    pub sources: Vec<String>,
    /// One per element of the layout.
    pub deviations: Vec<ElementDeviation>,
}

/// Distances between an element and the source points along it, in metres.
#[derive(Clone, Copy, Debug)]
pub struct ElementDeviation {
    /// Along the segment.
    pub start_distance: f64,
    pub end_distance: f64,
    pub maximum: f64,
    pub mean: f64,
    /// Without any point, both deviations are 0.
    pub point_count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct CurveComparison {
    pub position: DVec2,
    /// In metres, positive to the right along the laid track.
    pub official_radius: f64,
    /// `None` when laid straight.
    pub laid_radius: Option<f64>,
}

/// A bridge or a tunnel, or a mistake in the profile.
#[derive(Clone, Copy, Debug)]
pub struct GroundGap {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    pub position: DVec2,
    /// Largest height of the rails above the ground, negative below it.
    pub height: f64,
    /// What the sources say about this place.
    pub known_structure: Option<StructureKind>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayingWarning {
    pub position: DVec2,
    pub message: String,
}

/// The tracks of a line used by trains: main tracks, station tracks and crossovers, without yards
/// and private sidings.
pub fn select_line_tracks(tracks: &[Track], line: &str) -> Vec<Track> {
    tracks
        .iter()
        .filter(|track| {
            track.line.as_deref() == Some(line)
                && track
                    .service
                    .as_deref()
                    .is_none_or(|service| STATION_SERVICES.contains(&service))
        })
        .cloned()
        .collect()
}

/// Lays the tracks. With a `previous` track, segments and nodes that are still at the same place
/// keep their identifiers, and platforms, signals and signs stay on their segments.
///
/// The same sources always give the same result. A long line takes several seconds.
pub fn lay_tracks(
    sources: &LayingSources,
    options: &LayingOptions,
    previous: Option<&TrackFile>,
) -> anyhow::Result<Laying> {
    options.area.validate()?;
    let mut warnings = Vec::new();
    let graph = Graph::new(sources.tracks, &sources.features.points, &options.area);
    let chains = graph.chains(&mut warnings);
    ensure!(!chains.is_empty(), "tracks: none in the area");

    let official = OfficialData::new(sources.features, &mut warnings);
    let laid = lay_chains(&graph, chains, sources, &official, &mut warnings);
    let structures: Vec<_> = laid
        .iter()
        .map(|chain| assembly::known_structures(chain, sources.tracks))
        .collect();
    let structure_ranges: Vec<Vec<(f64, f64)>> = structures
        .iter()
        .map(|places| {
            places
                .iter()
                .map(|place| (place.start, place.end))
                .collect()
        })
        .collect();
    let profiles = VerticalSources {
        official: &official,
        ground: sources.ground,
        rail_height_above_ground: options.rail_height_above_ground,
    }
    .profiles(&laid, &structure_ranges, &mut warnings);

    let stations: Vec<DVec2> = sources
        .features
        .points
        .iter()
        .filter(|point| point.kind == RailwayPointKind::Station)
        .filter_map(|point| point.position)
        .collect();
    let laying = assembly::Assembly {
        laid: &laid,
        profiles: &profiles,
        structures: &structures,
        stations: &stations,
        sources,
        rail_height_above_ground: options.rail_height_above_ground,
        previous,
    }
    .build(warnings);
    check(&laying.track).context("the laid track is not valid")?;
    Ok(laying)
}

/// What the game accepts: fields in their limits and segments that meet.
fn check(track: &TrackFile) -> anyhow::Result<()> {
    track.validate()?;
    railer_sim::track::Track::new(track)?;
    Ok(())
}

fn lay_chains(
    graph: &Graph,
    mut waiting: Vec<Chain>,
    sources: &LayingSources,
    official: &OfficialData,
    warnings: &mut Vec<LayingWarning>,
) -> Vec<LaidChain> {
    let horizontal = HorizontalSources { graph, official };
    let mut laid: Vec<LaidChain> = Vec::new();
    // Each repair ends one wait, so there cannot be more useful ones than chain ends.
    let mut repairs_left = 2 * waiting.len();
    while !waiting.is_empty() {
        let priority = |chain: &Chain| {
            let is_main = identity(chain, graph, sources.tracks).service.is_none();
            (is_main, graph.polyline(&chain.vertices).length())
        };
        let is_ready = |chain: &Chain| {
            [false, true].iter().all(|&is_end| {
                !chain.is_attached[usize::from(is_end)]
                    || laid
                        .iter()
                        .any(|host| host.chain.is_through(chain.end_vertex(is_end)))
            })
        };
        // Main tracks first, then the longest ones.
        let next = waiting
            .iter()
            .enumerate()
            .filter(|(_, chain)| is_ready(chain))
            .max_by(|(_, first), (_, second)| {
                let ((first_main, first_length), (second_main, second_length)) =
                    (priority(first), priority(second));
                first_main
                    .cmp(&second_main)
                    .then(first_length.total_cmp(&second_length))
            })
            .map(|(index, _)| index);
        if let Some(index) = next {
            let chain = waiting.remove(index);
            let identity = identity(&chain, graph, sources.tracks);
            let speeds = known_speeds(&chain, graph, sources, &identity);
            let chain = horizontal.lay(chain, identity, &speeds, &laid, warnings);
            laid.push(chain);
        } else if repairs_left == 0 || !graph.break_deadlock(&mut waiting) {
            for chain in &mut waiting {
                for is_end in [false, true] {
                    let vertex = chain.end_vertex(is_end);
                    let is_attached = &mut chain.is_attached[usize::from(is_end)];
                    if *is_attached {
                        warnings.push(LayingWarning {
                            position: graph.positions[vertex],
                            message: "these switches form a loop: a track is left unconnected"
                                .to_owned(),
                        });
                        *is_attached = false;
                    }
                }
            }
        } else {
            repairs_left -= 1;
        }
    }
    laid
}

/// The names that hold over most of the length of a chain.
fn identity(chain: &Chain, graph: &Graph, tracks: &[Track]) -> Identity {
    let line = graph.polyline(&chain.vertices);
    let longest = |value_of: &dyn Fn(&Track) -> Option<String>| {
        let mut lengths: Vec<(Option<String>, f64)> = Vec::new();
        for (track, ends) in chain.tracks.iter().zip(line.distances.windows(2)) {
            let value = value_of(&tracks[*track]);
            let length = ends[1] - ends[0];
            match lengths.iter_mut().find(|(known, _)| *known == value) {
                Some((_, total)) => *total += length,
                None => lengths.push((value, length)),
            }
        }
        lengths
            .into_iter()
            .max_by(|first, second| first.1.total_cmp(&second.1))
            .and_then(|(value, _)| value)
    };
    Identity {
        line: longest(&|track| track.line.clone()),
        track: longest(&|track| {
            track
                .track
                .as_deref()
                .map(|name| track_name(name).to_owned())
        }),
        service: longest(&|track| track.service.clone()),
    }
}

/// For each edge: the speed of its track, or else of the line for running tracks.
fn known_speeds(
    chain: &Chain,
    graph: &Graph,
    sources: &LayingSources,
    identity: &Identity,
) -> Vec<Option<f64>> {
    let line_speed = |position: DVec2| {
        if identity.service.is_some() || identity.line.is_none() {
            return None;
        }
        sources
            .features
            .tracks
            .iter()
            .filter(|track| track.line == identity.line)
            .filter_map(|track| {
                let speed = track.maximum_speed_kilometres_per_hour?;
                let (offset, _) = polyline::Polyline::new(track.shape.clone()).nearest(position);
                (offset < LARGEST_SPEED_OFFSET).then_some((offset, speed))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0))
            .map(|(_, speed)| speed)
    };
    chain
        .tracks
        .iter()
        .zip(chain.vertices.windows(2))
        .map(|(track, ends)| {
            sources.tracks[*track]
                .maximum_speed_kilometres_per_hour
                .filter(|speed| *speed > 0.0)
                .or_else(|| line_speed(graph.positions[ends[0]].midpoint(graph.positions[ends[1]])))
        })
        .collect()
}

/// The content of `track.ron`. The same track always gives the same text.
pub fn track_file_text(track: &TrackFile) -> anyhow::Result<String> {
    // Elements of layouts and profiles stay on one line.
    let layout = PrettyConfig::new().depth_limit(4).new_line("\n");
    let mut text = ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES)
        .to_string_pretty(track, layout)?;
    text.push('\n');
    Ok(text)
}
