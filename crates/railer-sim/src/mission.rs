//! What the player does: see "Missions" in docs/WORLD.md. A mission only reads the world, gives
//! the player's train its way, and never makes, moves or removes a train.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use anyhow::{Context, bail, ensure};
use glam::DVec3;

use crate::day_traffic::{DayTraffic, ServiceRun, platforms_of};
use crate::economy::{self, Pay, Supply};
use crate::format::track::{PlatformId, SegmentId, Side};
use crate::format::yard::{Siding, SidingId, YardFile};
use crate::next_trip::PlannedTrip;
use crate::track::{Direction, Path, Track, TrackPosition};
use crate::traffic::StopTime;
use crate::train::{Handling, Train, TrainId, Vehicle, VehicleId};
use crate::trip_report::{TripReport, TripWatch, mark};
use crate::world::{STANDSTILL_SPEED, World};

/// The services offered leave within this.
const OFFERED_SECONDS: f64 = 3600.0;
/// The same for those with a lent train.
const LENT_OFFERED_SECONDS: f64 = 7200.0;
/// After its departure, a lent service that never got its train is given up.
const LENT_MISSED_SECONDS: f64 = 1200.0;
/// To load goods, and to unload them.
const LOADING_SECONDS: f64 = 60.0;
const GOODS_OFFERS: u64 = 8;
const GOODS_WAGON_STEP: usize = 4;
const GOODS: [&str; 8] = [
    "cereals",
    "cement",
    "timber",
    "scrap iron",
    "fertiliser",
    "sand",
    "wine",
    "salt",
];
/// Trains cut from the player's are numbered from this.
const FIRST_CUT_TRAIN_NUMBER: u32 = 500;
/// Before the departure, when the way is asked.
const WAY_SECONDS: f64 = 240.0;
/// Between two asks, after a refusal.
const RETRY_SECONDS: f64 = 20.0;
/// A train that has not left this long after its time gives the way back.
const LATE_SECONDS: f64 = 300.0;
const LARGEST_WAGON_OFFERS: usize = 12;
/// After its departure, a service whose train never came is given up.
const MISSED_SECONDS: f64 = 600.0;
/// Metres in a straight line, from which wagons go to another yard.
const HAUL_DISTANCE: f64 = 2000.0;
/// Metres past the ends of a siding where wagons still count as being on it.
const SIDING_MARGIN: f64 = 5.0;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MissionId(pub u32);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum MissionKind {
    /// A trip chosen by the player.
    Free,
    /// `departure` is one of `DayTraffic`.
    Service { departure: usize },
    Wagons {
        from: SidingId,
        to: SidingId,
        wagons: Vec<VehicleId>,
    },
    /// In wagons that the player owns.
    Goods {
        from: SidingId,
        to: SidingId,
        wagon_count: usize,
        goods: String,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Task {
    /// To a stop at each of these stations.
    Run {
        stations: Vec<String>,
    },
    /// Couple to the wagons that stand there.
    Fetch {
        siding: Siding,
    },
    /// Leave them there.
    Bring {
        siding: Siding,
    },
    Load {
        siding: Siding,
    },
    Unload {
        siding: Siding,
    },
}

#[derive(Deserialize, Serialize)]
pub struct Mission {
    pub id: MissionId,
    pub kind: MissionKind,
    pub title: String,
    pub departure_seconds: Option<f64>,
    /// Empty for a free trip.
    pub tasks: Vec<Task>,
    /// In `tasks`: the present one.
    pub task_index: usize,
    /// Grows each time the mission gives the train a way, which may move the driver to the other
    /// cab.
    pub run_count: u32,
    pub supply: Supply,
    pub price: f64,
    /// A lent service before `start_lent`: `player` means nothing yet.
    is_awaiting_train: bool,
    /// Since when the train stands where goods are loaded or unloaded.
    loading_since_seconds: Option<f64>,
    player: TrainId,
    handling: Handling,
    maximum_speed_kilometres_per_hour: f64,
    /// Of a service: where its train is waited for.
    start_station: String,
    /// Of the yard, to say where the wagons stand.
    sidings: Vec<Siding>,
    /// Of a service, without the other trains: lateness is counted on these.
    planned_stops: Vec<PlannedStation>,
    way: Way,
    retry_seconds: f64,
    watch: Option<TripWatch>,
    /// Of the trips before the one watched.
    earlier: Option<TripReport>,
    /// Of the trip of `watch`.
    watched_path: Option<Path>,
}

#[derive(Clone, Deserialize, Serialize)]
struct PlannedStation {
    station: String,
    arrival_seconds: f64,
    departure_seconds: Option<f64>,
}

/// The way of a service.
#[derive(Clone, Copy, Deserialize, Serialize)]
enum Way {
    ToAsk,
    Given {
        seconds: f64,
    },
    /// Until the player closes the doors or moves the power.
    TakenBack {
        were_doors_closed: bool,
        was_power_off: bool,
    },
}

#[derive(Clone, Debug)]
pub struct MissionOffer {
    pub kind: MissionKind,
    pub title: String,
    pub departure_seconds: Option<f64>,
    pub arrival_seconds: Option<f64>,
    pub metres: f64,
    pub stop_count: usize,
    /// Where a service starts, when that is before the station of the player.
    pub comes_from: Option<String>,
    /// The AI train that would be replaced.
    pub takes_over: Option<TrainId>,
    /// Station or siding it starts from.
    pub place: String,
    /// In a straight line from the player's train to where it starts, in metres. 0 without a train.
    pub empty_metres: f64,
    pub supply: Supply,
    /// Paid by the client.
    pub price: f64,
    /// The share of the price that the player gets, before the mark and the energy.
    pub pay: f64,
}

/// To draw a mission or an offer on a map.
pub struct MissionWay {
    pub path: Option<Path>,
    pub from_distance: f64,
    pub to_distance: f64,
    /// Of the places it starts and ends at.
    pub ends: [DVec3; 2],
    /// Along the path, with the name of the station.
    pub stops: Vec<(f64, String)>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FinishedMission {
    pub kind: MissionKind,
    pub title: String,
    pub report: TripReport,
    pub points: u32,
    pub end_seconds: f64,
    /// Nothing when given up.
    pub pay: Pay,
}

/// What the status bar shows.
#[derive(Clone, Debug)]
pub struct PresentTask {
    /// Such as `Next stop: Nîmes` or `Couple to the wagons in Depot 1`.
    pub instruction: String,
    /// Of the next stop.
    pub planned_seconds: Option<f64>,
    pub late_seconds: f64,
}

/// What the player does now and has done.
#[derive(Default, Deserialize, Serialize)]
pub struct MissionBook {
    /// A free trip or a service.
    pub current: Option<Mission>,
    /// In the order they were accepted.
    pub freight: Vec<Mission>,
    pub done: Vec<FinishedMission>,
    /// Off in the game: also offers the services that pass where the train stands.
    pub offers_services_on_their_way: bool,
    pub owned_vehicles: BTreeSet<VehicleId>,
    next_mission_number: u32,
}

impl MissionBook {
    /// The service or the free trip first, then the freight ones.
    pub fn accepted(&self) -> impl Iterator<Item = &Mission> {
        self.current.iter().chain(&self.freight)
    }

    /// `consist_names` are those of the services made of the same vehicles as the player's train.
    /// Without a train, only services with a lent one are on offer.
    pub fn offers(
        &self,
        world: &World,
        day: Option<&DayTraffic>,
        yard: Option<&YardFile>,
        player: Option<TrainId>,
        consist_names: &[String],
    ) -> Vec<MissionOffer> {
        let mut offers = Vec::new();
        // Under way, the train of the player is not theirs.
        let player = player.filter(|_| !self.is_lent());
        let now = world.clock_seconds();
        if let Some(day) = day {
            if !self.is_lent() {
                let offered_seconds = now..=now + LENT_OFFERED_SECONDS;
                for (departure, station, takes_over) in day.departures_offered(world, None, None) {
                    let Some(run) = day.service_run(departure, &station, None) else {
                        continue;
                    };
                    if offered_seconds.contains(&run.departure_seconds) {
                        offers.push(service_offer(
                            world,
                            None,
                            (departure, station, takes_over, run),
                            Supply::LentTrain,
                        ));
                    }
                }
            }
            if let Some(player) = player {
                let front = front_of(world, player);
                let offered_seconds = now..=now + OFFERED_SECONDS;
                for service in self.service_runs(world, day, player, consist_names) {
                    if offered_seconds.contains(&service.3.departure_seconds) {
                        offers.push(service_offer(world, front, service, Supply::FullTrain));
                    }
                }
            }
            let departure_of = |offer: &MissionOffer| offer.departure_seconds.unwrap_or_default();
            offers.sort_by(|a, b| departure_of(a).total_cmp(&departure_of(b)));
        }
        if let (Some(yard), Some(player)) = (yard, player) {
            offers.extend(wagon_offers(
                &self.freight,
                &self.owned_vehicles,
                world,
                day,
                yard,
                player,
            ));
            offers.extend(self.goods_offers(world, day, yard, player));
        }
        offers
    }

    /// Made from the clock: the same all through an hour.
    fn goods_offers(
        &self,
        world: &World,
        day: Option<&DayTraffic>,
        yard: &YardFile,
        player: TrainId,
    ) -> Vec<MissionOffer> {
        let mut offers: Vec<MissionOffer> = Vec::new();
        let (Some(train), Some(front)) = (world.trains.get(&player), front_of(world, player))
        else {
            return offers;
        };
        let promised_count: usize = self
            .freight
            .iter()
            .filter_map(|mission| match mission.kind {
                MissionKind::Goods { wagon_count, .. } => Some(wagon_count),
                _ => None,
            })
            .sum();
        let free_count = own_wagons(train, &self.owned_vehicles)
            .count()
            .saturating_sub(promised_count);
        let step_count = (free_count / GOODS_WAGON_STEP) as u64;
        let sidings: Vec<&Siding> = yard
            .sidings
            .iter()
            .filter(|siding| {
                !siding.is_depot
                    && siding.length() >= train.length()
                    && !day.is_some_and(|day| day.is_on_a_service(siding.segment))
            })
            .collect();
        if step_count == 0 || sidings.len() < 2 {
            return offers;
        }
        let hour = (world.clock_seconds() / 3600.0) as u64;
        let siding_count = sidings.len() as u64;
        for number in 0..GOODS_OFFERS {
            let draw = scrambled(hour * GOODS_OFFERS + number);
            let from_index = draw % siding_count;
            let to_index = (from_index + 1 + (draw >> 16) % (siding_count - 1)) % siding_count;
            let (from, to) = (sidings[from_index as usize], sidings[to_index as usize]);
            let wagon_count = GOODS_WAGON_STEP * (1 + ((draw >> 32) % step_count) as usize);
            let goods = GOODS[(draw >> 48) as usize % GOODS.len()];
            let kind = MissionKind::Goods {
                from: from.id,
                to: to.id,
                wagon_count,
                goods: goods.to_owned(),
            };
            let is_taken = self.freight.iter().any(|mission| mission.kind == kind)
                || self.done.iter().any(|finished| {
                    finished.kind == kind && (finished.end_seconds / 3600.0) as u64 == hour
                })
                || offers.iter().any(|offer| offer.kind == kind);
            let places = (middle_of(&world.track, from), middle_of(&world.track, to));
            let (false, (Some(from_place), Some(to_place))) = (is_taken, places) else {
                continue;
            };
            let metres = from_place.distance(to_place);
            let price = economy::freight_price(metres, wagon_count);
            offers.push(MissionOffer {
                title: format!("{} from {} to {}", capitalised(goods), from.name, to.name),
                kind,
                departure_seconds: None,
                arrival_seconds: None,
                metres,
                stop_count: 0,
                comes_from: None,
                takes_over: None,
                place: from.name.clone(),
                empty_metres: front.distance(from_place),
                supply: Supply::FullTrain,
                price,
                pay: price * Supply::FullTrain.share(),
            });
        }
        offers
    }

    /// The waiting or running lent mission, if the present one is.
    pub fn is_lent(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|mission| mission.supply == Supply::LentTrain)
    }

    /// What `take_lent` would refuse, with its sentence. Changes nothing.
    pub fn can_take_lent(
        &self,
        world: &World,
        day: &DayTraffic,
        offer: &MissionOffer,
    ) -> anyhow::Result<()> {
        ensure!(!self.is_lent(), "one passenger service at a time");
        ensure!(
            offer.supply == Supply::LentTrain,
            "no train is lent for this contract"
        );
        let MissionKind::Service { departure } = offer.kind else {
            bail!("trains are only lent for passenger services");
        };
        day.service_run(departure, &offer.place, None)
            .context("this service does not leave from there")?;
        ensure!(
            day.can_reserve(world, departure),
            "this departure is not free any more"
        );
        Ok(())
    }

    /// Before the train exists: reserves the departure, closes what is under way. Refused with a
    /// sentence.
    pub fn take_lent(
        &mut self,
        world: &mut World,
        day: &mut DayTraffic,
        offer: &MissionOffer,
    ) -> anyhow::Result<()> {
        self.can_take_lent(world, day, offer)?;
        let MissionKind::Service { departure } = offer.kind else {
            bail!("trains are only lent for passenger services");
        };
        let run = day
            .service_run(departure, &offer.place, None)
            .context("this service does not leave from there")?;
        day.reserve(world, departure);
        if let Some(previous) = self.current.take() {
            let player = previous.player;
            self.close(previous, world, Some(day));
            if self.freight.is_empty() {
                world.cancel_trip(player);
            }
        }
        let mut mission = Mission::new(
            MissionId(self.next_mission_number),
            offer.kind.clone(),
            offer.title.clone(),
            TrainId(0),
            Handling::Easy,
        );
        mission.supply = Supply::LentTrain;
        mission.price = offer.price;
        mission.is_awaiting_train = true;
        mission.plan_service(offer.place.clone(), &run);
        self.next_mission_number += 1;
        self.current = Some(mission);
        Ok(())
    }

    /// Once the lent train stands in the world.
    pub fn start_lent(
        &mut self,
        world: &mut World,
        day: &mut DayTraffic,
        player: TrainId,
        handling: Handling,
    ) -> anyhow::Result<()> {
        ensure!(world.trains.contains_key(&player), "there is no such train");
        let mission = self
            .current
            .as_mut()
            .filter(|mission| mission.is_awaiting_train)
            .context("no lent service waits for its train")?;
        let MissionKind::Service { departure } = mission.kind else {
            bail!("no lent service waits for its train");
        };
        let platform = station_of(world, player)
            .filter(|(station, _)| *station == mission.start_station)
            .map(|(_, platform)| platform);
        let run = day
            .service_run(departure, &mission.start_station, platform)
            .context("this service does not leave from there")?;
        mission.plan_service(mission.start_station.clone(), &run);
        mission.player = player;
        mission.handling = handling;
        mission.is_awaiting_train = false;
        Ok(())
    }

    /// Gives everything up. The wagons of clients that are in the player's train are uncoupled and
    /// put back in the siding they came from, as those left outside any siding.
    pub fn abandon_all(
        &mut self,
        world: &mut World,
        mut day: Option<&mut DayTraffic>,
        _yard: Option<&YardFile>,
        player: Option<TrainId>,
    ) {
        if let Some(player) = player {
            world.cancel_trip(player);
        }
        let missions: Vec<Mission> = self
            .current
            .take()
            .into_iter()
            .chain(std::mem::take(&mut self.freight))
            .collect();
        for mission in missions {
            if let Some(player) = player {
                put_back(world, &mission, player);
            }
            put_back_strays(world, &mission);
            self.close(mission, world, day.as_deref_mut());
        }
    }

    /// Of the player's train, without the wagons that `abandon_all` would take off.
    pub fn abandoned_length(&self, world: &World, player: TrainId) -> f64 {
        let is_of_a_client = |id| {
            self.freight.iter().any(|mission| {
                matches!(&mission.kind, MissionKind::Wagons { wagons, .. } if wagons.contains(&id))
            })
        };
        world.trains.get(&player).map_or(0.0, |train| {
            train
                .vehicles
                .iter()
                .filter(|vehicle| !vehicle.id.is_some_and(is_of_a_client))
                .map(|vehicle| vehicle.shape.length)
                .sum()
        })
    }

    /// When the next service on offer leaves, however far that is.
    pub fn next_departure_seconds(
        &self,
        world: &World,
        day: &DayTraffic,
        player: TrainId,
        consist_names: &[String],
    ) -> Option<f64> {
        self.service_runs(world, day, player, consist_names)
            .map(|(_, _, _, run)| run.departure_seconds)
            .min_by(f64::total_cmp)
    }

    /// With the station each one is taken from, and the train that would be replaced.
    fn service_runs<'a>(
        &'a self,
        world: &'a World,
        day: &'a DayTraffic,
        player: TrainId,
        consist_names: &'a [String],
    ) -> impl Iterator<Item = (usize, String, Option<TrainId>, ServiceRun)> + 'a {
        let standing = station_of(world, player);
        let on_the_way = standing
            .as_ref()
            .filter(|_| self.offers_services_on_their_way)
            .map(|(station, _)| station.clone());
        day.departures_offered(world, on_the_way, Some(consist_names))
            .filter_map(move |(departure, station, takes_over)| {
                let platform = standing
                    .as_ref()
                    .filter(|(known, _)| *known == station)
                    .map(|&(_, platform)| platform);
                let run = day.service_run(departure, &station, platform)?;
                Some((departure, station, takes_over, run))
            })
    }

    /// Nothing changes when the offer is refused. A service or a freight mission closes a free trip.
    pub fn take(
        &mut self,
        world: &mut World,
        mut day: Option<&mut DayTraffic>,
        yard: Option<&YardFile>,
        player: TrainId,
        offer: &MissionOffer,
        handling: Handling,
    ) -> anyhow::Result<()> {
        ensure!(world.trains.contains_key(&player), "there is no such train");
        let mut mission = Mission::new(
            MissionId(self.next_mission_number),
            offer.kind.clone(),
            offer.title.clone(),
            player,
            handling,
        );
        let has_service = matches!(
            self.current,
            Some(Mission {
                kind: MissionKind::Service { .. },
                ..
            })
        );
        match offer.kind {
            MissionKind::Free => bail!("a free trip is not on offer"),
            MissionKind::Service { departure } => {
                ensure!(
                    offer.supply != Supply::LentTrain,
                    "a lent train is taken before it is made"
                );
                ensure!(!has_service, "one passenger service at a time");
                let day = day.as_deref_mut().context("there is no traffic")?;
                let platform = station_of(world, player)
                    .filter(|(station, _)| *station == offer.place)
                    .map(|(_, platform)| platform);
                let run = day
                    .service_run(departure, &offer.place, platform)
                    .context("this service does not leave from there")?;
                ensure!(
                    day.reserve(world, departure),
                    "this departure is not free any more"
                );
                mission.price = offer.price;
                mission.plan_service(offer.place.clone(), &run);
            }
            MissionKind::Wagons { from, to, .. } => {
                let yard = yard.context("there is no yard")?;
                let known = wagon_offers(
                    &self.freight,
                    &self.owned_vehicles,
                    world,
                    day.as_deref(),
                    yard,
                    player,
                )
                .into_iter()
                .find(|known| known.kind == offer.kind)
                .context("these wagons cannot be moved any more")?;
                mission.supply = known.supply;
                mission.price = known.price;
                let siding = |id| {
                    let siding = yard.sidings.iter().find(|siding| siding.id == id);
                    siding.cloned().context("there is no such siding")
                };
                mission.tasks = vec![
                    Task::Fetch {
                        siding: siding(from)?,
                    },
                    Task::Bring {
                        siding: siding(to)?,
                    },
                ];
                mission.sidings = yard.sidings.clone();
            }
            MissionKind::Goods { from, to, .. } => {
                let yard = yard.context("there is no yard")?;
                let known = self
                    .goods_offers(world, day.as_deref(), yard, player)
                    .into_iter()
                    .find(|known| known.kind == offer.kind)
                    .context("this contract is not on offer any more")?;
                mission.price = known.price;
                let siding = |id| {
                    let siding = yard.sidings.iter().find(|siding| siding.id == id);
                    siding.cloned().context("there is no such siding")
                };
                mission.tasks = vec![
                    Task::Load {
                        siding: siding(from)?,
                    },
                    Task::Unload {
                        siding: siding(to)?,
                    },
                ];
            }
        }
        // The present trip is kept when a mission already uses it.
        let is_trip_in_use = has_service || !self.freight.is_empty();
        if let Some(free) = self
            .current
            .take_if(|present| present.kind == MissionKind::Free)
        {
            self.close(free, world, day);
        }
        if !is_trip_in_use {
            world.cancel_trip(player);
        }
        self.next_mission_number += 1;
        if mission.is_freight() {
            self.freight.push(mission);
        } else {
            self.current = Some(mission);
        }
        Ok(())
    }

    /// A trip outside the services. `plan` is started here; without one, the trip that the train has
    /// already is followed, such as the first one of a game. While there are freight missions, every
    /// trip is part of them: the train may turn back at a station. A service that waits for the train
    /// at its station is kept.
    pub fn start_free(
        &mut self,
        world: &mut World,
        day: Option<&mut DayTraffic>,
        player: TrainId,
        plan: Option<PlannedTrip>,
        handling: Handling,
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<()> {
        if let Some(plan) = plan {
            world.start_next_trip(player, plan, handling)?;
        }
        if self.current.as_ref().is_some_and(Mission::is_waiting) {
            return Ok(());
        }
        if !self.freight.is_empty() {
            if let Some(mission) = self.current.take() {
                self.close(mission, world, day);
            }
            return Ok(());
        }
        let trip = world.trips.get(&player).context("this train has no trip")?;
        let destination = trip
            .stops
            .last()
            .and_then(|stop| world.track.platform(stop.platform));
        let title = destination.map_or_else(
            || "Shunting".to_owned(),
            |platform| format!("To {}", platform.station),
        );
        ensure!(world.trains.contains_key(&player), "there is no such train");
        let mut mission = Mission::new(
            MissionId(self.next_mission_number),
            MissionKind::Free,
            title,
            player,
            handling,
        );
        self.next_mission_number += 1;
        let times = TripWatch::times_of(world, player, maximum_speed_kilometres_per_hour);
        mission.watch = TripWatch::new(world, player, times);
        if let Some(previous) = self.current.take() {
            self.close(previous, world, day);
        }
        self.current = Some(mission);
        Ok(())
    }

    /// Gives one up. Its trip is cancelled when no other mission uses it. A departure that had not
    /// left is given back.
    pub fn give_up(&mut self, world: &mut World, day: Option<&mut DayTraffic>, id: MissionId) {
        let Some(mission) = self.remove(id) else {
            return;
        };
        let player = mission.player;
        put_back_strays(world, &mission);
        self.close(mission, world, day);
        if self.accepted().next().is_none() {
            world.cancel_trip(player);
        }
    }

    /// For tests of the game: it ends here, as if it had been driven without a fault.
    pub fn complete(&mut self, world: &mut World, id: MissionId) {
        let Some(mission) = self.remove(id) else {
            return;
        };
        put_back_strays(world, &mission);
        let now = world.clock_seconds();
        self.record(&mission, TripReport::empty(now), now);
        if self.accepted().next().is_none() {
            world.cancel_trip(mission.player);
        }
    }

    fn remove(&mut self, id: MissionId) -> Option<Mission> {
        if self
            .current
            .as_ref()
            .is_some_and(|mission| mission.id == id)
        {
            return self.current.take();
        }
        let index = self.freight.iter().position(|mission| mission.id == id)?;
        Some(self.freight.remove(index))
    }

    /// Once after each step of the world. How many missions have just finished: they are the last
    /// ones of `done`.
    pub fn follow(&mut self, world: &mut World) -> usize {
        let done_before = self.done.len();
        if let Some(mission) = &mut self.current {
            if let MissionKind::Service { departure } = mission.kind
                && mission.is_missed(world)
            {
                world.returned_departures.push(departure);
                self.current = None;
            } else if !mission.is_awaiting_train {
                if matches!(mission.kind, MissionKind::Service { .. }) {
                    mission.follow_way(world);
                }
                let report = mission.watch.as_mut().and_then(|watch| watch.follow(world));
                if let Some(report) = report
                    && let Some(mission) = self.current.take()
                {
                    self.record(&mission, report, world.clock_seconds());
                }
            }
        }
        // Contracts pulled together share the energy of the train.
        let watched_count = self.freight.iter().filter(|m| m.watch.is_some()).count();
        let energy_share = 1.0 / watched_count.max(1) as f64;
        for watch in self.freight.iter_mut().filter_map(|m| m.watch.as_mut()) {
            watch.set_energy_share(energy_share);
        }
        let mut index = 0;
        while index < self.freight.len() {
            let mission = &mut self.freight[index];
            let is_finished = match mission.kind {
                MissionKind::Goods { .. } => mission.follow_goods(world, &self.owned_vehicles),
                _ => mission.follow_wagons(world),
            };
            if !is_finished {
                index += 1;
                continue;
            }
            let mut mission = self.freight.remove(index);
            let now = world.clock_seconds();
            let report = mission.take_report(world);
            let report = report.unwrap_or_else(|| TripReport::empty(now));
            self.record(&mission, report, now);
        }
        self.done.len() - done_before
    }

    /// Of the service or free trip, else of the first freight one.
    pub fn present_task(&self, world: &World) -> Option<PresentTask> {
        self.accepted().next()?.present_task(world)
    }

    pub fn task_of(&self, world: &World, id: MissionId) -> Option<PresentTask> {
        self.accepted()
            .find(|mission| mission.id == id)?
            .present_task(world)
    }

    fn close(&mut self, mut mission: Mission, world: &World, day: Option<&mut DayTraffic>) {
        let has_moved = mission.watch.as_ref().is_some_and(TripWatch::has_moved)
            || mission
                .earlier
                .as_ref()
                .is_some_and(|report| report.metres_run > 0.0);
        // One that never left is as if it had not been taken.
        if !has_moved {
            if let MissionKind::Service { departure } = mission.kind
                && let Some(day) = day
            {
                day.release(departure, world.clock_seconds());
            }
            return;
        }
        if let Some(mut report) = mission.take_report(world) {
            report.is_given_up = mission.is_freight()
                || report
                    .stops
                    .last()
                    .is_some_and(|stop| stop.arrival_seconds.is_none());
            self.record(&mission, report, world.clock_seconds());
        }
    }

    fn record(&mut self, mission: &Mission, report: TripReport, end_seconds: f64) {
        let points = mark(&report).points;
        let kilowatt_hours =
            report.energy_used_kilowatt_hours - report.energy_returned_kilowatt_hours;
        let mut pay = economy::pay(mission.price, mission.supply, points, kilowatt_hours);
        if report.is_given_up {
            pay.total = 0.0;
        }
        self.done.push(FinishedMission {
            kind: mission.kind.clone(),
            title: mission.title.clone(),
            points,
            report,
            end_seconds,
            pay,
        });
    }
}

impl Mission {
    fn new(
        id: MissionId,
        kind: MissionKind,
        title: String,
        player: TrainId,
        handling: Handling,
    ) -> Self {
        Self {
            id,
            kind,
            title,
            departure_seconds: None,
            tasks: Vec::new(),
            task_index: 0,
            run_count: 0,
            supply: Supply::FullTrain,
            price: 0.0,
            is_awaiting_train: false,
            loading_since_seconds: None,
            player,
            handling,
            maximum_speed_kilometres_per_hour: 0.0,
            start_station: String::new(),
            sidings: Vec::new(),
            planned_stops: Vec::new(),
            way: Way::ToAsk,
            retry_seconds: 0.0,
            watch: None,
            earlier: None,
            watched_path: None,
        }
    }

    /// A service that has no way yet, or not any more.
    fn is_waiting(&self) -> bool {
        matches!(self.kind, MissionKind::Service { .. }) && !matches!(self.way, Way::Given { .. })
    }

    fn has_left(&self) -> bool {
        self.watch.as_ref().is_some_and(TripWatch::has_moved)
    }

    fn is_at_start(&self, world: &World) -> bool {
        station_of(world, self.player).is_some_and(|(station, _)| station == self.start_station)
    }

    fn is_freight(&self) -> bool {
        matches!(
            self.kind,
            MissionKind::Wagons { .. } | MissionKind::Goods { .. }
        )
    }

    fn plan_service(&mut self, start_station: String, run: &ServiceRun) {
        let stops = &run.stations[1..];
        self.start_station = start_station;
        self.departure_seconds = Some(run.departure_seconds);
        self.maximum_speed_kilometres_per_hour = run.maximum_speed_kilometres_per_hour;
        self.tasks = vec![Task::Run {
            stations: stops.to_vec(),
        }];
        self.planned_stops = stops
            .iter()
            .zip(&run.arrival_seconds)
            .enumerate()
            .map(|(index, (station, &arrival_seconds))| PlannedStation {
                station: station.clone(),
                arrival_seconds,
                departure_seconds: (index + 1 < stops.len())
                    .then_some(arrival_seconds + crate::timetable::DWELL_SECONDS),
            })
            .collect();
    }

    /// Whether the train of a service did not come in time.
    fn is_missed(&self, world: &World) -> bool {
        if self.is_awaiting_train {
            return self
                .departure_seconds
                .is_some_and(|departure| world.clock_seconds() >= departure + LENT_MISSED_SECONDS);
        }
        self.is_waiting()
            && !self.has_left()
            && self
                .departure_seconds
                .is_some_and(|departure| world.clock_seconds() >= departure + MISSED_SECONDS)
            && !self.is_at_start(world)
    }

    fn present_task(&self, world: &World) -> Option<PresentTask> {
        let simple = |instruction| {
            Some(PresentTask {
                instruction,
                planned_seconds: None,
                late_seconds: 0.0,
            })
        };
        match self.tasks.get(self.task_index) {
            Some(Task::Fetch { siding }) => {
                return simple(format!("Couple to the wagons in {}", siding.name));
            }
            Some(Task::Bring { siding }) => {
                return simple(format!("Leave the wagons in {}", siding.name));
            }
            Some(Task::Load { siding }) => {
                return simple(self.goods_instruction(world, "Load", "Loading", siding));
            }
            Some(Task::Unload { siding }) => {
                return simple(self.goods_instruction(world, "Unload", "Unloading", siding));
            }
            Some(Task::Run { .. }) | None => {}
        }
        let now = world.clock_seconds();
        if self.is_waiting() && !self.has_left() && !self.is_at_start(world) {
            return Some(PresentTask {
                instruction: format!("Go to {}", self.start_station),
                planned_seconds: self.departure_seconds,
                late_seconds: self
                    .departure_seconds
                    .map_or(0.0, |departure| (now - departure).max(0.0)),
            });
        }
        let stops = self.watch.as_ref().map(|watch| &watch.report().stops);
        let next = stops.and_then(|stops| stops.iter().find(|stop| stop.arrival_seconds.is_none()));
        let (station, planned_seconds) = match (next, stops) {
            (Some(stop), _) => (stop.station.clone(), stop.planned_arrival_seconds),
            // Before the way is given.
            (None, None) => match self.planned_stops.first() {
                Some(stop) => (stop.station.clone(), Some(stop.arrival_seconds)),
                None => return simple("Shunting".to_owned()),
            },
            (None, Some(stops)) => match stops.last() {
                Some(stop) => return simple(format!("Open the doors at {}", stop.station)),
                None => return simple("Shunting".to_owned()),
            },
        };
        let has_left = self.watch.as_ref().is_some_and(TripWatch::has_moved);
        let departure_delay = self
            .departure_seconds
            .filter(|_| !has_left)
            .map_or(0.0, |departure| now - departure);
        let arrival_delay = planned_seconds.map_or(0.0, |planned| now - planned);
        Some(PresentTask {
            instruction: format!("Next stop: {station}"),
            planned_seconds,
            late_seconds: departure_delay.max(arrival_delay).max(0.0),
        })
    }

    fn goods_instruction(&self, world: &World, verb: &str, doing: &str, siding: &Siding) -> String {
        if let Some(since) = self.loading_since_seconds {
            let left = (since + LOADING_SECONDS - world.clock_seconds()).ceil();
            return format!("{doing}, {left} s left");
        }
        let goods = match &self.kind {
            MissionKind::Goods { goods, .. } => goods.as_str(),
            _ => "goods",
        };
        format!("{verb} {goods} at {}", siding.name)
    }

    /// Returns whether the goods are where they belong.
    fn follow_goods(&mut self, world: &World, owned_vehicles: &BTreeSet<VehicleId>) -> bool {
        let MissionKind::Goods { wagon_count, .. } = self.kind else {
            return false;
        };
        let Some(train) = world.trains.get(&self.player) else {
            return false;
        };
        let Some(Task::Load { siding } | Task::Unload { siding }) = self.tasks.get(self.task_index)
        else {
            return false;
        };
        let count_there = own_wagons(train, owned_vehicles)
            .filter(|vehicle| vehicle_stands_on(world, train, vehicle, siding))
            .count();
        let is_there = train.speed().abs() < STANDSTILL_SPEED && count_there >= wagon_count;
        let now = world.clock_seconds();
        self.loading_since_seconds = is_there.then(|| self.loading_since_seconds.unwrap_or(now));
        let is_loaded_or_loading = self.task_index > 0 || self.loading_since_seconds.is_some();
        let is_pulling = is_loaded_or_loading && own_wagons(train, owned_vehicles).next().is_some();
        self.watch_trips(world, is_pulling);
        if self
            .loading_since_seconds
            .is_none_or(|since| now - since < LOADING_SECONDS)
        {
            return false;
        }
        self.loading_since_seconds = None;
        self.task_index += 1;
        self.task_index == self.tasks.len()
    }

    /// Watches each trip started while the train pulls what the mission is about.
    fn watch_trips(&mut self, world: &World, is_pulling: bool) {
        if is_pulling {
            let path = world.trips.get(&self.player).map(|trip| &trip.path);
            if path.is_some() && path != self.watched_path.as_ref() {
                self.watched_path = path.cloned();
                self.earlier = self.take_report(world);
                // No time limit.
                self.watch = TripWatch::new(world, self.player, Vec::new());
            }
            if let Some(report) = self.watch.as_mut().and_then(|watch| watch.follow(world)) {
                self.watch = None;
                match &mut self.earlier {
                    Some(earlier) => earlier.add(report),
                    None => self.earlier = Some(report),
                }
            }
        } else if self.watch.is_some() {
            self.earlier = self.take_report(world);
            self.watched_path = None;
        }
    }

    /// Asks the way of a service in time, and gives it back when the train does not use it.
    fn follow_way(&mut self, world: &mut World) {
        let Some(departure_seconds) = self.departure_seconds else {
            return;
        };
        let now = world.clock_seconds();
        let Some(train) = world.trains.get(&self.player) else {
            return;
        };
        let are_doors_closed = train.are_doors_closed();
        let is_power_off = train.controls().power == 0.0;
        let has_left = self.has_left();
        // A change of cab, a coupling or a cut removes the trip.
        if matches!(self.way, Way::Given { .. }) && !world.trips.contains_key(&self.player) {
            if !has_left {
                self.watch = None;
            }
            // Asked again once the driver is ready, not against what they are doing.
            self.way = Way::TakenBack {
                were_doors_closed: are_doors_closed,
                was_power_off: is_power_off,
            };
            return;
        }
        match self.way {
            Way::ToAsk => {
                if now >= departure_seconds - WAY_SECONDS
                    && now >= self.retry_seconds
                    && (has_left || self.is_at_start(world))
                    && self.ask_way(world, departure_seconds).is_err()
                {
                    self.retry_seconds = now + RETRY_SECONDS;
                }
            }
            Way::Given { seconds } => {
                if now >= departure_seconds.max(seconds) + LATE_SECONDS && !has_left {
                    world.cancel_trip(self.player);
                    self.watch = None;
                    self.way = Way::TakenBack {
                        were_doors_closed: are_doors_closed,
                        was_power_off: is_power_off,
                    };
                }
            }
            Way::TakenBack {
                were_doors_closed,
                was_power_off,
            } => {
                let is_ready =
                    (are_doors_closed && !were_doors_closed) || (!is_power_off && was_power_off);
                if is_ready {
                    self.way = Way::ToAsk;
                    self.retry_seconds = now;
                } else {
                    self.way = Way::TakenBack {
                        were_doors_closed: are_doors_closed,
                        was_power_off: is_power_off,
                    };
                }
            }
        }
    }

    fn ask_way(&mut self, world: &mut World, departure_seconds: f64) -> anyhow::Result<()> {
        // Of those of the report: what is left of a service under way.
        let served_count = self.watch.as_ref().and_then(|watch| {
            let stops = &watch.report().stops;
            stops
                .iter()
                .rposition(|stop| stop.arrival_seconds.is_some())
        });
        let first_left = served_count
            .map_or(0, |index| index + 1)
            .min(self.planned_stops.len().saturating_sub(1));
        let (destination, between) = self.planned_stops[first_left..]
            .split_last()
            .context("this service goes nowhere")?;
        let between: Vec<&str> = between.iter().map(|stop| stop.station.as_str()).collect();
        let plan = world.plan_next_trip(
            self.player,
            &platforms_of(&world.track, &destination.station),
            &between,
            self.maximum_speed_kilometres_per_hour,
        )?;
        let now = world.clock_seconds();
        world.start_next_trip_from(self.player, plan, self.handling, departure_seconds.max(now))?;
        let trip = world.trips.get(&self.player).context("no trip was given")?;
        let times = trip
            .stops
            .iter()
            .filter_map(|stop| {
                let station = &world.track.platform(stop.platform)?.station;
                let planned = self.planned_stops.iter().find(|p| p.station == *station)?;
                Some(StopTime {
                    platform: stop.platform,
                    arrival_seconds: planned.arrival_seconds,
                    departure_seconds: planned.departure_seconds,
                })
            })
            .collect();
        match &mut self.watch {
            Some(watch) if watch.has_moved() => watch.resume(world),
            _ => self.watch = TripWatch::new(world, self.player, times),
        }
        self.way = Way::Given { seconds: now };
        self.run_count += 1;
        Ok(())
    }

    /// Watches each trip that the player starts while pulling some of the wagons. Returns whether
    /// all of them are where they belong.
    fn follow_wagons(&mut self, world: &World) -> bool {
        let MissionKind::Wagons {
            from,
            to,
            ref wagons,
        } = self.kind
        else {
            return false;
        };
        let wagons = wagons.clone();
        let Some(train) = world.trains.get(&self.player) else {
            return false;
        };
        let is_pulling = train
            .vehicles
            .iter()
            .any(|vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id)));
        self.watch_trips(world, is_pulling);

        let siding_of = |id| self.sidings.iter().find(|siding| siding.id == id);
        let Some(destination) = siding_of(to) else {
            return false;
        };
        // Those that are not delivered, each with the train it stands in.
        let mut missing = wagons
            .iter()
            .map(|&id| vehicle_of(world, id))
            .filter(|found| {
                !found.is_some_and(|(train_id, train, vehicle)| {
                    train_id != self.player && vehicle_stands_on(world, train, vehicle, destination)
                })
            })
            .peekable();
        if missing.peek().is_none() {
            return true;
        }
        self.task_index = usize::from(is_pulling);
        if !is_pulling {
            let present = missing.flatten().find_map(|(_, train, vehicle)| {
                self.sidings
                    .iter()
                    .find(|siding| vehicle_stands_on(world, train, vehicle, siding))
            });
            if let Some(siding) = present.or_else(|| siding_of(from)).cloned() {
                self.tasks[0] = Task::Fetch { siding };
            }
        }
        false
    }

    /// Of all the trips so far, which are then no longer watched.
    fn take_report(&mut self, world: &World) -> Option<TripReport> {
        let present = self.watch.take().map(|watch| watch.give_up(world));
        let report = match (self.earlier.take(), present) {
            (Some(mut earlier), Some(present)) => {
                earlier.add(present);
                Some(earlier)
            }
            (earlier, present) => earlier.or(present),
        };
        report.map(|mut report| {
            report.is_given_up = false;
            // Those of a mission that moves wagons are only places to turn back.
            if self.is_freight() {
                report.stops.clear();
            }
            report
        })
    }
}

