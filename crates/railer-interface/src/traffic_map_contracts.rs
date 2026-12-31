//! The contracts of the map of the trains: the panel where they are chosen and followed, the badges
//! of the places they start from, and the way of the one pointed at.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke,
    Ui, UiBuilder, vec2,
};
use railer_sim::mission::{MissionId, MissionKind, MissionOffer, MissionWay};

use super::line_map::{LineMap, MapView, flat};
use super::money_text;
use super::next_trip::track_name;
use super::traffic_map::{
    CELL_PADDING, COLUMNS_HEIGHT, HEAD_HEIGHT, MISSION_COLOR, SELECTED_ROW, STRIPE, TEXT_SIZE,
    bold_font, cut_text, number_text, show_head, time_text,
};
use super::traffic_map_route::draw_way;
use railer_game::game::{GameState, OwnedTrain, PlayerCommand, ShopOffer};
use railer_play::simulation::Simulation;
use railer_sim::economy::Supply;
use railer_sim::format::track::Side;
use railer_widgets::style::STUDIO;
use railer_widgets::widgets::{ButtonKind, show_button};

const SERVICE_COLOR: Color32 = Color32::from_rgb(0xb9, 0x8c, 0xe8);
/// Between two readings of the offers, which search ways.
const OFFERS_AGE: Duration = Duration::from_secs(1);
/// During which `Give up` waits for its second click.
const SURE_SECONDS: f64 = 3.0;
const ROW_HEIGHT: f32 = 42.0;
const LINE_HEIGHT: f32 = 18.0;
const DETAILS_HEIGHT: f32 = 32.0;
const BUTTON_HEIGHT: f32 = 22.0;
const TAKE_WIDTH: f32 = 64.0;
const GIVE_UP_WIDTH: f32 = 72.0;
const ALL_WIDTH: f32 = 40.0;
const PAY_WIDTH: f32 = 86.0;
const DEPOT_WIDTH: f32 = 76.0;
const PRICE_DETAILS_HEIGHT: f32 = 50.0;
const SHOP_ROW_HEIGHT: f32 = 62.0;
const TABS: [(Supply, &str); 3] = [
    (Supply::LentTrain, "Lent train"),
    (Supply::Locomotive, "My locomotive"),
    (Supply::FullTrain, "My full train"),
];
const COUNT_WIDTH: f32 = 40.0;
const SORT_WIDTH: f32 = 90.0;
const LARGEST_ACCEPTED_SHARE: f32 = 0.4;
const BADGE_RADIUS: f32 = 8.0;
/// Of a badge from its station, passengers above and freight below.
const BADGE_OFFSET: f32 = 11.0;
const STOP_RADIUS: f32 = 4.0;
const DASH_LENGTH: f32 = 8.0;
const WAY_WIDTH: f32 = 3.0;
/// Metres from the player's train, under which the distance to the start is not told.
const NEARBY_METRES: f64 = 1000.0;

#[derive(Clone, PartialEq)]
enum RowKey {
    Accepted(MissionId),
    /// The first departure of the row.
    Offer(MissionKind),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum SortOrder {
    #[default]
    Departure,
    Distance,
    Pay,
}

struct Badge {
    place: String,
    is_freight: bool,
    count: usize,
    position: glam::DVec2,
}

impl Badge {
    fn screen_position(&self, rect: Rect, view: &MapView) -> Pos2 {
        let below = if self.is_freight { 1.0 } else { -1.0 };
        view.to_screen(rect, self.position) + vec2(-BADGE_OFFSET, below * BADGE_OFFSET)
    }
}

pub(super) struct Contracts {
    offers: Vec<MissionOffer>,
    offers_read_at: Option<Instant>,
    /// Asked once per reading of the offers.
    ways: Vec<(MissionKind, Option<MissionWay>)>,
    badges: Vec<Badge>,
    selected: Option<RowKey>,
    /// The mission whose way is drawn.
    highlighted: Option<MissionKind>,
    /// Only the offers that start there are listed.
    place: Option<String>,
    order: SortOrder,
    give_up_asked: Option<(MissionId, f64)>,
    /// Enter, until the panel is drawn.
    is_take_asked: bool,
    has_company: bool,
    /// The menu of contracts of a company.
    tab: Supply,
    /// Instead of the contracts.
    is_depot_open: bool,
    owned_trains: Vec<OwnedTrain>,
    shop_offers: Vec<ShopOffer>,
    buy_asked: Option<(String, f64)>,
}

impl Default for Contracts {
    fn default() -> Self {
        Self {
            offers: Vec::new(),
            offers_read_at: None,
            ways: Vec::new(),
            badges: Vec::new(),
            selected: None,
            highlighted: None,
            place: None,
            order: SortOrder::default(),
            give_up_asked: None,
            is_take_asked: false,
            has_company: false,
            tab: Supply::LentTrain,
            is_depot_open: false,
            owned_trains: Vec::new(),
            shop_offers: Vec::new(),
            buy_asked: None,
        }
    }
}

impl Contracts {
    pub fn has_selected_offer(&self) -> bool {
        matches!(self.selected, Some(RowKey::Offer(_)))
    }

