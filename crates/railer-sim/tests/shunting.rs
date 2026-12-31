//! Wagons fetched from the depot of the test yard and left elsewhere, by a scripted driver.

use std::path::{Path as FilePath, PathBuf};

use glam::DVec3;
use railer_sim::ai_driver::AiDriver;
use railer_sim::format::read_file;
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{Siding, SidingId, YardFile};
use railer_sim::mission::{MissionBook, MissionKind};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{
    BrakeHandle, DrivenBy, Handling, Reverser, SavedTrain, StartState, Train, TrainId, TrainStart,
    VehicleId,
};
use railer_sim::trip::ShuntingPlace;
use railer_sim::world::{Event, STEP_SECONDS, World};
use railer_train::Start;
use railer_train::names::controls;
use railer_train::names::pipes::RELEASED_PIPE_BAR;
use railer_train_parts::simple;

const LOCOMOTIVE: TrainId = TrainId(1);
const WAGONS: TrainId = TrainId(2);
const OTHER_WAGONS: TrainId = TrainId(3);
const CUT_WAGONS: TrainId = TrainId(4);
const OTHER_TRAIN: TrainId = TrainId(5);
const WAGON_COUNT: usize = 4;
const EAST_HALT_SEGMENT: SegmentId = SegmentId(238);
const MAXIMUM_SPEED: f64 = 60.0;
const BRAKING: f64 = 0.3;

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn train_on(
    world: &World,
    segment: SegmentId,
    front_distance: f64,
    vehicle_files: &[&VehicleFile],
) -> Train {
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(
        &world.track,
        position(0.0),
        Direction::Forward,
        &[position(front_distance)],
    )
    .unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    Train::new(path, front_distance, vehicle_files, &start).unwrap()
}

fn vehicle_places(world: &World, id: TrainId) -> Vec<DVec3> {
    let train = &world.trains[&id];
    train
        .vehicles
        .iter()
        .map(|vehicle| {
            let middle = vehicle.front_distance - vehicle.shape.length / 2.0;
            train.body_path().pose_at(&world.track, middle).position
        })
        .collect()
}

thread_local! {
    /// By the locomotive, in kilowatt hours, since the test last set it.
    static ENERGY_USED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// One step, with what must never happen. The book stays empty in the tests without missions.
fn step(world: &mut World, book: &mut MissionBook) {
    world.step();
    book.follow(world);
    if let Some(train) = world.trains.get(&LOCOMOTIVE) {
        let amperes: f64 = train
            .vehicles
            .iter()
            .map(|vehicle| vehicle.systems.output().line_current_amperes)
            .sum();
        let kilowatt_hours = amperes * world.line_voltage_volts * STEP_SECONDS / 3.6e6;
        ENERGY_USED.set(ENERGY_USED.get() + kilowatt_hours.max(0.0));
    }
    for event in &world.events {
        match *event {
            Event::SignalPassed { signal, aspect, .. } => {
                let aspect = world.signalling.aspect_at(aspect);
                assert!(
                    aspect.stop.is_none(),
                    "signal {} passed at {}",
                    signal.0,
                    aspect.name
                );
            }
            Event::SwitchMoved { node, .. } => {
                for (id, train) in &world.trains {
                    let front = train.front_distance();
                    let is_under = train
                        .travel_path()
                        .nodes_between(train.rear_distance(), front)
                        .any(|under| under == node);
                    assert!(!is_under, "switch {} moved under train {}", node.0, id.0);
                }
            }
            _ => {}
        }
    }
}

fn run(world: &mut World, book: &mut MissionBook, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        step(world, book);
    }
}