/// The station of the platform where the train stands.
fn station_of(world: &World, id: TrainId) -> Option<(String, PlatformId)> {
    let train = world.trains.get(&id)?;
    if train.speed().abs() >= STANDSTILL_SPEED {
        return None;
    }
    let platforms = train.travel_path().platforms(&world.track);
    let under = platforms.iter().find(|platform| {
        platform.start_distance < train.front_distance()
            && train.rear_distance() < platform.end_distance
    })?;
    let platform = world.track.platform(under.platform)?;
    Some((platform.station.clone(), under.platform))
}

/// Of the front of the train.
fn front_of(world: &World, id: TrainId) -> Option<DVec3> {
    let train = world.trains.get(&id)?;
    let path = train.travel_path();
    Some(path.pose_at(&world.track, train.front_distance()).position)
}

fn position_on(track: &Track, segment: SegmentId, distance: f64) -> Option<DVec3> {
    Some(track.segment(segment)?.pose_at(distance).position)
}

fn middle_of(track: &Track, siding: &Siding) -> Option<DVec3> {
    let distance = (siding.start_distance + siding.end_distance) / 2.0;
    position_on(track, siding.segment, distance)
}

fn vehicle_of(world: &World, id: VehicleId) -> Option<(TrainId, &Train, &Vehicle)> {
    world.trains.iter().find_map(|(&train_id, train)| {
        let vehicle = train.vehicles.iter().find(|v| v.id == Some(id))?;
        Some((train_id, train, vehicle))
    })
}