    pub fn ask_take(&mut self) {
        self.is_take_asked = true;
    }

    /// The tab of what the player drives now: their own locomotive or trainset, else lent trains.
    pub fn show_those_for_train(&mut self, state: &GameState) {
        let simulation = &state.simulation;
        self.tab = match simulation.player_train() {
            Some(_) if simulation.is_train_lent() => Supply::LentTrain,
            Some(train) if train.door_state(Side::Left).is_none() => Supply::Locomotive,
            Some(_) => Supply::FullTrain,
            None => Supply::LentTrain,
        };
    }

    /// Returns false when nothing was selected.
    pub fn clear_selection(&mut self) -> bool {
        self.selected.take().is_some()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        state: &GameState,
        map: &LineMap,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let simulation = &state.simulation;
        self.refresh(state, map);
        ui.painter()
            .rect_filled(panel, CornerRadius::ZERO, STUDIO.window);
        if self.is_depot_open && self.has_company {
            self.show_depot(ui, panel, commands);
            self.highlighted = None;
            self.is_take_asked = false;
            return;
        }
        let (accepted_bottom, pointed_accepted) =
            self.show_accepted(ui, panel, simulation, commands);
        let mut offers_panel = panel.with_min_y(accepted_bottom);
        if self.has_company {
            offers_panel = self.show_tabs(ui, offers_panel);
        }
        let pointed_offer = self.show_offers(ui, offers_panel, simulation, commands);
        self.is_take_asked = false;

        let pointed = pointed_accepted.or(pointed_offer);
        self.highlighted = match pointed.as_ref().or(self.selected.as_ref()) {
            Some(RowKey::Offer(kind)) => Some(kind.clone()),
            Some(RowKey::Accepted(id)) => simulation
                .missions
                .accepted()
                .find(|mission| mission.id == *id)
                .map(|mission| mission.kind.clone()),
            None => None,
        };
        if let Some(kind) = self.highlighted.clone() {
            self.way(simulation, &kind);
        }
    }

    fn refresh(&mut self, state: &GameState, map: &LineMap) {
        let simulation = &state.simulation;
        self.has_company = state.company.is_some();
        if self
            .offers_read_at
            .is_some_and(|read_at| read_at.elapsed() < OFFERS_AGE)
        {
            return;
        }
        self.offers_read_at = Some(Instant::now());
        self.offers = simulation.mission_offers();
        if self.has_company {
            self.owned_trains = state.owned_trains();
            self.shop_offers = state.shop_offers();
        } else {
            self.offers
                .retain(|offer| offer.supply != Supply::LentTrain);
        }
        self.ways.clear();
        if let Some(RowKey::Offer(kind)) = &self.selected
            && !self.offers.iter().any(|offer| offer.kind == *kind)
        {
            self.selected = None;
        }
        self.place_badges(simulation, map);
    }

    fn way(&mut self, simulation: &Simulation, kind: &MissionKind) -> Option<&MissionWay> {
        let index = self
            .ways
            .iter()
            .position(|(known, _)| known == kind)
            .unwrap_or_else(|| {
                let way = simulation.way_of_mission(kind);
                self.ways.push((kind.clone(), way));
                self.ways.len() - 1
            });
        self.ways[index].1.as_ref()
    }

