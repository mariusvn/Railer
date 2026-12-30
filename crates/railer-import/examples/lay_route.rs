//! Lays real lines from the sources of France in the plane of a route, and prints how well they
//! match them. An area may be larger than what the editor imports at once.
//!
//! cargo run --release -p railer-import --example lay_route -- lay <route.ron> <south> <west> <north> <east> <lines, separated by commas> <track.ron to write> [tracks to leave out, separated by commas, or to add when they start with +]
//!
//! With `signals` instead of `lay`, adds the signals of the sources to an existing track file.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use glam::DVec2;
use railer_import::laying::{
    DEFAULT_RAIL_HEIGHT_ABOVE_GROUND, LayingOptions, LayingSources, add_signals, lay_tracks,
    select_line_tracks, track_file_text,
};
use railer_import::{
    Area, Converter, Downloader, ImportedFeatures, SourceFile, SourceKind, import_elevation,
    import_features,
};
use railer_sim::format::read_file;
use railer_sim::format::route::RouteFile;
use railer_sim::format::track::TrackFile;

const GROUND_TILE: f64 = 1000.0;
/// Metres from the tracks within which the ground is read.
const GROUND_MARGIN: f64 = 60.0;
const GROUND_SPACING: f64 = 2.0;

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [
        mode,
        route,
        south,
        west,
        north,
        east,
        lines,
        output,
        left_out @ ..,
    ] = &arguments[..]
    else {
        anyhow::bail!(
            "expected lay or signals, route file, south, west, north, east, lines and track file"
        );
    };
    let is_laying = match mode.as_str() {
        "lay" => true,
        "signals" => false,
        _ => anyhow::bail!("expected lay or signals, got {mode}"),
    };
    let (south, west, north, east): (f64, f64, f64, f64) =
        (south.parse()?, west.parse()?, north.parse()?, east.parse()?);
    let route: RouteFile = read_file(Path::new(route))?;
    let projection = route.projection;
    let converter = Converter::new(4326, &projection)?;
    let corner = converter.source_to_route(DVec2::new(west, south))?;
    let opposite = converter.source_to_route(DVec2::new(east, north))?;
    let area = Area {
        west: corner.x,
        south: corner.y,
        east: opposite.x,
        north: opposite.y,
    };
    println!("area {area:?}");

    let source_path = Path::new("content/sources/france.ron");
    let source_file: SourceFile = read_file(source_path)?;
    let downloader = Downloader::new(
        PathBuf::from("content-packs/editor/downloads"),
        source_path.parent().context("no folder")?.to_owned(),
        false,
        Arc::default(),
    );
    let mut features = ImportedFeatures::default();
    for source in &source_file.sources {
        let is_needed = match source.kind {
            SourceKind::Overpass => source.id == "osm_railway",
            SourceKind::GeoJson { .. } => {
                (source.id == "sncf_signals_2018") != is_laying || source.id == "sncf_line_shapes"
            }
            _ => false,
        };
        if !is_needed {
            continue;
        }
        let start = Instant::now();
        let found = import_features(&downloader, source, &projection, &area)?;
        println!(
            "{}: {} skipped, {:.1} s",
            source.id,
            found.skipped.len(),
            start.elapsed().as_secs_f64()
        );
        // SNCF publishes one shape per line, not one per track.
        if source.kind == SourceKind::Overpass {
            features.tracks.extend(found.tracks);
        }
        features.points.extend(found.points);
        features.gradients.extend(found.gradients);
        features.curves.extend(found.curves);
        features.line_shapes.extend(found.line_shapes);
    }

    let output = Path::new(output);
    if !is_laying {
        let track: TrackFile = read_file(output)?;
        let import = add_signals(&track, &features)?;
        println!(
            "{} new signals, {} new signs, {} already there",
            import.signal_count, import.sign_count, import.known_count
        );
        for warning in &import.left_out {
            println!("left out at {:.0}: {}", warning.position, warning.message);
        }
        std::fs::write(output, track_file_text(&import.track)?)?;
        return Ok(());
    }

    let mut tracks: Vec<_> = lines
        .split(',')
        .flat_map(|line| select_line_tracks(&features.tracks, line))
        .collect();
    // In stations, OpenStreetMap often gives the name of a track without its line.
    tracks.extend(
        features
            .tracks
            .iter()
            .filter(|track| {
                track.line.is_none()
                    && track.track.is_some()
                    && track
                        .service
                        .as_deref()
                        .is_none_or(|service| service == "crossover")
            })
            .cloned(),
    );
    let left_out: Vec<&str> = left_out.iter().flat_map(|list| list.split(',')).collect();
    tracks.retain(|track| !left_out.contains(&track.identifier.as_str()));
    // Yards and depots are only laid on request.
    let added: Vec<&str> = left_out
        .iter()
        .filter_map(|track| track.strip_prefix('+'))
        .collect();
    tracks.retain(|track| !added.contains(&track.identifier.as_str()));
    tracks.extend(
        features
            .tracks
            .iter()
            .filter(|track| added.contains(&track.identifier.as_str()))
            .cloned(),
    );
    let ground_tiles: BTreeSet<(i32, i32)> = tracks
        .iter()
        .flat_map(|track| track.shape.windows(2))
        .flat_map(|ends| {
            let steps = (ends[0].distance(ends[1]) / GROUND_MARGIN).ceil().max(1.0) as usize;
            (0..=steps).map(move |step| ends[0].lerp(ends[1], step as f64 / steps as f64))
        })
        .filter(|place| {
            (area.west..=area.east).contains(&place.x)
                && (area.south..=area.north).contains(&place.y)
        })
        .flat_map(|place| {
            [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].map(|(east, north)| {
                let corner = (place + DVec2::new(east, north) * GROUND_MARGIN) / GROUND_TILE;
                (corner.x.floor() as i32, corner.y.floor() as i32)
            })
        })
        .collect();
    let ground_source = source_file
        .sources
        .iter()
        .find(|source| source.id == "ign_lidar_ground")
        .context("no LiDAR ground in the sources")?;
    println!(
        "{} tracks, {} ground tiles",
        tracks.len(),
        ground_tiles.len()
    );
    let ground = ground_tiles
        .iter()
        .map(|&(column, row)| {
            let (west, south) = (
                f64::from(column) * GROUND_TILE,
                f64::from(row) * GROUND_TILE,
            );
            let tile = Area {
                west,
                south,
                east: west + GROUND_TILE,
                north: south + GROUND_TILE,
            };
            import_elevation(
                &downloader,
                ground_source,
                &projection,
                &tile,
                GROUND_SPACING,
            )
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    let start = Instant::now();
    let laying = lay_tracks(
        &LayingSources {
            tracks: &tracks,
            features: &features,
            ground: &ground,
        },
        &LayingOptions {
            area,
            rail_height_above_ground: DEFAULT_RAIL_HEIGHT_ABOVE_GROUND,
        },
        None,
    )?;
    println!("laid in {:.1} s", start.elapsed().as_secs_f64());
    for laid in &laying.report.segments {
        let largest = laid
            .deviations
            .iter()
            .map(|deviation| deviation.maximum)
            .fold(0.0, f64::max);
        println!(
            "segment {} track {:?} service {:?}: {largest:.2} m",
            laid.segment.0, laid.track, laid.service
        );
    }
    for curve in &laying.report.official_curves {
        println!(
            "curve at {:.0}: official {:.0}, laid {:?}",
            curve.position, curve.official_radius, curve.laid_radius
        );
    }
    for gap in &laying.report.ground_gaps {
        println!("{gap:?}");
    }
    for warning in &laying.report.warnings {
        println!("warning at {:.0}: {}", warning.position, warning.message);
    }
    if let Some(folder) = output.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(output, track_file_text(&laying.track)?)?;
    Ok(())
}
