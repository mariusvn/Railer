//! The side panels of the map of a company: its trains and the shop on the left, its contracts on the
//! right.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, ScrollArea, Sense, Ui, UiBuilder,
    pos2, vec2,
};
use glam::DVec2;
use railer_game::game::{GameState, OwnedTrain, PlayerCommand, ShopOffer};
use railer_play::simulation::Simulation;
use railer_sim::contracts::{Contract, ContractId, ContractKind, ContractOffer};
use railer_sim::economy::{Supply, contract_pay};
use railer_sim::train::{TrainId, VehicleId};
use railer_widgets::style::STUDIO;
use railer_widgets::widgets::{ButtonKind, show_button};

use super::line_map::{LineMap, MapMark, flat};
use super::money_text;
use super::traffic_map::{
    CELL_PADDING, HEAD_HEIGHT, SELECTED_ROW, TEXT_SIZE, bold_font, cut_text, show_head,
};

/// By the place of the contract among those under way. None is the blue of the way or the orange
/// of a switch set to the side.
const CONTRACT_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xf2, 0xd1, 0x4a),
    Color32::from_rgb(0x5f, 0xd0, 0x7a),
    Color32::from_rgb(0xe0, 0x70, 0xd0),
    Color32::from_rgb(0x4f, 0xd6, 0xd6),
    Color32::from_rgb(0xf0, 0x6a, 0x6a),
    Color32::from_rgb(0xa9, 0x8c, 0xf0),
];
/// Between two readings of the offers, which search ways.
const OFFERS_AGE: Duration = Duration::from_secs(1);
/// During which `Give up` and `Buy` wait for their second click.
const SURE_SECONDS: f64 = 3.0;
const BUTTON_HEIGHT: f32 = 22.0;
const BUTTON_WIDTH: f32 = 72.0;
const CHIP: f32 = 10.0;
const BAR_WIDTH: f32 = 120.0;

pub(super) fn contract_colour(index: usize) -> Color32 {
    CONTRACT_COLORS[index % CONTRACT_COLORS.len()]
}

#[derive(Default)]
pub(super) struct CareerPanel {
    offers: Vec<ContractOffer>,
    read_at: Option<Instant>,
    owned_trains: Vec<OwnedTrain>,
    shop_offers: Vec<ShopOffer>,
    is_passengers_tab: bool,
    selected: Option<ContractKind>,
    /// Enter, until the panel is drawn.
    is_take_asked: bool,
    give_up_asked: Option<(ContractId, f64)>,
    buy_asked: Option<(String, f64)>,
    /// The contract that was last clicked, and whether its destination is shown.
    focused: Option<(ContractId, bool)>,
    /// Where the offer under the pointer starts, or else the selected one.
    pub highlight: Option<DVec2>,
}

impl CareerPanel {
    pub fn has_selected_offer(&self) -> bool {
        self.selected.is_some()
    }

    pub fn ask_take(&mut self) {
        self.is_take_asked = true;
    }

    /// Returns false when nothing was selected.
    pub fn clear_selection(&mut self) -> bool {
        self.selected.take().is_some()
    }

    fn refresh(&mut self, state: &GameState) {
        if self
            .read_at
            .is_some_and(|read_at| read_at.elapsed() < OFFERS_AGE)
        {
            return;
        }
        self.read_at = Some(Instant::now());
        self.offers = state.simulation.contract_offers();
        self.owned_trains = state.owned_trains();
        self.shop_offers = state.shop_offers();
        if let Some(kind) = &self.selected
            && !self.offers.iter().any(|offer| offer.kind == *kind)
        {
            self.selected = None;
        }
    }

