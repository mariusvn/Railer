//! Services taken by the player on the test yard, one after the other in the same world.

use std::collections::BTreeMap;
use std::path::{Path as FilePath, PathBuf};

use railer_sim::ai_driver::AiDriver;
use railer_sim::day_traffic::{ConsistSize, DayTraffic};
use railer_sim::format::read_file;
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::{PlatformId, SegmentId};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::mission::{MissionBook, MissionOffer};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, SavedTrain, StartState, Train, TrainId, TrainStart};
use railer_sim::trip::{PlatformCall, Trip};
use railer_sim::world::World;
use railer_train::Start;
use railer_train_parts::simple;

const PLAYER: TrainId = TrainId(1);
const MAXIMUM_SPEED: f64 = 160.0;

struct Game {
    world: World,
    day: DayTraffic,
    book: MissionBook,
}

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

impl Game {
    fn step(&mut self, vehicle: &VehicleFile) -> bool {
        self.world.step();
        self.day
            .step(&mut self.world, &mut |_, _, path, front_distance, start| {
                Train::new(path, front_distance, &[vehicle], start)
            });
        self.book.follow(&mut self.world).is_some()
    }

    fn run_until(&mut self, vehicle: &VehicleFile, seconds: f64, is_done: impl Fn(&Self) -> bool) {
        let end = self.world.clock_seconds() + seconds;
        while !is_done(self) {
            assert!(
                self.world.clock_seconds() < end,
                "nothing came at {}: {}",
                self.world.clock_seconds(),
                self.world.describe_wait(PLAYER)
            );
            self.step(vehicle);
        }
    }

    fn offers(&self) -> Vec<MissionOffer> {
        let consists = ["z27500_4_cars".to_owned()];
        self.book
            .offers(&self.world, Some(&self.day), None, PLAYER, &consists)
    }

    fn take(&mut self, offer: &MissionOffer) {
        self.book
            .take(
                &mut self.world,
                Some(&mut self.day),
                None,
                PLAYER,
                offer,
                Handling::Easy,
            )
            .unwrap();
    }

    /// Through bytes, as a save file would.
    fn saved_and_restored(
        &self,
        rules: SignallingFile,
        vehicle: &VehicleFile,
        sizes: BTreeMap<String, ConsistSize>,
    ) -> Self {
        let bytes =
            postcard::to_allocvec(&(self.world.save(), self.day.save(), &self.book)).unwrap();
        let (world, day, book): (_, _, MissionBook) = postcard::from_bytes(&bytes).unwrap();
        let mut restore_train = |_: TrainId, saved: SavedTrain, warnings: &mut Vec<String>| {
            let create =
                |_: usize, start: &Start| Ok(simple::create(&vehicle.simple_settings(), start));
            Train::from_saved(saved, &[vehicle], &create, warnings)
        };
        let world = World::from_saved(
            (*self.world.track).clone(),
            Some(rules),
            world,
            &mut restore_train,
            &mut Vec::new(),
        )
        .unwrap();
        let day = DayTraffic::from_saved(day, sizes, &world.track);
        Self { world, day, book }
    }
}

