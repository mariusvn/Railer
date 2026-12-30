use std::f64::consts::TAU;
use std::ops::Range;

use railer_sim::format::parse;
use railer_sim::format::scenery::{SceneryFile, SceneryId};
use railer_sim::format::terrain_layers::{
    EarthMoved, FadeShape, HeightChange, PathPoint, TerrainBox, TerrainEffect, TerrainEffectKind,
    TerrainLayer, TerrainShape,
};
use railer_sim::format::track::{StructureKind, StructureSection, TrackFile};

use super::natural::{NaturalTile, Water};
use super::shore::{Neighbour, WaterAround};
use super::test_support::{displayed_tile, natural_tile, synthetic_height, test_route};
use super::water::Grid;
use super::*;

fn tiles_around_test_route() -> impl Iterator<Item = TileCoordinates> {
    (-2..=0).flat_map(|south| (-1..=0).map(move |east| TileCoordinates { east, south }))
}

fn displayed_terrain(ground_track: &GroundTrack) -> Terrain {
    let mut terrain = Terrain::default();
    for coordinates in tiles_around_test_route() {
        terrain.insert(displayed_tile(coordinates, ground_track));
    }
    terrain
}

#[test]
fn the_ground_stays_just_below_the_track_at_every_level() {
    let (_, track, ground_track) = test_route();
    let terrain = displayed_terrain(&ground_track);
    let faults = terrain.platform_faults(&ground_track, &track);
    assert!(faults.is_empty(), "{faults:?}");

    for (id, segment) in track.segments() {
        for distance in 0..=segment.length() as u32 {
            let pose = segment.pose_at(f64::from(distance));
            let ground = terrain
                .ground_height(pose.position.x, -pose.position.z)
                .unwrap();
            let gap = lowest_foot_height(&pose) - ground;
            assert!((0.0..0.03).contains(&gap), "{id:?} at {distance}: {gap}");
        }
    }
    // The check itself notices a terrain that ignores the track.
    let no_track = GroundTrack::new(&no_track_file(), &track, EarthworkSlopes::default());
    let faults = displayed_terrain(&no_track).platform_faults(&ground_track, &track);
    assert!(faults.iter().any(|fault| fault.rise > 1.0));
}

fn no_track_file() -> TrackFile {
    let (file, ..) = test_route();
    // Everything is on a bridge.
    TrackFile {
        structures: file
            .segments
            .iter()
            .map(|segment| StructureSection {
                segment: segment.id,
                start_distance: 0.0,
                end_distance: segment.length(),
                kind: StructureKind::Bridge,
            })
            .collect(),
        ..file
    }
}

#[test]
fn the_ground_does_not_move_in_a_tunnel() {
    let (mut file, track, _) = test_route();
    let tunnel = StructureSection {
        segment: SegmentId(4),
        start_distance: 250.0,
        end_distance: 400.0,
        kind: StructureKind::Tunnel,
    };
    file.structures.push(tunnel);
    let ground_track = GroundTrack::new(&file, &track, EarthworkSlopes::default());
    assert_eq!(ground_track.openings().len(), 2);

    let terrain = displayed_terrain(&ground_track);
    let segment = track.segment(tunnel.segment).unwrap();
    for distance in [255.0, 325.0, 395.0] {
        let position = segment.pose_at(distance).position;
        let natural = synthetic_height(DVec2::new(position.x, position.z));
        let ground = terrain.ground_height(position.x, -position.z).unwrap();
        assert!((ground - natural).abs() < 0.05, "{distance}");
    }
    let faults = terrain.platform_faults(&ground_track, &track);
    assert!(faults.is_empty(), "{faults:?}");
}

