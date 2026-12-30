use std::path::Path as FilePath;

use glam::DVec3;
use railer_train::names::pipes::BRAKE_PIPE;
use railer_train::names::{controls, values};
use railer_train::{
    CONTRACT_VERSION, CreatedVehicle, PipeDeclaration, PipeFlow, StepInput, StepOutput,
    TracksideMessage, VehicleDeclaration, VehicleSimulation, WheelGroup,
};

use crate::format::track::{NodeId, SegmentId};
use crate::format::vehicle::VehicleFile;
use crate::format::{parse, read_file};
use crate::level_crossing::{LevelCrossing, LevelCrossingState};
use crate::track::{Direction, Path, Track, TrackPosition};
use crate::train::{
    DrivenBy, Handling, Reverser, StartState, Train, TrainId, TrainStart, VehicleSystems,
};
use crate::world::{Event, STEP_SECONDS, World};

const COLD: TrainStart = TrainStart {
    driven_by: DrivenBy::Player,
    state: StartState::Cold,
    handling: Handling::Manual,
    speed: 0.0,
    is_service_brake_applied: false,
};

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
    let track = Track::new(&read_file(&track_file).unwrap()).unwrap();
    let speed = 400.0 / 3.6;
    let vehicle_file: VehicleFile =
        read_file(&content.join("vehicles/articulated_test/vehicle.ron")).unwrap();
    let shape = &vehicle_file.shape;

    // One train by each branch, and a third one rolling backwards. Each in its own world: they would
    // hit one another.
    for (branch, front_distance, speed) in [(2, 60.0, speed), (3, 60.0, speed), (3, 1700.0, -speed)]
    {
        let mut world = World::new(track.clone());
        let path = Path::find(
            &world.track,
            position(1, 0.0),
            Direction::Forward,
            &[position(branch, 100.0), position(5, 0.0)],
        )
        .unwrap();
        let train = Train::new(path, front_distance, &[&vehicle_file], &COLD).unwrap();
        world.trains.insert(TrainId(1), train);

        let mut crossings = Vec::new();
        for _ in 0..1450 {
            world.trains.get_mut(&TrainId(1)).unwrap().vehicles[0].speed = speed;
            world.step();
            crossings.extend(world.events.iter().copied());
            let train = &world.trains[&TrainId(1)];
            let vehicle = &train.vehicles[0];
            let place = |progress| {
                vehicle.shape.place(
                    &world.track,
                    train.body_path(),
                    vehicle.interpolated_front_distance(progress),
                )
            };
            for (before, after) in place(0.0).bodies.iter().zip(place(1.0).bodies) {
                let movement = after.position.distance(before.position);
                assert!(
                    (movement - speed.abs() * STEP_SECONDS).abs() < 0.01,
                    "{movement}"
                );
                assert!(before.orientation.angle_between(after.orientation) < 0.004);
            }
        }

        for axle in 0..shape.bogies.len() * 2 {
            let mut crossed: Vec<u32> = crossings
                .iter()
                .filter_map(|event| match *event {
                    Event::AxleCrossedNode {
                        axle: event_axle,
                        node: NodeId(node),
                        ..
                    } => (event_axle == axle).then_some(node),
                    _ => None,
                })
                .collect();
            if speed < 0.0 {
                crossed.reverse();
            }
            assert_eq!(
                crossed,
                [2, 3, 4],
                "branch {branch}, speed {speed}, axle {axle}"
            );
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
        let train = Train::new(path, 400.0, &[&vehicle_file], &COLD).unwrap();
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

struct NanTrain;

impl VehicleSimulation for NanTrain {
    fn step(&mut self, _input: &StepInput, output: &mut StepOutput) {
        output.wheels[0].driving_newtons = f64::NAN;
    }
}

#[test]
fn a_vehicle_whose_simulation_fails_stops_and_stays_on_its_path() {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let track_file = content.join("routes/test_route/track.ron");
    let mut world = World::new(Track::new(&read_file(&track_file).unwrap()).unwrap());
    let vehicle_file: VehicleFile =
        read_file(&content.join("vehicles/z27500/vehicle.ron")).unwrap();
    let path = Path::find(
        &world.track,
        position(1, 0.0),
        Direction::Forward,
        &[position(2, 100.0), position(5, 0.0)],
    )
    .unwrap();
    let start = TrainStart {
        state: StartState::Ready,
        speed: 10.0,
        ..COLD
    };
    let mut train = Train::new(path, 100.0, &[&vehicle_file], &start).unwrap();
    train.vehicles[0].systems = VehicleSystems::new(CreatedVehicle {
        declaration: VehicleDeclaration {
            contract_version: CONTRACT_VERSION,
            wheel_groups: vec![WheelGroup { mass_share: 1.0 }],
            ..VehicleDeclaration::default()
        },
        simulation: Box::new(NanTrain),
        values: Vec::new(),
        train_lines: Vec::new(),
    })
    .unwrap();
    world.trains.insert(TrainId(1), train);

    for _ in 0..2_000 {
        world.step();
        assert!(world.trains[&TrainId(1)].front_distance().is_finite());
    }
    let vehicle = &world.trains[&TrainId(1)].vehicles[0];
    assert!(vehicle.systems.failure().is_some());
    assert_eq!(vehicle.speed, 0.0);
}

/// Forty kilometres of straight and level track, with a train that is ready to leave.
fn world_with_ready_train(vehicle_files: &[&VehicleFile]) -> World {
    let track_file = parse(
        "(
            version: 1,
            segments: [(
                id: 1,
                start: (east: 0, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 40000)],
                profile: [Gradient(length: 40000, per_mille: 0)],
            )],
            nodes: [(id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1)))],
        )",
    )
    .unwrap();
    let mut world = World::new(Track::new(&track_file).unwrap());
    let path = Path::find(&world.track, position(1, 0.0), Direction::Forward, &[]).unwrap();
    let start = TrainStart {
        state: StartState::Ready,
        handling: Handling::Easy,
        ..COLD
    };
    let train = Train::new(path, 1000.0, vehicle_files, &start).unwrap();
    world.trains.insert(TrainId(1), train);
    world
}

