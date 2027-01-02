//! The company of the career: its world, its contracts, its own trains, and the jumps from one
//! place to another behind a black screen.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, bail, ensure};
use glam::DVec3;
use railer_play::cameras::View;
use railer_play::company::{
    self, COMPANY_ROUTE, COMPANY_START_TIME, Company, DoneContract, Purchase,
};
use railer_play::saves::{self, Header, SavedTrip};
use railer_play::sound_state::SoundState;
use railer_play::trip_request::{HandlingChoice, Season, TrainState, TripRequest};
use railer_renderer::Renderer;
use railer_renderer::weather::Weather;
use railer_sim::contracts::{ContractId, ContractKind, ContractOffer};
use railer_sim::economy::{self, Supply};
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::shop::ShopItem;
use railer_sim::format::track::PlatformId;
use railer_sim::train::TrainId;
use railer_sim::trip::Trip;
use railer_sim::world::World;

use crate::driving::{CAB_FADE_DURATION, CabFade, LeverMemory};
use crate::game::{GameState, Screen, nearest_station};
use crate::trip_preparation::TripContent;

/// Of computing in one frame, while the world runs behind the black screen.
const JUMP_FRAME_BUDGET: Duration = Duration::from_millis(60);
/// For the ground of the new place.
const LONGEST_GROUND_WAIT: Duration = Duration::from_secs(20);
/// Metres per second under which a train stands, as the simulation sees it.
const STANDING_SPEED: f64 = 0.01;
/// Bought for free by a new company.
const FIRST_PURCHASE: &str = "bb26000";
/// Where a new company brings its first passengers.
const FIRST_CONTRACT_STATIONS: [&str; 2] = ["Montpellier Saint-Roch", "Nîmes"];
/// Of the view of the map: metres above the ground, and as far to the south.
const MAP_VIEW_DISTANCE: f64 = 80.0;
const MAP_VIEW_PITCH: f32 = -0.8;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LauncherPage {
    #[default]
    Home,
    NewCompany,
    Companies,
    FreeDrive,
}

pub struct ShopOffer {
    pub item: ShopItem,
    /// Why it cannot be bought now.
    pub refusal: Option<String>,
}

pub struct OwnedTrain {
    pub train: TrainId,
    /// In the world.
    pub position: DVec3,
    /// Straight from the train that the player drives, if any.
    pub metres: Option<f64>,
    pub description: String,
    pub place: String,
    /// Why the player cannot board it.
    pub refusal: Option<String>,
    pub is_driven: bool,
}

/// While the screen is black for a jump.
#[derive(Clone)]
pub struct Transition {
    pub title: String,
    pub clock_seconds: f64,
}

pub(crate) struct Jump {
    title: String,
    step: JumpStep,
}

enum JumpStep {
    /// The part of the network around the destination loads, without a driver anywhere.
    Area { destination: DVec3, goal: Goal },
    /// The world runs until this time of the day.
    Time { until_seconds: f64 },
    /// The player is in the cab, and the ground loads.
    Ground { since: Instant, has_streamed: bool },
}

/// What the player does once their destination is loaded.
enum Goal {
    Board(TrainId),
    TakeLentTrain(ContractOffer),
}

impl JumpStep {
    fn ground() -> Self {
        Self::Ground {
            since: Instant::now(),
            has_streamed: false,
        }
    }
}

fn company_request(handling: HandlingChoice) -> TripRequest {
    TripRequest {
        route: COMPANY_ROUTE.to_owned(),
        train: String::new(),
        // A company has no trip of its own.
        origin: PlatformId(0),
        destination: PlatformId(0),
        between: Vec::new(),
        start_time: COMPANY_START_TIME.to_owned(),
        season: Season::default(),
        weather: Weather::default(),
        weather_conditions: None,
        safety_systems_isolated: false,
        train_state: TrainState::Ready,
        handling,
        traffic: TrafficLevel::Normal,
    }
}

impl GameState {
    pub fn read_companies(&mut self) {
        self.save_writer.wait();
        self.companies = company::list_companies();
    }