fn straight_track(east: f64) -> GroundTrack {
    let text = format!(
        "(
            version: 1,
            segments: [(
                id: 1,
                start: (east: {east:?}, north: 200, height: 5, heading_degrees: 0),
                layout: [Straight(length: 300)],
                profile: [Gradient(length: 300, per_mille: 4)],
            )],
            nodes: [
                (id: 1, kind: TrackEnd(Start(1))),
                (id: 2, kind: TrackEnd(End(1))),
            ],
        )"
    );
    let file: TrackFile = parse(&text).unwrap();
    GroundTrack::new(
        &file,
        &Track::new(&file).unwrap(),
        EarthworkSlopes::default(),
    )
}

#[test]
fn moving_a_track_restores_the_ground() {
    let (old, new) = (straight_track(-300.0), straight_track(850.0));
    let changed = old.changed_tiles(&new);
    let at_old_place = TileCoordinates {
        east: -1,
        south: -1,
    };
    let at_new_place = TileCoordinates { east: 0, south: -1 };
    assert!(changed.contains(&at_old_place) && changed.contains(&at_new_place));
    assert!(old.changed_tiles(&old).is_empty());

    let natural = natural_tile(at_old_place, FINEST_INTERVALS);
    let restored = displayed_tile(at_old_place, &new);
    let is_natural = |tile: &DisplayedTile| {
        tile.heights
            .iter()
            .zip(&natural.heights)
            .all(|(displayed, natural)| f64::from(*displayed) + tile.base == f64::from(*natural))
    };
    assert!(is_natural(&restored));
    assert!(!is_natural(&displayed_tile(at_old_place, &old)));

    for south in -3..=2 {
        for east in -3..=3 {
            let coordinates = TileCoordinates { east, south };
            if !changed.contains(&coordinates) {
                assert!(!old.is_near(coordinates) && !new.is_near(coordinates));
            }
        }
    }
}

#[test]
fn neighbours_share_their_edges() {
    let (_, _, ground_track) = test_route();
    // The track runs exactly along the edge between these two.
    let west = displayed_tile(
        TileCoordinates {
            east: -1,
            south: -1,
        },
        &ground_track,
    );
    let east = displayed_tile(TileCoordinates { east: 0, south: -1 }, &ground_track);
    for layout in levels(FINEST_INTERVALS) {
        for row in 0..=layout.intervals {
            let first = layout.first_sample + row * (layout.intervals + 1);
            assert_eq!(
                f64::from(west.heights[first + layout.intervals]) + west.base,
                f64::from(east.heights[first]) + east.base,
                "level {}, row {row}",
                layout.level
            );
        }
    }

    // Far from the track, next to a tile with 4 times fewer samples.
    let coordinates = TileCoordinates { east: 5, south: 0 };
    let coarse = natural_tile(TileCoordinates { east: 6, south: 0 }, 256);
    let fine = DisplayedTile::new(
        coordinates,
        &natural_tile(coordinates, FINEST_INTERVALS),
        None,
        &[],
        EarthworkSlopes::default(),
        &TerrainLayers::default(),
        [None, None, None, Some(256)],
    );
    for row in 0..=FINEST_INTERVALS {
        let height = fine.heights[(row + 1) * (FINEST_INTERVALS + 1) - 1];
        let expected = surface_height(&coarse.heights, 256, 0.0, row as f64 / 4.0);
        let difference = f64::from(height) + fine.base - expected;
        assert!(difference.abs() < 0.001, "row {row}: {difference}");
    }
}

fn circle(center: DVec2, radius: f64) -> Vec<DVec2> {
    (0..256)
        .map(|step| center + DVec2::from_angle(f64::from(step) * TAU / 256.0) * radius)
        .collect()
}