fn service_offer(
    world: &World,
    front: Option<DVec3>,
    (departure, station, takes_over, run): (usize, String, Option<TrainId>, ServiceRun),
    supply: Supply,
) -> MissionOffer {
    let start = platforms_of(&world.track, &station)
        .first()
        .and_then(|&id| world.track.platform(id))
        .and_then(|platform| {
            let distance = (platform.start_distance + platform.end_distance) / 2.0;
            position_on(&world.track, platform.segment, distance)
        });
    let stop_count = run.arrival_seconds.len();
    let price = economy::service_price(run.metres, stop_count);
    MissionOffer {
        kind: MissionKind::Service { departure },
        title: format!("{station} - {}", run.stations[run.stations.len() - 1]),
        departure_seconds: Some(run.departure_seconds),
        arrival_seconds: run.arrival_seconds.last().copied(),
        metres: run.metres,
        stop_count,
        comes_from: run.comes_from,
        takes_over,
        place: station,
        empty_metres: front
            .zip(start)
            .map_or(0.0, |(front, start)| front.distance(start)),
        supply,
        price,
        pay: price * supply.share(),
    }
}

/// Without cabs, among those that the player owns.
fn own_wagons<'a>(
    train: &'a Train,
    owned_vehicles: &'a BTreeSet<VehicleId>,
) -> impl Iterator<Item = &'a Vehicle> {
    train.vehicles.iter().filter(|vehicle| {
        vehicle.cabs.is_empty() && vehicle.id.is_some_and(|id| owned_vehicles.contains(&id))
    })
}