    pub fn new_company(
        &mut self,
        name: &str,
        handling: HandlingChoice,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        ensure!(
            self.editor.is_none(),
            "a route is being edited: close it first"
        );
        let file = company::new_company_file(name)?;
        let company = Company {
            name: name.trim().to_owned(),
            handling,
            money: 0.0,
            // Made at the depot with the world.
            purchases: vec![Purchase {
                item: FIRST_PURCHASE.to_owned(),
                vehicles: Vec::new(),
            }],
            done: Vec::new(),
            save_count: 0,
        };
        company::write_company(&file, &company)?;
        self.begin_company(file, company, None, renderer);
        Ok(())
    }

    pub fn continue_company(&mut self, file: &Path, renderer: &mut Renderer) -> anyhow::Result<()> {
        ensure!(
            self.editor.is_none(),
            "a route is being edited: close it first"
        );
        // It may be the company that is being played.
        self.save_company()?;
        self.save_writer.wait();
        let company = company::read_company(file)?;
        let world_file = company::world_file(file);
        let resumed = match world_file.exists().then(|| saves::read_save(&world_file)) {
            Some(Ok(resumed)) => Some(resumed),
            Some(Err(error)) => {
                log::warn!("a new world for this company: {error:#}");
                company::set_world_aside(file).inspect_err(|error| self.show_refusal(error))?;
                None
            }
            None => None,
        };
        self.begin_company(file.to_owned(), company, resumed, renderer);
        Ok(())
    }

    fn begin_company(
        &mut self,
        file: PathBuf,
        company: Company,
        resumed: Option<(Header, SavedTrip)>,
        renderer: &mut Renderer,
    ) {
        let (request, weather) = match &resumed {
            Some((_, saved)) => (saved.request.clone(), saved.weather),
            None => {
                let request = company_request(company.handling);
                let weather = request.weather_conditions();
                (request, weather)
            }
        };
        self.begin_loading(request, weather, resumed, Some((file, company)), renderer);
    }

    /// The save of the company does not fit the route any more.
    pub(crate) fn restart_company_world(&mut self, renderer: &mut Renderer) -> anyhow::Result<()> {
        self.save_writer.wait();
        let file = self
            .company_file
            .as_deref()
            .context("there is no company")?;
        company::set_world_aside(file)?;
        let (Some(file), Some(company)) = (self.company_file.take(), self.company.take()) else {
            bail!("there is no company");
        };
        log::warn!("the world of the company could not be resumed: a new one is made");
        self.begin_company(file, company, None, renderer);
        Ok(())
    }

    pub fn delete_company(&mut self, file: &Path) -> anyhow::Result<()> {
        ensure!(
            self.company_file.as_deref() != Some(file),
            "this company is being played"
        );
        self.save_writer.wait();
        let result = company::delete_company(file);
        self.read_companies();
        result
    }

    /// The route of a company is loaded and its save could not be used, or it has none.
    pub(crate) fn start_company_world(&mut self, content: &TripContent) {
        let (track, network) = (Arc::clone(&content.track), Arc::clone(&content.network));
        let mut world = World::in_network(track, network, None);
        world.line_voltage_volts = content.route.line_voltage_volts;
        world.start_seconds = content.start_time;
        self.simulation.world = world;
        self.simulation.start_company_world(
            content.yard.as_ref(),
            content.traffic.clone(),
            content.consists.clone(),
        );
        if let Some(company) = &mut self.company {
            // The numbers of the vehicles of the earlier world mean nothing in this one.
            for purchase in &mut company.purchases {
                purchase.vehicles.clear();
            }
        }
        self.restore_purchases(&content.shop);
    }

    /// Makes again what was bought and is not in the world.
    pub(crate) fn restore_purchases(&mut self, shop: &[ShopItem]) {
        let Some(company) = &mut self.company else {
            return;
        };
        let handling = company.handling.handling();
        for purchase in &mut company.purchases {
            let is_there = purchase
                .vehicles
                .iter()
                .any(|&id| self.simulation.has_vehicle(id));
            if is_there {
                continue;
            }
            let item = shop.iter().find(|item| item.id == purchase.item);
            let added = item
                .with_context(|| format!("the shop has no item {:?}", purchase.item))
                .and_then(|item| {
                    self.simulation
                        .add_owned_train(&item.consist, true, handling)
                });
            purchase.vehicles = added.unwrap_or_else(|error| {
                log::error!("a train of the company is missing: {error:#}");
                Vec::new()
            });
        }
        // The company file is the one to trust.
        self.simulation.owned_vehicles = company
            .purchases
            .iter()
            .flat_map(|purchase| purchase.vehicles.iter().copied())
            .collect();
    }