#[test]
fn water_is_burned_with_its_islands_and_the_sea_on_the_right_side() {
    let mut water = WaterShapes::default();
    let lake = DVec2::new(-20.0, 20.0);
    water.add_body(&[circle(lake, 18.0), circle(lake, 7.0)]);
    // Towards the east: the sea is in the south. Some rows of the grid never meet it.
    let bend = DVec2::new(0.0, 10.0);
    water.add_coastline(&[DVec2::new(-100.0, -30.0), bend, DVec2::new(100.0, 20.0)]);
    let grid = Grid {
        west: -60.25,
        north: 60.25,
        spacing: 0.5,
        columns: 241,
        rows: 241,
    };
    for (index, label) in water.labels(&grid).into_iter().enumerate() {
        let position = grid.position(index);
        let from_lake = position.distance(lake);
        let slope = if position.x < bend.x { 0.4 } else { 0.1 };
        let above_sea = position.y - (bend.y + slope * position.x);
        let shores = [from_lake - 18.0, from_lake - 7.0, above_sea];
        if shores.iter().any(|distance| distance.abs() < 0.01) {
            continue;
        }
        let expected = if (7.0..18.0).contains(&from_lake) {
            2
        } else {
            u32::from(above_sea < 0.0)
        };
        assert_eq!(label, expected, "{position}");
    }
}

/// A box around samples 15.625 m apart, counted from the north-west corner of two tiles.
fn sample_box(columns: Range<usize>, rows: Range<usize>) -> Vec<DVec2> {
    let place = |column: usize, row: usize| {
        DVec2::new(
            -1000.0 + (column as f64 - 0.5) * 15.625,
            1000.0 - (row as f64 - 0.5) * 15.625,
        )
    };
    vec![
        place(columns.start, rows.start),
        place(columns.end, rows.start),
        place(columns.end, rows.end),
        place(columns.start, rows.end),
    ]
}

