use std::path::Path;
use std::sync::Arc;

use railer_import::SourceFile;
use railer_sim::format::scenery::{SceneryFile, VegetationArea};
use railer_sim::format::track::{StructureKind, StructureSection};
use railer_sim::format::{parse, read_file};

use super::grass::grow_patch;
use super::species::{KINDS, first_variant, species_index};
use super::*;
use crate::terrain::test_support::{displayed_tile, test_route};
use crate::terrain::{AerialImage, KnownTree, TILE_SIZE, TerrainLayers, TileCoordinates, TileLand};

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
            let plants = planter.plant(&displayed_tile(coordinates, &ground_track), None);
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
    scenery.vegetation.to_vec()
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
fn known_trees_replace_the_random_ones_of_an_imported_wood() {
    let scenery = scenery(
        "(id: 1, outline: [(-400, 100), (-100, 100), (-100, 400), (-400, 400)], plants: [\"pine_wood\"],
            plants_per_hectare: 500, source: (source: \"ign_vegetation\", feature: \"1\"))",
    );
    let (_, _, ground_track) = test_route();
    let coordinates = TileCoordinates {
        east: -1,
        south: -1,
    };
    let trees = [
        (650.0, 700.0, 8.0),
        (700.0, 700.0, 12.0),
        (750.0, 800.0, 1.5),
    ]
    .map(|(east, south, height)| KnownTree {
        position: glam::Vec2::new(east, south),
        height,
    });
    let mut tile = displayed_tile(coordinates, &ground_track);
    tile.land = Some(Arc::new(TileLand {
        trees: Some(trees.to_vec()),
        ..TileLand::default()
    }));
    let planter = Planter::new(&scenery.vegetation, Obstacles::default());
    let plants = planter.plant(&tile, None).instances;

    assert_eq!(plants.len(), trees.len());
    let heights: Vec<f64> = SPECIES
        .iter()
        .flat_map(|species| species.heights)
        .copied()
        .collect();
    for tree in trees {
        let plant = plants
            .iter()
            .find(|plant| plant.position().distance(tree.position.as_dvec2()) < 0.02)
            .expect("a known tree is missing");
        let height = heights[usize::from(plant.variant)] * f64::from(plant.scale());
        assert!(
            (height / f64::from(tree.height) - 1.0).abs() < 0.15,
            "{height} of {}",
            tree.height
        );
    }
}

#[test]
fn a_known_tree_does_not_hang_over_the_track() {
    let (track_file, track, ground_track) = test_route();
    let obstacles = Obstacles::new(&track_file, &track, &SceneryFile::empty());
    let planter = Planter::new(&[], obstacles);
    // The first track runs along the western edge of the tile.
    let mut tile = displayed_tile(TileCoordinates { east: 0, south: -1 }, &ground_track);
    let mut count_at = |east: f32| {
        let tree = KnownTree {
            position: glam::Vec2::new(east, 780.0),
            height: 15.0,
        };
        tile.land = Some(Arc::new(TileLand {
            trees: Some(vec![tree]),
            ..TileLand::default()
        }));
        planter.plant(&tile, None).instances.len()
    };
    assert_eq!(count_at(5.0), 0);
    assert_eq!(count_at(30.0), 1);
}

#[test]
fn a_cleared_path_removes_its_plants_and_leaves_the_others() {
    let scenery: SceneryFile = parse(
        "(version: 1, vegetation: [
            (id: 1, outline: [(-400, -100), (-200, -100), (-200, 100), (-400, 100)], plants: [\"garrigue\"], plants_per_hectare: 500),
        ], terrain_layers: [
            (id: 2, name: \"Lane\", shape: path(points: [(position: (-500, 0)), (position: (-100, 0))]),
                effects: [(size: 10, kind: clear(kinds: [plants]))]),
        ])",
    )
    .unwrap();
    let planter = Planter::new(&scenery.vegetation, Obstacles::default());
    let before = plant_everything(&planter);
    let cleared = planter.with_layers(Arc::new(TerrainLayers::new(&scenery)));
    let after = plant_everything(&cleared);

    assert!(after.len() < before.len());
    // The places of plants are rounded to 2 cm.
    for plant in &after {
        assert!(
            plant.0.y.abs() > 4.98 && before.contains(plant),
            "{}",
            plant.0
        );
    }
    for plant in before
        .iter()
        .filter(|(position, _)| position.y.abs() > 5.02)
    {
        assert!(after.contains(plant), "{}", plant.0);
    }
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
fn a_change_only_touches_the_tiles_where_plants_change() {
    let (track_file, track, ground_track) = test_route();
    let old_scenery = scenery(
        "(id: 1, outline: [(-1900, -900), (1900, -900), (1900, 900), (-1900, 900)], plants: [\"garrigue\"],
            plants_per_hectare: 200, source: (source: \"ign_vegetation\", feature: \"1\")),
         (id: 2, outline: [(300, -400), (400, -400), (400, -300), (300, -300)], plants: [\"olive_grove\"],
            plants_per_hectare: 278)",
    );
    let mut with_building = old_scenery.clone();
    with_building
        .buildings
        .extend(scenery("").buildings.iter().cloned().map(|mut building| {
            let moved = Arc::make_mut(&mut building);
            moved.footprint = vec![
                [500.0, 500.0],
                [560.0, 500.0],
                [560.0, 560.0],
                [500.0, 560.0],
            ];
            building
        }));
    let mut without_grove = old_scenery.clone();
    without_grove.vegetation.pop();
    // Only the last segment, in the north-east, stays in the open.
    let mut underground = track_file.clone();
    underground.structures = track
        .segments()
        .take(4)
        .map(|(segment, geometry)| StructureSection {
            segment,
            start_distance: 0.0,
            end_distance: geometry.length(),
            kind: StructureKind::Tunnel,
        })
        .collect();

    let tiles: Vec<_> = (-1..=0)
        .flat_map(|south| (-2..=1).map(move |east| TileCoordinates { east, south }))
        .map(|coordinates| displayed_tile(coordinates, &ground_track))
        .collect();
    let old = Planter::new(
        &old_scenery.vegetation,
        Obstacles::new(&track_file, &track, &old_scenery),
    );
    for (file, new_scenery, touched) in [
        (
            &track_file,
            &with_building,
            TileCoordinates { east: 0, south: -1 },
        ),
        (
            &track_file,
            &without_grove,
            TileCoordinates { east: 0, south: 0 },
        ),
        // Too far from the open track for its bushes, but not from the old one.
        (
            &underground,
            &old_scenery,
            TileCoordinates {
                east: -2,
                south: -1,
            },
        ),
    ] {
        let new = old.renewed(
            &new_scenery.vegetation,
            Obstacles::new(file, &track, new_scenery),
        );
        let changed = old.changed_tiles(&new, &old_scenery.buildings, &new_scenery.buildings);
        for tile in &tiles {
            let (before, after) = (old.plant(tile, None), new.plant(tile, None));
            let is_different = before.instances != after.instances
                || before.grass.is_some() != after.grass.is_some();
            assert!(!is_different || changed.contains(tile.coordinates));
            assert!(is_different || tile.coordinates != touched);
        }
        assert!(!changed.contains(TileCoordinates { east: 5, south: 5 }));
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
    let plants = planter.plant(&tile, None);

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
    let drowned = planter.plant(&tile, None);
    assert!(!drowned.instances.is_empty());
    assert!(
        drowned
            .instances
            .iter()
            .all(|plant| (first_reed..first_reed + 2).contains(&usize::from(plant.variant)))
    );
}

/// Of the tile east of the test route, with its photo: green in the north, the colour of dry grass in
/// the south, and a road from north to south between 300 and 312 m.
fn grass_of_test_tile() -> Arc<TileGrass> {
    const SIDE: usize = 512;
    let (track_file, track, ground_track) = test_route();
    let texels = (0..SIDE * SIDE)
        .map(|texel| {
            let east = (texel % SIDE) as f64 / SIDE as f64 * TILE_SIZE;
            if (300.0..312.0).contains(&east) {
                [116, 124, 132, 255]
            } else if texel / SIDE < SIDE / 2 {
                [70, 110, 60, 255]
            } else {
                [150, 145, 120, 255]
            }
        })
        .collect();
    let photo = GroundPhoto::new(&AerialImage::new(SIDE, texels));
    let planter = Planter::new(
        &[],
        Obstacles::new(&track_file, &track, &SceneryFile::empty()),
    );
    let tile = displayed_tile(TileCoordinates { east: 0, south: -1 }, &ground_track);
    let plants = planter.plant(&tile, Some(Arc::new(photo)));
    plants.grass.unwrap()
}

/// Of one level, in a box given by its corners, as x and z in the world.
fn grow_box(
    ground: &Arc<TileGrass>,
    level: usize,
    low: DVec2,
    high: DVec2,
) -> Vec<(DVec2, GrassInstance)> {
    let first = PatchCoordinates::containing(level, low);
    let last = PatchCoordinates::containing(level, high - 0.01);
    let mut tufts = Vec::new();
    for south in first.south..=last.south {
        for east in first.east..=last.east {
            let patch = PatchCoordinates { level, east, south };
            let grown = grow_patch(patch, ground);
            assert!(grown.instances.len() <= TUFTS_PER_PATCH);
            assert!(grown.instances.is_sorted_by_key(|tuft| tuft.rank));
            tufts.extend(grown.instances.into_iter().map(|tuft| {
                let [x, z] = tuft.horizontal.map(|steps| f64::from(steps) / 65536.0);
                let offset = DVec2::new(x, z) * PatchCoordinates::size(level);
                (patch.corner() + offset, tuft)
            }));
        }
    }
    tufts
}

#[test]
fn grass_follows_the_photo_and_leaves_roads_and_ballast_bare() {
    let ground = grass_of_test_tile();
    let count_between = |tufts: &[(DVec2, GrassInstance)], west: f64, east: f64| {
        tufts
            .iter()
            .filter(|(position, _)| (west..east).contains(&position.x))
            .count()
    };
    for level in 1..GRASS_LEVELS.len() {
        let north = (DVec2::new(250.0, -900.0), DVec2::new(375.0, -775.0));
        let green = grow_box(&ground, level, north.0, north.1);
        assert_eq!(green, grow_box(&ground, level, north.0, north.1));
        assert_eq!(count_between(&green, 303.0, 309.0), 0, "level {level}");
        assert!(count_between(&green, 320.0, 370.0) > 100, "level {level}");

        let south = (DVec2::new(250.0, -400.0), DVec2::new(375.0, -275.0));
        let dry = grow_box(&ground, level, south.0, south.1);
        assert!(!dry.is_empty() && dry.len() < green.len());
        let mean_dryness = |tufts: &[(DVec2, GrassInstance)]| {
            let sum: usize = tufts
                .iter()
                .map(|(_, tuft)| usize::from(tuft.dryness))
                .sum();
            sum / tufts.len()
        };
        assert!(mean_dryness(&dry) > mean_dryness(&green) + 40);

        // The first track runs along the western edge of the tile.
        let beside_track = grow_box(
            &ground,
            level,
            DVec2::new(0.0, -250.0),
            DVec2::new(62.5, -187.5),
        );
        assert_eq!(count_between(&beside_track, 0.0, 2.65), 0);
        // Beyond the verge, so even a ground is a field.
        assert!(count_between(&beside_track, 8.0, 14.0) > 5);
    }
}