/// Drives the trip of the locomotive until it stands at its end.
fn drive_to_the_end(world: &mut World, book: &mut MissionBook) {
    let mut power = 0.0_f64;
    for step_index in 0..(1800.0 / STEP_SECONDS) as u32 {
        step(world, book);
        if step_index % 10 != 0 {
            continue;
        }
        let trip = &world.trips[&LOCOMOTIVE];
        // Where the front aims, and how close is close enough.
        let (mut aim, tolerance) = match trip.shunting {
            // Within reach of the couplers.
            Some(end) if end.joins.is_some() => (end.end_distance + 0.7, 0.25),
            Some(end) => (end.end_distance - 1.0, 1.5),
            None => (trip.stops.last().unwrap().end_distance - 3.0, 1.5),
        };
        let train = &world.trains[&LOCOMOTIVE];
        let (front, speed) = (train.front_distance(), train.speed());

        let mut from_distance = front;
        let mut is_held_by_signal = false;
        while let Some((signal, metres)) = world
            .signalling
            .next_signal(train.travel_path(), from_distance)
            && from_distance + metres < aim
        {
            if world.signalling.aspect(signal).stop.is_some() {
                aim = from_distance + metres - 4.0;
                is_held_by_signal = true;
                break;
            }
            from_distance += metres + 0.01;
        }
        let distance = aim - front;
        let is_standing = train
            .vehicles
            .iter()
            .all(|vehicle| vehicle.speed.abs() < 0.01);
        if is_standing && distance <= tolerance && !is_held_by_signal {
            // Left on a slope, it must not roll away.
            let train = world.trains.get_mut(&LOCOMOTIVE).unwrap();
            let mut orders = train.controls();
            orders.power = 0.0;
            orders.brake = BrakeHandle::Apply;
            let _ = train.set_controls(&orders);
            return;
        }

        let limit = trip
            .speed_limit(train.rear_distance(), front)
            .unwrap_or(MAXIMUM_SPEED)
            .min(MAXIMUM_SPEED);
        let mut target = (limit - 3.0) / 3.6;
        for section in &trip.speed_limits {
            if let Some(limit) = section.value
                && section.start_distance > front
            {
                let at_limit = (limit - 3.0) / 3.6;
                let to_limit = section.start_distance - front;
                target = target.min((at_limit * at_limit + 2.0 * BRAKING * to_limit).sqrt());
            }
        }
        let braking_distance = (distance - 3.0 * speed).max(0.0);
        // Creeps up to the aim once the curve is down.
        target = target.min((2.0 * BRAKING * braking_distance).sqrt().max(0.2));

        let pipe_bar = if !world.signalling.may_depart(LOCOMOTIVE) || distance <= 2.0 * speed + 0.05
        {
            power = 0.0;
            3.5
        } else if speed > target + 0.15 {
            power = 0.0;
            RELEASED_PIPE_BAR - (0.4 + 0.5 * (speed - target)).min(1.5)
        } else {
            power = if speed < target - 0.05 {
                (power + 0.005).min(0.6)
            } else {
                0.0
            };
            RELEASED_PIPE_BAR
        };

        let train = world.trains.get_mut(&LOCOMOTIVE).unwrap();
        if train.safety_stop().is_some() && train.position(controls::SAFETY_ISOLATION) == Some(0.0)
        {
            let _ = train.move_control(controls::SAFETY_ISOLATION, 1.0);
        }
        let present_bar = train.leading_vehicle().brake_pipe_bar();
        let mut orders = train.controls();
        orders.power = power;
        orders.reverser = Reverser::Forward;
        orders.pantograph_raised = true;
        orders.line_breaker_closed = true;
        orders.brake = if pipe_bar >= RELEASED_PIPE_BAR || present_bar < pipe_bar - 0.1 {
            BrakeHandle::Release
        } else if present_bar > pipe_bar + 0.1 {
            BrakeHandle::Apply
        } else {
            BrakeHandle::Hold
        };
        let _ = train.set_controls(&orders);
    }
    let train = &world.trains[&LOCOMOTIVE];
    panic!(
        "the end of the trip was not reached: front at {}, speed {}, {}",
        train.front_distance(),
        train.speed(),
        world.describe_wait(LOCOMOTIVE)
    );
}

fn shunt_to(world: &mut World, place: &ShuntingPlace) {
    let plan = world
        .plan_shunting(LOCOMOTIVE, place, MAXIMUM_SPEED)
        .unwrap();
    world
        .start_next_trip(LOCOMOTIVE, plan, Handling::Easy)
        .unwrap();
}

/// Both ends of each vehicle stand on the place.
fn assert_stands_on(world: &World, id: TrainId, place: &ShuntingPlace) {
    let train = &world.trains[&id];
    for vehicle in &train.vehicles {
        for distance in [
            vehicle.front_distance,
            vehicle.front_distance - vehicle.shape.length,
        ] {
            let (position, _) = train.body_path().locate(&world.track, distance);
            assert_eq!(position.segment, place.segment, "train {}", id.0);
            assert!(
                (place.start_distance..=place.end_distance).contains(&position.distance),
                "train {} at {}",
                id.0,
                position.distance
            );
        }
    }
}

