use std::path::Path;
use std::sync::Arc;

use railer_import::SourceFile;
use railer_sim::format::scenery::{SceneryFile, VegetationArea};
use railer_sim::format::{parse, read_file};

use super::species::{KINDS, first_variant, species_index};
use super::*;
use crate::terrain::TileCoordinates;
use crate::terrain::tests::{displayed_tile, test_route};

const TILES_AROUND_ORIGIN: [TileCoordinates; 4] = [
    TileCoordinates {
        east: -1,
        south: -1,
    },
    TileCoordinates { east: 0, south: -1 },
    TileCoordinates { east: -1, south: 0 },
    TileCoordinates { east: 0, south: 0 },
];

/// Its four tiles, with their plants as x and z in the world.
fn plant_everything(planter: &Planter) -> Vec<(DVec2, PlantInstance)> {
    let (_, _, ground_track) = test_route();
    TILES_AROUND_ORIGIN
        .into_iter()
        .flat_map(|coordinates| {
            let plants = planter.plant(&displayed_tile(coordinates, &ground_track));
            let corner = coordinates.corner();
            plants
                .instances
                .into_iter()
                .map(move |plant| (corner + plant.position(), plant))
        })
        .collect()
}

fn scenery(vegetation: &str) -> SceneryFile {
    parse(&format!(
        "(version: 1, vegetation: [{vegetation}], buildings: [
            (id: 90, footprint: [(-60, 200), (-40, 200), (-40, 220), (-60, 220)], height: 5),
        ])"
    ))
    .unwrap()
}

/// Rows have no random gap: a plant missing or present twice at the edge of a tile is noticed.
/// Every kind of plant, along the test route.
fn test_vegetation() -> Vec<Arc<VegetationArea>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/routes/test_route/scenery.ron"
    );
    let scenery: SceneryFile = read_file(Path::new(path)).unwrap();
    scenery.vegetation
}