    fn place_badges(&mut self, simulation: &Simulation, map: &LineMap) {
        let mut badges: Vec<Badge> = Vec::new();
        for row in group_offers(&self.offers) {
            let offer = &self.offers[row[0]];
            let is_freight = is_freight(&offer.kind);
            let known = badges
                .iter_mut()
                .find(|badge| badge.place == offer.place && badge.is_freight == is_freight);
            if let Some(badge) = known {
                badge.count += 1;
                continue;
            }
            let (place, kind) = (offer.place.clone(), offer.kind.clone());
            let station = map.station_position(&place).filter(|_| !is_freight);
            let position =
                station.or_else(|| self.way(simulation, &kind).map(|way| flat(way.ends[0])));
            if let Some(position) = position {
                badges.push(Badge {
                    place,
                    is_freight,
                    count: 1,
                    position,
                });
            }
        }
        self.badges = badges;
    }

    /// Returns where the panel goes on, and the row under the pointer.
    fn show_accepted(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        simulation: &Simulation,
        commands: &mut Vec<PlayerCommand>,
    ) -> (f32, Option<RowKey>) {
        let below_head = show_head(ui, panel, "Accepted");
        if self.has_company {
            let button = head_button(panel, DEPOT_WIDTH);
            if show_button(ui, button, "depot", "Depot", ButtonKind::Normal, &STUDIO) {
                self.is_depot_open = true;
                self.buy_asked = None;
            }
        }
        let missions: Vec<_> = simulation
            .missions
            .accepted()
            .filter(|mission| mission.kind != MissionKind::Free)
            .collect();
        if missions.is_empty() {
            let line = below_head.with_max_y(below_head.top() + ROW_HEIGHT);
            show_note(ui, line, "No contract yet. Choose one below.");
            return (line.bottom(), None);
        }
        let height =
            (missions.len() as f32 * ROW_HEIGHT).min(panel.height() * LARGEST_ACCEPTED_SHARE);
        let list = below_head.with_max_y(below_head.top() + height);
        let mut pointed = None;
        show_scrolled(ui, list, "accepted contracts", |ui| {
            for (index, mission) in missions.iter().enumerate() {
                let key = RowKey::Accepted(mission.id);
                let (row, is_pointed) = show_row(ui, index, &key, &mut self.selected);
                if is_pointed {
                    pointed = Some(key);
                }
                let task = simulation
                    .missions
                    .task_of(&simulation.world, mission.id)
                    .map(|task| {
                        let late_minutes = (task.late_seconds / 60.0).floor() as i64;
                        if late_minutes >= 1 {
                            format!("{}, {late_minutes} min late", task.instruction)
                        } else {
                            task.instruction
                        }
                    })
                    .unwrap_or_default();
                let text_cell = row.with_max_x(row.right() - GIVE_UP_WIDTH - CELL_PADDING);
                show_two_lines(ui, text_cell, &mission.title, &task);
                self.show_give_up(ui, row, mission.id, commands);
            }
        });
        (list.bottom(), pointed)
    }

    fn show_give_up(
        &mut self,
        ui: &Ui,
        row: Rect,
        id: MissionId,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let now = ui.input(|input| input.time);
        let is_sure_asked = self
            .give_up_asked
            .is_some_and(|(asked, at)| asked == id && now - at < SURE_SECONDS);
        let button = Rect::from_center_size(
            row.right_center() - vec2(CELL_PADDING + GIVE_UP_WIDTH / 2.0, 0.0),
            vec2(GIVE_UP_WIDTH, BUTTON_HEIGHT),
        );
        let title = if is_sure_asked { "Sure?" } else { "Give up" };
        let name = format!("give up {}", id.0);
        if !show_button(ui, button, &name, title, ButtonKind::Normal, &STUDIO) {
            return;
        }
        if is_sure_asked {
            commands.push(PlayerCommand::GiveUpMission(id));
            self.give_up_asked = None;
            self.offers_read_at = None;
        } else {
            self.give_up_asked = Some((id, now));
        }
    }

