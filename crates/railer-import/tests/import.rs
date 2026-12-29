//! Imports real answers saved in `tests/fixtures`, without any network access.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use glam::dvec2;
use railer_import::{
    Area, Downloader, FeatureContent, ImportedFeatures, KilometreReference, RunningDirection, Side,
    Source, SourceFile, SourceKind, import_elevation, import_features, import_image,
    import_land_cover,
};
use railer_sim::format::route::Projection;
use railer_sim::format::{parse, read_file};

const ROUTE: Projection = Projection {
    central_latitude_degrees: 43.4,
    central_longitude_degrees: 3.7,
};
const FRONTIGNAN: Area = Area {
    west: 3000.0,
    south: 3000.0,
    east: 6000.0,
    north: 7000.0,
};

fn offline_downloader() -> Downloader {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    Downloader::new(
        PathBuf::new(),
        fixtures,
        true,
        Arc::new(AtomicBool::new(false)),
    )
}

fn france() -> SourceFile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/sources/france.ron");
    read_file(&path).unwrap()
}

/// A source of France, reading a saved answer instead of its address.
fn saved_source(id: &str, file_name: &str) -> Source {
    let source = france().sources.into_iter().find(|source| source.id == id);
    Source {
        address: file_name.to_owned(),
        ..source.unwrap()
    }
}

fn import_saved(id: &str, file_name: &str, area: &Area) -> ImportedFeatures {
    let source = saved_source(id, file_name);
    let features = import_features(&offline_downloader(), &source, &ROUTE, area).unwrap();
    assert!(features.skipped.is_empty(), "{:?}", features.skipped);
    features
}

#[test]
fn france_only_contacts_known_hosts() {
    assert_eq!(
        Vec::from_iter(france().hosts()),
        [
            "data.geopf.fr",
            "overpass-api.de",
            "ressources.data.sncf.com",
            "signal.eu.org"
        ]
    );
}

#[test]
fn gradients_have_a_sign_and_two_ends() {
    let features = import_saved("sncf_gradients", "gradients.geojson", &FRONTIGNAN);
    let per_mille: Vec<f64> = features
        .gradients
        .iter()
        .map(|gradient| gradient.per_mille)
        .collect();
    assert_eq!(per_mille, [3.1, 6.1, 0.0, -6.1]);

    let section = &features.gradients[0].section;
    assert_eq!(section.line, "810000");
    assert_eq!(section.track.as_deref(), Some("V2"));
    assert_eq!(section.start_kilometre_point, 96_808.0);
    let start = section.start_position.unwrap();
    assert!(
        start.distance(dvec2(4988.0224, 5854.1811)) < 0.001,
        "{start}"
    );
    assert_eq!(
        section.end_position,
        features.gradients[1].section.start_position
    );
}

#[test]
fn copies_of_2018_are_read() {
    let area = Area {
        west: -200_000.0,
        south: -100_000.0,
        east: 300_000.0,
        north: 700_000.0,
    };
    let curves = import_saved("sncf_curves_2018", "curves_2018.json", &area).curves;
    let radii: Vec<_> = curves.iter().map(|curve| curve.radius).collect();
    assert_eq!(radii, [None, Some(-2000.0), Some(1923.0)]);
    assert_eq!(curves[0].section.line, "1000");

    let signals = import_saved("sncf_signals_2018", "signals_2018.json", &area).points;
    assert_eq!(signals[0].category.as_deref(), Some("DIVERS"));
    assert_eq!(signals[0].side, Some(Side::Left));
    assert_eq!(
        signals[0].direction,
        Some(RunningDirection::DecreasingKilometrePoints)
    );
    // Without a position, the line and the kilometre point remain.
    assert_eq!(signals[1].position, None);
    assert_eq!(signals[1].kilometre_point, Some(2399.0));
    assert_eq!(signals[2].name.as_deref(), Some("C766"));
}

#[test]
fn buildings_are_read_in_lambert_93() {
    let source_file: SourceFile = parse(
        r#"(
            version: 1,
            country: "Test",
            sources: [(
                id: "buildings",
                name: "BD TOPO",
                kind: GeoJson(content: Buildings),
                address: "buildings_wfs.geojson",
                projection: 2154,
                licence: "Licence Ouverte 2.0",
                attribution: "IGN",
                fields: {Identifier: "cleabs", Height: "hauteur", Use: "usage_1"},
            )],
        )"#,
    )
    .unwrap();
    let features = import_features(
        &offline_downloader(),
        &source_file.sources[0],
        &ROUTE,
        &FRONTIGNAN,
    )
    .unwrap();
    assert_eq!(features.buildings.len(), 2);
    let building = &features.buildings[0];
    assert_eq!(building.footprint.len(), 4);
    assert!(building.footprint[0].distance(dvec2(4038.0386, 4303.4568)) < 0.001);
    assert_eq!(building.height, Some(3.8));
    assert_eq!(building.usage.as_deref(), Some("Commercial et services"));
}

#[test]
fn only_permanent_water_is_kept() {
    let source = Source {
        kind: SourceKind::GeoJson {
            content: FeatureContent::Water,
        },
        ..saved_source("ign_water", "water_wfs.geojson")
    };
    let area = Area {
        west: 0.0,
        south: 0.0,
        east: 10_000.0,
        north: 10_000.0,
    };
    let water = import_features(&offline_downloader(), &source, &ROUTE, &area)
        .unwrap()
        .water;
    let hole_counts: Vec<usize> = water.iter().map(|body| body.holes.len()).collect();
    // The second feature of the file is an intermittent basin.
    assert_eq!(hole_counts, [1, 0]);
}

