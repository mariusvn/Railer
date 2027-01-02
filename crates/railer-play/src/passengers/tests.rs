use std::path::Path as FilePath;

use railer_scenery::platform_mesh::TrackChords;
use railer_sim::format::read_file;
use railer_sim::format::track::{Side, TrackFile};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DoorState, StartState, Train, TrainStart};
use railer_sim::world::World;
use railer_train::names::controls;
use railer_train::{DrivenBy, Handling};

use super::*;
use railer_renderer::people::{BodyKind, Gesture};
use railer_renderer::scene::USUAL_OUTFIT;

const TRAIN: TrainId = TrainId(1);

/// A Z 27500 stands at the first platform of the test route, at 8:00.
struct Stage {
    world: World,
    passengers: Passengers,
    viewer: DVec3,
}

fn survey(track: &Track) -> Vec<PlatformGround> {
    let chords = TrackChords::new(track);
    let platforms = track.platforms().iter();
    platforms
        .filter_map(|platform| PlatformGround::new(track, &chords, platform, &[], &[]))
        .collect()
}

impl Stage {
    fn new() -> Self {
        let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let track_file: TrackFile =
            read_file(&content.join("routes/test_route/track.ron")).unwrap();
        let track = Track::new(&track_file).unwrap();
        let vehicle: VehicleFile = read_file(&content.join("vehicles/z27500/vehicle.ron")).unwrap();
        let grounds = survey(&track).into();
        let segment = track.platforms()[0].segment;
        let position = |distance| TrackPosition { segment, distance };
        let path = Path::find(
            &track,
            position(0.0),
            Direction::Forward,
            &[position(299.0)],
        )
        .unwrap();
        let start = TrainStart {
            driven_by: DrivenBy::Player,
            state: StartState::Ready,
            handling: Handling::Easy,
            speed: 0.0,
            is_service_brake_applied: true,
        };
        let train = Train::new(path, 240.0, &[&vehicle], &start).unwrap();
        let mut world = World::new(track);
        world.start_seconds = 8.0 * 3600.0;
        world.trains.insert(TRAIN, train);
        let mut passengers = Passengers::default();
        passengers.set_models(
            (0..7)
                .map(|index| PersonDescription {
                    name: format!("person_{index}"),
                    animations: BodyKind::Female,
                    is_child: index == 5,
                    is_worker: index == 6,
                    waist_height: 0.9,
                    outfit: USUAL_OUTFIT,
                })
                .collect(),
        );
        passengers.density = 2.0;
        passengers.restart(grounds);
        Self {
            world,
            passengers,
            viewer: dvec3(-20.0, 3.0, -200.0),
        }
    }

    fn run(&mut self, seconds: f64, mut check: impl FnMut(&Self)) {
        for step in 0..(seconds * 100.0) as u32 {
            self.world.step();
            if step % 10 == 9 {
                let around = Surroundings::of(&self.world, self.viewer, |_| true);
                self.passengers.tick(&around);
            }
            if step % 10 == 0 {
                check(self);
            }
        }
    }

    fn move_doors(&mut self, is_open: bool) {
        let train = self.world.trains.get_mut(&TRAIN).unwrap();
        train
            .move_control(controls::DOORS_LEFT, f64::from(u8::from(is_open)))
            .unwrap();
    }

    fn door_state(&self) -> DoorState {
        self.world.trains[&TRAIN].door_state(Side::Left).unwrap()
    }

    fn count(&self, is_counted: impl Fn(&Passenger) -> bool) -> usize {
        self.passengers
            .people
            .values()
            .filter(|person| is_counted(person))
            .count()
    }

    fn aboard(&self) -> Vec<u64> {
        let people = self.passengers.people.values();
        people
            .filter(|person| person.frame != Frame::World)
            .map(|person| person.id)
            .collect()
    }

    /// In the world.
    fn place_of(&self, person: &Passenger) -> DVec3 {
        let place = person.positions[1];
        match person.frame {
            Frame::World => place,
            Frame::Body { vehicle, body, .. } => {
                let pose = self.passengers.poses[&(TRAIN, vehicle)][body];
                pose.position + pose.orientation * place
            }
        }
    }