    /// The left panel. Returns where the map is to be centred.
    pub fn show_trains(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) -> Option<DVec2> {
        self.refresh(state);
        let simulation = &state.simulation;
        let body = show_head(ui, panel, "Trains");
        let mut focus = None;
        show_scrolled(ui, body, "career trains", |ui| {
            let player = simulation.player_train_id();
            // A lent train is not among the owned ones.
            let is_owned = self.owned_trains.iter().any(|owned| owned.is_driven);
            if let Some(player) = player.filter(|_| !is_owned) {
                show_part(ui, "You drive");
                if clickable(ui, "player train", |ui| {
                    show_line(ui, &simulation.describe_train(player), STUDIO.text);
                }) {
                    focus = train_middle(simulation, player);
                }
            }
            show_part(ui, "My trains");
            if self.owned_trains.is_empty() {
                show_line(ui, "No train of your own yet.", STUDIO.muted);
            }
            for (index, owned) in self.owned_trains.iter().enumerate() {
                if clickable(ui, ("owned train", index), |ui| {
                    show_line(ui, &owned.description, STUDIO.text);
                    let place = match owned.metres {
                        Some(metres) if !owned.is_driven => {
                            format!("{}, {}", owned.place, kilometres(metres))
                        }
                        _ => owned.place.clone(),
                    };
                    show_line(ui, &place, STUDIO.muted);
                }) {
                    focus = train_middle(simulation, owned.train);
                }
                if owned.is_driven {
                    show_line(ui, "You drive it", STUDIO.accent);
                    continue;
                }
                let kind = enabled(owned.refusal.is_none());
                let name = format!("drive {index}");
                if row_button(ui, &name, "Drive", kind) {
                    commands.push(PlayerCommand::BoardTrain(owned.train));
                    self.read_at = None;
                }
                if let Some(refusal) = &owned.refusal {
                    show_line(ui, refusal, STUDIO.warning);
                }
            }

            show_part(ui, "Buy");
            let now = ui.input(|input| input.time);
            for offer in &self.shop_offers {
                let item = &offer.item;
                let title = format!("{}, {}", item.name, money_text(item.price));
                show_line(ui, &title, STUDIO.text);
                show_line(ui, &item.description, STUDIO.muted);
                if let Some(refusal) = &offer.refusal {
                    show_line(ui, refusal, STUDIO.warning);
                }
                let is_sure_asked = self
                    .buy_asked
                    .as_ref()
                    .is_some_and(|(id, at)| *id == item.id && now - at < SURE_SECONDS);
                let title = if is_sure_asked { "Sure?" } else { "Buy" };
                let name = format!("buy {}", item.id);
                if row_button(ui, &name, title, enabled(offer.refusal.is_none())) {
                    if is_sure_asked {
                        commands.push(PlayerCommand::Buy(item.id.clone()));
                        self.buy_asked = None;
                        self.read_at = None;
                    } else {
                        self.buy_asked = Some((item.id.clone(), now));
                    }
                }
            }
        });
        focus
    }

    /// The right panel: accepted contracts, then offers. Returns where the map is to be centred.
    pub fn show_contracts(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        state: &GameState,
        map: &LineMap,
        commands: &mut Vec<PlayerCommand>,
    ) -> Option<DVec2> {
        let simulation = &state.simulation;
        let body = show_head(ui, panel, "Contracts");
        let mut focus = None;
        show_scrolled(ui, body, "career contracts", |ui| {
            show_part(ui, "Accepted");
            if simulation.contracts.accepted.is_empty() {
                show_line(ui, "No contract yet. Choose one below.", STUDIO.muted);
            }
            for (index, contract) in simulation.contracts.accepted.iter().enumerate() {
                if self.show_accepted(ui, index, contract, simulation, commands) {
                    let was_wagons = self.focused == Some((contract.id, false));
                    let wagons = wagons_middle(simulation, &contract.kind);
                    let is_destination = was_wagons || wagons.is_none();
                    self.focused = Some((contract.id, is_destination));
                    focus = if is_destination {
                        destination(simulation, map, &contract.kind)
                    } else {
                        wagons
                    };
                }
                ui.separator();
            }
            self.show_offers(ui, simulation, commands);
        });
        self.is_take_asked = false;
        focus
    }