#[test]
fn tiles_share_their_plants_without_gap_or_duplicate() {
    // Around the corner of four tiles, far from any track.
    let scenery = scenery(
        "(id: 1, outline: [(-400, -400), (-200, -400), (-200, 200), (-400, 200)], plants: [\"vineyard\"], plants_per_hectare: 2000),
         (id: 2, outline: [(100, -60), (300, -60), (300, 60), (100, 60)], plants: [\"olive_grove\"], plants_per_hectare: 278)",
    );
    let planter = Planter::new(&scenery.vegetation, Obstacles::default());
    let mut plants = plant_everything(&planter);
    let expected: f64 = 200.0 * 600.0 * 0.2 + 200.0 * 120.0 * 0.0278;
    let count = plants.len() as f64;
    assert!(
        (count / expected - 1.0).abs() < 0.02,
        "{count} of {expected}"
    );

    plants.sort_by(|(first, _), (second, _)| {
        first
            .x
            .total_cmp(&second.x)
            .then(first.y.total_cmp(&second.y))
    });
    for (index, (position, _)) in plants.iter().enumerate() {
        let is_alone = plants[index + 1..]
            .iter()
            .take_while(|(other, _)| other.x - position.x < 1.0)
            .all(|(other, _)| other.distance(*position) > 1.0);
        assert!(is_alone, "two plants at {position}");
    }
    let across = plants
        .iter()
        .filter(|(position, _)| position.y.abs() < 2.0 && position.x < 0.0)
        .count();
    // 80 rows, 2 m between the plants of a row.
    assert!((150..=170).contains(&across), "{across}");
}

#[test]
fn imported_areas_share_the_ground_and_keep_their_holes() {
    let source = |name: &str| format!("source: (source: \"{name}\", feature: \"1\")");
    let scenery = scenery(&format!(
        "(id: 1, outline: [(-400, -400), (-100, -400), (-100, 200), (-400, 200)],
            holes: [[(-350, 50), (-250, 50), (-250, 150), (-350, 150)]],
            plants: [\"vineyard\"], plants_per_hectare: 2000, {}),
         (id: 2, outline: [(-300, -300), (-200, -300), (-200, -200), (-300, -200)],
            plants: [\"garrigue\"], plants_per_hectare: 2000, {}),
         (id: 3, outline: [(-450, -450), (50, -450), (50, -350), (-450, -350)],
            plants: [\"reed\"], plants_per_hectare: 2000, priority: 1, {}),
         (id: 4, outline: [(-400, 0), (-300, 0), (-300, 40), (-400, 40)],
            plants: [\"olive\"], plants_per_hectare: 300)",
        source("ign_vegetation"),
        source("ign_vegetation"),
        source("osm_wetlands"),
    ));
    let planter = Planter::new(&scenery.vegetation, Obstacles::default());
    let first_of = |name: &str| first_variant(species_index(name).unwrap());
    let vines = first_of("vine")..first_of("vine") + 2;
    let is_between = |position: DVec2, [west, south, east, north]: [f64; 4], margin: f64| {
        // To the south in the world, to the north in the file.
        (west - margin..east + margin).contains(&position.x)
            && (south - margin..north + margin).contains(&-position.y)
    };
    let is_covered = |position: DVec2, margin: f64| {
        is_between(position, [-300.0, -300.0, -200.0, -200.0], margin)
            || is_between(position, [-450.0, -450.0, 50.0, -350.0], margin)
            || is_between(position, [-400.0, 0.0, -300.0, 40.0], margin)
    };
    let mut vine_count = 0;
    let mut other_count = 0;
    for (position, plant) in plant_everything(&planter) {
        let is_vine = vines.contains(&usize::from(plant.variant));
        // The places of plants are rounded to 2 cm.
        assert!(
            !is_vine || !is_covered(position, -0.02),
            "a vine at {position}"
        );
        assert!(
            is_vine || is_covered(position, 0.02),
            "another plant at {position}"
        );
        assert!(
            !is_between(position, [-350.0, 50.0, -250.0, 150.0], -0.02),
            "{position}"
        );
        vine_count += u32::from(is_vine);
        other_count += u32::from(!is_vine);
    }
    // 18 hectares, without the hole, the bushes, the reeds and the olive trees.
    let expected = (18.0 - 1.0 - 1.0 - 1.5 - 0.4) * 2000.0;
    let share = f64::from(vine_count) / expected;
    assert!((share - 1.0).abs() < 0.03, "{vine_count} of {expected}");
    assert!(other_count > 100);
}

#[test]
fn every_plant_of_the_sources_exists() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/sources/france.ron"
    );
    let file: SourceFile = read_file(Path::new(path)).unwrap();
    let plantings = file
        .sources
        .iter()
        .flat_map(|source| source.vegetation.values());
    let names: Vec<&String> = plantings.flat_map(|planting| &planting.plants).collect();
    assert!(!names.is_empty());
    for name in names {
        let is_kind = KINDS.iter().any(|kind| kind.name == name);
        assert!(is_kind || species_index(name).is_some(), "{name}");
    }
}

#[test]
fn plants_are_the_same_each_time_and_keep_clear_of_obstacles() {
    let (track_file, track, _) = test_route();
    let scenery = scenery(
        "(id: 1, outline: [(-80, -50), (80, -50), (80, 900), (-80, 900)], plants: [\"garrigue\", \"plane\"], plants_per_hectare: 3000)",
    );
    let planter = Planter::new(
        &scenery.vegetation,
        Obstacles::new(&track_file, &track, &scenery),
    );
    let plants = plant_everything(&planter);
    assert!(plants.len() > 3000, "{}", plants.len());
    assert_eq!(plants, plant_everything(&planter));

    let first_plane = first_variant(species_index("plane").unwrap());
    let axis: Vec<DVec2> = track
        .segments()
        .flat_map(|(_, segment)| {
            (0..=segment.length() as u32).map(|distance| {
                let position = segment.pose_at(f64::from(distance)).position;
                DVec2::new(position.x, position.z)
            })
        })
        .collect();
    for (position, plant) in &plants {
        let distance = axis
            .iter()
            .map(|point| point.distance(*position))
            .fold(f64::INFINITY, f64::min);
        assert!(distance > 3.95, "{distance} at {position}");
        if usize::from(plant.variant) == first_plane {
            let crown_radius = 5.8 * f64::from(plant.scale());
            assert!(distance > crown_radius + 2.4, "{distance} at {position}");
        }
        // The platform of the first track, on the left of a line that goes north.
        let is_on_platform =
            (-7.0..0.0).contains(&position.x) && (-280.0..-120.0).contains(&position.y);
        let is_in_building =
            (-60.0..-40.0).contains(&position.x) && (-220.0..-200.0).contains(&position.y);
        assert!(!is_on_platform && !is_in_building, "{position}");
    }
}

#[test]
fn cells_hold_every_plant_and_water_drowns_them() {
    let (_, _, ground_track) = test_route();
    let coordinates = TileCoordinates {
        east: -1,
        south: -1,
    };
    let mut tile = displayed_tile(coordinates, &ground_track);
    let planter = Planter::new(&test_vegetation(), Obstacles::default());
    let plants = planter.plant(&tile);

    let mut held = vec![false; plants.instances.len()];
    for (index, cell) in plants.cells.iter().enumerate() {
        for range in [&cell.tall, &cell.low] {
            let members = &plants.instances[range.start as usize..range.end as usize];
            assert!(members.is_sorted_by_key(|plant| plant.rank));
            for plant in members {
                let place = (plant.position() / PLANT_CELL_SIZE).floor();
                assert_eq!(
                    place.y as usize * PLANT_CELLS_PER_SIDE + place.x as usize,
                    index
                );
            }
            held[range.start as usize..range.end as usize].fill(true);
        }
    }
    assert!(held.iter().all(|is_held| *is_held));

    let low_species = SPECIES.iter().filter(|species| !species.is_tall);
    let farthest = low_species.map(|species| f64::from(species.ranges[2]));
    assert_eq!(farthest.fold(0.0, f64::max), LOW_PLANT_RANGE);
    let trees = plants.tall_only();
    let tall_count: usize = plants.cells.iter().map(|cell| cell.tall.len()).sum();
    assert!(tall_count > 0 && tall_count < plants.instances.len());
    assert_eq!(trees.instances, plants.instances[..tall_count]);
    for (cell, tree_cell) in plants.cells.iter().zip(&trees.cells) {
        assert_eq!(cell.tall, tree_cell.tall);
        assert!(tree_cell.low.is_empty());
    }

    // Half a metre of water: only the reeds are left.
    tile.water_depths = vec![0.5; (tile.intervals + 1).pow(2)];
    let first_reed = first_variant(species_index("reed").unwrap());
    let drowned = planter.plant(&tile);
    assert!(!drowned.instances.is_empty());
    assert!(
        drowned
            .instances
            .iter()
            .all(|plant| (first_reed..first_reed + 2).contains(&usize::from(plant.variant)))
    );
}