#[test]
fn services_are_taken_one_after_the_other_in_the_same_world() {
    let route = "routes/test_yard";
    let track_file = read_file(&content(&format!("{route}/track.ron"))).unwrap();
    let services: ServicesFile = read_file(&content(&format!("{route}/services.ron"))).unwrap();
    let rules: SignallingFile = read_file(&content("signalling/france.ron")).unwrap();
    let z27500: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let size = ConsistSize {
        length: z27500.shape.length,
        maximum_speed_kilometres_per_hour: MAXIMUM_SPEED,
    };
    let sizes: BTreeMap<String, ConsistSize> = [("z27500_4_cars".to_owned(), size)].into();

    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules.clone());
    world.start_seconds = 5.0 * 3600.0 + 52.0 * 60.0;
    let day = DayTraffic::new(services, TrafficLevel::Normal, sizes.clone(), &world.track);
    world.start_dispatching();
    let mut game = Game {
        world,
        day,
        book: MissionBook::default(),
    };
    game.day
        .start(&mut game.world, &mut |_, _, path, front_distance, start| {
            Train::new(path, front_distance, &[&z27500], start)
        });
    let first_name = "East halt - Saint-Césaire 06:00";
    game.run_until(&z27500, 60.0, |game| {
        game.day
            .trains
            .values()
            .any(|train| train.name == first_name)
    });
    let holder = *game
        .day
        .trains
        .iter()
        .find(|(_, train)| train.name == first_name)
        .unwrap()
        .0;

    // The player stands at the other platform of the East halt.
    let holder_train = &game.world.trains[&holder];
    let (place, _) = holder_train
        .travel_path()
        .locate(&game.world.track, holder_train.front_distance());
    let (segment, front_distance) = if place.segment == SegmentId(238) {
        (SegmentId(227), 2240.0)
    } else {
        (SegmentId(238), 740.0)
    };
    // Trains in sight of the player stay.
    game.world.traffic.viewer = Some(
        game.world
            .track
            .segment(segment)
            .unwrap()
            .pose_at(front_distance)
            .position,
    );
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(
        &game.world.track,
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
    let train = Train::new(path, front_distance, &[&z27500], &start).unwrap();
    game.world.trains.insert(PLAYER, train);
    game.world.traffic.kept_trains.insert(PLAYER);
    game.world
        .ai_drivers
        .insert(PLAYER, AiDriver::new(MAXIMUM_SPEED));
    game.step(&z27500);

    let offer = game.offers().remove(0);
    assert_eq!(offer.takes_over, Some(holder));
    game.take(&offer);
    assert!(game.world.trains.contains_key(&holder));
    assert!(!game.world.trips.contains_key(&holder));

    // Saved on the way: both go on the same.
    game.run_until(&z27500, 900.0, |game| {
        game.world.trains[&PLAYER].speed() > 5.0
    });
    let mut restored = game.saved_and_restored(rules, &z27500, sizes);
    for game in [&mut game, &mut restored] {
        game.run_until(&z27500, 1500.0, |game| {
            game.book.current.is_none() && game.world.ai_drivers[&PLAYER].has_finished()
        });
    }
    let report = &game.book.done[0].report;
    assert_eq!(report.destination, "Saint-Césaire");
    assert!(!report.is_given_up);
    assert!(
        report
            .stops
            .iter()
            .all(|stop| stop.planned_arrival_seconds.is_some())
    );
    assert_eq!(
        format!("{report:?}"),
        format!("{:?}", restored.book.done[0].report)
    );
    game.world.ai_drivers.remove(&PLAYER);

    // A second one in the same world, given back before it leaves.
    let second = game.offers().remove(0);
    game.take(&second);
    game.book.give_up(&mut game.world, Some(&mut game.day));
    assert_eq!(game.book.done.len(), 1);
    let again = game.offers().remove(0);
    assert_eq!(again.kind, second.kind);
    assert_eq!(again.takes_over, None);

    // Taken and never left: the way is given back, the mission goes on.
    game.take(&again);
    game.run_until(&z27500, 3600.0, |game| {
        game.world.trips.contains_key(&PLAYER)
    });
    game.run_until(&z27500, 900.0, |game| {
        !game.world.trips.contains_key(&PLAYER)
    });
    assert!(game.world.clock_seconds() >= again.departure_seconds.unwrap() + 300.0);
    assert!(game.book.current.is_some());

    // The train whose departure was taken went on with another one.
    assert_ne!(game.day.trains[&holder].name, first_name);
}

/// The player leaves the first trip for a service that goes later: a train is due at the same platform
/// meanwhile.
#[test]
fn a_train_due_at_the_platform_of_the_player_goes_to_another_one() {
    for is_due_already in [true, false] {
        leave_the_first_trip(is_due_already);
    }
}

fn leave_the_first_trip(is_train_due_already: bool) {
    let route = "routes/test_yard";
    let track_file = read_file(&content(&format!("{route}/track.ron"))).unwrap();
    let services: ServicesFile = read_file(&content(&format!("{route}/services.ron"))).unwrap();
    let rules: SignallingFile = read_file(&content("signalling/france.ron")).unwrap();
    let z27500: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let size = ConsistSize {
        length: z27500.shape.length,
        maximum_speed_kilometres_per_hour: MAXIMUM_SPEED,
    };
    let sizes: BTreeMap<String, ConsistSize> = [("z27500_4_cars".to_owned(), size)].into();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    world.start_seconds = 8.75 * 3600.0;

    // From East halt, track 2, to Nîmes.
    let calls = [107, 71].map(|platform| PlatformCall {
        platform: PlatformId(platform),
        is_stop: true,
    });
    let trip = Trip::find(&world.track, &calls, z27500.shape.length).unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    let front_distance = trip.start_distance().unwrap();
    let train = Train::new(trip.path.clone(), front_distance, &[&z27500], &start).unwrap();
    world.trains.insert(PLAYER, train);
    world.trips.insert(PLAYER, trip);
    world.traffic.kept_trains.insert(PLAYER);
    let day = DayTraffic::new(services, TrafficLevel::Normal, sizes, &world.track);
    world.start_dispatching();
    world.plan_current_trip(PLAYER, MAXIMUM_SPEED).unwrap();
    let mut game = Game {
        world,
        day,
        book: MissionBook::default(),
    };
    game.day
        .start(&mut game.world, &mut |_, _, path, front_distance, start| {
            Train::new(path, front_distance, &[&z27500], start)
        });

    if is_train_due_already {
        game.run_until(&z27500, 60.0, |game| !game.day.trains.is_empty());
    }
    let offer = game.offers().remove(0);
    game.take(&offer);
    game.world
        .ai_drivers
        .insert(PLAYER, AiDriver::new(MAXIMUM_SPEED));
    game.run_until(&z27500, 2400.0, |game| !game.book.done.is_empty());
    assert!(!game.book.done[0].report.is_given_up);
    assert!(game.world.traffic.removed_trains.is_empty());
    let due = game
        .day
        .trains
        .values()
        .any(|train| train.name == "Saint-Césaire - East halt 08:45");
    assert!(!due, "the train due at the same platform never arrived");
}