#[test]
fn bodies_that_touch_share_one_level_across_tiles_and_survive_the_disk() {
    let columns = 129;
    let mut heights = vec![5.0_f32; 65 * columns];
    // A lake across both tiles, a canal that starts from it, and a pond higher up.
    let bodies = [
        (50..80, 20..40, 1.0),
        (80..101, 29..32, 1.25),
        (10..21, 50..56, 3.0),
    ];
    let island = (55..59, 25..29);
    let mut water = WaterShapes::default();
    for (body_columns, body_rows, height) in bodies {
        let mut rings = vec![sample_box(body_columns.clone(), body_rows.clone())];
        if height == 1.0 {
            rings.push(sample_box(island.0.clone(), island.1.clone()));
        }
        water.add_body(&rings);
        for row in body_rows {
            heights[row * columns..][body_columns.clone()].fill(height);
        }
    }
    heights[5 * columns + 10] = f32::NAN;
    let elevation = Elevation {
        west: -1000.0,
        north: 1000.0,
        spacing: 15.625,
        columns,
        rows: 65,
        heights: &heights,
    };
    let west = TileCoordinates {
        east: -1,
        south: -1,
    };
    let east = TileCoordinates { east: 0, south: -1 };
    let mut tiles = BTreeMap::new();
    let wanted = BTreeMap::from([(west, 128), (east, 64)]);
    build_natural_tiles(&[elevation], &water, &wanted, |coordinates, tile| {
        tiles.insert(coordinates, tile);
        Ok(())
    })
    .unwrap();
    let (west_tile, east_tile) = (&tiles[&west], &tiles[&east]);
    let level_in = |tile: &NaturalTile, row: usize, column: usize| {
        let ratio = tile.intervals / 64;
        let sample = row * ratio * (tile.intervals + 1) + column * ratio;
        tile.water.as_ref().unwrap().level_at(sample)
    };
    assert_eq!(level_in(west_tile, 35, 60), Some(1.0));
    assert_eq!(level_in(east_tile, 35, 10), Some(1.0));
    assert_eq!(level_in(east_tile, 30, 26), Some(1.0));
    assert_eq!(level_in(west_tile, 52, 15), Some(3.0));
    assert_eq!(level_in(west_tile, 27, 57), None);
    assert_eq!(west_tile.heights[10 * 129 + 20], 5.0);
    assert!(west_tile.heights[70 * 129 + 120] < 1.0);
    for row in 0..=64 {
        let surface = |tile: &NaturalTile, column: usize| {
            let sample = row * (tile.intervals / 64) * (tile.intervals + 1) + column;
            level_in(tile, row, column * 64 / tile.intervals).unwrap_or(tile.heights[sample])
        };
        assert_eq!(surface(west_tile, 128), surface(east_tile, 0), "row {row}");
    }

    let displayed = DisplayedTile::new(
        west,
        west_tile,
        None,
        &[],
        EarthworkSlopes::default(),
        &TerrainLayers::default(),
        [None; 4],
    );
    let lake = west.corner() + DVec2::new(60.0, 35.0) * 15.625;
    let surface = displayed.height_at(finest_level(128), lake).unwrap();
    assert_eq!(surface, 1.0);

    let folder = TerrainFolder {
        path: std::env::temp_dir().join(format!("railer-terrain-test-{}", std::process::id())),
    };
    folder.write_natural(west, west_tile).unwrap();
    let hills = natural_tile(TileCoordinates { east: 3, south: -7 }, 256);
    let far_away = TileCoordinates { east: 3, south: -7 };
    folder.write_natural(far_away, &hills).unwrap();
    let pixels = [[200, 100, 50, 255]; 16];
    folder.write_image(west, 4, &pixels).unwrap();

    let list = folder.list().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[&far_away], 256);
    // From the index this time, then after a change of a tile.
    assert_eq!(folder.list().unwrap(), list);
    let coarse = natural_tile(far_away, 128);
    folder.write_natural(far_away, &coarse).unwrap();
    assert_eq!(folder.list().unwrap()[&far_away], 128);
    folder.write_natural(far_away, &hills).unwrap();
    assert_eq!(folder.read_natural(west).unwrap(), *west_tile);
    assert_eq!(folder.read_natural(far_away).unwrap(), hills);
    let image = folder.read_image(west).unwrap().unwrap();
    assert_eq!((image.side, image.texels.len()), (4, 16 + 4 + 1));
    // JPEG rounds the colours a little.
    let [red, green, blue, alpha] = image.texels[20];
    assert!(red.abs_diff(200) <= 2 && green.abs_diff(100) <= 2 && blue.abs_diff(50) <= 2);
    assert_eq!(alpha, 255);
    assert!(folder.read_image(far_away).unwrap().is_none());

    std::fs::write(folder.path.join("tile_3_-7.terrain"), b"RLTR").unwrap();
    assert!(folder.list().is_err());
    std::fs::remove_dir_all(&folder.path).unwrap();
}

#[test]
fn files_keep_every_height_and_read_the_first_version() {
    let intervals = 64;
    let sample_count = (intervals + 1) * (intervals + 1);
    let mut random = 0x2545_f491_u32;
    let mut steps: Vec<u16> = (0..sample_count)
        .map(|_| {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            (random >> 16) as u16
        })
        .collect();
    (steps[0], steps[1]) = (0, u16::MAX);
    let tile = NaturalTile {
        intervals,
        heights: steps
            .iter()
            .map(|&step| -100.0 + f32::from(step) / 64.0)
            .collect(),
        water: Some(Water {
            levels: vec![1.5, -3.25],
            bodies: (0..sample_count).map(|sample| (sample % 3) as u8).collect(),
            shares: Vec::new(),
        }),
    };
    let folder = TerrainFolder {
        path: std::env::temp_dir().join(format!("railer-format-test-{}", std::process::id())),
    };
    let coordinates = TileCoordinates { east: 1, south: 2 };
    let check = || {
        assert_eq!(folder.list().unwrap()[&coordinates], intervals);
        assert_eq!(folder.read_natural(coordinates).unwrap(), tile);
        assert_eq!(folder.read_water(coordinates).unwrap(), tile.water);
    };
    folder.write_natural(coordinates, &tile).unwrap();
    check();

    let mut bytes = b"RLTR".to_vec();
    for field in [1, intervals as i32, -100, 2] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(steps.iter().flat_map(|step| step.to_le_bytes()));
    bytes.extend([96_i32, -208].into_iter().flat_map(i32::to_le_bytes));
    bytes.extend(&tile.water.as_ref().unwrap().bodies);
    std::fs::write(folder.path.join("tile_1_2.terrain"), bytes).unwrap();
    check();

    let mut pixels = [[200, 100, 50, 255]; 16];
    folder.write_image(coordinates, 4, &pixels).unwrap();
    pixels[5] = [1, 2, 3, 0];
    folder.write_image(coordinates, 4, &pixels).unwrap();
    assert!(!folder.path.join("tile_1_2.jpg").exists());
    let image = folder.read_image(coordinates).unwrap().unwrap();
    assert_eq!(image.texels[..16], pixels);
    std::fs::remove_dir_all(&folder.path).unwrap();
}

