//! A company on the test yard: a lent train, its own locomotive and wagons.

use std::collections::BTreeMap;
use std::path::{Path as FilePath, PathBuf};

use railer_sim::ai_driver::AiDriver;
use railer_sim::day_traffic::{ConsistSize, DayTraffic};
use railer_sim::economy::{self, Supply};
use railer_sim::format::read_file;
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::shop::ShopFile;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{Siding, YardFile};
use railer_sim::mission::{MissionBook, MissionKind};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart, VehicleId};
use railer_sim::trip::ShuntingPlace;
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::names::controls;

const PLAYER: TrainId = TrainId(1);
const RAKE: TrainId = TrainId(2);
const WAGON_COUNT: usize = 4;
const MAXIMUM_SPEED: f64 = 160.0;

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn vehicle(name: &str) -> VehicleFile {
    read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
}

fn test_yard() -> (World, YardFile) {
    let track_file = read_file(&content("routes/test_yard/track.ron")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let yard = read_file(&content("routes/test_yard/yard.ron")).unwrap();
    (world, yard)
}

fn player_start() -> TrainStart {
    TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    }
}

fn train_on(
    world: &World,
    segment: SegmentId,
    front_distance: f64,
    files: &[&VehicleFile],
) -> Train {
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(
        &world.track,
        position(0.0),
        Direction::Forward,
        &[position(front_distance)],
    )
    .unwrap();
    Train::new(path, front_distance, files, &player_start()).unwrap()
}

fn run(world: &mut World, book: &mut MissionBook, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        world.step();
        book.follow(world);
    }
}

fn assert_stands_on(world: &World, id: TrainId, siding: &Siding) {
    let train = &world.trains[&id];
    for vehicle in &train.vehicles {
        for distance in [
            vehicle.front_distance,
            vehicle.front_distance - vehicle.shape.length,
        ] {
            let (position, _) = train.body_path().locate(&world.track, distance);
            assert_eq!(position.segment, siding.segment, "train {}", id.0);
            assert!(
                (siding.start_distance..=siding.end_distance).contains(&position.distance),
                "train {} at {}",
                id.0,
                position.distance
            );
        }
    }
}

