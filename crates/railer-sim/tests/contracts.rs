//! The contracts of a career, and what damages a load.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::contracts::{ContractBook, ContractId, ContractKind, usual_tracks};
use railer_sim::economy;
use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::track::{SegmentId, TrackFile};
use railer_sim::format::vehicle::{VehicleFile, WagonLoad};
use railer_sim::format::yard::{Siding, YardFile};
use railer_sim::goods::Goods;
use railer_sim::load_condition::{LossCause, side_force};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::{Event, World};

const PLAYER: TrainId = TrainId(1);
const RAKE: TrainId = TrainId(2);
const LEFT: TrainId = TrainId(3);

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn vehicle(name: &str) -> VehicleFile {
    read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
}

fn train_on(world: &World, segment: SegmentId, front: f64, files: &[&VehicleFile]) -> Train {
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(
        &world.track,
        position(0.0),
        Direction::Forward,
        &[position(front)],
    )
    .unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    Train::new(path, front, files, &start).unwrap()
}

struct Game {
    world: World,
    yard: YardFile,
    book: ContractBook,
    id: ContractId,
    to: Siding,
}

impl Game {
    /// A contract to move the four wagons of the first depot track, the locomotive coupled to them.
    fn coupled() -> Self {
        Self::coupled_with(None, true)
    }

