//! The services of the map of the trains in free drive: the panel where they are chosen and
//! followed, the badges of the places they start from, and the way of the one pointed at.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke,
    Ui, UiBuilder, vec2,
};
use railer_sim::mission::{MissionId, MissionKind, MissionOffer, MissionWay};

use super::line_map::{LineMap, MapView, flat};
use super::next_trip::track_name;
use super::traffic_map::{
    CELL_PADDING, COLUMNS_HEIGHT, HEAD_HEIGHT, SELECTED_ROW, STRIPE, TEXT_SIZE, bold_font,
    cut_text, number_text, show_head, time_text,
};
use super::traffic_map_route::draw_way;
use railer_game::game::{GameState, PlayerCommand};
use railer_play::simulation::Simulation;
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
const COUNT_WIDTH: f32 = 40.0;
const SORT_WIDTH: f32 = 90.0;
const LARGEST_ACCEPTED_SHARE: f32 = 0.4;
const BADGE_RADIUS: f32 = 8.0;
/// Of a badge from its station.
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
}

struct Badge {
    place: String,
    count: usize,
    position: glam::DVec2,
}

impl Badge {
    fn screen_position(&self, rect: Rect, view: &MapView) -> Pos2 {
        view.to_screen(rect, self.position) + vec2(-BADGE_OFFSET, -BADGE_OFFSET)
    }
}

#[derive(Default)]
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
}

impl Contracts {
    pub fn has_selected_offer(&self) -> bool {
        matches!(self.selected, Some(RowKey::Offer(_)))
    }

    pub fn ask_take(&mut self) {
        self.is_take_asked = true;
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
        let (accepted_bottom, pointed_accepted) =
            self.show_accepted(ui, panel, simulation, commands);
        let offers_panel = panel.with_min_y(accepted_bottom);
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
        if self
            .offers_read_at
            .is_some_and(|read_at| read_at.elapsed() < OFFERS_AGE)
        {
            return;
        }
        self.offers_read_at = Some(Instant::now());
        self.offers = simulation.mission_offers();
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
            let known = badges.iter_mut().find(|badge| badge.place == offer.place);
            if let Some(badge) = known {
                badge.count += 1;
                continue;
            }
            let (place, kind) = (offer.place.clone(), offer.kind.clone());
            let station = map.station_position(&place);
            let position =
                station.or_else(|| self.way(simulation, &kind).map(|way| flat(way.ends[0])));
            if let Some(position) = position {
                badges.push(Badge {
                    place,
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

    /// Returns the row under the pointer.
    fn show_offers(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        simulation: &Simulation,
        commands: &mut Vec<PlayerCommand>,
    ) -> Option<RowKey> {
        let mut rows = group_offers(&self.offers);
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
                show_two_lines(ui, row, &first_line, &second_line);
                if is_selected {
                    let is_clicked = show_details(ui, offer, simulation);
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
        ];
        for (index, (order, title)) in orders.into_iter().enumerate() {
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
        let colour = SERVICE_COLOR;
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
            painter.circle_filled(centre, BADGE_RADIUS, SERVICE_COLOR);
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

fn row_button(row: Rect) -> Rect {
    Rect::from_center_size(
        row.right_center() - vec2(CELL_PADDING + TAKE_WIDTH / 2.0, 0.0),
        vec2(TAKE_WIDTH, BUTTON_HEIGHT),
    )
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

/// The offers as rows, each by its indices, the first to leave first. Services that only differ by
/// when they leave share a row.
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
        && first.title == second.title
        && first.place == second.place
        && first.stop_count == second.stop_count
        && first.comes_from == second.comes_from
        && (first.metres - second.metres).abs() < 1.0
}

fn offer_lines(offer: &MissionOffer, departures: &str) -> (String, String) {
    let kilometres = offer.metres / 1000.0;
    let stops = match offer.stop_count {
        1 => "1 stop".to_owned(),
        count => format!("{count} stops"),
    };
    let first_line = format!("{departures}  {}", offer.title);
    let mut second_line = format!("{stops}, {kilometres:.0} km");
    if offer.empty_metres > NEARBY_METRES {
        let away = offer.empty_metres / 1000.0;
        second_line.push_str(&format!(", {away:.0} km away"));
    }
    (first_line, second_line)
}

fn details_text(offer: &MissionOffer, simulation: &Simulation) -> String {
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
fn show_details(ui: &mut Ui, offer: &MissionOffer, simulation: &Simulation) -> bool {
    let size = vec2(ui.available_width(), DETAILS_HEIGHT);
    let line = ui.allocate_exact_size(size, Sense::hover()).0;
    ui.painter()
        .rect_filled(line, CornerRadius::ZERO, SELECTED_ROW);
    let button = row_button(line);
    cut_text(
        ui,
        line.with_max_x(button.left()),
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
        };
        let offers = [
            offer(0, "Narbonne - Cerbère", 7200.0),
            offer(1, "Narbonne - Sète", 5400.0),
            offer(2, "Narbonne - Cerbère", 3600.0),
        ];
        assert_eq!(group_offers(&offers), vec![vec![2, 0], vec![1]]);
    }
}