#[test]
fn a_service_is_run_with_a_lent_train_and_paid() {
    let shop: ShopFile = read_file(&content("shop.ron")).unwrap();
    assert_eq!(shop.items.len(), 3);
    let services: ServicesFile = read_file(&content("routes/test_yard/services.ron")).unwrap();
    let z27500 = vehicle("z27500");
    let size = ConsistSize {
        length: z27500.shape.length,
        maximum_speed_kilometres_per_hour: MAXIMUM_SPEED,
    };
    let sizes: BTreeMap<String, ConsistSize> = [("z27500_4_cars".to_owned(), size)].into();
    let (mut world, _) = test_yard();
    world.start_seconds = 5.0 * 3600.0 + 52.0 * 60.0;
    let mut day = DayTraffic::new(services, TrafficLevel::Normal, sizes, &world.track);
    world.start_dispatching();
    let mut book = MissionBook::default();
    let mut make_train =
        |_: TrainId, _: &str, path: Path, front_distance: f64, start: &TrainStart| {
            Train::new(path, front_distance, &[&z27500], start)
        };
    day.start(&mut world, &mut make_train);
    let mut step = |world: &mut World, day: &mut DayTraffic, book: &mut MissionBook| {
        world.step();
        day.step(world, &mut make_train);
        book.follow(world);
    };
    step(&mut world, &mut day, &mut book);

    let now = world.clock_seconds();
    let offer = book
        .offers(&world, Some(&day), None, None, &[])
        .into_iter()
        .find(|offer| offer.departure_seconds.unwrap() > now + 300.0 && offer.stop_count > 1)
        .unwrap();
    assert_eq!(offer.supply, Supply::LentTrain);
    assert_eq!(
        offer.price,
        economy::service_price(offer.metres, offer.stop_count)
    );
    let MissionKind::Service { departure } = offer.kind else {
        panic!("not a service");
    };
    book.can_take_lent(&world, &day, &offer).unwrap();
    book.take_lent(&mut world, &mut day, &offer).unwrap();
    assert!(book.can_take_lent(&world, &day, &offer).is_err());
    assert!(book.is_lent());
    assert!(book.offers(&world, Some(&day), None, None, &[]).is_empty());

    let start = loop {
        if let Some(start) = day.lent_start(&world, departure) {
            break start;
        }
        assert!(world.clock_seconds() < offer.departure_seconds.unwrap());
        step(&mut world, &mut day, &mut book);
    };
    let train = Train::new(
        start.trip.path.clone(),
        start.front_distance,
        &[&z27500],
        &player_start(),
    )
    .unwrap();
    world.trains.insert(PLAYER, train);
    world.traffic.kept_trains.insert(PLAYER);
    book.start_lent(&mut world, &mut day, PLAYER, Handling::Easy)
        .unwrap();
    let end = offer.departure_seconds.unwrap() + 3600.0;
    let destination = offer.title.rsplit(" - ").next().unwrap();
    let last_leg = format!("Next stop: {destination}");
    let mut has_turned_round = false;
    while book.done.is_empty() {
        assert!(
            world.clock_seconds() < end,
            "not arrived: {}",
            world.describe_wait(PLAYER)
        );
        step(&mut world, &mut day, &mut book);
        if world.trips.contains_key(&PLAYER) {
            world
                .ai_drivers
                .entry(PLAYER)
                .or_insert_with(|| AiDriver::new(MAXIMUM_SPEED));
        }
        let train = &world.trains[&PLAYER];
        // At an intermediate stop, the driver goes to the other cab and back.
        if !has_turned_round
            && train.speed().abs() < 0.01
            && !train.are_doors_closed()
            && book
                .present_task(&world)
                .is_some_and(|task| task.instruction == last_leg)
        {
            has_turned_round = true;
            world.ai_drivers.remove(&PLAYER);
            world.change_cab(PLAYER, Handling::Easy).unwrap();
            step(&mut world, &mut day, &mut book);
            world.change_cab(PLAYER, Handling::Easy).unwrap();
            step(&mut world, &mut day, &mut book);
            assert!(!world.trips.contains_key(&PLAYER), "asked at once");
            let train = world.trains.get_mut(&PLAYER).unwrap();
            for doors in [controls::DOORS_LEFT, controls::DOORS_RIGHT] {
                train.move_control(doors, 0.0).unwrap();
            }
            for _ in 0..(60.0 / STEP_SECONDS) as u32 {
                step(&mut world, &mut day, &mut book);
            }
            assert!(world.trips.contains_key(&PLAYER), "no way given again");
        }
    }
    assert!(has_turned_round);
    let finished = &book.done[0];
    assert!(!finished.report.is_given_up);
    assert_eq!(finished.report.stops.len(), offer.stop_count);
    assert!(
        finished
            .report
            .stops
            .iter()
            .all(|stop| stop.arrival_seconds.is_some())
    );
    assert_eq!(finished.pay.price, offer.price);
    assert_eq!(finished.pay.share, Supply::LentTrain.share());
    assert_eq!(finished.pay.energy, 0.0);
    assert!(finished.pay.total > 0.0);
}