    /// Returns true when the contract is clicked.
    fn show_accepted(
        &mut self,
        ui: &mut Ui,
        index: usize,
        contract: &Contract,
        simulation: &Simulation,
        commands: &mut Vec<PlayerCommand>,
    ) -> bool {
        let share = contract.condition.share;
        let is_clicked = clickable(ui, ("contract", contract.id.0), |ui| {
            let line = show_line(ui, &format!("     {}", contract.title), STUDIO.text);
            let chip = Rect::from_center_size(
                pos2(line.left() + CELL_PADDING + CHIP / 2.0, line.center().y),
                vec2(CHIP, CHIP),
            );
            ui.painter()
                .rect_filled(chip, CornerRadius::ZERO, contract_colour(index));
            if let ContractKind::Freight { wagons, .. } = &contract.kind {
                let labels = wagon_labels(simulation, wagons);
                show_line(ui, &labels, contract_colour(index));
            }
            show_line(
                ui,
                &way_text(&contract.from, &contract.to, contract.metres),
                STUDIO.muted,
            );
            let next = contract
                .stops
                .iter()
                .rposition(|stop| stop.is_served)
                .map_or(0, |last_served| last_served + 1);
            for (stop_index, stop) in contract.stops.iter().enumerate() {
                let (state, colour) = if stop.is_served {
                    ("  done", STUDIO.muted)
                } else if stop_index < next {
                    ("  missed", STUDIO.warning)
                } else if stop_index == next {
                    ("  next", contract_colour(index))
                } else {
                    ("", STUDIO.text)
                };
                let track = stop
                    .track
                    .as_ref()
                    .map_or_else(String::new, |track| format!(", track {track}"));
                let line = format!("{}. {}{track}{state}", stop_index + 1, stop.station);
                show_line(ui, &line, colour);
            }
            let pay = contract_pay(contract.price, contract.supply, share);
            show_line(ui, &format!("Pays {}", money_text(pay)), STUDIO.text);
            let line = show_line(
                ui,
                &format!("Condition {:.0} %", share * 100.0),
                STUDIO.text,
            );
            let bar = Rect::from_min_size(
                pos2(
                    line.right() - CELL_PADDING - BAR_WIDTH,
                    line.center().y - 4.0,
                ),
                vec2(BAR_WIDTH, 8.0),
            );
            ui.painter()
                .rect_filled(bar, CornerRadius::ZERO, STUDIO.caption);
            let filled = bar.with_max_x(bar.left() + BAR_WIDTH * share.clamp(0.0, 1.0) as f32);
            ui.painter()
                .rect_filled(filled, CornerRadius::ZERO, contract_colour(index));
        });

        let missing = simulation.contract_missing(contract.id);
        for reason in &missing {
            show_line(ui, reason, STUDIO.warning);
        }
        let now = ui.input(|input| input.time);
        let is_sure_asked = self
            .give_up_asked
            .is_some_and(|(asked, at)| asked == contract.id && now - at < SURE_SECONDS);
        let row = allocate(ui, BUTTON_HEIGHT + 6.0);
        let button = |left: f32| {
            Rect::from_min_size(
                pos2(left, row.top() + 3.0),
                vec2(BUTTON_WIDTH, BUTTON_HEIGHT),
            )
        };
        let hand_in = button(row.left() + CELL_PADDING);
        let kind = if missing.is_empty() {
            ButtonKind::Primary
        } else {
            ButtonKind::Disabled
        };
        let name = format!("hand in {}", contract.id.0);
        if show_button(ui, hand_in, &name, "Hand in", kind, &STUDIO) && missing.is_empty() {
            commands.push(PlayerCommand::HandInContract(contract.id));
            self.read_at = None;
        }
        let give_up = button(row.right() - CELL_PADDING - BUTTON_WIDTH);
        let title = if is_sure_asked { "Sure?" } else { "Give up" };
        let name = format!("give up {}", contract.id.0);
        if show_button(ui, give_up, &name, title, ButtonKind::Normal, &STUDIO) {
            if is_sure_asked {
                commands.push(PlayerCommand::GiveUpContract(contract.id));
                self.give_up_asked = None;
                self.read_at = None;
            } else {
                self.give_up_asked = Some((contract.id, now));
            }
        }
        is_clicked
    }