/// SplitMix64: the same number always gives the same draw.
fn scrambled(number: u64) -> u64 {
    let mut mixed = number.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// Cuts the wagons of this contract out of the player's train, and puts them back.
fn put_back(world: &mut World, mission: &Mission, player: TrainId) {
    let MissionKind::Wagons { from, wagons, .. } = &mission.kind else {
        return;
    };
    let Some(rake) = world
        .trains
        .get_mut(&player)
        .and_then(|train| train.take_vehicles(wagons))
    else {
        return;
    };
    let mut number = FIRST_CUT_TRAIN_NUMBER;
    while world.trains.contains_key(&TrainId(number)) {
        number += 1;
    }
    world.add_standing_train(TrainId(number), rake);
    put_in_a_siding(world, mission, TrainId(number), *from);
}

/// Those of this contract that were left outside any siding.
fn put_back_strays(world: &mut World, mission: &Mission) {
    let MissionKind::Wagons { from, wagons, .. } = &mission.kind else {
        return;
    };
    let strays: Vec<TrainId> = world
        .trains
        .iter()
        .filter(|(_, train)| {
            !train.has_driver()
                && train
                    .vehicles
                    .iter()
                    .all(|vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id)))
                && !mission
                    .sidings
                    .iter()
                    .any(|siding| stands_on(world, train, siding))
        })
        .map(|(&id, _)| id)
        .collect();
    for id in strays {
        put_in_a_siding(world, mission, id, *from);
    }
}