#[test]
fn vegetation_keeps_its_clearings_and_unknown_words_are_reported() {
    let mut source = Source {
        kind: SourceKind::GeoJson {
            content: FeatureContent::Vegetation,
        },
        ..saved_source("ign_vegetation", "vegetation_wfs.geojson")
    };
    let area = Area {
        west: -2000.0,
        south: 0.0,
        east: 10_000.0,
        north: 10_000.0,
    };
    let import =
        |source: &Source| import_features(&offline_downloader(), source, &ROUTE, &area).unwrap();
    let features = import(&source);
    assert!(features.skipped.is_empty(), "{:?}", features.skipped);
    let found: Vec<(usize, Vec<usize>, &str)> = features
        .vegetation
        .iter()
        .map(|area| {
            let holes = area.holes.iter().map(Vec::len).collect();
            (area.outline.len(), holes, area.planting.plants[0].as_str())
        })
        .collect();
    assert_eq!(
        found,
        [
            (43, vec![34], "cypress"),
            (24, vec![], "vineyard"),
            (33, vec![], "garrigue")
        ]
    );
    assert_eq!(
        features.vegetation[1].identifier,
        "ZONEVEGE0000002479224283"
    );

    source.vegetation.remove("Vigne");
    let features = import(&source);
    assert_eq!(features.vegetation.len(), 2);
    assert_eq!(features.skipped[0].identifier, "ZONEVEGE0000002479224283");
}

/// Expected heights computed with pyproj and numpy from the same file.
#[test]
fn elevation_is_resampled_and_holes_stay_holes() {
    let source = Source {
        kind: SourceKind::GeoTiffElevation,
        ..saved_source("ign_lidar_ground", "ground_with_hole.tif")
    };
    let area = Area {
        west: 4270.0,
        south: 2084.0,
        east: 4278.0,
        north: 2092.0,
    };
    let grid = import_elevation(&offline_downloader(), &source, &ROUTE, &area, 2.0).unwrap();
    assert_eq!((grid.columns, grid.rows), (5, 5));
    for (column, row, expected) in [
        (0, 0, 0.0832),
        (4, 0, 0.0924),
        (0, 3, 0.1148),
        (4, 3, 0.1240),
    ] {
        let height = grid.heights[row * grid.columns + column];
        assert!(
            (height - expected).abs() < 0.0002,
            "column {column}, row {row}: {height}, expected {expected}"
        );
    }
    assert!(grid.heights[20..].iter().all(|height| height.is_nan()));
}

/// Run with `cargo test -p railer-import -- --ignored`. The large 2018 copies are left out.
#[test]
#[ignore = "contacts the public services"]
fn france_answers_then_works_offline() {
    let area = Area {
        west: 4300.0,
        south: 4200.0,
        east: 5000.0,
        north: 5200.0,
    };
    let cache_folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("france_cache");
    for offline in [false, true] {
        let downloader = Downloader::new(
            cache_folder.clone(),
            PathBuf::new(),
            offline,
            Arc::new(AtomicBool::new(false)),
        );
        let features = |id: &str| {
            let source = france().sources.into_iter().find(|source| source.id == id);
            import_features(&downloader, &source.unwrap(), &ROUTE, &area).unwrap()
        };
        let railway = features("osm_railway");
        assert!(!railway.tracks.is_empty() && !railway.points.is_empty());
        assert!(!features("ign_buildings").buildings.is_empty());
        assert!(!features("ign_water").water.is_empty());
        assert!(!features("ign_vegetation").vegetation.is_empty());
        features("osm_wetlands");
        assert!(!features("ign_roads").roads.is_empty());
        features("ign_car_parks");
        features("osm_paved_areas");
        assert!(!features("sncf_line_speeds").tracks.is_empty());
        features("sncf_level_crossings");

        let gradients = features("sncf_gradients");
        let line = &features("sncf_line_shapes").line_shapes[0];
        let known_points = gradients.known_kilometre_points(line);
        let reference = KilometreReference::new(line, &known_points).unwrap();
        // The end of a crossover south of Frontignan station, at 98.249 km in OpenStreetMap.
        let switch = dvec2(4696.7397, 4441.2946);
        let placed = reference.position(98_249.0).unwrap();
        assert!(placed.distance(switch) < 30.0, "{placed}");

        for source in france().sources {
            match source.kind {
                SourceKind::WmsElevation { .. } => {
                    let grid = import_elevation(&downloader, &source, &ROUTE, &area, 1.0).unwrap();
                    let known = grid.heights.iter().filter(|height| !height.is_nan());
                    assert!(known.count() > grid.heights.len() / 2, "{}", source.id);
                }
                SourceKind::WmsLandCover { .. } => {
                    let map = import_land_cover(&downloader, &source, &ROUTE, &area, 2.0).unwrap();
                    let known = map.pixels.iter().flatten();
                    assert!(known.count() > map.pixels.len() / 2, "{}", source.id);
                }
                SourceKind::WmsImage { .. } => {
                    let image = import_image(&downloader, &source, &ROUTE, &area, 1.0).unwrap();
                    assert!(image.pixels.iter().all(|pixel| pixel[3] == 255));
                }
                _ => {}
            }
        }
    }
}