    fn show_offers(
        &mut self,
        ui: &mut Ui,
        simulation: &Simulation,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let player = simulation.player_train_id();
        let player = player.and_then(|id| simulation.place_of_train(id));
        let line = allocate(ui, HEAD_HEIGHT);
        show_part_on(ui, line, "Offers");
        if player.is_some() {
            show_at_right(ui, line, "Nearest to your train first");
        }
        self.highlight = None;
        let row = allocate(ui, BUTTON_HEIGHT + 6.0);
        let width = (row.width() - 2.0 * CELL_PADDING) / 2.0;
        for (index, (is_passengers, title)) in [(false, "Freight"), (true, "Passengers")]
            .into_iter()
            .enumerate()
        {
            let button = Rect::from_min_size(
                pos2(
                    row.left() + CELL_PADDING + index as f32 * width,
                    row.top() + 3.0,
                ),
                vec2(width, BUTTON_HEIGHT),
            );
            let kind = if self.is_passengers_tab == is_passengers {
                ButtonKind::Normal
            } else {
                ButtonKind::Bare
            };
            if show_button(ui, button, title, title, kind, &STUDIO) {
                self.is_passengers_tab = is_passengers;
                self.selected = None;
            }
        }

        let mut taken = None;
        let mut is_empty = true;
        for (index, offer) in self.offers.iter().enumerate() {
            let is_passengers = matches!(offer.kind, ContractKind::Passengers { .. });
            if is_passengers != self.is_passengers_tab {
                continue;
            }
            is_empty = false;
            let is_selected = self.selected.as_ref() == Some(&offer.kind);
            let background = ui.painter().add(egui::Shape::Noop);
            let top = ui.cursor().top();
            let response = interactive(ui, ("offer", index), |ui| {
                show_line(ui, &offer.title, STUDIO.text);
                show_line(
                    ui,
                    &way_text(&offer.from, &offer.to, offer.metres),
                    STUDIO.muted,
                );
                let lent = if offer.supply == Supply::LentTrain {
                    ", Lent train"
                } else {
                    ""
                };
                let pay = format!("{}{lent}", money_text(offer.pay));
                let line = show_line(ui, &pay, STUDIO.text);
                if let Some(player) = player {
                    let metres = player.distance(offer.place);
                    show_at_right(ui, line, &format!("{} from you", kilometres(metres)));
                }
                if is_selected && let ContractKind::Freight { wagons, .. } = &offer.kind {
                    show_line(ui, &wagon_labels(simulation, wagons), STUDIO.text);
                }
                if is_selected && let ContractKind::Passengers { stations, .. } = &offer.kind {
                    let stops = format!("Stops: {}", stations[1..].join(", "));
                    show_line(ui, &stops, STUDIO.text);
                }
            });
            if response.hovered() || (is_selected && self.highlight.is_none()) {
                self.highlight = Some(flat(offer.place));
            }
            if response.clicked() {
                self.selected = Some(offer.kind.clone());
            }
            if is_selected {
                let area = Rect::from_min_max(
                    pos2(ui.min_rect().left(), top),
                    pos2(
                        ui.max_rect().right(),
                        ui.cursor().top() + BUTTON_HEIGHT + 6.0,
                    ),
                );
                ui.painter().set(
                    background,
                    egui::Shape::rect_filled(area, CornerRadius::ZERO, SELECTED_ROW),
                );
                let name = format!("take {index}");
                if row_button(ui, &name, "Take", ButtonKind::Primary) || self.is_take_asked {
                    taken = Some(offer.clone());
                }
            }
            ui.separator();
        }
        if is_empty {
            show_line(ui, "No contract in this list for now.", STUDIO.muted);
        }
        if let Some(offer) = taken {
            commands.push(PlayerCommand::TakeContract(offer));
            self.selected = None;
            // A refused one may be gone from the list.
            self.read_at = None;
        }
    }
}

fn kilometres(metres: f64) -> String {
    format!("{:.0} km", (metres / 1000.0).max(1.0))
}

fn way_text(from: &str, to: &str, metres: f64) -> String {
    format!("{from} to {to}, {:.0} km", metres / 1000.0)
}

/// Such as `EAOS 142, EAOS 143`.
fn wagon_labels(simulation: &Simulation, wagons: &[VehicleId]) -> String {
    let labels: Vec<String> = simulation
        .world
        .every_train()
        .flat_map(|(_, train)| &train.vehicles)
        .filter(|vehicle| vehicle.id.is_some_and(|id| wagons.contains(&id)))
        .filter_map(|vehicle| vehicle.label())
        .collect();
    labels.join(", ")
}

fn train_middle(simulation: &Simulation, id: TrainId) -> Option<DVec2> {
    let train = simulation.world.train(id)?;
    let distance = (train.front_distance() + train.rear_distance()) / 2.0;
    let pose = train
        .travel_path()
        .pose_at(&simulation.world.network, distance);
    Some(flat(pose.position))
}