    /// Of a company that was never saved: a lent train, ready to bring passengers to Nîmes. Its
    /// route must be loaded. When that fails, the player starts on the map.
    pub(crate) fn start_first_contract(
        &mut self,
        services: &ServicesFile,
        renderer: &mut Renderer,
    ) {
        let is_new = self
            .company
            .as_ref()
            .is_some_and(|company| company.save_count == 0);
        if !is_new {
            return;
        }
        let result = first_contract_line(services)
            .context("no service goes from Montpellier to Nîmes")
            .and_then(|(consist, stations)| self.start_lent_contract(consist, stations, renderer));
        if let Err(error) = result {
            log::warn!("no first contract: {error:#}");
        }
    }

    /// Makes the lent train and accepts its contract, priced from the way that it runs.
    fn start_lent_contract(
        &mut self,
        consist: String,
        stations: Vec<String>,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        let (trip, front_distance) = self.simulation.lent_start(&consist, &stations)?;
        let (Some(from), Some(to)) = (stations.first().cloned(), stations.last().cloned()) else {
            bail!("a passenger contract needs two stations");
        };
        let place = self.place_of_station(&from).unwrap_or_default();
        // The trip of the lent train only goes to the second station.
        let metres = self.distance_between_stations(&stations);
        let price = economy::passenger_price(metres, stations.len() - 1);
        let offer = ContractOffer {
            title: format!("{from} - {to}"),
            from,
            to,
            place,
            metres,
            supply: Supply::LentTrain,
            pay: economy::contract_pay(price, Supply::LentTrain, 1.0),
            kind: ContractKind::Passengers {
                consist: consist.clone(),
                stations,
            },
        };
        let id = self.simulation.take_contract(&offer)?;
        self.take_lent_train(&consist, (trip, front_distance), id, &offer.title, renderer)
    }

    /// Straight from station to station.
    fn distance_between_stations(&self, stations: &[String]) -> f64 {
        let place = |station| self.place_of_station(station);
        stations
            .windows(2)
            .filter_map(|pair| Some(place(&pair[0])?.distance(place(&pair[1])?)))
            .sum()
    }

    /// However far it is.
    fn place_of_station(&self, station: &str) -> Option<DVec3> {
        let track = &self.simulation.world.network;
        let mut platforms = track.platforms().iter();
        let platform = platforms.find(|platform| platform.station == station)?;
        let middle = f64::midpoint(platform.start_distance, platform.end_distance);
        Some(track.segment(platform.segment)?.pose_at(middle).position)
    }

    /// The player leaves their own train where it stands, and sits in the lent one.
    fn take_lent_train(
        &mut self,
        consist: &str,
        start: (Trip, f64),
        id: ContractId,
        title: &str,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        let handling = self.company_handling().handling();
        let result = self
            .leave_own_train()
            .and_then(|()| self.simulation.start_lent_train(consist, start, handling));
        if let Err(error) = result {
            if let Err(error) = self.simulation.give_up_contract(id) {
                log::warn!("{error:#}");
            }
            if self.simulation.player_train().is_none() {
                self.show_map_without_train();
            }
            return Err(error);
        }
        self.screen = Screen::Driving;
        self.enter_cab(renderer);
        self.jump = Some(Jump {
            title: title.to_owned(),
            step: JumpStep::ground(),
        });
        Ok(())
    }

    fn leave_own_train(&mut self) -> anyhow::Result<()> {
        if self.simulation.player_train().is_some() {
            self.let_go_of_controls();
            self.simulation.leave_train()?;
        }
        Ok(())
    }