/// In the siding they came from, or in another one when there is no room left.
fn put_in_a_siding(world: &mut World, mission: &Mission, id: TrainId, from: SidingId) {
    let Some(length) = world.trains.get(&id).map(Train::length) else {
        return;
    };
    let yard = YardFile {
        version: 1,
        sidings: mission.sidings.clone(),
        standing_trains: Vec::new(),
    };
    let place = yard
        .sidings
        .iter()
        .find(|siding| siding.id == from)
        .and_then(|siding| {
            let front_distance = world.free_front_on(siding, length, &[id])?;
            Some((siding.clone(), front_distance))
        })
        .or_else(|| world.free_place_ignoring(&yard, length, false, &[id]));
    // shortcut: with every siding full, they stay where they are.
    if let Some((siding, front_distance)) = place {
        // A place that was found takes them.
        let _ = world.relocate_train(id, &siding, front_distance);
    }
}

fn wagon_offers(
    freight: &[Mission],
    owned_vehicles: &BTreeSet<VehicleId>,
    world: &World,
    day: Option<&DayTraffic>,
    yard: &YardFile,
    player: TrainId,
) -> Vec<MissionOffer> {
    let mut offers = Vec::new();
    let (Some(train), Some(front)) = (world.trains.get(&player), front_of(world, player)) else {
        return offers;
    };
    // A locomotive, not a trainset.
    let can_pull = train.has_driver()
        && train
            .vehicles
            .iter()
            .any(|vehicle| vehicle.systems.declaration().is_powered)
        && [Side::Left, Side::Right]
            .iter()
            .all(|&side| train.door_state(side).is_none());
    if !can_pull {
        return offers;
    }
    let locomotive_length: f64 = train
        .vehicles
        .iter()
        .filter(|vehicle| !vehicle.cabs.is_empty())
        .map(|vehicle| vehicle.shape.length)
        .sum();
    let accepted: Vec<(SidingId, &[VehicleId])> = freight
        .iter()
        .filter_map(|mission| match &mission.kind {
            MissionKind::Wagons { to, wagons, .. } => Some((*to, wagons.as_slice())),
            _ => None,
        })
        .collect();
    let promised_length = |siding: SidingId| -> f64 {
        accepted
            .iter()
            .filter(|(to, _)| *to == siding)
            .flat_map(|(_, wagons)| wagons.iter())
            .filter_map(|&id| vehicle_of(world, id))
            .map(|(_, _, vehicle)| vehicle.shape.length)
            .sum()
    };

    let mut standing: Vec<(f64, &Train, Vec<VehicleId>, &Siding, DVec3)> = world
        .trains
        .values()
        .filter(|rake| {
            !rake.has_driver()
                && rake.speed().abs() < STANDSTILL_SPEED
                && rake.vehicles.iter().all(|vehicle| vehicle.cabs.is_empty())
        })
        .filter_map(|rake| {
            let ids: Vec<VehicleId> = rake.vehicles.iter().map(|v| v.id).collect::<Option<_>>()?;
            if ids.iter().any(|id| owned_vehicles.contains(id))
                || accepted
                    .iter()
                    .any(|(_, wagons)| ids.iter().any(|id| wagons.contains(id)))
            {
                return None;
            }
            let mut sidings = yard.sidings.iter();
            let from = sidings.find(|siding| stands_on(world, rake, siding))?;
            let place = middle_of(&world.track, from)?;
            Some((front.distance(place), rake, ids, from, place))
        })
        .collect();
    standing.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut destinations: Vec<SidingId> = Vec::new();
    for (empty_metres, rake, wagons, from, from_place) in standing {
        let length = locomotive_length + rake.length();
        let mut free: Vec<(f64, &Siding)> = yard
            .sidings
            .iter()
            .filter(|siding| {
                siding.id != from.id
                    && siding.length() >= length + promised_length(siding.id)
                    && is_empty(world, siding)
                    && !day.is_some_and(|day| day.is_on_a_service(siding.segment))
            })
            .filter_map(|siding| {
                let place = middle_of(&world.track, siding)?;
                Some((from_place.distance(place), siding))
            })
            .collect();
        free.sort_by(|a, b| a.0.total_cmp(&b.0));
        // One in the same yard, and one that takes the wagons along the line.
        for is_haul in [false, true] {
            if offers.len() == LARGEST_WAGON_OFFERS {
                return offers;
            }
            let Some(&(metres, to)) = free.iter().find(|(metres, siding)| {
                (*metres >= HAUL_DISTANCE) == is_haul && !destinations.contains(&siding.id)
            }) else {
                continue;
            };
            destinations.push(to.id);
            offers.push(MissionOffer {
                title: format!("{} wagons from {} to {}", wagons.len(), from.name, to.name),
                kind: MissionKind::Wagons {
                    from: from.id,
                    to: to.id,
                    wagons: wagons.clone(),
                },
                departure_seconds: None,
                arrival_seconds: None,
                // As the crow flies: the way depends on where the driver turns back.
                metres,
                stop_count: 0,
                comes_from: None,
                takes_over: None,
                place: from.name.clone(),
                empty_metres,
                supply: Supply::Locomotive,
                price: economy::freight_price(metres, wagons.len()),
                pay: economy::freight_price(metres, wagons.len()) * Supply::Locomotive.share(),
            });
        }
    }
    offers
}