    /// Nobody may be there beside a door.
    fn is_in_side_of_train(&self, place: DVec3) -> bool {
        let train = &self.passengers.trains[&TRAIN];
        self.passengers.poses.iter().any(|((_, vehicle), bodies)| {
            train.saloons_of(*vehicle).iter().any(|saloon| {
                let pose = bodies[saloon.body];
                let local = pose.orientation.inverse() * (place - pose.position);
                let aisle = &saloon.aisle;
                let is_beside = (aisle[aisle.len() - 1].along..aisle[0].along).contains(&local.z);
                let threshold = saloon.doors[0].threshold;
                let is_in_side = (threshold - 0.1..threshold + 0.25).contains(&local.x.abs());
                if !is_beside || !is_in_side {
                    return false;
                }
                let mut doors = saloon.doors.iter();
                assert!(
                    doors.any(|door| (door.along - local.z).abs() < door.half_width - 0.2),
                    "in the side of the train at {local}"
                );
                true
            })
        })
    }

    /// Nobody holds two seats or a seat that is not theirs.
    fn check_seats(&self) {
        // Before their first tick, they have not seen the train yet.
        let Some(train) = self.passengers.trains.get(&TRAIN) else {
            return;
        };
        for (seat, person) in &train.seats {
            let Some(person) = person else { continue };
            let goal = self.passengers.people[person].goal;
            assert!(
                matches!(goal, Goal::Ride(own) | Goal::Alight { seat: own, .. } if own == *seat),
                "{person} {goal:?}"
            );
        }
        let holders = train
            .seats
            .iter()
            .filter(|(_, person)| person.is_some())
            .count();
        let riders = self.count(|person| matches!(person.goal, Goal::Ride(_)));
        let leaving = self.count(|person| {
            matches!(person.goal, Goal::Alight { .. }) && person.frame != Frame::World
        });
        assert_eq!(holders, riders + leaving);
    }
}

#[test]
fn passengers_get_off_then_on_and_never_through_a_closed_door() {
    let mut stage = Stage::new();
    stage.run(20.0, Stage::check_seats);
    let first_aboard = stage.aboard();
    assert!(first_aboard.len() > 20, "{}", first_aboard.len());
    let queueing = stage.count(|person| matches!(person.goal, Goal::Queue { .. }));
    assert!(queueing > 2, "{queueing}");
    assert_eq!(stage.door_state(), DoorState::Closed);

    stage.move_doors(true);
    let mut aboard = stage.aboard();
    let mut entered = 0;
    let mut left = 0;
    stage.run(60.0, |stage| {
        stage.check_seats();
        let now = stage.aboard();
        let changes = now.len().abs_diff(aboard.len());
        let went_in = now.iter().filter(|id| !aboard.contains(id)).count();
        let went_out = aboard.iter().filter(|id| !now.contains(id)).count();
        assert!(changes == 0 || stage.door_state() == DoorState::Open);
        entered += went_in;
        left += went_out;
        aboard = now;
    });
    assert!(entered > 2 && left > 2, "{entered} in, {left} out");
    // Everyone in the train ends up on a seat, once nobody comes any more.
    stage.move_doors(false);
    stage.run(30.0, Stage::check_seats);
    let walking = stage.count(|person| person.frame != Frame::World && !person.way.is_empty());
    assert_eq!(walking, 0);
}

#[test]
fn closing_the_doors_leaves_everyone_on_their_side() {
    let mut stage = Stage::new();
    stage.run(12.0, |_| {});
    stage.move_doors(true);
    // In the middle of the boarding.
    stage.run(7.0, |_| {});
    stage.move_doors(false);
    stage.run(0.2, |_| {});
    let aboard = stage.aboard();
    stage.run(4.0, |stage| {
        assert_eq!(stage.aboard(), aboard);
        if stage.door_state() == DoorState::Closed {
            for id in stage.passengers.people.keys() {
                assert!(!stage.passengers.is_going_through(*id), "{id}");
            }
        }
    });
    assert_eq!(stage.door_state(), DoorState::Closed);
    stage.run(30.0, Stage::check_seats);
    assert_eq!(stage.aboard(), aboard);
    let lost = stage.count(|person| matches!(person.goal, Goal::Alight { .. }));
    assert_eq!(lost, 0);
}