    /// The three menus of a company. Returns what is below them.
    fn show_tabs(&mut self, ui: &Ui, rect: Rect) -> Rect {
        let line = rect.with_max_y(rect.top() + HEAD_HEIGHT + 4.0);
        let width = (line.width() - 2.0 * CELL_PADDING) / TABS.len() as f32;
        for (index, (supply, title)) in TABS.into_iter().enumerate() {
            let button = Rect::from_min_size(
                egui::pos2(
                    line.left() + CELL_PADDING + index as f32 * width,
                    line.top() + 3.0,
                ),
                vec2(width, BUTTON_HEIGHT),
            );
            let is_open = supply == Supply::LentTrain
                || !self.owned_trains.is_empty()
                || self.offers.iter().any(|offer| offer.supply == supply);
            let kind = if !is_open {
                ButtonKind::Disabled
            } else if self.tab == supply {
                ButtonKind::Normal
            } else {
                ButtonKind::Bare
            };
            if show_button(ui, button, title, title, kind, &STUDIO) {
                self.tab = supply;
                self.selected = None;
            }
            if !is_open {
                let need = if supply == Supply::Locomotive {
                    "Buy a locomotive first"
                } else {
                    "Buy wagons or a trainset first"
                };
                ui.interact(button, ui.make_persistent_id(need), Sense::hover())
                    .on_hover_text(need);
            }
        }
        rect.with_min_y(line.bottom())
    }

    fn show_depot(&mut self, ui: &mut Ui, panel: Rect, commands: &mut Vec<PlayerCommand>) {
        let body = show_head(ui, panel, "Depot");
        let back = head_button(panel, DEPOT_WIDTH);
        if show_button(
            ui,
            back,
            "contracts",
            "Contracts",
            ButtonKind::Normal,
            &STUDIO,
        ) {
            self.is_depot_open = false;
        }
        show_scrolled(ui, body, "depot", |ui| {
            show_part(ui, "My trains");
            if self.owned_trains.is_empty() {
                let size = vec2(ui.available_width(), ROW_HEIGHT);
                let line = ui.allocate_exact_size(size, Sense::hover()).0;
                show_note(ui, line, "No train of your own yet.");
            }
            for (index, owned) in self.owned_trains.iter().enumerate() {
                let size = vec2(ui.available_width(), ROW_HEIGHT);
                let row = ui.allocate_exact_size(size, Sense::hover()).0;
                if index % 2 == 1 {
                    ui.painter().rect_filled(row, CornerRadius::ZERO, STRIPE);
                }
                let text_cell = row.with_max_x(row.right() - PAY_WIDTH - CELL_PADDING);
                show_two_lines(ui, text_cell, &owned.description, &owned.place);
                if owned.is_driven {
                    number_text(ui, row, "You drive it", STUDIO.muted);
                    continue;
                }
                let button = row_button(row);
                let kind = if owned.refusal.is_some() {
                    ButtonKind::Disabled
                } else {
                    ButtonKind::Normal
                };
                let name = format!("drive {index}");
                if show_button(ui, button, &name, "Drive", kind, &STUDIO) {
                    commands.push(PlayerCommand::BoardTrain(owned.train));
                    self.offers_read_at = None;
                }
                if let Some(refusal) = &owned.refusal {
                    let id = ui.make_persistent_id(("drive refusal", index));
                    ui.interact(button, id, Sense::hover())
                        .on_hover_text(refusal);
                }
            }

            show_part(ui, "Buy");
            let now = ui.input(|input| input.time);
            for (index, offer) in self.shop_offers.iter().enumerate() {
                let item = &offer.item;
                let size = vec2(ui.available_width(), SHOP_ROW_HEIGHT);
                let (row, response) = ui.allocate_exact_size(size, Sense::hover());
                if index % 2 == 1 {
                    ui.painter().rect_filled(row, CornerRadius::ZERO, STRIPE);
                }
                let text_right = row.right() - PAY_WIDTH - CELL_PADDING;
                let line = |number: f32| {
                    Rect::from_min_size(
                        egui::pos2(row.left(), row.top() + 4.0 + number * LINE_HEIGHT),
                        vec2(text_right - row.left(), LINE_HEIGHT),
                    )
                };
                let font = FontId::proportional(TEXT_SIZE);
                let title = format!("{}, {}", item.name, money_text(item.price));
                cut_text(ui, line(0.0), &title, bold_font(), STUDIO.text);
                cut_text(ui, line(1.0), &item.description, font.clone(), STUDIO.muted);
                if let Some(refusal) = &offer.refusal {
                    cut_text(ui, line(2.0), refusal, font, STUDIO.warning);
                }
                response.on_hover_text(&item.description);

                let is_sure_asked = self
                    .buy_asked
                    .as_ref()
                    .is_some_and(|(id, at)| *id == item.id && now - at < SURE_SECONDS);
                let kind = if offer.refusal.is_some() {
                    ButtonKind::Disabled
                } else {
                    ButtonKind::Normal
                };
                let title = if is_sure_asked { "Sure?" } else { "Buy" };
                let name = format!("buy {}", item.id);
                if show_button(ui, row_button(row), &name, title, kind, &STUDIO) {
                    if is_sure_asked {
                        commands.push(PlayerCommand::Buy(item.id.clone()));
                        self.buy_asked = None;
                        self.offers_read_at = None;
                    } else {
                        self.buy_asked = Some((item.id.clone(), now));
                    }
                }
            }
        });
    }