fn run(world: &mut World, seconds: u32) {
    for _ in 0..seconds * 100 {
        world.step();
    }
}

struct OpenPipe;

impl VehicleSimulation for OpenPipe {
    fn step(&mut self, _input: &StepInput, output: &mut StepOutput) {
        output.pipe_flows[0] = PipeFlow {
            source_bar: 0.0,
            rate_per_second: 100.0,
        };
    }
}

#[test]
fn the_last_vehicle_can_brake_the_first_one() {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let locomotive: VehicleFile = read_file(&content.join("vehicles/z27500/vehicle.ron")).unwrap();
    let wagon: VehicleFile = read_file(&content.join("vehicles/eaos_wagon/vehicle.ron")).unwrap();
    let mut vehicle_files = vec![&wagon; 6];
    vehicle_files[0] = &locomotive;
    let mut world = world_with_ready_train(&vehicle_files);
    world.trains.get_mut(&TrainId(1)).unwrap().vehicles[5].systems =
        VehicleSystems::new(CreatedVehicle {
            declaration: VehicleDeclaration {
                contract_version: CONTRACT_VERSION,
                wheel_groups: vec![WheelGroup { mass_share: 1.0 }],
                pipes: vec![PipeDeclaration {
                    name: BRAKE_PIPE.to_owned(),
                    volume_litres: 12.0,
                }],
                ..VehicleDeclaration::default()
            },
            simulation: Box::new(OpenPipe),
            values: Vec::new(),
            train_lines: Vec::new(),
        })
        .unwrap();

    run(&mut world, 20);
    let leading = &world.trains[&TrainId(1)].vehicles[0];
    assert!(
        leading.brake_pipe_bar() < 4.5,
        "{}",
        leading.brake_pipe_bar()
    );
    assert!(leading.number(values::TRAILER_CYLINDER_BAR) > Some(0.38));
}

#[test]
fn a_coupled_unit_pulls_and_stops_pulling_with_the_leading_one() {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let unit: VehicleFile = read_file(&content.join("vehicles/z27500/vehicle.ron")).unwrap();
    let mut world = world_with_ready_train(&[&unit, &unit]);
    let effort = |world: &World| {
        world.trains[&TrainId(1)].vehicles[1].number(values::TRACTION_EFFORT_NEWTONS)
    };
    let move_control = |world: &mut World, control: &str, position: f64| {
        let train = world.trains.get_mut(&TrainId(1)).unwrap();
        train.move_control(control, position).unwrap();
    };

    move_control(&mut world, controls::DOORS_LEFT, 1.0);
    run(&mut world, 1);
    let train = world.trains.get_mut(&TrainId(1)).unwrap();
    let mut driving = train.controls();
    driving.power = 1.0;
    driving.reverser = Reverser::Forward;
    train.set_controls(&driving).unwrap();
    run(&mut world, 3);
    assert_eq!(effort(&world), Some(0.0));
    move_control(&mut world, controls::DOORS_LEFT, 0.0);
    run(&mut world, 10);
    assert!(effort(&world) > Some(0.0));

    world.trains.get_mut(&TrainId(1)).unwrap().vehicles[0]
        .systems
        .receive(&TracksideMessage::Crocodile {
            is_signal_closed: true,
        });
    run(&mut world, 6);
    assert!(world.trains[&TrainId(1)].is_stopped_by_safety_systems());
    assert_eq!(effort(&world), Some(0.0));
}