    pub fn take_contract(
        &mut self,
        offer: &ContractOffer,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        self.check_company_action()?;
        let (consist, stations) = match &offer.kind {
            ContractKind::Passengers { consist, stations } if offer.supply == Supply::LentTrain => {
                (consist, stations)
            }
            _ => {
                self.simulation.take_contract(offer)?;
                return self.save_company();
            }
        };
        let is_carrying = self
            .simulation
            .contracts
            .accepted
            .iter()
            .any(|contract| matches!(contract.kind, ContractKind::Passengers { .. }));
        ensure!(!is_carrying, "Finish the passenger contract first");
        if self.simulation.is_train_lent() {
            self.leave_lent_train();
        }
        let is_moving = self
            .simulation
            .player_train()
            .is_some_and(|train| train.speed().abs() >= STANDING_SPEED);
        ensure!(!is_moving, "Stop the train first");
        let place = stations
            .first()
            .and_then(|station| self.place_of_station(station));
        if let Some(destination) = place.filter(|place| !self.has_area_around(*place)) {
            self.leave_own_train()?;
            self.jump_to_area(
                destination,
                &offer.title,
                Goal::TakeLentTrain(offer.clone()),
            );
            return Ok(());
        }
        // Before anything is given up.
        let start = self.simulation.lent_start(consist, stations)?;
        let id = self.simulation.take_contract(offer)?;
        self.take_lent_train(consist, start, id, &offer.title, renderer)
    }

    /// The player must have left their train.
    fn jump_to_area(&mut self, destination: DVec3, title: &str, goal: Goal) {
        self.screen = Screen::Driving;
        self.jump = Some(Jump {
            title: title.to_owned(),
            step: JumpStep::Area { destination, goal },
        });
    }

    /// Of a jump that waits for its area.
    pub(crate) fn jump_destination(&self) -> Option<DVec3> {
        match &self.jump.as_ref()?.step {
            JumpStep::Area { destination, .. } => Some(*destination),
            _ => None,
        }
    }

    /// Back to the map, when the destination could not be loaded.
    pub(crate) fn cancel_jump_to_area(&mut self, error: &anyhow::Error) {
        if self.jump_destination().is_some() {
            self.jump = None;
            self.show_refusal(error);
            self.show_map_without_train();
        }
    }

    /// Its destination is loaded.
    fn arrive(&mut self, goal: Goal, renderer: &mut Renderer) {
        let result = match goal {
            Goal::Board(id) => self.sit_in_train(id, renderer),
            Goal::TakeLentTrain(offer) => self.take_contract(&offer, renderer),
        };
        if let Err(error) = result {
            self.show_refusal(&error);
            if self.simulation.player_train().is_none() {
                self.show_map_without_train();
            }
        }
    }

    pub fn hand_in_contract(&mut self, id: ContractId) -> anyhow::Result<()> {
        self.check_company_action()?;
        self.simulation.hand_in_contract(id)?;
        self.show_contract_report();
        Ok(())
    }

    pub fn give_up_contract(&mut self, id: ContractId) -> anyhow::Result<()> {
        self.check_company_action()?;
        self.let_go_of_controls();
        self.simulation.give_up_contract(id)?;
        self.follow_consist_change();
        self.show_contract_report();
        Ok(())
    }

    /// Pays the last finished contract to the company.
    fn settle_last_contract(&mut self) {
        let (Some(company), Some(finished)) =
            (&mut self.company, self.simulation.contracts.done.last())
        else {
            return;
        };
        company.money += finished.total;
        company.done.push(DoneContract {
            title: finished.title.clone(),
            condition: finished.condition.share,
            total: finished.total,
            end_seconds: finished.end_seconds,
            is_given_up: finished.is_given_up,
        });
    }

    /// Of the contract that has just finished.
    pub(crate) fn show_contract_report(&mut self) {
        self.settle_last_contract();
        self.shown_contract = self.simulation.contracts.done.len().checked_sub(1);
        self.screen = Screen::Report;
        self.save_company_or_log();
    }

    /// Writes the world of the company, when it is in a state to be saved, then the company.
    pub(crate) fn save_company(&mut self) -> anyhow::Result<()> {
        let (Some(company), Some(file)) = (&mut self.company, &self.company_file) else {
            return Ok(());
        };
        company.save_count += 1;
        let company_bytes = company::encode_company(company)?;
        let file = file.clone();
        // A jump is not saved: the world before it stays.
        let can_save_world = self.current_trip.is_some()
            && self.jump.is_none()
            && self.editor.is_none()
            && self.screen != Screen::Loading;
        let mut files = Vec::new();
        let mut world_result = Ok(());
        if can_save_world {
            match self.encode_trip(true) {
                Ok(bytes) => files.push((company::world_file(&file), bytes)),
                Err(error) => world_result = Err(error),
            }
        }
        // The money is written even when the world cannot be.
        files.push((file, company_bytes));
        self.save_writer.write_in_order(files);
        world_result
    }

