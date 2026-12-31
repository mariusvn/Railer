//! The company of the career: its world, its contracts with a lent train, its own trains, and the
//! jumps from one place to another behind a black screen.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail, ensure};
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
use railer_sim::day_traffic::DayTraffic;
use railer_sim::format::services::TrafficLevel;
use railer_sim::format::shop::ShopItem;
use railer_sim::format::track::PlatformId;
use railer_sim::mission::{MissionKind, MissionOffer};
use railer_sim::train::TrainId;
use railer_sim::world::World;

use crate::driving::{CAB_FADE_DURATION, CabFade, LeverMemory};
use crate::game::{GameState, Screen, nearest_station};
use crate::trip_preparation::TripContent;

/// Before its departure, when the player gets into a lent train.
const SECONDS_BEFORE_DEPARTURE: f64 = 180.0;
/// Simulated, between two looks for a free platform.
const PLATFORM_RETRY_SECONDS: f64 = 10.0;
/// After the departure.
const PLATFORM_GIVE_UP_SECONDS: f64 = 900.0;
/// Of computing in one frame, while the world runs behind the black screen.
const JUMP_FRAME_BUDGET: Duration = Duration::from_millis(60);
/// For the ground of the new place.
const LONGEST_GROUND_WAIT: Duration = Duration::from_secs(20);
/// Metres per second under which a train stands, as the simulation sees it.
const STANDING_SPEED: f64 = 0.01;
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
    /// The world runs until the lent train stands at its platform.
    Departure {
        departure: usize,
        departure_seconds: f64,
        next_seconds: f64,
    },
    /// The world runs until this time of the day.
    Time { until_seconds: f64 },
    /// The player is in the cab, and the ground loads.
    Ground { since: Instant, has_streamed: bool },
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
            purchases: Vec::new(),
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
    pub(crate) fn start_company_world(&mut self, content: &TripContent, day: Option<DayTraffic>) {
        let mut world = World::new(content.track.clone());
        world.line_voltage_volts = content.route.line_voltage_volts;
        world.start_seconds = content.start_time;
        self.simulation.world = world;
        self.simulation
            .start_company_world(content.yard.as_ref(), day, content.consists.clone());
        self.paid_mission_count = 0;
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
                .and_then(|item| self.simulation.add_owned_train(&item.consist, true));
            purchase.vehicles = added.unwrap_or_else(|error| {
                log::error!("a train of the company is missing: {error:#}");
                Vec::new()
            });
        }
        // The company file is the one to trust.
        self.simulation.missions.owned_vehicles = company
            .purchases
            .iter()
            .flat_map(|purchase| purchase.vehicles.iter().copied())
            .collect();
    }

    /// Adds the pay of the contracts that have just finished. Returns whether there was any.
    pub(crate) fn settle_contracts(&mut self) -> bool {
        let done = &self.simulation.missions.done;
        let (Some(company), true) = (&mut self.company, self.current_trip.is_some()) else {
            return false;
        };
        let mut has_contract = false;
        for finished in done.iter().skip(self.paid_mission_count) {
            // A resumed world may hold contracts that the company has already.
            let is_paid = company.done.iter().any(|contract| {
                contract.end_seconds == finished.end_seconds && contract.title == finished.title
            });
            if finished.kind == MissionKind::Free || is_paid {
                continue;
            }
            has_contract = true;
            company.money += finished.pay.total;
            company.done.push(DoneContract {
                title: finished.title.clone(),
                points: finished.points,
                total: finished.pay.total,
                end_seconds: finished.end_seconds,
                is_given_up: finished.report.is_given_up,
            });
        }
        self.paid_mission_count = done.len();
        has_contract
    }

    /// Writes the world of the company, when it is in a state to be saved, then the company.
    pub(crate) fn save_company(&mut self) -> anyhow::Result<()> {
        self.settle_contracts();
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
        match &mut jump.step {
            JumpStep::Departure {
                departure,
                departure_seconds,
                next_seconds,
            } => {
                if self.simulation.run_until(*next_seconds, JUMP_FRAME_BUDGET) {
                    if let Some(start) = self.simulation.lent_start(*departure) {
                        let handling = self.company_handling().handling();
                        if let Err(error) = self.simulation.start_lent_train(start, handling) {
                            self.cancel_lent_departure(&error);
                            return;
                        }
                        self.enter_cab(renderer);
                        jump.step = JumpStep::ground();
                    } else if *next_seconds >= *departure_seconds + PLATFORM_GIVE_UP_SECONDS
                        || self.simulation.missions.current.is_none()
                    {
                        let error = anyhow!("No platform was free for this service");
                        self.cancel_lent_departure(&error);
                        return;
                    } else {
                        *next_seconds += PLATFORM_RETRY_SECONDS;
                    }
                }
            }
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
                    && streaming.is_none_or(|streaming| streaming.hurried_tile_count() == 0);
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

    /// Returns false when the game is not waiting for a departure.
    pub(crate) fn cancel_departure(&mut self) -> bool {
        let is_waiting = matches!(
            self.jump,
            Some(Jump {
                step: JumpStep::Departure { .. },
                ..
            })
        );
        if is_waiting {
            self.jump = None;
            self.cancel_lent_departure(&anyhow!("The service was cancelled"));
        }
        is_waiting
    }

    fn company_handling(&self) -> HandlingChoice {
        self.company
            .as_ref()
            .map_or_else(HandlingChoice::default, |company| company.handling)
    }

    fn cancel_lent_departure(&mut self, error: &anyhow::Error) {
        log::warn!("{error:#}");
        self.simulation.abandon_all();
        self.show_map_without_train();
        self.show_refusal(error);
        self.save_company_or_log();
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

    /// Its service is over: it goes away.
    pub(crate) fn leave_lent_train(&mut self) {
        self.let_go_of_controls();
        self.simulation.abandon_all();
        self.simulation.remove_player_train();
        self.show_map_without_train();
        self.save_company_or_log();
    }

    pub(crate) fn take_lent_mission(&mut self, offer: &MissionOffer) -> anyhow::Result<()> {
        let MissionKind::Service { departure } = offer.kind else {
            bail!("only a service comes with a train");
        };
        let departure_seconds = offer
            .departure_seconds
            .context("this service has no departure")?;
        if self.simulation.is_train_lent() {
            ensure!(
                self.simulation.missions.current.is_none(),
                "Finish the service first"
            );
            self.leave_lent_train();
        }
        ensure!(
            !self.simulation.missions.is_lent(),
            "Finish the service first"
        );
        // Before anything is given up.
        self.simulation.can_take_lent(offer)?;
        if let Some(train) = self.simulation.player_train() {
            ensure!(train.speed().abs() < STANDING_SPEED, "Stop the train first");
            let length = self.simulation.abandoned_length()?;
            self.simulation.place_for_player_train(length)?;
            self.let_go_of_controls();
            self.simulation.abandon_all();
            self.simulation.relocate_to_depot()?;
            self.simulation.leave_train()?;
            self.show_map_without_train();
        }
        self.simulation.take_lent(offer)?;
        self.screen = Screen::Driving;
        self.panels.traffic_map = false;
        self.jump = Some(Jump {
            title: offer.title.clone(),
            step: JumpStep::Departure {
                departure,
                departure_seconds,
                next_seconds: departure_seconds - SECONDS_BEFORE_DEPARTURE,
            },
        });
        Ok(())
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
        let vehicles = self.simulation.add_owned_train(&item.consist, false)?;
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
        let world = &self.simulation.world;
        self.simulation
            .owned_trains()
            .into_iter()
            .filter_map(|id| {
                let train = world.trains.get(&id)?;
                let place = self.simulation.siding_of(id).map_or_else(
                    || {
                        let pose = train
                            .travel_path()
                            .pose_at(&world.track, train.front_distance());
                        nearest_station(&world.track, pose.position)
                    },
                    str::to_owned,
                );
                Some(OwnedTrain {
                    train: id,
                    description: self.simulation.describe_train(id),
                    place,
                    refusal: self.board_refusal(id).map(str::to_owned),
                    is_driven: self.simulation.player_train_id() == Some(id),
                })
            })
            .collect()
    }

    fn board_refusal(&self, id: TrainId) -> Option<&'static str> {
        let train = self.simulation.world.trains.get(&id)?;
        if train.vehicles.iter().all(|vehicle| vehicle.cabs.is_empty()) {
            return Some("No cab to drive from");
        }
        let player = self.simulation.player_train_id()?;
        if player == id {
            return Some("You are driving it");
        }
        if self.simulation.is_train_lent() {
            return self
                .simulation
                .missions
                .current
                .is_some()
                .then_some("Finish the service first");
        }
        let is_moving = self
            .simulation
            .player_train()
            .is_some_and(|train| train.speed().abs() >= STANDING_SPEED);
        if is_moving {
            Some("Stop the train first")
        } else {
            self.simulation
                .siding_of(player)
                .is_none()
                .then_some("Park your train in a siding first")
        }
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
        } else if self.simulation.player_train().is_some() {
            self.let_go_of_controls();
            self.simulation.abandon_all();
            self.simulation.leave_train()?;
        }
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

    /// An own train goes back to the depot, a lent one gives its service up.
    pub fn unstuck(&mut self, renderer: &mut Renderer) -> anyhow::Result<()> {
        self.check_company_action()?;
        if self.simulation.is_train_lent() {
            if let Some(mission) = &self.simulation.missions.current {
                let id = mission.id;
                self.give_up_mission(id);
            }
            self.screen = Screen::Driving;
            return Ok(());
        }
        ensure!(
            self.simulation.player_train().is_some(),
            "there is no train to unstick"
        );
        let length = self.simulation.abandoned_length()?;
        self.simulation.place_for_player_train(length)?;
        self.let_go_of_controls();
        self.simulation.abandon_all();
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

impl Drop for GameState {
    /// The window may close in the middle of a company.
    fn drop(&mut self) {
        // After a panic, what is in memory may be wrong: the last save stays.
        if !std::thread::panicking() {
            self.save_company_or_log();
        }
    }
}
