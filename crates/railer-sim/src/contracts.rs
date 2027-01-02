//! The contracts of a career: see "Contracts" in docs/PLAN.md. The player does all the work by
//! hand, so a contract only reads the world, and moves wagons only when it is given up.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use anyhow::{Context, ensure};
use glam::DVec3;

use crate::day_traffic::platforms_of;
use crate::economy::{self, Supply};
use crate::format::services::ServicesFile;
use crate::format::track::Side;
use crate::format::yard::{Siding, SidingId, YardFile};
use crate::goods::Goods;
use crate::load_condition::{
    Condition, CurveWatch, LossCause, Shaken, SpoilingWatch, TrainWatch, shock_loss, side_force,
};
use crate::track::Track;
use crate::train::{DoorState, Train, TrainId, Vehicle, VehicleId};
use crate::trip::{PlatformCall, Trip};
use crate::world::{Event, STANDSTILL_SPEED, World};

/// Metres past the ends of a siding where wagons still count as being on it.
const SIDING_MARGIN: f64 = 5.0;
/// Room left at a destination beyond the wagons themselves.
const SPARE_METRES: f64 = 20.0;
/// Of the straight line, what the way by the track is taken to be.
const DETOUR: f64 = 1.1;
/// For everybody, while there are no licences.
const LONGEST_METRES: f64 = 60_000.0;
const FREIGHT_OFFERS: usize = 12;
/// The nearest free wagons that are looked at, so that a network does not take longer than a line.
const MOST_RAKES: usize = 40;
/// Among them, moves inside one site.
const MOVE_OFFERS: usize = 3;
/// A rake of this many wagons is also offered by half.
const SMALLEST_HALVED_RAKE: usize = 4;
const PASSENGER_OFFERS: usize = 10;
const FEWEST_STATIONS: usize = 3;
const MOST_STATIONS: usize = 8;
/// Trains cut when a contract is given up are numbered from this.
const FIRST_CUT_TRAIN_NUMBER: u32 = 500;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ContractId(pub u32);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ContractKind {
    Freight {
        from: SidingId,
        to: SidingId,
        wagons: Vec<VehicleId>,
        /// The same in each wagon. Nothing when they are empty.
        goods: Option<Goods>,
    },
    Passengers {
        consist: String,
        stations: Vec<String>,
    },
}