/// Metres into a lake whose shore is straight and crosses the samples at an angle.
fn depth_into_lake(position: DVec2) -> f64 {
    (position - DVec2::new(500.0, -480.0)).dot(DVec2::new(0.28, 0.96))
}

/// The lake as it is imported: its bank is 1 m high, and its edge is a stair.
fn lake_tile(coordinates: TileCoordinates) -> NaturalTile {
    let intervals = 128;
    let is_wet: Vec<bool> = (0..=intervals)
        .flat_map(|row| (0..=intervals).map(move |column| DVec2::new(column as f64, row as f64)))
        .map(|sample| depth_into_lake(coordinates.corner() + sample * 7.8125) > 0.0)
        .collect();
    NaturalTile {
        intervals,
        heights: is_wet
            .iter()
            .map(|is_wet| if *is_wet { 0.75 } else { 2.0 })
            .collect(),
        water: is_wet.contains(&true).then(|| Water {
            levels: vec![1.0],
            bodies: is_wet.iter().map(|is_wet| u8::from(*is_wet)).collect(),
            shares: Vec::new(),
        }),
    }
}

#[test]
fn shores_have_no_teeth_at_any_level_of_detail() {
    let show = |east: i32| {
        let coordinates = TileCoordinates { east, south: -1 };
        let mut natural = lake_tile(coordinates);
        let water = WaterAround::new(&natural, |east, south| {
            let neighbour = TileCoordinates {
                east: coordinates.east + east,
                south: coordinates.south + south,
            };
            let water = lake_tile(neighbour).water;
            Ok(water.map_or(Neighbour::Dry, Neighbour::Wet))
        });
        let water = water.unwrap().unwrap().smooth_shores(&mut natural);
        DisplayedTile::new(
            coordinates,
            &natural,
            Some(water),
            &[],
            EarthworkSlopes::default(),
            &TerrainLayers::default(),
            [None; 4],
        )
    };
    let (west, east) = (show(0), show(1));
    let shore_at = |x: f64| DVec2::new(x, -480.0 - (x - 500.0) * 0.28 / 0.96);

    // The water line is straight, where the ground crosses the level of the water.
    for column in 0..=128 {
        let depth = |row: usize| f64::from(west.water_depths[row * 129 + column]);
        let row = (0..128)
            .find(|row| depth(*row) <= 0.0 && depth(row + 1) > 0.0)
            .unwrap();
        let steps = row as f64 + depth(row) / (depth(row) - depth(row + 1));
        let shore = (shore_at(column as f64 * 7.8125).y + 1000.0) / 7.8125;
        assert!((steps - shore).abs() < 0.35, "column {column}");
    }
    // It lies on flat ground, beside which a bank would look like teeth.
    for step in 2..98 {
        let place = shore_at(f64::from(step) * 10.0);
        for level in 3..=COARSEST_LEVEL {
            let rise = west.height_at(level, place).unwrap() - 1.0;
            let largest = if level == 3 { 0.15 } else { 0.002 };
            assert!(rise.abs() < largest, "level {level} at {place}: {rise}");
        }
    }
    assert_eq!(west.base, east.base);
    for layout in levels(128) {
        for row in 0..=layout.intervals {
            let first = layout.first_sample + row * (layout.intervals + 1);
            assert_eq!(
                west.heights[first + layout.intervals],
                east.heights[first],
                "level {}, row {row}",
                layout.level
            );
        }
    }
}