#[test]
fn a_locomotive_abandons_a_rake_is_left_in_the_depot_and_boarded_again() {
    let (mut world, yard) = test_yard();
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let entry = &yard.standing_trains[0];
    let depot = yard.sidings.iter().find(|s| s.id == entry.siding).unwrap();
    let rake_rear = depot.start_distance + entry.distance;
    let rake_front = rake_rear + WAGON_COUNT as f64 * wagon.shape.length;
    let rake = train_on(&world, depot.segment, rake_front, &[&wagon; WAGON_COUNT]);
    world.add_standing_train(RAKE, rake);
    world.trains.insert(
        PLAYER,
        train_on(&world, SegmentId(238), 700.0, &[&locomotive]),
    );
    world.start_dispatching();
    let mut book = MissionBook::default();
    run(&mut world, &mut book, 1.0);

    let offer = book
        .offers(&world, None, Some(&yard), Some(PLAYER), &[])
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(offer.supply, Supply::Locomotive);
    book.take(
        &mut world,
        None,
        Some(&yard),
        PLAYER,
        &offer,
        Handling::Easy,
    )
    .unwrap();
    let wagons: Vec<VehicleId> = world.trains[&RAKE]
        .vehicles
        .iter()
        .map(|vehicle| vehicle.id.unwrap())
        .collect();
    world
        .relocate_train(PLAYER, depot, rake_rear - 0.2)
        .unwrap();
    run(&mut world, &mut book, 2.0);
    world.couple(PLAYER, RAKE).unwrap();
    run(&mut world, &mut book, 2.0);
    let alone = locomotive.shape.length;
    assert!((book.abandoned_length(&world, PLAYER) - alone).abs() < 0.01);

    book.abandon_all(&mut world, None, Some(&yard), Some(PLAYER));
    run(&mut world, &mut book, 2.0);
    assert!(book.freight.is_empty());
    assert_eq!(world.trains[&PLAYER].vehicles.len(), 1);
    let (&cut, rake) = world.trains.iter().find(|&(&id, _)| id != PLAYER).unwrap();
    let cut_wagons: Vec<VehicleId> = rake.vehicles.iter().map(|v| v.id.unwrap()).collect();
    assert_eq!(cut_wagons, wagons);
    assert!(!rake.has_driver());
    assert_stands_on(&world, cut, depot);

    // Left on the main line, the contract given up: they go back.
    let offer = book
        .offers(&world, None, Some(&yard), Some(PLAYER), &[])
        .into_iter()
        .find(|offer| matches!(offer.kind, MissionKind::Wagons { .. }))
        .unwrap();
    book.take(
        &mut world,
        None,
        Some(&yard),
        PLAYER,
        &offer,
        Handling::Easy,
    )
    .unwrap();
    let main_line = Siding {
        segment: SegmentId(238),
        start_distance: 100.0,
        end_distance: 400.0,
        ..depot.clone()
    };
    world.relocate_train(cut, &main_line, 300.0).unwrap();
    let id = book.freight[0].id;
    book.give_up(&mut world, None, id);
    assert_stands_on(&world, cut, depot);

    let length = world.trains[&PLAYER].length();
    let (siding, front_distance) = world.free_place(&yard, length, true).unwrap();
    assert!(siding.is_depot);
    world
        .relocate_train(PLAYER, &siding, front_distance)
        .unwrap();
    world.leave_train(PLAYER).unwrap();
    run(&mut world, &mut book, 5.0);
    assert!(!world.trains[&PLAYER].has_driver());
    assert_stands_on(&world, PLAYER, &siding);
    world.board_train(PLAYER, Handling::Easy).unwrap();
    run(&mut world, &mut book, 5.0);
    let exit: ShuntingPlace = yard
        .sidings
        .iter()
        .find(|siding| siding.name == "Depot exit")
        .unwrap()
        .into();
    let plan = world.plan_shunting(PLAYER, &exit, 60.0).unwrap();
    world.start_next_trip(PLAYER, plan, Handling::Easy).unwrap();
}

#[test]
fn goods_are_loaded_unloaded_and_paid_in_full() {
    let (mut world, mut yard) = test_yard();
    // The test yard has no two sidings outside its depot.
    for siding in &mut yard.sidings[2..4] {
        siding.is_depot = false;
    }
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let files = [&locomotive, &wagon, &wagon, &wagon, &wagon];
    world
        .trains
        .insert(PLAYER, train_on(&world, SegmentId(238), 700.0, &files));
    world.name_vehicles(PLAYER);
    world.start_dispatching();
    let mut book = MissionBook::default();
    run(&mut world, &mut book, 1.0);
    let offers = book.offers(&world, None, Some(&yard), Some(PLAYER), &[]);
    assert!(offers.is_empty(), "goods offered in wagons of others");

    let wagons = world.trains[&PLAYER].vehicles[1..].iter();
    book.owned_vehicles = wagons.map(|vehicle| vehicle.id.unwrap()).collect();
    let offer = book
        .offers(&world, None, Some(&yard), Some(PLAYER), &[])
        .into_iter()
        .next()
        .unwrap();
    book.take(
        &mut world,
        None,
        Some(&yard),
        PLAYER,
        &offer,
        Handling::Easy,
    )
    .unwrap();
    let MissionKind::Goods { from, to, .. } = offer.kind else {
        panic!("not goods");
    };
    for id in [from, to] {
        let siding = yard.sidings.iter().find(|siding| siding.id == id).unwrap();
        let front_distance = siding.start_distance + world.trains[&PLAYER].length() + 1.0;
        world
            .relocate_train(PLAYER, siding, front_distance)
            .unwrap();
        run(&mut world, &mut book, 20.0);
        let task = book.present_task(&world).unwrap().instruction;
        assert!(task.ends_with("s left"), "{task}");
        run(&mut world, &mut book, 45.0);
    }
    assert!(book.freight.is_empty());
    let finished = &book.done[0];
    assert!(!finished.report.is_given_up);
    assert_eq!(finished.pay.price, offer.price);
    assert_eq!(finished.pay.share, 1.0);
    assert!(finished.pay.total > 0.0);
}