    /// Returns the row under the pointer.
    fn show_offers(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        simulation: &Simulation,
        commands: &mut Vec<PlayerCommand>,
    ) -> Option<RowKey> {
        let mut rows = group_offers(&self.offers);
        if self.has_company {
            rows.retain(|row| self.offers[row[0]].supply == self.tab);
        }
        if self.order == SortOrder::Pay {
            rows.sort_by(|first, second| {
                self.offers[second[0]]
                    .pay
                    .total_cmp(&self.offers[first[0]].pay)
            });
        }
        if let Some(place) = &self.place {
            rows.retain(|row| self.offers[row[0]].place == *place);
        }
        if self.order == SortOrder::Distance {
            rows.sort_by(|first, second| {
                self.offers[first[0]]
                    .metres
                    .total_cmp(&self.offers[second[0]].metres)
            });
        }
        let below_head = self.show_offers_head(ui, panel, rows.len());
        let body = self.show_sort_buttons(ui, below_head);
        if rows.is_empty() {
            let line = body.with_max_y(body.top() + ROW_HEIGHT);
            show_note(ui, line, &self.empty_text(simulation));
            return None;
        }
        let mut pointed = None;
        let mut taken = None;
        let has_company = self.has_company;
        show_scrolled(ui, body, "offered contracts", |ui| {
            for (index, row_offers) in rows.iter().enumerate() {
                let offer = &self.offers[row_offers[0]];
                let key = RowKey::Offer(offer.kind.clone());
                let is_selected = self.selected.as_ref() == Some(&key);
                let (row, is_pointed) = show_row(ui, index, &key, &mut self.selected);
                if is_pointed {
                    pointed = Some(key);
                }
                let departures = row_offers
                    .iter()
                    .filter_map(|&offer| self.offers[offer].departure_seconds)
                    .map(time_text)
                    .collect::<Vec<_>>()
                    .join(", ");
                let (first_line, second_line) = offer_lines(offer, &departures);
                let mut text_cell = row;
                if has_company {
                    text_cell.max.x -= PAY_WIDTH;
                    ui.painter().text(
                        row.right_center() - vec2(CELL_PADDING, 0.0),
                        Align2::RIGHT_CENTER,
                        money_text(offer.pay),
                        bold_font(),
                        STUDIO.text,
                    );
                }
                show_two_lines(ui, text_cell, &first_line, &second_line);
                if is_selected {
                    let is_clicked = show_details(ui, offer, simulation, has_company);
                    if is_clicked || self.is_take_asked {
                        taken = Some(offer.clone());
                    }
                }
            }
        });
        if let Some(offer) = taken {
            commands.push(PlayerCommand::TakeMission(offer));
            self.selected = None;
            // A refused one may be gone from the list.
            self.offers_read_at = None;
        }
        pointed
    }

    fn show_offers_head(&mut self, ui: &Ui, panel: Rect, row_count: usize) -> Rect {
        let title = self.place.as_ref().map_or_else(
            || "Contracts".to_owned(),
            |place| format!("Contracts, {place}"),
        );
        let reserved = COUNT_WIDTH + ALL_WIDTH;
        let below_head = show_head(ui, panel, "");
        let head = panel.with_max_y(panel.top() + HEAD_HEIGHT);
        cut_text(
            ui,
            head.with_max_x(head.right() - reserved),
            &title,
            bold_font(),
            STUDIO.text,
        );
        number_text(ui, head, &row_count.to_string(), STUDIO.muted);
        if self.place.is_some() {
            let button = Rect::from_center_size(
                head.right_center() - vec2(COUNT_WIDTH + ALL_WIDTH / 2.0, 0.0),
                vec2(ALL_WIDTH, HEAD_HEIGHT - 4.0),
            );
            if show_button(ui, button, "all places", "All", ButtonKind::Normal, &STUDIO) {
                self.place = None;
            }
        }
        below_head
    }