    pub(crate) fn save_company_or_log(&mut self) {
        if let Err(error) = self.save_company() {
            log::error!("the company was not saved: {error:#}");
        }
    }

    /// Saved, then forgotten: the route is left.
    pub(crate) fn leave_company(&mut self) {
        self.save_company_or_log();
        self.company = None;
        self.company_file = None;
        self.simulation.is_company = false;
        self.shop.clear();
        self.jump = None;
    }

    pub fn transition(&self) -> Option<Transition> {
        self.jump.as_ref().map(|jump| Transition {
            title: jump.title.clone(),
            clock_seconds: self.simulation.world.clock_seconds(),
        })
    }

    pub(crate) fn is_jumping(&self) -> bool {
        self.jump.is_some()
    }

    /// Behind the black screen, with the train where it stands.
    pub(crate) fn skip_time(&mut self, seconds: f64) -> anyhow::Result<()> {
        let is_moving = self
            .simulation
            .player_train()
            .is_some_and(|train| train.speed().abs() >= STANDING_SPEED);
        ensure!(!is_moving, "Stop the train first");
        self.simulation.stop_fast_forward();
        self.jump = Some(Jump {
            title: "Time goes by".to_owned(),
            step: JumpStep::Time {
                until_seconds: self.simulation.world.clock_seconds() + seconds,
            },
        });
        Ok(())
    }

    pub(crate) fn is_waiting_for_ground(&self) -> bool {
        matches!(
            self.jump,
            Some(Jump {
                step: JumpStep::Ground { .. },
                ..
            })
        )
    }

    pub(crate) fn advance_jump(&mut self, renderer: &mut Renderer) {
        let Some(mut jump) = self.jump.take() else {
            return;
        };
        if let JumpStep::Area { destination, .. } = jump.step
            && self.has_area_around(destination)
        {
            if let JumpStep::Area { goal, .. } = jump.step {
                self.arrive(goal, renderer);
            }
            return;
        }
        match &mut jump.step {
            JumpStep::Area { .. } => {}
            JumpStep::Time { until_seconds } => {
                if self.simulation.run_until(*until_seconds, JUMP_FRAME_BUDGET) {
                    jump.step = JumpStep::ground();
                }
            }
            JumpStep::Ground {
                since,
                has_streamed,
            } => {
                let streaming = self
                    .loaded_route
                    .as_ref()
                    .and_then(|route| route.streaming.as_ref());
                // The first frame only asks for it.
                let is_there = *has_streamed
                    && streaming.is_none_or(|streaming| streaming.hurried_count() == 0);
                *has_streamed = true;
                if is_there || since.elapsed() >= LONGEST_GROUND_WAIT {
                    // From black, back to the view.
                    self.cab_fade = Some(CabFade {
                        elapsed: CAB_FADE_DURATION,
                        pending: None,
                    });
                    self.save_company_or_log();
                    return;
                }
            }
        }
        self.jump = Some(jump);
    }

    fn company_handling(&self) -> HandlingChoice {
        self.company
            .as_ref()
            .map_or_else(HandlingChoice::default, |company| company.handling)
    }

    fn enter_cab(&mut self, renderer: &mut Renderer) {
        self.cameras.select(View::Cab);
        self.sit_in_new_cab(renderer);
        self.sound = SoundState::default();
        self.panels.traffic_map = false;
        self.panels.shunting = false;
        let description = self
            .simulation
            .player_train_id()
            .map(|id| self.simulation.describe_train(id));
        if let (Some(trip), Some(description)) = (&mut self.current_trip, description) {
            trip.train_name = description;
        }
    }

    /// Looks down at a place, for a world without a train of the player.
    pub(crate) fn look_at_map(&mut self, ground: DVec3) {
        self.scene.camera.position = ground + DVec3::new(0.0, MAP_VIEW_DISTANCE, MAP_VIEW_DISTANCE);
        self.scene.camera.yaw = 0.0;
        self.scene.camera.set_pitch(MAP_VIEW_PITCH);
    }