// The sidings of the depot open to the east: from one to another, the train goes out as far as "Depot
// exit", then comes back pushing its wagons.
#[test]
fn a_locomotive_takes_wagons_out_of_the_depot_and_leaves_them() {
    let mut book = MissionBook::default();
    let route = "routes/test_yard";
    let track_file = read_file(&content(&format!("{route}/track.ron"))).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let yard: YardFile = read_file(&content(&format!("{route}/yard.ron"))).unwrap();
    let vehicle = |name: &str| -> VehicleFile {
        read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
    };
    let locomotive = vehicle("bb26000");
    let wagon = vehicle("eaos_wagon");

    for (id, entry) in [WAGONS, OTHER_WAGONS]
        .into_iter()
        .zip(&yard.standing_trains)
    {
        let siding: &Siding = yard
            .sidings
            .iter()
            .find(|siding| siding.id == entry.siding)
            .unwrap();
        let wagons = [&wagon; WAGON_COUNT];
        let front_distance =
            siding.start_distance + entry.distance + WAGON_COUNT as f64 * wagon.shape.length;
        let train = train_on(&world, siding.segment, front_distance, &wagons);
        world.add_standing_train(id, train);
    }
    let train = train_on(&world, EAST_HALT_SEGMENT, 700.0, &[&locomotive]);
    world.trains.insert(LOCOMOTIVE, train);
    world.start_dispatching();
    step(&mut world, &mut book);

    let wagon_places = vehicle_places(&world, WAGONS);
    let other_places = vehicle_places(&world, OTHER_WAGONS);
    let depot: ShuntingPlace = (&yard.sidings[0]).into();
    shunt_to(&mut world, &depot);
    let end = world.trips[&LOCOMOTIVE].shunting.unwrap();
    assert_eq!(end.joins, Some(WAGONS));
    drive_to_the_end(&mut world, &mut book);
    run(&mut world, &mut book, 5.0);
    for (before, after) in wagon_places.iter().zip(vehicle_places(&world, WAGONS)) {
        assert!(before.distance(after) < 0.05, "the wagons moved");
    }
    world.couple(LOCOMOTIVE, WAGONS).unwrap();
    // The couplers pull the wagons in.
    run(&mut world, &mut book, 5.0);

    let exit: ShuntingPlace = siding_named(&yard, "Depot exit").into();
    shunt_to(&mut world, &exit);
    assert!(!world.trains[&LOCOMOTIVE].is_pushing());
    drive_to_the_end(&mut world, &mut book);

    let new_siding: ShuntingPlace = siding_named(&yard, "Depot 4").into();
    shunt_to(&mut world, &new_siding);
    assert!(world.trains[&LOCOMOTIVE].is_pushing());
    drive_to_the_end(&mut world, &mut book);
    let after_vehicle = if world.trains[&LOCOMOTIVE].leading_vehicle_index() == 0 {
        0
    } else {
        WAGON_COUNT - 1
    };
    world
        .uncouple(LOCOMOTIVE, after_vehicle, CUT_WAGONS)
        .unwrap();
    run(&mut world, &mut book, 5.0);
    let left_places = vehicle_places(&world, CUT_WAGONS);

    shunt_to(&mut world, &exit);
    drive_to_the_end(&mut world, &mut book);

    assert_eq!(world.trains[&LOCOMOTIVE].vehicles.len(), 1);
    assert_eq!(world.trains[&CUT_WAGONS].vehicles.len(), WAGON_COUNT);
    assert_stands_on(&world, LOCOMOTIVE, &exit);
    assert_stands_on(&world, CUT_WAGONS, &new_siding);
    for (places, id) in [(left_places, CUT_WAGONS), (other_places, OTHER_WAGONS)] {
        for (before, after) in places.iter().zip(vehicle_places(&world, id)) {
            assert!(before.distance(after) < 0.05, "train {} moved", id.0);
        }
    }
}