pub fn way_of(
    world: &World,
    day: Option<&DayTraffic>,
    yard: Option<&YardFile>,
    kind: &MissionKind,
) -> Option<MissionWay> {
    let track = &world.track;
    match *kind {
        MissionKind::Free => None,
        MissionKind::Service { departure } => {
            let (trip, from_distance) = day?.way_of_departure(departure)?;
            let to_distance = trip.stops.last()?.end_distance;
            Some(MissionWay {
                from_distance,
                to_distance,
                ends: [from_distance, to_distance]
                    .map(|distance| trip.path.pose_at(track, distance).position),
                stops: trip
                    .stops
                    .iter()
                    .filter_map(|stop| {
                        let platform = track.platform(stop.platform)?;
                        Some((stop.end_distance, platform.station.clone()))
                    })
                    .collect(),
                path: Some(trip.path.clone()),
            })
        }
        MissionKind::Wagons { from, to, .. } | MissionKind::Goods { from, to, .. } => {
            let sidings = &yard?.sidings;
            let siding = |id| sidings.iter().find(|siding| siding.id == id);
            let (from, to) = (siding(from)?, siding(to)?);
            let middle = |siding: &Siding| TrackPosition {
                segment: siding.segment,
                distance: (siding.start_distance + siding.end_distance) / 2.0,
            };
            let (origin, destination) = (middle(from), middle(to));
            let path = [Direction::Forward, Direction::Backward]
                .into_iter()
                .filter_map(|direction| Path::find(track, origin, direction, &[destination]).ok())
                .min_by_key(|path| path.cost(track));
            let (mut from_distance, mut to_distance) = (0.0, 0.0);
            if let Some(path) = &path {
                let travelled = |position: TrackPosition, direction| {
                    let length = track.segment(position.segment).map_or(0.0, |s| s.length());
                    match direction {
                        Direction::Forward => (position.distance, length),
                        Direction::Backward => (length - position.distance, length),
                    }
                };
                let first = path.segments().next()?;
                let last = path.segments().last()?;
                from_distance = travelled(origin, first.direction).0;
                let (into_last, last_length) = travelled(destination, last.direction);
                to_distance = path.length() - last_length + into_last;
            }
            Some(MissionWay {
                path,
                from_distance,
                to_distance,
                ends: [middle_of(track, from)?, middle_of(track, to)?],
                stops: Vec::new(),
            })
        }
    }
}

/// Whether all of the train is on the siding, but for a small margin.
fn stands_on(world: &World, train: &Train, siding: &Siding) -> bool {
    train
        .vehicles
        .iter()
        .all(|vehicle| vehicle_stands_on(world, train, vehicle, siding))
}

fn vehicle_stands_on(world: &World, train: &Train, vehicle: &Vehicle, siding: &Siding) -> bool {
    [
        vehicle.front_distance,
        vehicle.front_distance - vehicle.shape.length,
    ]
    .into_iter()
    .all(|distance| {
        let (position, _) = train.body_path().locate(&world.track, distance);
        position.segment == siding.segment
            && position.distance >= siding.start_distance - SIDING_MARGIN
            && position.distance <= siding.end_distance + SIDING_MARGIN
    })
}

/// Whether no train touches the segment of the siding.
fn is_empty(world: &World, siding: &Siding) -> bool {
    world.trains.values().all(|train| {
        let (Some(first), Some(last)) = (train.vehicles.first(), train.vehicles.last()) else {
            return true;
        };
        let rear = last.front_distance - last.shape.length;
        train
            .body_path()
            .segments_between(rear, first.front_distance)
            .all(|(step, _)| step.segment != siding.segment)
    })
}
