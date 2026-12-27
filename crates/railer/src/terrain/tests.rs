use std::path::Path;

use railer_sim::format::track::{StructureKind, StructureSection, TrackFile};
use railer_sim::format::{parse, read_file};

use super::*;

pub fn test_route() -> (TrackFile, Track, GroundTrack) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes/test_route/track.ron");
    let file: TrackFile = read_file(&path).unwrap();
    let track = Track::new(&file).unwrap();
    let ground_track = GroundTrack::new(&file, &track, EarthworkSlopes::default());
    (file, track, ground_track)
}

/// Hills up to 20 m above and below the track, with small bumps.
fn synthetic_height(position: DVec2) -> f64 {
    let DVec2 { x, y } = position;
    6.0 * (x / 90.0 + 1.0).sin() * (y / 130.0).cos()
        + 14.0 * (x / 310.0 + y / 420.0).sin()
        + 0.4 * (x / 7.0).sin() * (y / 9.0).sin()
        + 3.0
}

fn natural_tile(coordinates: TileCoordinates, intervals: usize) -> NaturalTile {
    let spacing = TILE_SIZE / intervals as f64;
    let heights = (0..=intervals)
        .flat_map(|row| (0..=intervals).map(move |column| (row, column)))
        .map(|(row, column)| {
            let offset = DVec2::new(column as f64, row as f64) * spacing;
            let height = synthetic_height(coordinates.corner() + offset);
            ((height * 64.0).round() / 64.0) as f32
        })
        .collect();
    NaturalTile {
        intervals,
        heights,
        water: None,
    }
}

pub fn displayed_tile(coordinates: TileCoordinates, ground_track: &GroundTrack) -> DisplayedTile {
    DisplayedTile::new(
        coordinates,
        &natural_tile(coordinates, FINEST_INTERVALS),
        &ground_track.runs_near(coordinates),
        ground_track.slopes,
        [None; 4],
    )
}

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
        &[],
        EarthworkSlopes::default(),
        [None, None, None, Some(256)],
    );
    for row in 0..=FINEST_INTERVALS {
        let height = fine.heights[(row + 1) * (FINEST_INTERVALS + 1) - 1];
        let expected = surface_height(&coarse.heights, 256, 0.0, row as f64 / 4.0);
        let difference = f64::from(height) + fine.base - expected;
        assert!(difference.abs() < 0.001, "row {row}: {difference}");
    }
}

#[test]
fn holes_become_water_or_ground_and_survive_the_disk() {
    let spacing = TILE_SIZE / 64.0;
    let columns = 129;
    let mut elevation = Elevation {
        west: -1000.0,
        north: 1000.0,
        spacing,
        columns,
        rows: 65,
        heights: (0..65 * columns)
            .map(|index| 2.0 + (index % columns) as f32 * 0.013)
            .collect(),
    };
    // A lake across both tiles, and one missing point, smaller than any water.
    for row in 20..40 {
        elevation.heights[row * columns + 50..row * columns + 80].fill(f32::NAN);
    }
    elevation.heights[5 * columns + 10] = f32::NAN;

    let tiles = build_natural_tiles(elevation, 64).unwrap();
    assert_eq!(tiles.len(), 2);
    let (west, west_tile) = &tiles[0];
    let (_, east_tile) = &tiles[1];
    assert_eq!(
        *west,
        TileCoordinates {
            east: -1,
            south: -1
        }
    );
    assert!((west_tile.heights[5 * 65 + 10] - 2.13).abs() < 0.03);
    let in_lake = |row: usize, column: usize| row * 65 + column;
    let level_in = |tile: &NaturalTile, sample| tile.water.as_ref().unwrap().level_at(sample);
    let level = level_in(west_tile, in_lake(30, 60)).unwrap();
    assert!((2.6..3.1).contains(&level), "{level}");
    assert_eq!(level_in(east_tile, in_lake(30, 10)), Some(level));
    assert_eq!(level_in(west_tile, in_lake(5, 10)), None);
    assert!(west_tile.heights[in_lake(30, 60)] < level);

    let displayed =
        DisplayedTile::new(*west, west_tile, &[], EarthworkSlopes::default(), [None; 4]);
    let lake = west.corner() + DVec2::new(60.0, 30.0) * spacing;
    let surface = displayed.height_at(finest_level(64), lake).unwrap();
    assert_eq!(surface, f64::from(level));

    let folder = TerrainFolder {
        path: std::env::temp_dir().join(format!("railer-terrain-test-{}", std::process::id())),
    };
    folder.write_natural(*west, west_tile).unwrap();
    let hills = natural_tile(TileCoordinates { east: 3, south: -7 }, 256);
    let far_away = TileCoordinates { east: 3, south: -7 };
    folder.write_natural(far_away, &hills).unwrap();
    let pixels = [[200, 100, 50, 255]; 16];
    folder.write_image(*west, 4, &pixels).unwrap();

    let list = folder.list().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[&far_away], 256);
    assert_eq!(folder.read_natural(*west).unwrap(), *west_tile);
    assert_eq!(folder.read_natural(far_away).unwrap(), hills);
    let image = folder.read_image(*west).unwrap().unwrap();
    assert_eq!((image.side, image.texels.len()), (4, 16 + 4 + 1));
    assert_eq!(image.texels[20], [200, 100, 50, 255]);
    assert!(folder.read_image(far_away).unwrap().is_none());

    std::fs::write(folder.path.join("tile_3_-7.terrain"), b"RLTR").unwrap();
    assert!(folder.list().is_err());
    std::fs::remove_dir_all(&folder.path).unwrap();
}