    fn show_map_without_train(&mut self) {
        if self.cameras.view() != View::Free {
            self.cameras.select(View::Free);
            self.scene.camera.position.y += MAP_VIEW_DISTANCE;
            self.scene.camera.set_pitch(MAP_VIEW_PITCH);
        }
        self.cameras.cut();
        self.levers = LeverMemory::default();
        self.sound = SoundState::default();
        self.fast_run = None;
        self.panels.traffic_map = true;
        self.panels.shunting = false;
    }

    /// Its contract is over: it goes away.
    pub(crate) fn leave_lent_train(&mut self) {
        self.let_go_of_controls();
        self.simulation.remove_player_train();
        self.show_map_without_train();
        self.save_company_or_log();
    }

    fn check_company_action(&self) -> anyhow::Result<()> {
        ensure!(self.company.is_some(), "Only with a company");
        ensure!(
            self.current_trip.is_some() && self.screen != Screen::Loading,
            "the company is still loading"
        );
        ensure!(
            self.jump.is_none() && self.cab_fade.is_none(),
            "you are on your way elsewhere"
        );
        Ok(())
    }

    pub fn buy(&mut self, item_id: &str) -> anyhow::Result<()> {
        self.check_company_action()?;
        let item = self
            .shop
            .iter()
            .find(|item| item.id == item_id)
            .with_context(|| format!("the shop has no item {item_id:?}"))?;
        let company = self.company.as_mut().context("Only with a company")?;
        ensure!(company.money >= item.price, "Not enough money");
        let vehicles =
            self.simulation
                .add_owned_train(&item.consist, false, company.handling.handling())?;
        company.money -= item.price;
        company.purchases.push(Purchase {
            item: item.id.clone(),
            vehicles,
        });
        self.save_company()
    }

    pub fn shop_offers(&self) -> Vec<ShopOffer> {
        let Some(company) = &self.company else {
            return Vec::new();
        };
        self.shop
            .iter()
            .map(|item| {
                let has_place = self
                    .simulation
                    .consist_length(&item.consist)
                    .is_some_and(|length| self.simulation.depot_place(length).is_ok());
                let refusal = if company.money < item.price {
                    Some("Not enough money")
                } else {
                    (!has_place).then_some("No free track at the depot")
                };
                ShopOffer {
                    item: item.clone(),
                    refusal: refusal.map(str::to_owned),
                }
            })
            .collect()
    }

    pub fn owned_trains(&self) -> Vec<OwnedTrain> {
        if self.company.is_none() {
            return Vec::new();
        }
        let network = &self.simulation.world.network;
        let player = self.simulation.player_train_id();
        let player = player.and_then(|id| self.simulation.place_of_train(id));
        self.simulation
            .owned_trains()
            .into_iter()
            .filter_map(|id| {
                let position = self.simulation.place_of_train(id)?;
                let place = self
                    .simulation
                    .siding_of(id)
                    .map_or_else(|| nearest_station(network, position), str::to_owned);
                Some(OwnedTrain {
                    train: id,
                    position,
                    metres: player.map(|player| player.distance(position)),
                    description: self.simulation.describe_train(id),
                    place,
                    refusal: self.board_refusal(id).map(str::to_owned),
                    is_driven: self.simulation.player_train_id() == Some(id),
                })
            })
            .collect()
    }

