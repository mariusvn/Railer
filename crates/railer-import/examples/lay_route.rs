//! Lays a real route from the sources of France, and prints how well it matches them.
//!
//! cargo run --release -p railer-import --example lay_route -- <south> <west> <north> <east> <line> <output folder>

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use glam::DVec2;
use railer_import::laying::{
    DEFAULT_RAIL_HEIGHT_ABOVE_GROUND, LayingOptions, LayingSources, lay_tracks, select_line_tracks,
    track_file_text,
};
use railer_import::{
    Area, Converter, Downloader, ImportedFeatures, SourceFile, SourceKind, import_elevation,
    import_features,
};
use railer_sim::format::read_file;
use railer_sim::format::route::Projection;

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [south, west, north, east, line, output] = &arguments[..] else {
        anyhow::bail!("expected south, west, north, east, line and output folder");
    };
    let (south, west, north, east): (f64, f64, f64, f64) =
        (south.parse()?, west.parse()?, north.parse()?, east.parse()?);
    let projection = Projection {
        central_latitude_degrees: (south + north) / 2.0,
        central_longitude_degrees: (west + east) / 2.0,
    };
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
        PathBuf::from("content-packs/cache"),
        source_path.parent().context("no folder")?.to_owned(),
        false,
        Arc::default(),
    );
    let mut features = ImportedFeatures::default();
    let mut ground = Vec::new();
    for source in &source_file.sources {
        let start = Instant::now();
        match source.kind {
            SourceKind::WmsElevation { .. } if source.id == "ign_lidar_ground" => {
                ground.push(import_elevation(
                    &downloader,
                    source,
                    &projection,
                    &area,
                    2.0,
                )?);
            }
            SourceKind::Overpass | SourceKind::GeoJson { .. }
                if source.id != "sncf_signals_2018" =>
            {
                let found = import_features(&downloader, source, &projection, &area)?;
                println!("{}: {} skipped", source.id, found.skipped.len());
                // SNCF publishes one shape per line, not one per track.
                if source.kind == SourceKind::Overpass {
                    features.tracks.extend(found.tracks);
                }
                features.points.extend(found.points);
                features.gradients.extend(found.gradients);
                features.curves.extend(found.curves);
                features.line_shapes.extend(found.line_shapes);
            }
            _ => continue,
        }
        println!("{}: {:.1} s", source.id, start.elapsed().as_secs_f64());
    }

    let start = Instant::now();
    let laying = lay_tracks(
        &LayingSources {
            tracks: &select_line_tracks(&features.tracks, line),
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
    std::fs::create_dir_all(output)?;
    std::fs::write(
        Path::new(output).join("track.ron"),
        track_file_text(&laying.track)?,
    )?;
    Ok(())
}
