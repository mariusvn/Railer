use std::path::Path as FilePath;

use crate::format::read_file;
use crate::format::track::{NodeId, SegmentId};
use crate::format::vehicle::VehicleFile;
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