fn wagons_middle(simulation: &Simulation, kind: &ContractKind) -> Option<DVec2> {
    let ContractKind::Freight { wagons, .. } = kind else {
        return None;
    };
    let track = &simulation.world.network;
    let positions: Vec<DVec2> = simulation
        .world
        .every_train()
        .flat_map(|(_, train)| train.vehicles.iter().map(move |vehicle| (train, vehicle)))
        .filter(|(_, vehicle)| vehicle.id.is_some_and(|id| wagons.contains(&id)))
        .map(|(train, vehicle)| {
            let distance = vehicle.front_distance - vehicle.shape.length / 2.0;
            flat(train.body_path().pose_at(track, distance).position)
        })
        .collect();
    (!positions.is_empty()).then(|| positions.iter().sum::<DVec2>() / positions.len() as f64)
}

fn destination(simulation: &Simulation, map: &LineMap, kind: &ContractKind) -> Option<DVec2> {
    match kind {
        ContractKind::Freight { to, .. } => {
            let siding = simulation
                .yard()?
                .sidings
                .iter()
                .find(|siding| siding.id == *to)?;
            let geometry = simulation.world.network.segment(siding.segment)?;
            let middle = (siding.start_distance + siding.end_distance) / 2.0;
            Some(flat(geometry.pose_at(middle).position))
        }
        ContractKind::Passengers { stations, .. } => map.station_position(stations.last()?),
    }
}

/// For the map seen from far: the wagons and the destination of each contract, in its colour.
pub(super) fn contract_marks(simulation: &Simulation, map: &LineMap) -> Vec<MapMark> {
    let accepted = simulation.contracts.accepted.iter().enumerate();
    accepted
        .flat_map(|(index, contract)| {
            let mark = |place: Option<DVec2>, is_destination| {
                place.map(|place| MapMark {
                    place,
                    colour: contract_colour(index),
                    is_destination,
                })
            };
            [
                mark(destination(simulation, map, &contract.kind), true),
                mark(wagons_middle(simulation, &contract.kind), false),
            ]
        })
        .flatten()
        .collect()
}

fn enabled(is_enabled: bool) -> ButtonKind {
    if is_enabled {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    }
}

fn allocate(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// A wrapped line of text. Returns its place.
fn show_line(ui: &mut Ui, text: &str, colour: Color32) -> Rect {
    let width = ui.available_width();
    let galley = ui.painter().layout(
        text.to_owned(),
        FontId::proportional(TEXT_SIZE),
        colour,
        width - 2.0 * CELL_PADDING,
    );
    let row = allocate(ui, galley.size().y + 3.0);
    let position: Pos2 = row.min + vec2(CELL_PADDING, 1.5);
    ui.painter().galley(position, galley, colour);
    row
}

/// Lines that are clicked as one.
fn clickable(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut Ui),
) -> bool {
    interactive(ui, id, add).clicked()
}

fn interactive(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut Ui),
) -> Response {
    let id = ui.make_persistent_id(id);
    let rect = ui.scope(add).response.rect;
    ui.interact(rect, id, Sense::click())
}

/// On a line that is already there.
fn show_at_right(ui: &Ui, line: Rect, text: &str) {
    ui.painter().text(
        pos2(line.right() - CELL_PADDING, line.center().y),
        Align2::RIGHT_CENTER,
        text,
        FontId::proportional(TEXT_SIZE),
        STUDIO.muted,
    );
}

/// A button alone at the right of its line.
fn row_button(ui: &mut Ui, name: &str, title: &str, kind: ButtonKind) -> bool {
    let row = allocate(ui, BUTTON_HEIGHT + 6.0);
    let button = Rect::from_min_size(
        pos2(row.right() - CELL_PADDING - BUTTON_WIDTH, row.top() + 3.0),
        vec2(BUTTON_WIDTH, BUTTON_HEIGHT),
    );
    let is_disabled = matches!(kind, ButtonKind::Disabled);
    show_button(ui, button, name, title, kind, &STUDIO) && !is_disabled
}

fn show_part(ui: &mut Ui, title: &str) {
    let line = allocate(ui, HEAD_HEIGHT);
    show_part_on(ui, line, title);
}

fn show_part_on(ui: &Ui, line: Rect, title: &str) {
    ui.painter()
        .rect_filled(line, CornerRadius::ZERO, STUDIO.caption);
    cut_text(ui, line, title, bold_font(), STUDIO.text);
}

fn show_scrolled(ui: &mut Ui, rect: Rect, name: &str, add_rows: impl FnOnce(&mut Ui)) {
    let mut body = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect));
    body.set_clip_rect(rect.intersect(ui.clip_rect()));
    body.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink(false)
        .show(&mut body, add_rows);
}