#[derive(Clone, Debug)]
pub struct ContractOffer {
    pub kind: ContractKind,
    pub title: String,
    pub from: String,
    pub to: String,
    /// Where it starts, in the world.
    pub place: DVec3,
    pub metres: f64,
    pub supply: Supply,
    /// For a perfect condition.
    pub pay: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Contract {
    pub id: ContractId,
    pub kind: ContractKind,
    pub title: String,
    pub from: String,
    pub to: String,
    pub metres: f64,
    pub supply: Supply,
    pub price: f64,
    pub condition: Condition,
    /// Of a passenger contract, one per station after the first.
    pub stops: Vec<ContractStop>,
    spoiling: SpoilingWatch,
    #[serde(skip)]
    curve: CurveWatch,
    /// Whether `ContractStop::track` was looked for since the contract was taken or loaded.
    #[serde(skip)]
    has_tracks: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ContractStop {
    pub station: String,
    pub is_served: bool,
    /// Where trains usually stop that way. Only advice: any platform of the station will do.
    #[serde(skip)]
    pub track: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FinishedContract {
    pub id: ContractId,
    pub kind: ContractKind,
    pub title: String,
    pub condition: Condition,
    pub stops: Vec<ContractStop>,
    pub price: f64,
    pub share: f64,
    pub total: f64,
    pub is_given_up: bool,
    pub end_seconds: f64,
}

#[derive(Default, Deserialize, Serialize)]
pub struct ContractBook {
    pub accepted: Vec<Contract>,
    pub done: Vec<FinishedContract>,
    next_contract_number: u32,
    #[serde(skip)]
    train_watches: BTreeMap<TrainId, TrainWatch>,
}

/// `EAOS 142, 143`: the type is said once.
fn short_labels(labels: &[String]) -> String {
    let mut said_type = None;
    let parts: Vec<&str> = labels
        .iter()
        .map(|label| {
            let (wagon_type, number) = label.rsplit_once(' ').unwrap_or(("", label));
            if said_type.replace(wagon_type) == Some(wagon_type) {
                number
            } else {
                label
            }
        })
        .collect();
    parts.join(", ")
}

impl ContractBook {
    /// `services` gives the lines of the passenger contracts. `player` is the own train that the
    /// player drives, if any: it takes passengers for the whole pay when it has doors. With a place,
    /// those that start the nearest to it come first, and the far ones are left out.
    pub fn offers(
        &self,
        world: &World,
        yard: Option<&YardFile>,
        services: Option<&ServicesFile>,
        player: Option<TrainId>,
        near: Option<DVec3>,
    ) -> Vec<ContractOffer> {
        let mut offers = yard.map_or_else(Vec::new, |yard| self.freight_offers(world, yard, near));
        if let Some(services) = services
            && !self.has_passengers()
        {
            let has_doors = player
                .and_then(|id| world.trains.get(&id))
                .is_some_and(|train| train.door_state(Side::Left).is_some());
            offers.extend(passenger_offers(world, services, has_doors, near));
        }
        offers
    }

    fn freight_offers(
        &self,
        world: &World,
        yard: &YardFile,
        near: Option<DVec3>,
    ) -> Vec<ContractOffer> {
        // Free wagons of the clients, with what they carry and the siding they stand in. Those of one
        // train that carry other goods are for another client.
        let mut rakes: Vec<(Vec<VehicleId>, Option<Goods>, &Siding)> = world
            .every_train()
            .map(|(_, train)| train)
            .filter(|train| {
                !train.has_driver()
                    && train.speed().abs() < STANDSTILL_SPEED
                    && train.vehicles.iter().all(|vehicle| {
                        vehicle.id.is_some() && vehicle.code.is_some() && vehicle.cabs.is_empty()
                    })
            })
            .filter_map(|train| {
                let from = yard
                    .sidings
                    .iter()
                    .find(|siding| stands_on(world, train, siding))?;
                let wagons: Vec<(VehicleId, Option<Goods>)> = train
                    .vehicles
                    .iter()
                    .filter_map(|vehicle| Some((vehicle.id?, vehicle.goods())))
                    .filter(|&(id, _)| self.contract_of(id).is_none())
                    .collect();
                Some(
                    wagons
                        .chunk_by(|(_, first), (_, second)| first == second)
                        .map(|rake| (rake.iter().map(|&(id, _)| id).collect(), rake[0].1, from))
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect();
        if let Some(near) = near
            && rakes.len() > MOST_RAKES
        {
            let distance = |siding: &Siding| {
                middle_of(world, siding).map_or(f64::INFINITY, |place| place.distance(near))
            };
            rakes.sort_by(|(.., first), (.., second)| distance(first).total_cmp(&distance(second)));
            rakes.truncate(MOST_RAKES);
        }
        rakes.sort_by_key(|(wagons, ..)| wagons.iter().min().copied());

        let mut moves: Vec<ContractOffer> = Vec::new();
        let mut hauls: Vec<ContractOffer> = Vec::new();
        let mut used: BTreeMap<SidingId, usize> = BTreeMap::new();
        for (is_move, is_half) in [(true, false), (false, false), (false, true)] {
            for &(ref wagons, goods, from) in &rakes {
                if is_move && moves.len() == MOVE_OFFERS {
                    break;
                }
                // Stable while nothing changes: drawn from the wagons and what is done.
                let first = wagons.iter().min().map_or(0, |id| u64::from(id.0));
                let seed = scrambled((first << 32) | self.done.len() as u64);
                let group = if !is_half {
                    wagons.as_slice()
                } else if wagons.len() >= SMALLEST_HALVED_RAKE {
                    let half = wagons.len() / 2;
                    if seed & 1 == 0 {
                        &wagons[..half]
                    } else {
                        &wagons[wagons.len() - half..]
                    }
                } else {
                    continue;
                };
                let length: f64 = group
                    .iter()
                    .filter_map(|&id| vehicle_of(world, id))
                    .map(|(_, _, vehicle)| vehicle.shape.length)
                    .sum();
                let Some(from_place) = middle_of(world, from) else {
                    continue;
                };
                let destination = yard
                    .sidings
                    .iter()
                    .filter(|to| {
                        to.id != from.id
                            && !to.is_kept_clear
                            && (to.site() == from.site()) == is_move
                            && self.room_on(world, to, group) >= length + SPARE_METRES
                    })
                    .filter_map(|to| {
                        let metres = from_place.distance(middle_of(world, to)?) * DETOUR;
                        (metres <= LONGEST_METRES).then_some((to, metres))
                    })
                    .min_by_key(|(to, _)| {
                        let count = used.get(&to.id).copied().unwrap_or(0);
                        (count, scrambled(seed ^ u64::from(to.id.0)))
                    });
                let Some((to, metres)) = destination else {
                    continue;
                };
                *used.entry(to.id).or_default() += 1;
                let price = if is_move {
                    economy::move_price(group.len())
                } else {
                    economy::freight_price(metres, group.len(), goods)
                };
                let count = group.len();
                let plural = if count == 1 { "" } else { "s" };
                let what = match goods {
                    Some(goods) => format!("{count} wagon{plural} of {}", goods.name()),
                    None => format!("{count} empty wagon{plural}"),
                };
                let list = if is_move { &mut moves } else { &mut hauls };
                list.push(ContractOffer {
                    kind: ContractKind::Freight {
                        from: from.id,
                        to: to.id,
                        wagons: group.to_vec(),
                        goods,
                    },
                    title: format!("{what} to {}", to.name),
                    from: from.name.clone(),
                    to: to.name.clone(),
                    place: from_place,
                    metres,
                    supply: Supply::OwnTrain,
                    pay: economy::contract_pay(price, Supply::OwnTrain, 1.0),
                });
            }
        }
        if near.is_none() {
            hauls.truncate(FREIGHT_OFFERS - moves.len());
        }
        hauls.extend(moves);
        put_nearest_first(&mut hauls, near);
        hauls.truncate(FREIGHT_OFFERS);
        hauls
    }

    /// What is left of a siding for more wagons than `coming`, in metres.
    fn room_on(&self, world: &World, siding: &Siding, coming: &[VehicleId]) -> f64 {
        let mut room = siding.length();
        for (_, train) in world.every_train() {
            room -= train
                .vehicles
                .iter()
                .filter(|vehicle| !vehicle.id.is_some_and(|id| coming.contains(&id)))
                .filter(|vehicle| vehicle_stands_on(world, train, vehicle, siding))
                .map(|vehicle| vehicle.shape.length)
                .sum::<f64>();
        }
        for contract in &self.accepted {
            let ContractKind::Freight { to, wagons, .. } = &contract.kind else {
                continue;
            };
            if *to != siding.id {
                continue;
            }
            room -= wagons
                .iter()
                .filter_map(|&id| vehicle_of(world, id))
                .filter(|(_, train, vehicle)| !vehicle_stands_on(world, train, vehicle, siding))
                .map(|(_, _, vehicle)| vehicle.shape.length)
                .sum::<f64>();
        }
        room
    }

    fn has_passengers(&self) -> bool {
        self.accepted
            .iter()
            .any(|contract| matches!(contract.kind, ContractKind::Passengers { .. }))
    }

    /// Several freight ones at once, one passenger one. The error is for the player.
    pub fn take(
        &mut self,
        world: &World,
        yard: Option<&YardFile>,
        offer: &ContractOffer,
    ) -> anyhow::Result<ContractId> {
        let mut stops = Vec::new();
        let price = match &offer.kind {
            ContractKind::Freight {
                from,
                to,
                wagons,
                goods,
            } => {
                let yard = yard.context("there is no yard")?;
                let from = siding_of(yard, *from)?;
                let to = siding_of(yard, *to)?;
                let mut length = 0.0;
                for &id in wagons {
                    let (_, train, vehicle) =
                        vehicle_of(world, id).context("these wagons are gone")?;
                    ensure!(
                        !train.has_driver() && self.contract_of(id).is_none(),
                        "these wagons are not free any more"
                    );
                    length += vehicle.shape.length;
                }
                ensure!(
                    !to.is_kept_clear && self.room_on(world, to, wagons) >= length + SPARE_METRES,
                    "there is no room left on {}",
                    to.name
                );
                if from.site() == to.site() {
                    economy::move_price(wagons.len())
                } else {
                    economy::freight_price(offer.metres, wagons.len(), *goods)
                }
            }
            ContractKind::Passengers { stations, .. } => {
                ensure!(!self.has_passengers(), "one passenger contract at a time");
                stops = stations
                    .iter()
                    .skip(1)
                    .map(|station| ContractStop {
                        station: station.clone(),
                        is_served: false,
                        track: None,
                    })
                    .collect();
                economy::passenger_price(offer.metres, stops.len())
            }
        };
        let id = ContractId(self.next_contract_number);
        self.next_contract_number += 1;
        self.accepted.push(Contract {
            id,
            kind: offer.kind.clone(),
            title: offer.title.clone(),
            from: offer.from.clone(),
            to: offer.to.clone(),
            metres: offer.metres,
            supply: offer.supply,
            price,
            condition: Condition::default(),
            stops,
            spoiling: SpoilingWatch::default(),
            curve: CurveWatch::default(),
            has_tracks: false,
        });
        Ok(id)
    }

    /// What keeps the contract from being handed in, for the player. Empty when it is ready.
    pub fn missing(
        &self,
        world: &World,
        yard: Option<&YardFile>,
        player: Option<TrainId>,
        id: ContractId,
    ) -> Vec<String> {
        let Some(contract) = self.contract(id) else {
            return vec!["There is no such contract".to_owned()];
        };
        match &contract.kind {
            ContractKind::Freight { to, wagons, .. } => {
                let Some(to) = yard.and_then(|yard| siding_of(yard, *to).ok()) else {
                    return vec!["There is no such siding".to_owned()];
                };
                let site = format!("not on {}", to.name);
                // One line per reason, with all its wagons.
                let mut reasons: Vec<(&str, Vec<String>)> = Vec::new();
                for &id in wagons {
                    let Some((train_id, train, vehicle)) = vehicle_of(world, id) else {
                        return vec!["A wagon is gone".to_owned()];
                    };
                    let reason = if Some(train_id) == player {
                        "still coupled to your train"
                    } else if train.has_driver() {
                        "still coupled to a train with a driver"
                    } else if !vehicle_stands_on(world, train, vehicle, to) {
                        site.as_str()
                    } else if vehicle.speed.abs() >= STANDSTILL_SPEED {
                        "still moving"
                    } else {
                        continue;
                    };
                    let label = vehicle.label().unwrap_or_default();
                    match reasons.iter_mut().find(|(known, _)| *known == reason) {
                        Some((_, labels)) => labels.push(label),
                        None => reasons.push((reason, vec![label])),
                    }
                }
                reasons
                    .into_iter()
                    .map(|(reason, labels)| {
                        let verb = if labels.len() == 1 { "is" } else { "are" };
                        format!("{} {verb} {reason}", short_labels(&labels))
                    })
                    .collect()
            }
            ContractKind::Passengers { .. } => contract
                .stops
                .last()
                .filter(|stop| !stop.is_served)
                .map(|stop| format!("{} is not served yet", stop.station))
                .into_iter()
                .collect(),
        }
    }

    /// The last of `done` afterwards. The error is for the player.
    pub fn hand_in(
        &mut self,
        world: &mut World,
        yard: Option<&YardFile>,
        player: Option<TrainId>,
        id: ContractId,
    ) -> anyhow::Result<()> {
        let contract = self.contract(id).context("there is no such contract")?;
        let missing = self.missing(world, yard, player, id);
        ensure!(missing.is_empty(), "{}", missing.join(", "));
        if let ContractKind::Freight {
            from,
            to,
            wagons,
            goods,
        } = &contract.kind
            && let Some(yard) = yard
            && siding_of(yard, *from)?.site() != siding_of(yard, *to)?.site()
        {
            exchange_goods(world, wagons, *goods, self.done.len() as u64);
        }
        self.record(world, id, false);
        Ok(())
    }

    /// Its wagons go back where they were, when they are not in a train that moves. Pays nothing.
    pub fn give_up(
        &mut self,
        world: &mut World,
        yard: Option<&YardFile>,
        id: ContractId,
    ) -> anyhow::Result<()> {
        let contract = self.contract(id).context("there is no such contract")?;
        if let ContractKind::Freight { from, wagons, .. } = &contract.kind {
            let holders: Vec<TrainId> = world
                .every_train()
                .filter(|(_, train)| {
                    let mut vehicles = train.vehicles.iter();
                    vehicles.any(|vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id)))
                })
                .map(|(train_id, _)| train_id)
                .collect();
            ensure!(
                holders
                    .iter()
                    .all(|&id| world.train(id).is_some_and(|train| !train.has_driver())),
                "uncouple the wagons of this contract from your train first"
            );
            if let Some(yard) = yard {
                for train_id in holders {
                    put_back(world, yard, train_id, *from, wagons);
                }
            }
        }
        self.record(world, id, true);
        Ok(())
    }

    /// For tests of the game: handed in as it is, whatever is missing.
    pub fn complete(&mut self, world: &World, id: ContractId) {
        self.record(world, id, false);
    }

    fn record(&mut self, world: &World, id: ContractId, is_given_up: bool) {
        let Some(index) = self.accepted.iter().position(|contract| contract.id == id) else {
            return;
        };
        let contract = self.accepted.remove(index);
        let price = match contract.kind {
            // A missed stop is not paid.
            ContractKind::Passengers { .. } => economy::passenger_price(
                contract.metres,
                contract.stops.iter().filter(|stop| stop.is_served).count(),
            ),
            ContractKind::Freight { .. } => contract.price,
        };
        let total = if is_given_up {
            0.0
        } else {
            economy::contract_pay(price, contract.supply, contract.condition.share)
        };
        self.done.push(FinishedContract {
            id,
            kind: contract.kind,
            title: contract.title,
            condition: contract.condition,
            stops: contract.stops,
            price,
            share: contract.supply.share(),
            total,
            is_given_up,
            end_seconds: world.clock_seconds(),
        });
    }

    /// After each step of the world: damage and stops.
    pub fn follow(&mut self, world: &World, yard: Option<&YardFile>, player: Option<TrainId>) {
        if self.accepted.is_empty() {
            self.train_watches.clear();
            return;
        }
        let clock_seconds = world.clock_seconds();
        let concerned: Vec<(TrainId, &Train)> = world
            .trains
            .iter()
            .filter(|&(&id, train)| {
                Some(id) == player
                    || train
                        .vehicles
                        .iter()
                        .any(|vehicle| vehicle.id.is_some_and(|id| self.contract_of(id).is_some()))
            })
            .map(|(&id, train)| (id, train))
            .collect();
        let shaken: BTreeMap<TrainId, Shaken> = concerned
            .into_iter()
            .map(|(id, train)| {
                let watch = self.train_watches.entry(id).or_default();
                (id, watch.follow(train, clock_seconds))
            })
            .collect();
        self.train_watches.retain(|id, _| shaken.contains_key(id));

        for contract in &mut self.accepted {
            if !contract.has_tracks {
                contract.has_tracks = true;
                if let ContractKind::Passengers { stations, .. } = &contract.kind {
                    let tracks = usual_tracks(&world.network, stations);
                    for (stop, track) in contract.stops.iter_mut().zip(tracks.into_iter().skip(1)) {
                        stop.track = track;
                    }
                }
            }
            let goods = match contract.kind {
                ContractKind::Freight { goods, .. } => goods,
                ContractKind::Passengers { .. } => None,
            };
            let sensitivity = |cause| goods.map_or(1.0, |goods| goods.sensitivity(cause));
            let mut shock: f64 = 0.0;
            let mut force: f64 = 0.0;
            let mut is_spoiling = false;
            for (&train_id, shaken) in &shaken {
                let train = &world.trains[&train_id];
                let is_of_the_load = |vehicle: &&Vehicle| match &contract.kind {
                    ContractKind::Freight { wagons, .. } => {
                        vehicle.id.is_some_and(|id| wagons.contains(&id))
                    }
                    // A locomotive alone has no doors, and nobody on board.
                    ContractKind::Passengers { .. } => {
                        Some(train_id) == player && train.door_state(Side::Left).is_some()
                    }
                };
                if !train
                    .vehicles
                    .iter()
                    .any(|vehicle| is_of_the_load(&vehicle))
                {
                    continue;
                }
                let losses: &[(LossCause, f64)] = match contract.kind {
                    ContractKind::Freight { .. } => &shaken.freight,
                    ContractKind::Passengers { .. } => &shaken.passengers,
                };
                for &(cause, share) in losses {
                    let share = share * sensitivity(cause);
                    contract.condition.lose(cause, share, clock_seconds, None);
                }
                for event in &world.events {
                    if let Event::BuffersMet { train, speed, .. }
                    | Event::TrackEndHit { train, speed } = *event
                        && train == train_id
                    {
                        shock = shock.max(shock_loss(speed));
                    }
                }
                let path = train.body_path();
                for vehicle in train.vehicles.iter().filter(is_of_the_load) {
                    let middle = vehicle.front_distance - vehicle.shape.length / 2.0;
                    force = force.max(side_force(
                        vehicle.speed,
                        path.curvature_at(&world.track, middle),
                        path.cant_at(&world.track, middle),
                    ));
                    // Never in a yard, where the player sorts the wagons.
                    is_spoiling |= goods.is_some_and(Goods::spoils)
                        && !yard.is_some_and(|yard| {
                            let mut sidings = yard.sidings.iter();
                            sidings.any(|siding| vehicle_stands_on(world, train, vehicle, siding))
                        });
                }
            }
            shock *= sensitivity(LossCause::Shock);
            contract
                .condition
                .lose(LossCause::Shock, shock, clock_seconds, None);
            contract.curve.follow(
                force,
                sensitivity(LossCause::SideForce),
                &mut contract.condition,
                clock_seconds,
            );
            if is_spoiling {
                contract
                    .spoiling
                    .follow(&mut contract.condition, clock_seconds);
            }
        }

        if let Some(train) = player.and_then(|id| world.trains.get(&id)) {
            for contract in &mut self.accepted {
                serve_stop(world, train, &mut contract.stops);
            }
        }
    }

    /// Of the wagons of the contracts under way, with their place in `accepted`.
    pub fn contract_of(&self, vehicle: VehicleId) -> Option<usize> {
        self.accepted.iter().position(|contract| {
            matches!(&contract.kind, ContractKind::Freight { wagons, .. } if wagons.contains(&vehicle))
        })
    }

    /// The one line that the status bar shows: what is to be done now.
    pub fn instruction(
        &self,
        world: &World,
        yard: Option<&YardFile>,
        player: Option<TrainId>,
        id: ContractId,
    ) -> String {
        let Some(contract) = self.contract(id) else {
            return String::new();
        };
        let hand_in = "Hand the contract in on the map".to_owned();
        match &contract.kind {
            ContractKind::Freight { wagons, .. } => {
                if self.missing(world, yard, player, id).is_empty() {
                    return hand_in;
                }
                let labels: Vec<String> = wagons
                    .iter()
                    .filter_map(|&id| vehicle_of(world, id)?.2.label())
                    .collect();
                format!("Bring {} to {}", short_labels(&labels), contract.to)
            }
            ContractKind::Passengers { .. } => contract.stops[first_left(&contract.stops)..]
                .first()
                .map_or(hand_in, |stop| match &stop.track {
                    Some(track) => format!("Next stop: {}, track {track}", stop.station),
                    None => format!("Next stop: {}", stop.station),
                }),
        }
    }

    fn contract(&self, id: ContractId) -> Option<&Contract> {
        self.accepted.iter().find(|contract| contract.id == id)
    }
}

/// The track of each station on the usual way from the first one to the last.
pub fn usual_tracks(track: &Track, stations: &[String]) -> Vec<Option<String>> {
    let platforms = |station: Option<&String>| {
        station.map_or_else(Vec::new, |station| platforms_of(track, station))
    };
    let (origins, destinations) = (platforms(stations.first()), platforms(stations.last()));
    let best = origins
        .iter()
        .flat_map(|&origin| destinations.iter().map(move |&end| [origin, end]))
        .filter_map(|ends| {
            let calls = ends.map(|platform| PlatformCall {
                platform,
                is_stop: true,
            });
            Trip::find(track, &calls, 0.0).ok()
        })
        .min_by_key(|trip| trip.path.cost(track));
    let met: Vec<_> = best
        .iter()
        .flat_map(|trip| &trip.platforms)
        .filter_map(|met| track.platform(met.platform))
        .collect();
    stations
        .iter()
        .map(|station| {
            met.iter()
                .find(|platform| platform.station == *station)
                .map(|platform| platform.track.clone())
        })
        .collect()
}

/// After the last one served: those before are missed.
fn first_left(stops: &[ContractStop]) -> usize {
    stops
        .iter()
        .rposition(|stop| stop.is_served)
        .map_or(0, |index| index + 1)
}

/// The train stands with its whole length along a platform, its doors open on that side.
fn serve_stop(world: &World, train: &Train, stops: &mut [ContractStop]) {
    let first = first_left(stops);
    if first == stops.len() || train.speed().abs() >= STANDSTILL_SPEED {
        return;
    }
    for platform in train.travel_path().platforms(&world.network) {
        if platform.start_distance > train.rear_distance()
            || train.front_distance() > platform.end_distance
            || train.door_state(platform.side) != Some(DoorState::Open)
        {
            continue;
        }
        let Some(station) = world
            .network
            .platform(platform.platform)
            .map(|p| &p.station)
        else {
            continue;
        };
        if let Some(stop) = stops[first..]
            .iter_mut()
            .find(|stop| stop.station == *station)
        {
            stop.is_served = true;
            return;
        }
    }
}

fn put_nearest_first(offers: &mut [ContractOffer], near: Option<DVec3>) {
    if let Some(near) = near {
        let distance = |offer: &ContractOffer| offer.place.distance(near);
        offers.sort_by(|first, second| distance(first).total_cmp(&distance(second)));
    }
}

fn passenger_offers(
    world: &World,
    services: &ServicesFile,
    has_own_train: bool,
    near: Option<DVec3>,
) -> Vec<ContractOffer> {
    let place = |station: &str| -> Option<DVec3> {
        let id = *platforms_of(&world.network, station).first()?;
        let platform = world.network.platform(id)?;
        let distance = (platform.start_distance + platform.end_distance) / 2.0;
        Some(
            world
                .network
                .segment(platform.segment)?
                .pose_at(distance)
                .position,
        )
    };
    let mut offers: Vec<ContractOffer> = Vec::new();
    let mut starts: Vec<String> = Vec::new();
    for service in &services.services {
        let mut stations: Vec<String> = service.stations.clone();
        for _way in 0..2 {
            for first in 0..stations.len() {
                if near.is_none() && starts.len() == PASSENGER_OFFERS {
                    break;
                }
                let mut metres = 0.0;
                let mut count = 1;
                for pair in stations[first..].windows(2).take(MOST_STATIONS - 1) {
                    let (Some(from), Some(to)) = (place(&pair[0]), place(&pair[1])) else {
                        break;
                    };
                    let longer = metres + from.distance(to) * DETOUR;
                    if longer > LONGEST_METRES {
                        break;
                    }
                    metres = longer;
                    count += 1;
                }
                if count < FEWEST_STATIONS {
                    continue;
                }
                let part = &stations[first..first + count];
                if starts.contains(&part[0]) {
                    continue;
                }
                let Some(start) = place(&part[0]) else {
                    continue;
                };
                starts.push(part[0].clone());
                let price = economy::passenger_price(metres, count - 1);
                for supply in [Supply::OwnTrain, Supply::LentTrain] {
                    if supply == Supply::OwnTrain && !has_own_train {
                        continue;
                    }
                    offers.push(ContractOffer {
                        kind: ContractKind::Passengers {
                            consist: service.train.clone(),
                            stations: part.to_vec(),
                        },
                        title: format!("{} - {}", part[0], part[count - 1]),
                        from: part[0].clone(),
                        to: part[count - 1].clone(),
                        place: start,
                        metres,
                        supply,
                        pay: economy::contract_pay(price, supply, 1.0),
                    });
                }
            }
            stations.reverse();
        }
    }
    put_nearest_first(&mut offers, near);
    offers.truncate(PASSENGER_OFFERS);
    offers
}

fn siding_of(yard: &YardFile, id: SidingId) -> anyhow::Result<&Siding> {
    let mut sidings = yard.sidings.iter();
    sidings
        .find(|siding| siding.id == id)
        .context("there is no such siding")
}

fn middle_of(world: &World, siding: &Siding) -> Option<DVec3> {
    let distance = (siding.start_distance + siding.end_distance) / 2.0;
    Some(
        world
            .network
            .segment(siding.segment)?
            .pose_at(distance)
            .position,
    )
}

fn vehicle_of(world: &World, id: VehicleId) -> Option<(TrainId, &Train, &Vehicle)> {
    world.every_train().find_map(|(train_id, train)| {
        let vehicle = train.vehicles.iter().find(|v| v.id == Some(id))?;
        Some((train_id, train, vehicle))
    })
}

/// Goods that arrived are unloaded. Wagons that came empty are loaded for their next contract, all
/// with the same goods.
fn exchange_goods(world: &mut World, wagons: &[VehicleId], carried: Option<Goods>, draw: u64) {
    let vehicles = world
        .trains
        .values_mut()
        .chain(world.sleeping_trains.values_mut())
        .flat_map(|train| &mut train.vehicles)
        .filter(|vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id)));
    let mut next = None;
    for vehicle in vehicles {
        if carried.is_none() && next.is_none() && !vehicle.loads().is_empty() {
            let index = scrambled(draw) % vehicle.loads().len() as u64;
            next = Some(vehicle.loads()[index as usize].goods);
        }
        // One of another type, that cannot take them, stays empty.
        let _ = vehicle.set_goods(next);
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
        let (position, _) = train.body_path().locate(&world.network, distance);
        position.segment == siding.segment
            && position.distance >= siding.start_distance - SIDING_MARGIN
            && position.distance <= siding.end_distance + SIDING_MARGIN
    })
}

/// Puts the wagons of a contract that stand in this train back in the siding they came from, or in
/// another one when there is no room left.
fn put_back(world: &mut World, yard: &YardFile, id: TrainId, from: SidingId, wagons: &[VehicleId]) {
    let Some(train) = world.train(id) else {
        return;
    };
    let Ok(home) = siding_of(yard, from) else {
        return;
    };
    let is_taken = |vehicle: &&Vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id));
    if train.speed().abs() >= STANDSTILL_SPEED
        || train
            .vehicles
            .iter()
            .filter(is_taken)
            .all(|vehicle| vehicle_stands_on(world, train, vehicle, home))
    {
        return;
    }
    let length: f64 = train
        .vehicles
        .iter()
        .filter(is_taken)
        .map(|vehicle| vehicle.shape.length)
        .sum();
    let is_whole = train.vehicles.iter().filter(is_taken).count() == train.vehicles.len();
    let ignored: &[TrainId] = if is_whole { &[id] } else { &[] };
    let other_places = YardFile {
        version: yard.version,
        sidings: yard
            .sidings
            .iter()
            .filter(|siding| !siding.is_kept_clear)
            .cloned()
            .collect(),
        standing_trains: Vec::new(),
    };
    // shortcut: with every siding full, they stay where they are.
    let Some((siding, front_distance)) = world
        .free_front_on(home, length, ignored)
        .map(|front_distance| (home.clone(), front_distance))
        .or_else(|| world.free_place_ignoring(&other_places, length, false, ignored))
    else {
        return;
    };
    let mut moved = id;
    if !is_whole {
        let Some(rake) = world
            .train_mut(id)
            .and_then(|train| train.take_vehicles(wagons))
        else {
            return;
        };
        let mut number = FIRST_CUT_TRAIN_NUMBER;
        while world.train(TrainId(number)).is_some() {
            number += 1;
        }
        moved = TrainId(number);
        world.add_standing_train(moved, rake);
    }
    // A place that was found takes them.
    let _ = world.relocate_train(moved, &siding, front_distance);
}

/// SplitMix64: the same number always gives the same draw.
fn scrambled(number: u64) -> u64 {
    let mut mixed = number.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}