    fn coupled_with(goods: Option<Goods>, stays_in_the_yard: bool) -> Self {
        let track_file: TrackFile = read_track(&content("routes/test_yard")).unwrap();
        let mut world = World::new(Track::new(&track_file).unwrap());
        let mut yard: YardFile = read_file(&content("routes/test_yard/yard.ron")).unwrap();
        if !stays_in_the_yard {
            for siding in &mut yard.sidings[1..] {
                siding.name = format!("Elsewhere {}", siding.id.0);
            }
        }
        let (locomotive, mut wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
        wagon.loads.push(WagonLoad {
            goods: Goods::Fruit,
            kilograms: 30_000.0,
            nodes: Vec::new(),
        });
        wagon.goods = goods;
        let entry = &yard.standing_trains[0];
        let depot = yard.sidings.iter().find(|s| s.id == entry.siding).unwrap();
        let rear = depot.start_distance + entry.distance;
        let rake = train_on(
            &world,
            depot.segment,
            rear + 4.0 * wagon.shape.length,
            &[&wagon; 4],
        );
        world.add_standing_train(RAKE, rake);
        let loco = train_on(&world, SegmentId(238), 700.0, &[&locomotive]);
        world.trains.insert(PLAYER, loco);

        let mut book = ContractBook::default();
        let offers = book.offers(&world, Some(&yard), None, Some(PLAYER), None);
        let offer = offers.first().unwrap();
        let ContractKind::Freight { to, ref wagons, .. } = offer.kind else {
            panic!("not a freight contract");
        };
        assert_eq!(wagons.len(), 4);
        let to = yard.sidings.iter().find(|s| s.id == to).unwrap().clone();
        let id = book.take(&world, Some(&yard), offer).unwrap();
        assert!(
            !book
                .missing(&world, Some(&yard), Some(PLAYER), id)
                .is_empty()
        );

        world.relocate_train(PLAYER, depot, rear - 0.2).unwrap();
        world.couple(PLAYER, RAKE).unwrap();
        Self {
            world,
            yard,
            book,
            id,
            to,
        }
    }

    fn follow(&mut self, steps: usize) {
        for _ in 0..steps {
            self.book
                .follow(&self.world, Some(&self.yard), Some(PLAYER));
        }
    }

    fn set(&mut self, speed: f64, pipe_bar: f64) {
        for vehicle in &mut self.world.trains.get_mut(&PLAYER).unwrap().vehicles {
            vehicle.speed = speed;
            vehicle.pipes_bar.fill(pipe_bar);
        }
    }

    fn condition(&self) -> f64 {
        self.book.accepted[0].condition.share
    }

    fn bring_and_uncouple(&mut self) {
        let only_there = YardFile {
            version: 1,
            sidings: vec![self.to.clone()],
            standing_trains: Vec::new(),
        };
        let length = self.world.trains[&PLAYER].length();
        let (siding, front) = self
            .world
            .free_place_ignoring(&only_there, length, false, &[PLAYER])
            .unwrap();
        self.world.relocate_train(PLAYER, &siding, front).unwrap();
        let vehicles = &self.world.trains[&PLAYER].vehicles;
        let after = if vehicles[0].cabs.is_empty() {
            vehicles.len() - 2
        } else {
            0
        };
        self.world.uncouple(PLAYER, after, LEFT).unwrap();
    }
}

#[test]
fn wagons_are_brought_uncoupled_and_paid() {
    let mut game = Game::coupled();
    let missing = game
        .book
        .missing(&game.world, Some(&game.yard), Some(PLAYER), game.id);
    assert!(
        missing[0].contains("still coupled to your train"),
        "{missing:?}"
    );

    game.bring_and_uncouple();
    game.follow(100);
    game.book
        .hand_in(&mut game.world, Some(&game.yard), Some(PLAYER), game.id)
        .unwrap();
    let done = &game.book.done[0];
    assert_eq!((done.condition.share, done.total), (1.0, 120.0));
}

#[test]
fn each_cause_damages_the_load_and_pay_keeps_a_tenth() {
    let mut game = Game::coupled();
    game.world.events.clear();

    // Hard braking after two seconds, once.
    game.set(10.0, 3.6);
    game.follow(150);
    assert_eq!(game.condition(), 1.0);
    game.follow(500);
    assert!((game.condition() - 0.95).abs() < 1e-9);
    game.set(10.0, 5.0);
    game.follow(1);
    game.set(10.0, 0.0);
    game.follow(500);
    assert!((game.condition() - 0.80).abs() < 1e-9);

    // Too fast in a curve: charged once for the whole curve.
    let track_file: TrackFile = read_track(&content("routes/test_yard")).unwrap();
    let (segment, middle, curvature) = track_file
        .segments
        .iter()
        .filter_map(|segment| {
            let geometry = game.world.track.segment(segment.id)?;
            let middle = geometry.length() / 2.0;
            let curvature = geometry.curvature_at(middle).abs();
            (geometry.length() > 150.0 && curvature > 1e-4)
                .then_some((segment.id, middle, curvature))
        })
        .next()
        .unwrap();
    game.set(0.0, 5.0);
    let curve = Siding {
        segment,
        start_distance: 0.0,
        end_distance: 2.0 * middle,
        ..game.to.clone()
    };
    let length = game.world.trains[&PLAYER].length();
    game.world
        .relocate_train(PLAYER, &curve, middle + length / 2.0)
        .unwrap();
    game.set((3.0 / curvature).sqrt(), 5.0);
    game.follow(200);
    let losses = &game.book.accepted[0].condition.losses;
    let side_losses = losses.iter().filter(|l| l.cause == LossCause::SideForce);
    assert_eq!(side_losses.count(), 1, "{losses:?}");
    assert!(game.condition() < 0.80);

    game.set(0.0, 5.0);
    let before = game.condition();
    game.world.events.push(Event::BuffersMet {
        train: PLAYER,
        other: LEFT,
        speed: 7.0 / 3.6,
    });
    game.follow(1);
    assert!((before - game.condition() - 0.2).abs() < 1e-9 || game.condition() == 0.0);
    game.world.events = vec![Event::TrackEndHit {
        train: PLAYER,
        speed: 15.0 / 3.6,
    }];
    game.follow(1);
    assert!(game.condition() < 1e-9);

    game.book.complete(&game.world, game.id);
    assert_eq!(game.book.done[0].total, 12.0);
}

#[test]
fn goods_have_one_weakness_and_change_where_they_arrive() {
    let mut game = Game::coupled_with(Some(Goods::Fruit), false);
    game.world.events.clear();
    assert!(game.book.accepted[0].title.contains("of fruit to"));
    let empty_price = economy::freight_price(game.book.accepted[0].metres, 4, None);
    assert!((game.book.accepted[0].price / empty_price - 2.5).abs() < 1e-9);

    // Sturdy against the brakes, and nothing spoils in a yard.
    game.set(10.0, 3.6);
    game.follow(250);
    assert!((game.condition() - 0.975).abs() < 1e-9);
    game.set(0.0, 5.0);
    game.follow(18_500);
    assert!((game.condition() - 0.975).abs() < 1e-9);
    let line = Siding {
        segment: SegmentId(238),
        start_distance: 0.0,
        end_distance: 2000.0,
        ..game.to.clone()
    };
    game.world.relocate_train(PLAYER, &line, 1000.0).unwrap();
    game.follow(18_500);
    assert!((game.condition() - 0.965).abs() < 1e-9);

    let carried = |game: &Game| {
        let train = &game.world.trains[&LEFT];
        let wagons = train.vehicles.iter().filter(|v| v.cabs.is_empty());
        let mut loads: Vec<_> = wagons.map(|v| (v.goods(), v.mass_kilograms)).collect();
        loads.dedup();
        assert_eq!(loads.len(), 1, "{loads:?}");
        loads[0]
    };
    for goods in [Some(Goods::Fruit), None] {
        let mut game = Game::coupled_with(goods, false);
        game.bring_and_uncouple();
        game.book
            .hand_in(&mut game.world, Some(&game.yard), Some(PLAYER), game.id)
            .unwrap();
        let (next, kilograms) = carried(&game);
        assert_eq!(next.is_none(), goods.is_some());
        assert_eq!(kilograms > 22_000.0, next.is_some());
    }
}

#[test]
fn a_loaded_wagon_brakes_harder() {
    let track_file: TrackFile = read_track(&content("routes/test_yard")).unwrap();
    let mut world = World::new(Track::new(&track_file).unwrap());
    let empty = vehicle("eaos_wagon");
    let mut loaded = empty.clone();
    loaded.goods = Some(Goods::Scrap);
    let rake = train_on(&world, SegmentId(238), 700.0, &[&empty, &loaded]);
    world.add_standing_train(RAKE, rake);
    for _ in 0..3000 {
        world.step();
    }
    let [empty_force, loaded_force] = [0, 1].map(|index| {
        let vehicle = &world.trains[&RAKE].vehicles[index];
        vehicle.braking_force - 15.0 * vehicle.mass_kilograms / 1000.0
    });
    let factor = loaded_force / empty_force;
    assert!(
        (factor - loaded.loaded_brake_factor).abs() < 0.05,
        "{factor}"
    );
}

/// Who respects the limits never damages anything in a curve.
#[test]
fn no_curve_of_the_line_damages_at_its_speed_limit() {
    let track_file: TrackFile = read_track(&content("routes/avignon_narbonne")).unwrap();
    let track = Track::new(&track_file).unwrap();
    let mut too_sharp = Vec::new();
    for limit in &track_file.speed_limits {
        let geometry = track.segment(limit.segment).unwrap();
        let mut distance = limit.start_distance;
        while distance < limit.end_distance {
            let force = side_force(
                limit.kilometres_per_hour / 3.6,
                geometry.curvature_at(distance),
                geometry.cant_at(distance),
            );
            if force > 2.0 {
                too_sharp.push((limit.segment, distance.round(), force));
            }
            distance += 50.0;
        }
    }
    assert!(too_sharp.is_empty(), "{too_sharp:?}");
}

#[test]
fn a_passenger_contract_tells_the_usual_tracks() {
    let track_file: TrackFile = read_track(&content("routes/avignon_narbonne")).unwrap();
    let track = Track::new(&track_file).unwrap();
    let mut stations: Vec<String> = ["Montpellier Saint-Roch", "Baillargues", "Lunel", "Nîmes"]
        .map(str::to_owned)
        .to_vec();
    let there = usual_tracks(&track, &stations);
    stations.reverse();
    let back = usual_tracks(&track, &stations);
    assert_eq!(there[1].as_deref(), Some("2"), "{there:?}");
    assert_eq!(back[2].as_deref(), Some("1"), "{back:?}");
    assert!(there.iter().chain(&back).all(Option::is_some));
}
