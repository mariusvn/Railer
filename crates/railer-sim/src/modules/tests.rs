use std::path::Path as FilePath;

use glam::DVec3;

use crate::format::track::{NodeId, SegmentId};
use crate::format::vehicle::VehicleFile;
use crate::format::{parse, read_file};
use crate::level_crossing::{LevelCrossing, LevelCrossingState};
use crate::track::{Direction, Path, Track, TrackPosition};
use crate::train::{Train, TrainId};
use crate::world::{Event, STEP_SECONDS, World};

fn position(segment: u32, distance: f64) -> TrackPosition {
    TrackPosition {
        segment: SegmentId(segment),
        distance,
    }
}

#[test]
fn an_articulated_train_at_400_km_h_misses_no_node_and_never_jumps() {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let track_file = content.join("routes/test_route/track.ron");
    let mut world = World::new(Track::new(&read_file(&track_file).unwrap()).unwrap());
    let speed = 400.0 / 3.6;
    let vehicle_file: VehicleFile =
        read_file(&content.join("vehicles/articulated_test/vehicle.ron")).unwrap();
    let shape = &vehicle_file.shape;

    // One train by each branch, and a third one rolling backwards.
    for (train_number, branch, front_distance) in [(1, 2, 60.0), (2, 3, 60.0), (3, 3, 1700.0)] {
        let path = Path::find(
            &world.track,
            position(1, 0.0),
            Direction::Forward,
            &[position(branch, 100.0), position(5, 0.0)],
        )
        .unwrap();
        let train = Train::new(path, front_distance, &[&vehicle_file]).unwrap();
        world.trains.insert(TrainId(train_number), train);
    }

    let mut crossings = Vec::new();
    for _ in 0..1450 {
        for (&TrainId(train_number), train) in &mut world.trains {
            train.vehicles[0].speed = if train_number == 3 { -speed } else { speed };
        }
        world.step();
        crossings.extend(world.events.iter().copied());
        for train in world.trains.values() {
            let vehicle = &train.vehicles[0];
            let place = |progress| {
                vehicle.shape.place(
                    &world.track,
                    &train.path,
                    vehicle.interpolated_front_distance(progress),
                )
            };
            for (before, after) in place(0.0).bodies.iter().zip(place(1.0).bodies) {
                let movement = after.position.distance(before.position);
                assert!((movement - speed * STEP_SECONDS).abs() < 0.01, "{movement}");
                assert!(before.orientation.angle_between(after.orientation) < 0.004);
            }
        }
    }

    for train in [1, 2, 3] {
        for axle in 0..shape.bogies.len() * 2 {
            let mut crossed: Vec<u32> = crossings
                .iter()
                .filter_map(|event| match *event {
                    Event::AxleCrossedNode {
                        train: TrainId(event_train),
                        axle: event_axle,
                        node: NodeId(node),
                    } => (event_train == train && event_axle == axle).then_some(node),
                    _ => None,
                })
                .collect();
            if train == 3 {
                crossed.reverse();
            }
            assert_eq!(crossed, [2, 3, 4], "train {train}, axle {axle}");
        }
    }
}

#[test]
fn a_level_crossing_is_closed_ten_seconds_before_each_train() {
    const PLACE: f64 = 4000.0;
    let track_file = parse(
        "(
            version: 1,
            segments: [(
                id: 1,
                start: (east: 0, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 6000)],
                profile: [Gradient(length: 6000, per_mille: 0)],
            )],
            nodes: [(id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1)))],
        )",
    )
    .unwrap();
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let vehicle_file: VehicleFile =
        read_file(&content.join("vehicles/articulated_test/vehicle.ron")).unwrap();
    // The road goes from west to east, and north is -Z.
    let road = [-8.0, 8.0].map(|east| DVec3::new(east, 0.0, -PLACE));

    for (kilometres_per_hour, direction) in [
        (60.0, Direction::Forward),
        (160.0, Direction::Forward),
        (160.0, Direction::Backward),
    ] {
        let mut world = World::new(Track::new(&track_file).unwrap());
        world.level_crossings = vec![LevelCrossing::new(7, &world.track, road)];
        let crossing_distance = match direction {
            Direction::Forward => PLACE,
            Direction::Backward => 6000.0 - PLACE,
        };
        let origin = match direction {
            Direction::Forward => position(1, 0.0),
            Direction::Backward => position(1, 6000.0),
        };
        let path = Path::find(&world.track, origin, direction, &[]).unwrap();
        let train = Train::new(path, 400.0, &[&vehicle_file]).unwrap();
        let axles = vehicle_file.shape.axle_distances();
        let last_axle = axles.fold(0.0, f64::max);
        world.trains.insert(TrainId(1), train);

        let advance = |world: &mut World, speed: f64| {
            let train = world.trains.get_mut(&TrainId(1)).unwrap();
            train.vehicles[0].speed = speed;
            world.step();
            let front = world.trains[&TrainId(1)].front_distance();
            (front, world.level_crossings[0].state())
        };
        let speed = kilometres_per_hour / 3.6;
        let case = format!("{kilometres_per_hour} km/h, {direction:?}");
        let mut lit_steps = 0;
        let mut closed_steps = 0;
        let (mut front, mut state) = advance(&mut world, speed);
        assert_eq!(state, LevelCrossingState::Open, "{case}");
        while front < crossing_distance {
            lit_steps += u32::from(world.level_crossings[0].are_lights_on());
            closed_steps += u32::from(state == LevelCrossingState::Closed);
            (front, state) = advance(&mut world, speed);
        }
        assert!(closed_steps >= 995, "{case}: {closed_steps} steps");
        assert!(
            (2395..4300).contains(&lit_steps),
            "{case}: {lit_steps} steps"
        );

        while front - last_axle < crossing_distance {
            assert_eq!(state, LevelCrossingState::Closed, "{case}");
            (front, state) = advance(&mut world, speed);
        }
        for _ in 0..5 {
            (_, state) = advance(&mut world, speed);
        }
        assert_eq!(state, LevelCrossingState::Opening, "{case}");
        for _ in 0..700 {
            (_, state) = advance(&mut world, speed);
        }
        assert_eq!(state, LevelCrossingState::Open, "{case}");
        assert!(!world.level_crossings[0].are_lights_on(), "{case}");

        // Far away, then back towards the crossing, and away again before it is reached.
        for _ in 0..2700 {
            advance(&mut world, speed);
        }
        for _ in 0..3000 {
            (front, state) = advance(&mut world, -speed);
            if state == LevelCrossingState::Closed {
                break;
            }
        }
        assert_eq!(state, LevelCrossingState::Closed, "{case}, going back");
        assert!(front - last_axle > crossing_distance, "{case}, going back");
        for _ in 0..800 {
            (_, state) = advance(&mut world, speed);
        }
        assert_eq!(state, LevelCrossingState::Open, "{case}, turning back");
    }
}