// Terrain layers.

fn height_layer(shape: TerrainShape, change: HeightChange) -> TerrainLayer {
    TerrainLayer {
        id: SceneryId(1),
        name: String::new(),
        is_visible: true,
        group: None,
        shape,
        effects: vec![TerrainEffect {
            is_enabled: true,
            size: 6.0,
            fade: 3.0,
            fade_shape: FadeShape::Smooth,
            unevenness_percent: 40,
            strength_percent: 100,
            kind: TerrainEffectKind::Height {
                change,
                earth: EarthMoved::FillAndDig,
                over_track: false,
            },
        }],
    }
}

fn terrain_layers(layers: Vec<TerrainLayer>) -> TerrainLayers {
    TerrainLayers::new(&SceneryFile {
        terrain_layers: layers.into_iter().map(std::sync::Arc::new).collect(),
        ..SceneryFile::default()
    })
}

fn path_points() -> Vec<PathPoint> {
    [(900.0, 10.0), (960.0, 30.0), (1060.0, 31.0), (1100.0, 5.0)]
        .into_iter()
        .zip([500.0, 520.0, 470.0, 500.0])
        .map(|((east, height), north)| PathPoint {
            position: [east, north],
            height: Some(height),
            width_share: 1.0,
        })
        .collect()
}

#[test]
fn a_layer_over_the_track_wins_except_under_the_ballast() {
    let (file, track, _) = test_route();
    let ground_track = GroundTrack::new(&file, &track, EarthworkSlopes::default());
    let pose = track.segment(SegmentId(4)).unwrap().pose_at(100.0);
    let middle = DVec2::new(pose.position.x, pose.position.z);
    let level = lowest_foot_height(&pose) + 5.0;
    let mut layer = height_layer(
        TerrainShape::Ellipse(TerrainBox {
            centre: [middle.x, -middle.y],
            width: 60.0,
            length: 60.0,
            heading_degrees: 0.0,
        }),
        HeightChange::FlattenAt { height: level },
    );
    let show = |layer: &TerrainLayer| {
        let layers = terrain_layers(vec![layer.clone()]);
        let mut terrain = Terrain::default();
        for coordinates in tiles_around_test_route() {
            let mut natural = natural_tile(coordinates, FINEST_INTERVALS);
            layers.apply(coordinates, &mut natural);
            terrain.insert(DisplayedTile::new(
                coordinates,
                &natural,
                None,
                &ground_track.runs_near(coordinates),
                ground_track.slopes,
                &layers,
                [None; 4],
            ));
        }
        (layers, terrain)
    };
    let right = pose.orientation * DVec3::X;
    let beside = middle + DVec2::new(right.x, right.z).normalize() * 8.0;
    let height =
        |terrain: &Terrain, place: DVec2| terrain.ground_height(place.x, -place.y).unwrap();
    let (_, terrain) = show(&layer);
    assert!(height(&terrain, beside) < level - 1.0);

    if let TerrainEffectKind::Height { over_track, .. } = &mut layer.effects[0].kind {
        *over_track = true;
    }
    let (layers, terrain) = show(&layer);
    assert!((height(&terrain, beside) - level).abs() < 0.01);
    assert!(terrain.platform_faults(&ground_track, &track).is_empty());

    // The ground computed at any place is the one of the tiles.
    let anywhere = TrackGround::new(std::sync::Arc::new(ground_track));
    for step in 0..60 {
        let place = middle + DVec2::from_angle(f64::from(step)) * f64::from(step) * 2.0;
        let place = (place / SAMPLE_SPACING).round() * SAMPLE_SPACING;
        let natural = (synthetic_height(place) * 64.0).round() / 64.0;
        let found = anywhere.height_at(&layers, place, natural);
        let shown = height(&terrain, place);
        assert!((found - shown).abs() < 0.01, "{place}: {found} {shown}");
    }
}