#[test]
fn the_same_situation_gives_the_same_people() {
    let describe = || {
        let mut stage = Stage::new();
        stage.run(8.0, |_| {});
        stage.move_doors(true);
        stage.run(15.0, |_| {});
        stage
            .passengers
            .people
            .values()
            .map(|person| {
                (
                    person.id,
                    person.model,
                    person.positions,
                    person.pose(0.0, 1.0),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(describe(), describe());
}

#[test]
fn nobody_waits_near_the_edge_nor_in_furniture() {
    let stage = Stage::new();
    for ground in stage.passengers.grounds.iter() {
        assert!(ground.places.len() > 10);
        for place in &ground.places {
            let stand = place.stand;
            assert!(ground.is_free(stand) && stand.y > 1.2, "{stand}");
            let back = ground.locate(ground.position(stand));
            assert!(back.distance(stand) < 0.05, "{back} {stand}");
        }
    }
}

#[test]
fn children_wave_once_at_each_train() {
    let mut child = Passenger::new(
        3,
        0,
        true,
        Frame::World,
        DVec3::ZERO,
        Goal::Wait {
            platform: 0,
            place: 0,
        },
        0.0,
    );
    let mut greetings = 0;
    let mut is_waving = false;
    for tick in 0..1200 {
        let seconds = f64::from(tick) * TICK_SECONDS;
        // Two trains of 400 m, one minute apart, at 20 m/s.
        let front = dvec3(0.0, 0.0, seconds.rem_euclid(60.0) * 20.0 - 300.0);
        child.advance(&Neighbourhood {
            seconds,
            others: &[],
            ground: None,
            pose: None,
            moving_trains: &[[front, front - DVec3::Z * 400.0]],
        });
        let waves = child.pose(seconds, 1.0).now.gesture == Gesture::Wave;
        greetings += u32::from(waves && !is_waving);
        is_waving = waves;
    }
    assert_eq!(greetings, 2);
    assert!(!is_waving);
}

/// They may brush past each other, but not walk together as one.
#[test]
fn nobody_walks_inside_another() {
    let mut stage = Stage::new();
    stage.passengers.density = 3.0;
    // Half seconds that two persons have spent in the same place.
    let mut touching: BTreeMap<(u64, u64), u32> = BTreeMap::new();
    for _ in 0..4 {
        for (is_open, seconds) in [(false, 15), (true, 40), (false, 20)] {
            stage.move_doors(is_open);
            for _ in 0..seconds * 2 {
                stage.run(0.5, |_| {});
                let people = stage.passengers.people.values();
                let outside: Vec<&Passenger> =
                    people.filter(|one| one.frame == Frame::World).collect();
                for (index, one) in outside.iter().enumerate() {
                    for other in &outside[index + 1..] {
                        let pair = (one.id, other.id);
                        if one.positions[1].distance(other.positions[1]) > 0.35 {
                            touching.remove(&pair);
                            continue;
                        }
                        let count = touching.entry(pair).or_default();
                        *count += 1;
                        assert!(*count < 7, "{:?} and {:?}", one.goal, other.goal);
                    }
                }
            }
        }
    }
}

/// What the eye sees on a platform while a train empties and fills: nobody jumps, trembles, stands in someone
/// else or goes through the side of the train.
#[test]
fn a_crowd_walks_smoothly() {
    let mut stage = Stage::new();
    stage.passengers.density = 3.0;
    let mut walked = 0.0;
    let mut reversals = 0;
    let mut overlaps = 0;
    let mut in_doors = 0;
    let mut last_turns: BTreeMap<u64, f64> = BTreeMap::new();
    for _ in 0..3 {
        for (is_open, seconds) in [(false, 20.0), (true, 45.0), (false, 15.0)] {
            stage.move_doors(is_open);
            stage.run(seconds, |stage| {
                let mut places = Vec::new();
                for person in stage.passengers.people.values() {
                    let [before, now] = person.positions.map(plan);
                    let step = now.distance(before);
                    assert!(step < 0.36, "{step} m: {:?}", person.goal);
                    if step > 0.03 {
                        walked += step;
                        let turn = turn_between(person.headings[0], person.headings[1]);
                        let last = last_turns.insert(person.id, turn).unwrap_or_default();
                        let is_reversal = turn.abs().min(last.abs()) > 0.06 && turn * last < 0.0;
                        reversals += u32::from(is_reversal);
                    }
                    if person.is_sitting() {
                        continue;
                    }
                    let place = stage.place_of(person);
                    in_doors += u32::from(stage.is_in_side_of_train(place));
                    places.push(plan(place));
                }
                for (index, place) in places.iter().enumerate() {
                    let others = places[index + 1..].iter();
                    overlaps += others.filter(|other| other.distance(*place) < 0.3).count();
                }
            });
        }
    }
    assert!(walked > 2000.0 && in_doors > 50, "{walked} m, {in_doors}");
    assert!(
        f64::from(reversals) < walked / 20.0,
        "{reversals} in {walked} m"
    );
    assert!(overlaps < 250, "{overlaps}");
}

/// Those who leave meet those who come, on a narrow platform: they pass beside each other.
#[test]
fn two_crowds_pass_through_each_other() {
    let mut stage = Stage::new();
    stage.passengers.set_density(0.0);
    stage.run(1.0, |_| {});
    let grounds = Arc::clone(&stage.passengers.grounds);
    let ground = &grounds[0];
    let exits = ground.exits();
    let across = ground.width(ground.start + 50.0);
    for index in 0..120_u32 {
        let comes = index % 2 == 0;
        let (rank, file) = (f64::from(index / 6), f64::from(index / 2 % 3));
        let along = if comes {
            40.0 - 0.8 * rank
        } else {
            60.0 + 0.8 * rank
        };
        let place = dvec2(ground.start + along, 1.1 + file * (across - 1.6) / 2.0);
        let goal = Goal::Leave { platform: 0 };
        let passengers = &mut stage.passengers;
        let id = passengers.add_person(Frame::World, ground.position(place), goal);
        let person = passengers.people.get_mut(&id).unwrap();
        person.way = way_on(ground, person, exits[usize::from(comes)]);
    }
    let passed = |stage: &Stage| {
        let people = stage.passengers.people.values();
        let waits = people
            .filter(|person| !person.way.is_empty())
            .filter(|person| {
                let along = ground.locate(person.positions[1]).x - ground.start;
                let comes = person.id % 2 == 0;
                if comes { along < 65.0 } else { along > 35.0 }
            });
        waits.count() == 0
    };
    let mut seconds = 0;
    while !passed(&stage) {
        stage.run(1.0, |_| {});
        seconds += 1;
        assert!(seconds < 60, "they are still there");
    }
}

#[test]
fn another_part_of_the_network_changes_nobody() {
    let run = |is_changed: bool| {
        let mut stage = Stage::new();
        stage.run(10.0, |_| {});
        stage.move_doors(true);
        stage.run(8.0, |_| {});
        if is_changed {
            // The same platforms under other numbers.
            let mut grounds = survey(&stage.world.track);
            grounds.reverse();
            stage.passengers.change_grounds(grounds.into());
        }
        stage.run(20.0, |_| {});
        let people = stage.passengers.people.values();
        people
            .map(|person| (person.id, person.positions, person.frame))
            .collect::<Vec<_>>()
    };
    let (same, changed) = (run(false), run(true));
    assert!(same.len() > 20);
    assert!(same == changed);
}