    fn show_sort_buttons(&mut self, ui: &Ui, rect: Rect) -> Rect {
        let line = rect.with_max_y(rect.top() + COLUMNS_HEIGHT);
        let orders = [
            (SortOrder::Departure, "Departure"),
            (SortOrder::Distance, "Distance"),
            (SortOrder::Pay, "Pay"),
        ];
        // The free drive pays nothing.
        let order_count = if self.has_company { 3 } else { 2 };
        for (index, (order, title)) in orders.into_iter().take(order_count).enumerate() {
            let left = line.left() + CELL_PADDING + index as f32 * SORT_WIDTH;
            let button = Rect::from_min_size(
                egui::pos2(left, line.top() + 1.0),
                vec2(SORT_WIDTH, COLUMNS_HEIGHT - 2.0),
            );
            let kind = if self.order == order {
                ButtonKind::Normal
            } else {
                ButtonKind::Bare
            };
            if show_button(ui, button, title, title, kind, &STUDIO) {
                self.order = order;
            }
        }
        ui.painter()
            .hline(line.x_range(), line.bottom() - 0.5, (1.0, STUDIO.border));
        rect.with_min_y(line.bottom())
    }

    fn empty_text(&self, simulation: &Simulation) -> String {
        if let Some(place) = &self.place {
            format!("No contract starts from {place} now.")
        } else if self.has_company {
            "No contract in this list for now.".to_owned()
        } else if simulation.day_traffic().is_none() {
            "This trip has no other train, so no service runs.".to_owned()
        } else {
            "No contract for your train in the next hour.".to_owned()
        }
    }

    pub fn draw_way(&self, painter: &Painter, rect: Rect, view: &MapView, simulation: &Simulation) {
        let Some(kind) = &self.highlighted else {
            return;
        };
        let Some((_, Some(way))) = self.ways.iter().find(|(known, _)| known == kind) else {
            return;
        };
        let is_freight = is_freight(kind);
        let colour = if is_freight {
            MISSION_COLOR
        } else {
            SERVICE_COLOR
        };
        let track = &simulation.world.track;
        let Some(path) = &way.path else {
            let ends = way.ends.map(|end| view.to_screen(rect, flat(end)));
            painter.extend(Shape::dashed_line(
                &ends,
                Stroke::new(WAY_WIDTH, colour),
                DASH_LENGTH,
                DASH_LENGTH,
            ));
            return;
        };
        draw_way(
            painter,
            rect,
            view,
            track,
            path,
            way.from_distance,
            way.to_distance,
            colour,
        );
        if is_freight {
            return;
        }
        for (distance, station) in &way.stops {
            let point = view.to_screen(rect, flat(path.pose_at(track, *distance).position));
            painter.circle_filled(point, STOP_RADIUS, colour);
            painter.text(
                point + vec2(STOP_RADIUS + 3.0, 0.0),
                Align2::LEFT_CENTER,
                station,
                FontId::proportional(TEXT_SIZE),
                colour,
            );
        }
    }

    pub fn draw_badges(&self, painter: &Painter, rect: Rect, view: &MapView) {
        for badge in &self.badges {
            let centre = badge.screen_position(rect, view);
            let colour = if badge.is_freight {
                MISSION_COLOR
            } else {
                SERVICE_COLOR
            };
            painter.circle_filled(centre, BADGE_RADIUS, colour);
            painter.text(
                centre,
                Align2::CENTER_CENTER,
                badge.count,
                FontId::proportional(11.0),
                STUDIO.on_accent,
            );
        }
    }

    pub fn badge_at(&self, rect: Rect, view: &MapView, pointer: Pos2) -> Option<&str> {
        self.badges
            .iter()
            .find(|badge| badge.screen_position(rect, view).distance(pointer) <= BADGE_RADIUS + 1.0)
            .map(|badge| badge.place.as_str())
    }

    pub fn has_offers_from(&self, place: &str) -> bool {
        self.badges.iter().any(|badge| badge.place == place)
    }