    fn board_refusal(&self, id: TrainId) -> Option<&'static str> {
        let train = self.simulation.world.train(id)?;
        if train.vehicles.iter().all(|vehicle| vehicle.cabs.is_empty()) {
            return Some("No cab to drive from");
        }
        let player = self.simulation.player_train_id()?;
        if player == id {
            return Some("You are driving it");
        }
        if self.simulation.is_train_lent() {
            return (!self.simulation.has_finished_lent_train())
                .then_some("Hand the passenger contract in first");
        }
        let is_moving = self
            .simulation
            .player_train()
            .is_some_and(|train| train.speed().abs() >= STANDING_SPEED);
        is_moving.then_some("Stop the train first")
    }

    pub fn board_train(&mut self, id: TrainId, renderer: &mut Renderer) -> anyhow::Result<()> {
        self.check_company_action()?;
        ensure!(
            self.simulation.owned_trains().contains(&id),
            "this train is not yours"
        );
        if let Some(refusal) = self.board_refusal(id) {
            bail!(refusal);
        }
        if self.simulation.is_train_lent() {
            self.leave_lent_train();
        } else {
            self.leave_own_train()?;
        }
        let place = self.simulation.place_of_train(id);
        if let Some(destination) = place.filter(|place| !self.has_area_around(*place)) {
            let title = self.simulation.describe_train(id);
            self.jump_to_area(destination, &title, Goal::Board(id));
            return Ok(());
        }
        self.sit_in_train(id, renderer)
    }

    /// In a train whose area is loaded, when the player is in none.
    fn sit_in_train(&mut self, id: TrainId, renderer: &mut Renderer) -> anyhow::Result<()> {
        let handling = self.company_handling().handling();
        if let Err(error) = self.simulation.board_train(id, handling) {
            self.show_map_without_train();
            return Err(error);
        }
        self.screen = Screen::Driving;
        self.enter_cab(renderer);
        self.jump = Some(Jump {
            title: self.simulation.describe_train(id),
            step: JumpStep::ground(),
        });
        Ok(())
    }

    /// An own train goes back to the depot, a lent one gives its contract up.
    pub fn unstuck(&mut self, renderer: &mut Renderer) -> anyhow::Result<()> {
        self.check_company_action()?;
        if self.simulation.is_train_lent() {
            let contract = self
                .simulation
                .contracts
                .accepted
                .iter()
                .find(|contract| contract.supply == Supply::LentTrain)
                .map(|contract| contract.id);
            match contract {
                Some(id) => return self.give_up_contract(id),
                None => self.leave_lent_train(),
            }
            self.screen = Screen::Driving;
            return Ok(());
        }
        let is_moving = self
            .simulation
            .player_train()
            .context("there is no train to unstick")?
            .speed()
            .abs()
            >= STANDING_SPEED;
        ensure!(!is_moving, "Stop the train first");
        // Before anything is given up.
        let (siding, _) = self
            .simulation
            .place_for_player_train(self.simulation.owned_length())?;
        let segment = self.simulation.world.network.segment(siding.segment);
        let place = segment.map(|segment| segment.pose_at(siding.start_distance).position);
        self.let_go_of_controls();
        // First: a contract is not given up while its wagons are coupled to a driver.
        self.simulation.cut_off_client_wagons()?;
        let ids: Vec<ContractId> = self
            .simulation
            .contracts
            .accepted
            .iter()
            .map(|contract| contract.id)
            .collect();
        for id in ids {
            self.simulation.give_up_contract(id)?;
            self.settle_last_contract();
        }
        self.follow_consist_change();
        if let Some(destination) = place.filter(|place| !self.has_area_around(*place)) {
            let id = self.simulation.send_to_depot()?;
            self.jump_to_area(destination, "Back to the depot", Goal::Board(id));
            return Ok(());
        }
        self.simulation.relocate_to_depot()?;
        self.screen = Screen::Driving;
        self.enter_cab(renderer);
        self.jump = Some(Jump {
            title: "Back to the depot".to_owned(),
            step: JumpStep::ground(),
        });
        Ok(())
    }
}

/// The consist and the stations of the first contract: the part of a service between the two
/// stations, with as few stops between them as there are, but some.
fn first_contract_line(services: &ServicesFile) -> Option<(String, Vec<String>)> {
    let [from, to] = FIRST_CONTRACT_STATIONS;
    services
        .services
        .iter()
        .filter_map(|service| {
            let place = |station| service.stations.iter().position(|known| known == station);
            let (start, end) = (place(from)?, place(to)?);
            let mut stations = service.stations[start.min(end)..=start.max(end)].to_vec();
            if start > end {
                stations.reverse();
            }
            Some((service.train.clone(), stations))
        })
        .min_by_key(|(_, stations)| (stations.len() < 3, stations.len()))
}

impl Drop for GameState {
    /// The window may close in the middle of a company.
    fn drop(&mut self) {
        // After a panic, what is in memory may be wrong: the last save stays.
        if !std::thread::panicking() {
            self.save_company_or_log();
        }
    }
}
