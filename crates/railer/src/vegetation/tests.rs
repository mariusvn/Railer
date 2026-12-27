use std::path::Path;
use std::sync::Arc;

use railer_sim::format::scenery::{SceneryFile, VegetationArea};
use railer_sim::format::{parse, read_file};

use super::species::{first_variant, species_index};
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