/// The way out of the depot ends on the main line, where another train is due later. On the
/// real line: a train holds its way 5 km ahead.
#[test]
fn shunting_goes_before_a_train_due_later() {
    let mut book = MissionBook::default();
    let route = "routes/avignon_narbonne";
    let track_file = read_file(&content(&format!("{route}/track.ron"))).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let yard: YardFile = read_file(&content(&format!("{route}/yard.ron"))).unwrap();
    let vehicle = |name: &str| -> VehicleFile {
        read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
    };
    let (locomotive, z27500) = (vehicle("bb26000"), vehicle("z27500"));
    let siding = siding_named(&yard, "Nîmes depot 1");
    let train = train_on(
        &world,
        siding.segment,
        siding.end_distance - 5.0,
        &[&locomotive],
    );
    world.trains.insert(LOCOMOTIVE, train);
    let platform_of = |station: &str| {
        let mut platforms = world.track.platforms().iter();
        let platform = platforms.find(|platform| platform.station == station);
        platform.unwrap().clone()
    };
    let far_station = platform_of("Gallargues");
    let destinations = world.track.platforms().iter();
    let destinations = destinations
        .filter(|platform| platform.station == "Nîmes-Pont-du-Gard")
        .map(|platform| platform.id)
        .collect();
    let other = train_on(
        &world,
        far_station.segment,
        far_station.end_distance - 5.0,
        &[&z27500],
    );
    world.trains.insert(OTHER_TRAIN, other);
    world.ai_drivers.insert(OTHER_TRAIN, AiDriver::new(160.0));
    world.start_dispatching();
    step(&mut world, &mut book);
    let begin = world.clock_seconds();
    world
        .request_next_trip(OTHER_TRAIN, destinations, Vec::new(), 160.0, begin)
        .unwrap();
    run(&mut world, &mut book, 5.0);
    world.traffic.take_answer(OTHER_TRAIN).unwrap().unwrap();

    let exit: ShuntingPlace = siding_named(&yard, "Nîmes depot exit").into();
    shunt_to(&mut world, &exit);
    drive_to_the_end(&mut world, &mut book);
    assert!(world.clock_seconds() < begin + 400.0, "it did not go first");

    // It stays there well after the other train was due, which waits without being in the way.
    run(&mut world, &mut book, 1200.0);
    assert!(!world.ai_drivers[&OTHER_TRAIN].has_finished());
    let new_siding: ShuntingPlace = siding_named(&yard, "Nîmes depot 4").into();
    shunt_to(&mut world, &new_siding);
    drive_to_the_end(&mut world, &mut book);
    run(&mut world, &mut book, 900.0);
    assert!(world.ai_drivers[&OTHER_TRAIN].has_finished());
}

fn siding_named<'a>(yard: &'a YardFile, name: &str) -> &'a Siding {
    yard.sidings
        .iter()
        .find(|siding| siding.name == name)
        .unwrap()
}

fn holds(world: &World, id: TrainId, wagons: &[VehicleId]) -> bool {
    world.trains[&id]
        .vehicles
        .iter()
        .any(|vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id)))
}

/// Cuts this rake, at the far end of the train from its locomotive, and numbers it `new_id`.
fn cut_off(world: &mut World, wagons: &[VehicleId], new_id: TrainId) {
    let vehicles = &world.trains[&LOCOMOTIVE].vehicles;
    let is_of_the_rake = |id: Option<VehicleId>| id.is_some_and(|id| wagons.contains(&id));
    let first = vehicles
        .iter()
        .position(|vehicle| is_of_the_rake(vehicle.id))
        .unwrap();
    let after_vehicle = if first == 0 {
        wagons.len() - 1
    } else {
        first - 1
    };
    world.uncouple(LOCOMOTIVE, after_vehicle, new_id).unwrap();
}

/// From the depot with both rakes: a wrong delivery first, then each one on its siding.
fn deliver(
    world: &mut World,
    book: &mut MissionBook,
    yard: &YardFile,
    contracts: &[(SidingId, Vec<VehicleId>); 2],
) {
    let [(first_to, first), (second_to, second)] = contracts;
    let place = |id: SidingId| -> ShuntingPlace {
        yard.sidings
            .iter()
            .find(|siding| siding.id == id)
            .unwrap()
            .into()
    };
    let exit: ShuntingPlace = siding_named(yard, "Depot exit").into();
    // The second rake is at the far end: it is left where the first one belongs, or elsewhere.
    let wrong = if first_to != second_to {
        *first_to
    } else {
        siding_named(yard, "Depot 6").id
    };
    assert_ne!(wrong, *second_to);
    shunt_to(world, &exit);
    drive_to_the_end(world, book);
    shunt_to(world, &place(wrong));
    drive_to_the_end(world, book);
    cut_off(world, second, CUT_WAGONS);
    run(world, book, 5.0);
    assert!(book.done.is_empty(), "the wrong rake finished a mission");
    world.couple(LOCOMOTIVE, CUT_WAGONS).unwrap();
    run(world, book, 5.0);

    shunt_to(world, &exit);
    drive_to_the_end(world, book);
    shunt_to(world, &place(*second_to));
    drive_to_the_end(world, book);
    cut_off(world, second, CUT_WAGONS);
    run(world, book, 5.0);
    assert_eq!(book.done.len(), 1);
    assert!(!holds(world, LOCOMOTIVE, second));

    shunt_to(world, &exit);
    drive_to_the_end(world, book);
    shunt_to(world, &place(*first_to));
    drive_to_the_end(world, book);
    cut_off(world, first, OTHER_TRAIN);
    run(world, book, 5.0);
    assert_eq!(book.done.len(), 2);
    assert!(book.freight.is_empty());
}