    /// Shows only the contracts of a place, or all of them again.
    pub fn toggle_place(&mut self, place: String) {
        self.place = (self.place.as_ref() != Some(&place)).then_some(place);
    }
}

/// At the right of the head of a panel.
fn head_button(panel: Rect, width: f32) -> Rect {
    Rect::from_min_size(
        egui::pos2(
            panel.right() - CELL_PADDING / 2.0 - width,
            panel.top() + 2.0,
        ),
        vec2(width, HEAD_HEIGHT - 4.0),
    )
}

fn is_freight(kind: &MissionKind) -> bool {
    matches!(kind, MissionKind::Wagons { .. } | MissionKind::Goods { .. })
}

fn row_button(row: Rect) -> Rect {
    Rect::from_center_size(
        row.right_center() - vec2(CELL_PADDING + TAKE_WIDTH / 2.0, 0.0),
        vec2(TAKE_WIDTH, BUTTON_HEIGHT),
    )
}

fn show_part(ui: &mut Ui, title: &str) {
    let size = vec2(ui.available_width(), HEAD_HEIGHT);
    let line = ui.allocate_exact_size(size, Sense::hover()).0;
    ui.painter()
        .rect_filled(line, CornerRadius::ZERO, STUDIO.caption);
    cut_text(ui, line, title, bold_font(), STUDIO.text);
}

/// Selects the row when it is clicked. Also returns whether it is under the pointer.
fn show_row(
    ui: &mut Ui,
    index: usize,
    key: &RowKey,
    selected: &mut Option<RowKey>,
) -> (Rect, bool) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (row, response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *selected = Some(key.clone());
    }
    let is_pointed = ui.rect_contains_pointer(row);
    let fill = if selected.as_ref() == Some(key) {
        SELECTED_ROW
    } else if is_pointed {
        STUDIO.caption
    } else if index % 2 == 1 {
        STRIPE
    } else {
        STUDIO.window
    };
    ui.painter().rect_filled(row, CornerRadius::ZERO, fill);
    (row, is_pointed)
}

/// The offers as rows, each by its indices, the first to leave first and freight last. Services that
/// only differ by when they leave share a row.
fn group_offers(offers: &[MissionOffer]) -> Vec<Vec<usize>> {
    let departure = |index: usize| offers[index].departure_seconds.unwrap_or(f64::INFINITY);
    let mut indices: Vec<usize> = (0..offers.len()).collect();
    indices.sort_by(|&first, &second| departure(first).total_cmp(&departure(second)));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for index in indices {
        match rows
            .iter_mut()
            .find(|row| is_same_service(&offers[row[0]], &offers[index]))
        {
            Some(row) => row.push(index),
            None => rows.push(vec![index]),
        }
    }
    rows
}

fn is_same_service(first: &MissionOffer, second: &MissionOffer) -> bool {
    matches!(first.kind, MissionKind::Service { .. })
        && matches!(second.kind, MissionKind::Service { .. })
        && first.supply == second.supply
        && first.title == second.title
        && first.place == second.place
        && first.stop_count == second.stop_count
        && first.comes_from == second.comes_from
        && (first.metres - second.metres).abs() < 1.0
}

fn offer_lines(offer: &MissionOffer, departures: &str) -> (String, String) {
    let kilometres = offer.metres / 1000.0;
    let way = offer
        .title
        .split_once(" from ")
        .map_or(offer.title.as_str(), |(_, way)| way);
    let (first_line, mut second_line) = match &offer.kind {
        MissionKind::Wagons { wagons, .. } => (
            format!("Any  {} wagons", wagons.len()),
            format!("{way}, {kilometres:.0} km"),
        ),
        MissionKind::Goods {
            wagon_count, goods, ..
        } => (
            format!("Any  {wagon_count} wagons of {goods}"),
            format!("{way}, {kilometres:.0} km"),
        ),
        _ => {
            let stops = match offer.stop_count {
                1 => "1 stop".to_owned(),
                count => format!("{count} stops"),
            };
            (
                format!("{departures}  {}", offer.title),
                format!("{stops}, {kilometres:.0} km"),
            )
        }
    };
    if offer.empty_metres > NEARBY_METRES {
        let away = offer.empty_metres / 1000.0;
        second_line.push_str(&format!(", {away:.0} km away"));
    }
    (first_line, second_line)
}