/// A plane, which interpolation keeps exactly, so that two tiles agree with any number of samples.
fn plane_tile(coordinates: TileCoordinates, intervals: usize) -> NaturalTile {
    let spacing = TILE_SIZE / intervals as f64;
    let heights = (0..=intervals)
        .flat_map(|row| (0..=intervals).map(move |column| (row, column)))
        .map(|(row, column)| {
            let offset = DVec2::new(column as f64, row as f64) * spacing;
            ((coordinates.corner() + offset).x / 64.0) as f32
        })
        .collect();
    NaturalTile {
        intervals,
        heights,
        water: None,
    }
}

#[test]
fn neighbours_find_the_same_heights_under_terrain_layers() {
    let layers = terrain_layers(vec![
        height_layer(
            TerrainShape::Path {
                points: path_points(),
            },
            HeightChange::FollowPath,
        ),
        height_layer(
            TerrainShape::Polygon {
                points: vec![[950.0, 300.0], [1080.0, 340.0], [990.0, 420.0]],
                is_curved: true,
            },
            HeightChange::RaiseBy { metres: 4.0 },
        ),
        height_layer(
            TerrainShape::Ellipse(TerrainBox {
                centre: [1010.0, 700.0],
                width: 120.0,
                length: 30.0,
                heading_degrees: 30.0,
            }),
            HeightChange::FlattenAt { height: -3.0 },
        ),
    ]);
    let apply = |east: i32, intervals: usize| {
        let coordinates = TileCoordinates { east, south: -1 };
        let mut tile = plane_tile(coordinates, intervals);
        layers.apply(coordinates, &mut tile);
        assert_eq!(tile.intervals, layers.intervals_of(coordinates, intervals));
        assert_ne!(tile, plane_tile(coordinates, tile.intervals));
        tile
    };
    let (west, east) = (apply(0, 128), apply(1, 256));
    assert_eq!(west.intervals, east.intervals);
    let row_length = west.intervals + 1;
    for row in 0..row_length {
        assert_eq!(
            west.heights[row * row_length + west.intervals].to_bits(),
            east.heights[row * row_length].to_bits(),
            "row {row}"
        );
    }
}

#[test]
fn a_hidden_terrain_layer_leaves_the_natural_tile() {
    let mut layer = height_layer(
        TerrainShape::Path {
            points: path_points(),
        },
        HeightChange::FollowPath,
    );
    layer.is_visible = false;
    let layers = terrain_layers(vec![layer]);
    let coordinates = TileCoordinates { east: 0, south: -1 };
    let mut tile = plane_tile(coordinates, 128);
    layers.apply(coordinates, &mut tile);
    assert_eq!(tile, plane_tile(coordinates, 128));
}

#[test]
fn a_followed_path_gives_its_heights_without_bumps() {
    let points = path_points();
    let (places, point_places) = path_curve(&points);
    for (span, pair) in point_places.windows(2).enumerate() {
        let ends = [places[pair[0]].height, places[pair[1]].height];
        assert_eq!(ends[0], points[span].height.unwrap());
        let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        for place in &places[pair[0]..=pair[1]] {
            assert!((low - 1e-9..=high + 1e-9).contains(&place.height));
        }
    }
    let layers = terrain_layers(vec![height_layer(
        TerrainShape::Path { points },
        HeightChange::FollowPath,
    )]);
    let middle = places[places.len() / 2];
    let height = layers.height_at(middle.position, 100.0);
    assert!((height - middle.height).abs() < 1e-6, "{height}");
}