#[test]
fn two_contracts_are_pulled_together_and_give_two_reports() {
    let route = "routes/test_yard";
    let track_file = read_file(&content(&format!("{route}/track.ron"))).unwrap();
    let rules: SignallingFile = read_file(&content("signalling/france.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules.clone());
    let yard: YardFile = read_file(&content(&format!("{route}/yard.ron"))).unwrap();
    let vehicle = |name: &str| -> VehicleFile {
        read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
    };
    let locomotive = vehicle("bb26000");
    let wagon = vehicle("eaos_wagon");
    for (id, entry) in [WAGONS, OTHER_WAGONS]
        .into_iter()
        .zip(&yard.standing_trains)
    {
        let siding = yard
            .sidings
            .iter()
            .find(|siding| siding.id == entry.siding)
            .unwrap();
        let front_distance =
            siding.start_distance + entry.distance + WAGON_COUNT as f64 * wagon.shape.length;
        let train = train_on(
            &world,
            siding.segment,
            front_distance,
            &[&wagon; WAGON_COUNT],
        );
        world.add_standing_train(id, train);
    }
    let train = train_on(&world, EAST_HALT_SEGMENT, 700.0, &[&locomotive]);
    world.trains.insert(LOCOMOTIVE, train);
    world.start_dispatching();
    let mut book = MissionBook::default();
    step(&mut world, &mut book);

    let contracts = [WAGONS, OTHER_WAGONS].map(|rake| {
        let ids: Vec<VehicleId> = world.trains[&rake]
            .vehicles
            .iter()
            .map(|vehicle| vehicle.id.unwrap())
            .collect();
        let offer = book
            .offers(&world, None, Some(&yard), Some(LOCOMOTIVE), &[])
            .into_iter()
            .find(
                |offer| matches!(&offer.kind, MissionKind::Wagons { wagons, .. } if *wagons == ids),
            )
            .unwrap();
        book.take(
            &mut world,
            None,
            Some(&yard),
            LOCOMOTIVE,
            &offer,
            Handling::Easy,
        )
        .unwrap();
        let MissionKind::Wagons { to, wagons, .. } = offer.kind else {
            unreachable!();
        };
        (to, wagons)
    });
    assert_eq!(book.freight.len(), 2);

    for rake in [WAGONS, OTHER_WAGONS] {
        let siding = yard
            .standing_trains
            .get(usize::from(rake == OTHER_WAGONS))
            .unwrap()
            .siding;
        let place: ShuntingPlace = yard
            .sidings
            .iter()
            .find(|known| known.id == siding)
            .unwrap()
            .into();
        shunt_to(&mut world, &place);
        drive_to_the_end(&mut world, &mut book);
        run(&mut world, &mut book, 5.0);
        world.couple(LOCOMOTIVE, rake).unwrap();
        run(&mut world, &mut book, 5.0);
        if rake == WAGONS {
            ENERGY_USED.set(0.0);
            shunt_to(&mut world, &siding_named(&yard, "Depot exit").into());
            drive_to_the_end(&mut world, &mut book);
        }
    }

    // Saved in the middle: both go on the same.
    let bytes = postcard::to_allocvec(&(world.save(), &book)).unwrap();
    let (saved, mut restored_book): (_, MissionBook) = postcard::from_bytes(&bytes).unwrap();
    let mut restore_train = |id: TrainId, train: SavedTrain, warnings: &mut Vec<String>| {
        let files: Vec<&VehicleFile> = world.trains[&id]
            .vehicles
            .iter()
            .map(|vehicle| {
                if vehicle.cabs.is_empty() {
                    &wagon
                } else {
                    &locomotive
                }
            })
            .collect();
        let create = |index: usize, start: &Start| {
            Ok(simple::create(&files[index].simple_settings(), start))
        };
        Train::from_saved(train, &files, &create, warnings)
    };
    let mut restored = World::from_saved(
        (*world.track).clone(),
        Some(rules),
        saved,
        &mut restore_train,
        &mut Vec::new(),
    )
    .unwrap();

    deliver(&mut world, &mut book, &yard, &contracts);
    // Pulled together, they share the energy instead of each paying all of it.
    let charged: f64 = book
        .done
        .iter()
        .map(|finished| finished.report.energy_used_kilowatt_hours)
        .sum();
    let used = ENERGY_USED.get();
    assert!(
        charged > 0.0 && charged <= used * 1.01,
        "{charged} of {used}"
    );
    deliver(&mut restored, &mut restored_book, &yard, &contracts);
    for finished in &book.done {
        assert!(!finished.report.is_given_up);
        assert!(finished.report.metres_run > 100.0);
    }
    assert_eq!(
        format!("{:?}", book.done),
        format!("{:?}", restored_book.done)
    );
}