fn details_text(offer: &MissionOffer, simulation: &Simulation) -> String {
    if is_freight(&offer.kind) {
        return "Shunting. No time limit.".to_owned();
    }
    let arrival = offer.arrival_seconds.map_or_else(String::new, |seconds| {
        format!("Arrives {}. ", time_text(seconds))
    });
    if let Some(origin) = &offer.comes_from {
        return format!("{arrival}Starts here, not at {origin}.");
    }
    let world = &simulation.world;
    let taken_over_track = offer.takes_over.and_then(|id| {
        let train = world.trains.get(&id)?;
        let under = train
            .travel_path()
            .platforms(&world.track)
            .into_iter()
            .find(|platform| {
                platform.start_distance < train.front_distance()
                    && train.rear_distance() < platform.end_distance
            })?;
        world.track.platform(under.platform)
    });
    match taken_over_track {
        Some(platform) => format!(
            "{arrival}Takes over from the train on track {}.",
            track_name(&platform.track)
        ),
        None => arrival,
    }
}

/// The line that opens under the selected offer. Returns true when `Take` is clicked.
fn show_details(
    ui: &mut Ui,
    offer: &MissionOffer,
    simulation: &Simulation,
    has_company: bool,
) -> bool {
    let height = if has_company {
        PRICE_DETAILS_HEIGHT
    } else {
        DETAILS_HEIGHT
    };
    let size = vec2(ui.available_width(), height);
    let line = ui.allocate_exact_size(size, Sense::hover()).0;
    ui.painter()
        .rect_filled(line, CornerRadius::ZERO, SELECTED_ROW);
    let button = Rect::from_center_size(
        line.right_center() - vec2(CELL_PADDING + TAKE_WIDTH / 2.0, 0.0),
        vec2(TAKE_WIDTH, BUTTON_HEIGHT),
    );
    let mut text_cell = line.with_max_x(button.left());
    if has_company {
        let price = format!(
            "Client pays {}, your share {:.0} %",
            money_text(offer.price),
            offer.supply.share() * 100.0
        );
        let lower = text_cell.with_min_y(line.center().y);
        let font = FontId::proportional(TEXT_SIZE);
        cut_text(ui, lower, &price, font, STUDIO.text);
        text_cell.max.y = line.center().y;
    }
    cut_text(
        ui,
        text_cell,
        &details_text(offer, simulation),
        FontId::proportional(TEXT_SIZE),
        STUDIO.text,
    );
    show_button(
        ui,
        button,
        "take the contract",
        "Take",
        ButtonKind::Primary,
        &STUDIO,
    )
}

fn show_two_lines(ui: &Ui, row: Rect, first_line: &str, second_line: &str) {
    let top = row.center().y - LINE_HEIGHT;
    let line = |number: f32| {
        Rect::from_min_size(
            egui::pos2(row.left(), top + number * LINE_HEIGHT),
            vec2(row.width(), LINE_HEIGHT),
        )
    };
    let font = FontId::proportional(TEXT_SIZE);
    cut_text(ui, line(0.0), first_line, font.clone(), STUDIO.text);
    cut_text(ui, line(1.0), second_line, font, STUDIO.muted);
}

fn show_note(ui: &Ui, line: Rect, note: &str) {
    let font = FontId::proportional(TEXT_SIZE);
    cut_text(ui, line, note, font, STUDIO.muted);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_that_only_differ_by_their_departure_share_a_row() {
        let offer = |departure: usize, title: &str, departure_seconds: f64| MissionOffer {
            kind: MissionKind::Service { departure },
            title: title.to_owned(),
            place: "Narbonne".to_owned(),
            departure_seconds: Some(departure_seconds),
            arrival_seconds: None,
            metres: 1000.0,
            empty_metres: 0.0,
            stop_count: 2,
            comes_from: None,
            takes_over: None,
            supply: Supply::LentTrain,
            price: 0.0,
            pay: 0.0,
        };
        let offers = [
            offer(0, "Narbonne - Cerbère", 7200.0),
            offer(1, "Narbonne - Sète", 5400.0),
            offer(2, "Narbonne - Cerbère", 3600.0),
        ];
        assert_eq!(group_offers(&offers), vec![vec![2, 0], vec![1]]);
    }
}
