//! Pan and zoom viewer of one line, for the main menu. Mockup: docs/ui-mockups/menu.html.
//!
//! World points are (east, south) in metres, so that they point the same way as the screen.

use std::cell::OnceCell;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

use egui::{
    Align, Align2, Color32, FontId, Key, Layout, Pos2, Rect, Sense, Shape, Stroke, UiBuilder, Vec2,
    pos2, vec2,
};
use egui::{Painter, Response};
use glam::{DVec2, DVec3};
use railer_sim::format::track::{PlatformId, SegmentId, Side};
use railer_sim::track::{Direction, SegmentGeometry, Track, TrackPosition};
use railer_sim::trip::Trip;

use railer_widgets::style::{self, STUDIO};

const VIEWPORT: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1d);
const GRID: Color32 = Color32::from_rgb(0x29, 0x29, 0x29);
const RAIL: Color32 = Color32::from_rgb(0x7d, 0x7d, 0x7d);
const PLATFORM: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
const PLATFORM_USED: Color32 = Color32::from_rgb(0x2f, 0x56, 0x74);
const RAISED: Color32 = Color32::from_rgb(0x3d, 0x3d, 0x3d);

/// Lines of the network, seen from far enough for them to be all there is.
const NETWORK_RAIL: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
const NETWORK_STATION: Color32 = Color32::from_rgb(0xb5, 0xb5, 0xb5);

/// Pixels per metre, below which the map of a network only shows its lines and its largest stations.
pub(super) const NETWORK_SCALE: f64 = 1.0 / 120.0;
/// Below it, small stations are left out.
const SMALL_STATION_SCALE: f64 = 1.0 / 150.0;
/// Platforms of a station that is always shown.
const LARGE_STATION: usize = 4;
/// In pixels, between two stations of the map of a network.
const STATION_SPACING: f32 = 38.0;
/// Pixels per metre, above which a segment is drawn from its fine samples.
const FINE_SCALE: f64 = 0.02;
const COARSE_SPACING: f64 = 400.0;
/// Metres by which a curve may go out of the box of its coarse points.
const COARSE_MARGIN: f64 = 100.0;
/// Pixels per metre, up to which contracts are marks and not coloured tracks.
pub(super) const MARK_SCALE: f64 = 0.15;
const SAMPLE_SPACING: f64 = 10.0;
const STRAIGHT_SAMPLE_SPACING: f64 = 50.0;
/// From the middle of the track to the near and far edges of a platform.
const PLATFORM_NEAR_EDGE: f64 = 1.6;
const PLATFORM_FAR_EDGE: f64 = 3.9;
const TRAIN_WIDTH: f64 = 2.8;
const TRAIN_NOSE_LENGTH: f64 = 4.0;
/// In pixels, so that a long train stays visible before its real width does.
const SMALLEST_TRAIN_WIDTH: f32 = 5.0;
const TRAIN_CLICK_DISTANCE: f32 = 15.0;
const SCALE_LIMITS: (f64, f64) = (0.001, 30.0);
/// Above this many pixels per metre, track labels and the train replace the station dots.
const TRACK_LABEL_SCALE: f64 = 3.0;
/// Closest view of a station when focusing one of its platforms.
const FOCUS_SCALE: f64 = 8.0;
/// Kept around the outer tracks of a focused station, for the platforms and the door side.
const FOCUS_MARGIN: f64 = 30.0;
/// Height of the row of track labels above the bottom of the viewer.
const TRACK_LABEL_HEIGHT: f32 = 60.0;

/// Points along a track, each with its distance from the start.
type Samples = Vec<(f64, DVec2)>;

struct MapPlatform {
    id: PlatformId,
    station: String,
    track: String,
    segment: SegmentId,
    start_distance: f64,
    end_distance: f64,
    /// Middle of the platform itself, beside the track.
    centre_line: Vec<DVec2>,
    middle: DVec2,
    track_middle: DVec2,
    /// Of the track, from the start of the segment to its end.
    forward: DVec2,
}

struct MapSegment {
    geometry: SegmentGeometry,
    coarse: Vec<DVec2>,
    /// Around the coarse points.
    minimum: DVec2,
    maximum: DVec2,
    /// Made the first time it is seen from near: a network has thousands of segments.
    fine: OnceCell<Samples>,
}

impl MapSegment {
    fn new(geometry: &SegmentGeometry) -> Self {
        let length = geometry.length();
        let step_count = (length / COARSE_SPACING).ceil().max(1.0) as usize;
        let coarse: Vec<DVec2> = (0..=step_count)
            .map(|step| length * step as f64 / step_count as f64)
            .map(|distance| flat(geometry.pose_at(distance).position))
            .collect();
        let (minimum, maximum) = bounds(coarse.iter().copied());
        Self {
            geometry: geometry.clone(),
            coarse,
            minimum,
            maximum,
            fine: OnceCell::new(),
        }
    }

    fn samples(&self) -> &Samples {
        self.fine.get_or_init(|| {
            let geometry = &self.geometry;
            let mut samples = Vec::new();
            let mut distance = 0.0;
            while distance < geometry.length() {
                samples.push((distance, flat(geometry.pose_at(distance).position)));
                let is_straight = geometry.curvature_at(distance) == 0.0
                    && geometry.curvature_at(distance + STRAIGHT_SAMPLE_SPACING) == 0.0;
                distance += if is_straight {
                    STRAIGHT_SAMPLE_SPACING
                } else {
                    SAMPLE_SPACING
                };
            }
            let length = geometry.length();
            samples.push((length, flat(geometry.pose_at(length).position)));
            samples
        })
    }

    fn may_touch(&self, minimum: DVec2, maximum: DVec2) -> bool {
        (self.minimum - COARSE_MARGIN).cmple(maximum).all()
            && (self.maximum + COARSE_MARGIN).cmpge(minimum).all()
    }
}

pub(super) struct LineMap {
    segments: BTreeMap<SegmentId, MapSegment>,
    platforms: Vec<MapPlatform>,
}

impl LineMap {
    pub(super) fn new(track: &Track) -> Self {
        let segments = track.segments();
        let segments = segments
            .map(|(id, geometry)| (id, MapSegment::new(geometry)))
            .collect();

        let platforms = track
            .platforms()
            .iter()
            .filter_map(|platform| {
                let geometry = track.segment(platform.segment)?;
                let beside = |distance: f64| {
                    let pose = geometry.pose_at(distance);
                    let forward = flat(pose.forward()).normalize_or_zero();
                    let outwards = match platform.side {
                        Side::Left => left_of(forward),
                        Side::Right => -left_of(forward),
                    };
                    let offset = (PLATFORM_NEAR_EDGE + PLATFORM_FAR_EDGE) / 2.0;
                    let on_track = flat(pose.position);
                    (on_track + outwards * offset, on_track, forward)
                };
                let length = platform.end_distance - platform.start_distance;
                let step_count = (length / SAMPLE_SPACING).ceil().max(1.0) as usize;
                let centre_line = (0..=step_count)
                    .map(|step| {
                        beside(platform.start_distance + length * step as f64 / step_count as f64).0
                    })
                    .collect();
                let (middle, track_middle, forward) =
                    beside((platform.start_distance + platform.end_distance) / 2.0);
                Some(MapPlatform {
                    id: platform.id,
                    station: platform.station.clone(),
                    track: platform.track.clone(),
                    segment: platform.segment,
                    start_distance: platform.start_distance,
                    end_distance: platform.end_distance,
                    centre_line,
                    middle,
                    track_middle,
                    forward,
                })
            })
            .collect();

        Self {
            segments,
            platforms,
        }
    }

    /// Each station once, with its number of platforms.
    pub(super) fn stations(&self) -> BTreeMap<&str, usize> {
        let mut stations = BTreeMap::new();
        for platform in &self.platforms {
            *stations.entry(platform.station.as_str()).or_default() += 1;
        }
        stations
    }

    /// The dot of a station on the map of the trains.
    pub(super) fn station_position(&self, station: &str) -> Option<DVec2> {
        self.platforms
            .iter()
            .find(|platform| platform.station == station)
            .map(|platform| platform.middle)
    }

    /// The place of a track nearest to a point, if one is within a distance in metres.
    pub(super) fn nearest_position(
        &self,
        point: DVec2,
        maximum_distance: f64,
    ) -> Option<TrackPosition> {
        let mut nearest = None;
        let mut nearest_distance = maximum_distance;
        let (low, high) = (point - maximum_distance, point + maximum_distance);
        let near = self.segments.iter();
        for (&segment, known) in near.filter(|(_, known)| known.may_touch(low, high)) {
            for ends in known.samples().windows(2) {
                let ((start_distance, start), (end_distance, end)) = (ends[0], ends[1]);
                let along = end - start;
                let progress = ((point - start).dot(along)
                    / along.length_squared().max(f64::EPSILON))
                .clamp(0.0, 1.0);
                let distance_to_point = point.distance(start + along * progress);
                if distance_to_point <= nearest_distance {
                    nearest_distance = distance_to_point;
                    nearest = Some(TrackPosition {
                        segment,
                        distance: start_distance + (end_distance - start_distance) * progress,
                    });
                }
            }
        }
        nearest
    }

    /// The middle of a train stopped at the far end of a platform, and the way it travels there,
    /// which on a curve is not that of the middle of the platform.
    fn stopped_train(&self, overlay: &MapOverlay, platform: &MapPlatform) -> (DVec2, DVec2) {
        let Some(samples) = self
            .segments
            .get(&platform.segment)
            .map(MapSegment::samples)
        else {
            return (
                platform.track_middle,
                travel_direction(overlay.trip, platform),
            );
        };
        let half_length = overlay.train_length / 2.0;
        let (distance, sign) = if is_run_backwards(overlay.trip, platform) {
            (platform.start_distance + half_length, -1.0)
        } else {
            (platform.end_distance - half_length, 1.0)
        };
        let tangent = point_at(samples, distance + 1.0) - point_at(samples, distance - 1.0);
        (
            point_at(samples, distance),
            tangent.normalize_or_zero() * sign,
        )
    }

    /// The samples of a whole path, with distances along it.
    fn path_samples(&self, trip: &Trip) -> Samples {
        let mut path_samples = Samples::new();
        let mut start_distance = 0.0;
        for directed_segment in trip.path.segments() {
            let segment = self.segments.get(&directed_segment.segment);
            let Some(samples) = segment.map(MapSegment::samples) else {
                continue;
            };
            let length = samples.last().map_or(0.0, |&(distance, _)| distance);
            match directed_segment.direction {
                Direction::Forward => path_samples.extend(
                    samples
                        .iter()
                        .map(|&(distance, point)| (start_distance + distance, point)),
                ),
                Direction::Backward => path_samples.extend(
                    samples
                        .iter()
                        .rev()
                        .map(|&(distance, point)| (start_distance + length - distance, point)),
                ),
            }
            start_distance += length;
        }
        path_samples
    }
}

pub(super) fn flat(position: DVec3) -> DVec2 {
    DVec2::new(position.x, position.z)
}

fn left_of(forward: DVec2) -> DVec2 {
    DVec2::new(forward.y, -forward.x)
}

fn is_run_backwards(trip: Option<&Trip>, platform: &MapPlatform) -> bool {
    trip.is_some_and(|trip| {
        trip.path
            .segments()
            .find(|directed| directed.segment == platform.segment)
            .is_some_and(|directed| directed.direction == Direction::Backward)
    })
}

fn travel_direction(trip: Option<&Trip>, platform: &MapPlatform) -> DVec2 {
    if is_run_backwards(trip, platform) {
        -platform.forward
    } else {
        platform.forward
    }
}

fn point_at(samples: &[(f64, DVec2)], distance: f64) -> DVec2 {
    let next_index = samples
        .partition_point(|&(sample_distance, _)| sample_distance < distance)
        .clamp(1, samples.len() - 1);
    let (previous_distance, previous) = samples[next_index - 1];
    let (next_distance, next) = samples[next_index];
    let span = next_distance - previous_distance;
    if span <= 0.0 {
        return next;
    }
    previous.lerp(
        next,
        ((distance - previous_distance) / span).clamp(0.0, 1.0),
    )
}

fn slice(samples: &[(f64, DVec2)], from_distance: f64, to_distance: f64) -> Vec<DVec2> {
    if samples.len() < 2 {
        return Vec::new();
    }
    let mut points = vec![point_at(samples, from_distance)];
    points.extend(
        samples
            .iter()
            .filter(|&&(distance, _)| distance > from_distance && distance < to_distance)
            .map(|&(_, point)| point),
    );
    points.push(point_at(samples, to_distance));
    points
}

#[derive(Clone, Copy)]
enum ViewRequest {
    Fit,
    Focus(PlatformId),
}

pub(super) struct MapView {
    centre: DVec2,
    pixels_per_metre: f64,
    /// Radians, clockwise on screen.
    rotation: f64,
    request: Option<ViewRequest>,
    /// The keyboard acts on the map.
    pub(super) is_focused: bool,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            centre: DVec2::ZERO,
            pixels_per_metre: 0.02,
            rotation: 0.0,
            request: Some(ViewRequest::Fit),
            is_focused: false,
        }
    }
}

impl MapView {
    pub(super) fn request_fit(&mut self) {
        self.request = Some(ViewRequest::Fit);
    }

    pub(super) fn focus_platform(&mut self, platform: PlatformId) {
        self.request = Some(ViewRequest::Focus(platform));
    }

    pub(super) fn north_up(&mut self) {
        self.rotation = 0.0;
    }

    pub(super) fn centre_on(&mut self, point: DVec2, pixels_per_metre: f64) {
        self.centre = point;
        self.pixels_per_metre = pixels_per_metre;
        self.request = None;
    }

    pub(super) fn zoom_at_centre(&mut self, factor: f64) {
        self.pixels_per_metre =
            (self.pixels_per_metre * factor).clamp(SCALE_LIMITS.0, SCALE_LIMITS.1);
    }

    pub(super) fn pixels_per_metre(&self) -> f64 {
        self.pixels_per_metre
    }

    pub(super) fn to_screen(&self, rect: Rect, point: DVec2) -> Pos2 {
        let offset =
            DVec2::from_angle(self.rotation).rotate((point - self.centre) * self.pixels_per_metre);
        rect.center() + vec2(offset.x as f32, offset.y as f32)
    }

    pub(super) fn to_world(&self, rect: Rect, position: Pos2) -> DVec2 {
        let offset = position - rect.center();
        let unrotated =
            DVec2::from_angle(-self.rotation).rotate(DVec2::new(offset.x.into(), offset.y.into()));
        self.centre + unrotated / self.pixels_per_metre
    }

    fn zoom(&mut self, rect: Rect, factor: f64, around: Pos2) {
        let before = self.to_world(rect, around);
        self.pixels_per_metre =
            (self.pixels_per_metre * factor).clamp(SCALE_LIMITS.0, SCALE_LIMITS.1);
        self.centre += before - self.to_world(rect, around);
    }

    fn apply_request(&mut self, rect: Rect, map: &LineMap, overlay: &MapOverlay, route: &[DVec2]) {
        match self.request.take() {
            Some(ViewRequest::Fit) => {
                let all_points = map
                    .segments
                    .values()
                    .flat_map(|known| known.coarse.iter().copied());
                let (minimum, maximum) = if route.is_empty() {
                    bounds(all_points)
                } else {
                    bounds(route.iter().copied())
                };
                if minimum.x > maximum.x {
                    return;
                }
                let size = (maximum - minimum).max(DVec2::ONE);
                self.rotation = 0.0;
                self.centre = (minimum + maximum) / 2.0;
                self.pixels_per_metre = (0.76
                    * (f64::from(rect.width()) / size.x).min(f64::from(rect.height()) / size.y))
                .clamp(SCALE_LIMITS.0, SCALE_LIMITS.1);
            }
            Some(ViewRequest::Focus(id)) => {
                let Some(platform) = map.platforms.iter().find(|platform| platform.id == id) else {
                    return;
                };
                let (stopped_at, travel) = map.stopped_train(overlay, platform);
                let right = -left_of(travel);
                let (leftmost, rightmost) = map
                    .platforms
                    .iter()
                    .filter(|other| other.station == platform.station)
                    .map(|other| (other.track_middle - platform.track_middle).dot(right))
                    .fold((0.0_f64, 0.0_f64), |(leftmost, rightmost), offset| {
                        (leftmost.min(offset), rightmost.max(offset))
                    });
                self.rotation = -FRAC_PI_2 - travel.to_angle();
                self.centre = stopped_at + right * ((leftmost + rightmost) / 2.0);
                self.pixels_per_metre = (f64::from(rect.width())
                    / (rightmost - leftmost + FOCUS_MARGIN))
                    .clamp(SCALE_LIMITS.0, FOCUS_SCALE);
            }
            None => {}
        }
    }
}

fn bounds(points: impl Iterator<Item = DVec2>) -> (DVec2, DVec2) {
    points.fold(
        (DVec2::INFINITY, DVec2::NEG_INFINITY),
        |(minimum, maximum), point| (minimum.min(point), maximum.max(point)),
    )
}

pub(super) struct MapOverlay<'a> {
    pub trip: Option<&'a Trip>,
    pub used_platforms: &'a [PlatformId],
    pub selected_station: Option<&'a str>,
    /// In metres, 0 without a train.
    pub train_length: f64,
    /// Where the driver opens the doors at the selected station.
    pub doors: Option<Side>,
    /// From far, only the lines and the largest stations.
    pub is_network: bool,
    pub marks: &'a [MapMark],
    /// A place to point out, from far.
    pub highlight: Option<DVec2>,
}

/// Of a contract, on a map too far to colour its tracks.
pub(super) struct MapMark {
    pub place: DVec2,
    pub colour: Color32,
    /// A ring around the destination, or else a square above the wagons.
    pub is_destination: bool,
}

/// A train on its own track, never moved aside.
pub(super) struct MapTrain {
    /// Empty when the train is too short on screen: it is then a marker.
    pub vehicles: Vec<MapVehicle>,
    pub middle: DVec2,
    /// Way of travel at the middle.
    pub heading: DVec2,
    pub has_driver: bool,
    pub colour: Color32,
    pub is_chosen: bool,
}

pub(super) struct MapVehicle {
    /// Ends where the nose starts, for one that has a nose.
    pub body: Vec<DVec2>,
    pub nose_tip: Option<DVec2>,
    /// Instead of that of the train.
    pub colour: Option<Color32>,
}

/// Of the map of a company.
pub(super) struct NetworkMarks<'a> {
    pub marks: &'a [MapMark],
    pub highlight: Option<DVec2>,
}

/// What the player just did on the map of the trains.
pub(super) struct TrafficMapInput {
    /// In the order given.
    pub clicked_train: Option<usize>,
    /// Of a click that is not on a train.
    pub clicked: Option<Pos2>,
    /// Of any click, on a train or not.
    pub clicked_anywhere: Option<Pos2>,
    /// The station whose name or dot was clicked, seen from far.
    pub clicked_station: Option<String>,
    /// Of the pointer over the map, when it does not drag it.
    pub hovered: Option<Pos2>,
    /// Where there is room beside the buttons.
    pub tools_end: Pos2,
}

pub(super) fn show_line_map(
    ui: &mut egui::Ui,
    rect: Rect,
    map: &LineMap,
    view: &mut MapView,
    overlay: &MapOverlay,
) -> Option<PlatformId> {
    draw_line_map(ui, rect, map, view, overlay, None, |_, _| {}).0
}

/// The whole line with trains, drawn in the given order above what `draw_under_trains` adds.
pub(super) fn show_traffic_line_map(
    ui: &mut egui::Ui,
    rect: Rect,
    map: &LineMap,
    view: &mut MapView,
    trains: &[MapTrain],
    network: Option<NetworkMarks>,
    draw_under_trains: impl FnOnce(&Painter, &MapView),
) -> TrafficMapInput {
    let overlay = MapOverlay {
        trip: None,
        used_platforms: &[],
        selected_station: None,
        train_length: 0.0,
        doors: None,
        is_network: network.is_some(),
        marks: network.as_ref().map_or(&[], |network| network.marks),
        highlight: network.as_ref().and_then(|network| network.highlight),
    };
    let (_, clicked_train, response, clicked_station, tools_end) = draw_line_map(
        ui,
        rect,
        map,
        view,
        &overlay,
        Some(trains),
        draw_under_trains,
    );
    TrafficMapInput {
        clicked_train,
        clicked_station,
        clicked: response
            .interact_pointer_pos()
            .filter(|_| response.clicked() && clicked_train.is_none()),
        clicked_anywhere: response
            .interact_pointer_pos()
            .filter(|_| response.clicked()),
        hovered: response.hover_pos().filter(|_| !response.dragged()),
        tools_end,
    }
}

fn draw_line_map(
    ui: &mut egui::Ui,
    rect: Rect,
    map: &LineMap,
    view: &mut MapView,
    overlay: &MapOverlay,
    trains: Option<&[MapTrain]>,
    draw_under_trains: impl FnOnce(&Painter, &MapView),
) -> (
    Option<PlatformId>,
    Option<usize>,
    Response,
    Option<String>,
    Pos2,
) {
    // The part of the path from the first stop to the last one, and its distances.
    let path_samples = overlay
        .trip
        .map(|trip| map.path_samples(trip))
        .unwrap_or_default();
    let route_distances = overlay.trip.and_then(|trip| {
        Some((
            trip.stops.first()?.start_distance,
            trip.stops.last()?.end_distance,
        ))
    });
    let route = route_distances.map_or_else(Vec::new, |(from, to)| slice(&path_samples, from, to));
    view.apply_request(rect, map, overlay, &route);

    let response = ui.interact(
        rect,
        ui.scope_id().with("line_map"),
        Sense::click_and_drag(),
    );
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if response.dragged() {
        view.centre = view.to_world(rect, rect.center() - response.drag_delta());
    }
    if response.hovered() {
        let (scroll, pointer) =
            ui.input(|input| (input.smooth_scroll_delta().y, input.pointer.hover_pos()));
        if let Some(pointer) = pointer
            && scroll != 0.0
        {
            view.zoom(rect, (f64::from(scroll) * 0.004).exp(), pointer);
        }
    }
    if response.double_clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        view.zoom(rect, 2.5, pointer);
    }
    view.is_focused = response.has_focus();
    if response.has_focus() {
        let (is_fit, is_zoom_in, is_zoom_out) = ui.input(|input| {
            (
                input.key_pressed(Key::F),
                input.key_pressed(Key::Plus) || input.key_pressed(Key::Equals),
                input.key_pressed(Key::Minus),
            )
        });
        if is_fit {
            view.request_fit();
            view.apply_request(rect, map, overlay, &route);
        }
        if is_zoom_in {
            view.zoom(rect, 1.5, rect.center());
        }
        if is_zoom_out {
            view.zoom(rect, 1.0 / 1.5, rect.center());
        }
    }

    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, VIEWPORT);
    let screen_line = |points: &[DVec2]| -> Vec<Pos2> {
        points
            .iter()
            .map(|&point| view.to_screen(rect, point))
            .collect()
    };

    let grid_step = [
        10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0, 50_000.0,
    ]
    .into_iter()
    .find(|step| step * view.pixels_per_metre > 70.0)
    .unwrap_or(100_000.0);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ];
    let (minimum, maximum) = bounds(
        corners
            .map(|corner| view.to_world(rect, corner))
            .into_iter(),
    );
    let grid_line = |from: DVec2, to: DVec2| {
        painter.line_segment(
            [view.to_screen(rect, from), view.to_screen(rect, to)],
            Stroke::new(1.0, GRID),
        );
    };
    let is_network = overlay.is_network && view.pixels_per_metre < NETWORK_SCALE;
    let mut east = if is_network {
        f64::INFINITY
    } else {
        (minimum.x / grid_step).ceil() * grid_step
    };
    while east <= maximum.x {
        grid_line(DVec2::new(east, minimum.y), DVec2::new(east, maximum.y));
        east += grid_step;
    }
    let mut south = if is_network {
        f64::INFINITY
    } else {
        (minimum.y / grid_step).ceil() * grid_step
    };
    while south <= maximum.y {
        grid_line(DVec2::new(minimum.x, south), DVec2::new(maximum.x, south));
        south += grid_step;
    }

    let clicked_position = response
        .interact_pointer_pos()
        .filter(|_| response.clicked());
    let mut clicked_platform = None;
    let mut clicked_station = None;

    let platform_width = ((PLATFORM_FAR_EDGE - PLATFORM_NEAR_EDGE) * view.pixels_per_metre) as f32;
    for platform in &map.platforms {
        let line = screen_line(&platform.centre_line);
        if let Some(position) = clicked_position
            && line.windows(2).any(|ends| {
                distance_to_segment(position, ends[0], ends[1]) <= (platform_width / 2.0).max(3.0)
            })
        {
            clicked_platform = Some(platform.id);
        }
        let colour = if overlay.used_platforms.contains(&platform.id) {
            PLATFORM_USED
        } else {
            PLATFORM
        };
        painter.line(line, Stroke::new(platform_width, colour));
    }

    let rail_width = (view.pixels_per_metre as f32 * 1.5).clamp(1.0, 2.5);
    let rail = if is_network {
        Stroke::new(2.0, NETWORK_RAIL)
    } else {
        Stroke::new(rail_width, RAIL)
    };
    let seen = map.segments.values();
    for segment in seen.filter(|segment| segment.may_touch(minimum, maximum)) {
        let points = if view.pixels_per_metre > FINE_SCALE {
            let samples = segment.samples().iter();
            samples
                .map(|&(_, point)| view.to_screen(rect, point))
                .collect()
        } else {
            screen_line(&segment.coarse)
        };
        painter.line(points, rail);
    }
    painter.line(
        screen_line(&route),
        Stroke::new(rail_width + 2.0, STUDIO.accent),
    );

    let label = |text: &str, position: Pos2, anchor: Align2, font, colour, background| {
        let galley = painter.layout_no_wrap(text.to_owned(), font, colour);
        let background_rect = anchor.anchor_size(position, vec2(galley.size().x + 10.0, 20.0));
        painter.rect_filled(background_rect, 0.0, background);
        let text_position = pos2(
            background_rect.left() + 5.0,
            background_rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(text_position, galley, colour);
        background_rect
    };
    let screen_direction = |direction: DVec2| -> Vec2 {
        let turned = DVec2::from_angle(view.rotation).rotate(direction);
        vec2(turned.x as f32, turned.y as f32)
    };

    if view.pixels_per_metre > TRACK_LABEL_SCALE {
        let selected_platform = map.platforms.iter().find(|platform| {
            overlay.selected_station == Some(platform.station.as_str())
                && overlay.used_platforms.contains(&platform.id)
        });
        if let Some(platform) = selected_platform {
            if overlay.train_length > 0.0 {
                // The front stops at the far end of the platform.
                let call = overlay
                    .trip
                    .zip(route_distances)
                    .and_then(|(trip, (from, to))| {
                        trip.platforms.iter().find(|met| {
                            met.platform == platform.id
                                && met.end_distance >= from
                                && met.start_distance <= to
                        })
                    });
                let train_line = match (
                    call,
                    map.segments.get(&platform.segment).map(MapSegment::samples),
                ) {
                    (Some(call), _) => slice(
                        &path_samples,
                        call.end_distance - overlay.train_length,
                        call.end_distance,
                    ),
                    (None, Some(samples)) => slice(
                        samples,
                        platform.end_distance - overlay.train_length,
                        platform.end_distance,
                    ),
                    (None, None) => Vec::new(),
                };
                if let [.., before_front, front] = train_line[..] {
                    let heading = (front - before_front).normalize_or_zero();
                    let half_width = left_of(heading) * (TRAIN_WIDTH / 2.0);
                    painter.line(
                        screen_line(&train_line),
                        Stroke::new((TRAIN_WIDTH * view.pixels_per_metre) as f32, STUDIO.text),
                    );
                    painter.add(Shape::convex_polygon(
                        screen_line(&[
                            front + heading * TRAIN_NOSE_LENGTH,
                            front + half_width,
                            front - half_width,
                        ]),
                        STUDIO.text,
                        Stroke::NONE,
                    ));
                }
            }

            // One label beside the stopped train, on the platform side.
            let (stopped_at, travel) = map.stopped_train(overlay, platform);
            let outwards = match overlay.doors {
                Some(Side::Left) => left_of(travel),
                Some(Side::Right) => -left_of(travel),
                None => (platform.middle - platform.track_middle).normalize_or_zero(),
            };
            let length = platform.end_distance - platform.start_distance;
            let text = match overlay.doors {
                Some(Side::Left) => format!("Doors left · platform {length:.0} m"),
                Some(Side::Right) => format!("Doors right · platform {length:.0} m"),
                None => format!("Platform {length:.0} m"),
            };
            let direction = screen_direction(outwards);
            let platform_edge = view.to_screen(rect, stopped_at + outwards * PLATFORM_FAR_EDGE);
            label(
                &text,
                platform_edge + direction * 8.0,
                if direction.x < 0.0 {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                },
                FontId::proportional(12.0),
                STUDIO.text,
                RAISED,
            );
        }

        // One row of track labels for the station in view, where each track crosses it.
        let nearest_station = map
            .platforms
            .iter()
            .min_by(|first, second| {
                first
                    .middle
                    .distance_squared(view.centre)
                    .total_cmp(&second.middle.distance_squared(view.centre))
            })
            .map(|platform| &platform.station);
        let row = rect.bottom() - TRACK_LABEL_HEIGHT;
        for platform in &map.platforms {
            if Some(&platform.station) != nearest_station {
                continue;
            }
            let Some(samples) = map.segments.get(&platform.segment).map(MapSegment::samples) else {
                continue;
            };
            let middle = view.to_screen(rect, platform.track_middle);
            let crossing = samples
                .windows(2)
                .filter_map(|ends| {
                    let start = view.to_screen(rect, ends[0].1);
                    let end = view.to_screen(rect, ends[1].1);
                    ((start.y - row) * (end.y - row) <= 0.0 && start.y != end.y)
                        .then(|| start + (end - start) * ((row - start.y) / (end.y - start.y)))
                })
                .min_by(|first, second| {
                    (first.x - middle.x)
                        .abs()
                        .total_cmp(&(second.x - middle.x).abs())
                });
            let Some(position) = crossing.or_else(|| {
                [platform.centre_line.first(), platform.centre_line.last()]
                    .into_iter()
                    .flatten()
                    .map(|&end| view.to_screen(rect, end))
                    .min_by(|first, second| {
                        (first.y - row).abs().total_cmp(&(second.y - row).abs())
                    })
            }) else {
                continue;
            };
            let (colour, background) = if overlay.used_platforms.contains(&platform.id) {
                (STUDIO.on_accent, STUDIO.accent)
            } else {
                (STUDIO.text, RAISED)
            };
            let label_rect = label(
                &platform.track,
                position,
                Align2::CENTER_CENTER,
                FontId::proportional(12.0),
                colour,
                background,
            );
            if clicked_position.is_some_and(|clicked| label_rect.contains(clicked)) {
                clicked_platform = Some(platform.id);
            }
        }
    } else if is_network {
        clicked_station = draw_network(&painter, rect, map, view, overlay, clicked_position);
    } else {
        let is_on_trip = |id: PlatformId| {
            overlay
                .trip
                .zip(route_distances)
                .is_some_and(|(trip, (from, to))| {
                    trip.platforms.iter().any(|met| {
                        met.platform == id && met.end_distance >= from && met.start_distance <= to
                    })
                })
        };
        let mut stations: BTreeMap<&str, Vec<&MapPlatform>> = BTreeMap::new();
        for platform in &map.platforms {
            stations
                .entry(&platform.station)
                .or_default()
                .push(platform);
        }
        // From far away names would cover one another: the largest stations are named first.
        let mut stations: Vec<(&str, Vec<&MapPlatform>)> = stations.into_iter().collect();
        stations.sort_by_key(|(station, platforms)| {
            let is_chosen = overlay.selected_station == Some(*station);
            let is_used = platforms
                .iter()
                .any(|platform| overlay.used_platforms.contains(&platform.id));
            (!is_chosen, !is_used, Reverse(platforms.len()))
        });
        let mut label_rects: Vec<Rect> = Vec::new();
        for (station, platforms) in stations {
            let used = platforms
                .iter()
                .find(|platform| overlay.used_platforms.contains(&platform.id));
            let shown = used.copied().unwrap_or(platforms[0]);
            let is_station_on_trip = platforms.iter().any(|platform| is_on_trip(platform.id));
            let position = view.to_screen(rect, shown.middle);
            painter.circle(
                position,
                4.0,
                if used.is_some() && is_station_on_trip {
                    STUDIO.accent
                } else {
                    VIEWPORT
                },
                Stroke::new(
                    2.0,
                    if is_station_on_trip {
                        STUDIO.accent
                    } else {
                        RAIL
                    },
                ),
            );
            let text = match used {
                Some(platform) if view.pixels_per_metre > 0.03 => {
                    format!("{station}  ·  {}", platform.track)
                }
                _ => station.to_owned(),
            };
            let colour = if overlay.selected_station == Some(station) {
                STUDIO.accent
            } else {
                STUDIO.text
            };
            let place = position + vec2(7.0, 0.0);
            let size = painter
                .layout_no_wrap(text.clone(), style::heading_font(), colour)
                .size();
            let wanted_rect = Align2::LEFT_CENTER.anchor_size(place, size).expand(2.0);
            if label_rects
                .iter()
                .any(|other| other.intersects(wanted_rect))
            {
                if clicked_position.is_some_and(|clicked| clicked.distance(position) <= 8.0) {
                    clicked_platform = Some(shown.id);
                    clicked_station = Some(station.to_owned());
                }
                continue;
            }
            label_rects.push(wanted_rect);
            let label_rect = label(
                &text,
                place,
                Align2::LEFT_CENTER,
                style::heading_font(),
                colour,
                Color32::TRANSPARENT,
            );
            if clicked_position.is_some_and(|clicked| {
                clicked.distance(position) <= 8.0 || label_rect.contains(clicked)
            }) {
                clicked_platform = Some(shown.id);
                clicked_station = Some(station.to_owned());
            }
        }
    }

    if view.pixels_per_metre <= MARK_SCALE {
        for mark in overlay.marks {
            let place = view.to_screen(rect, mark.place);
            if mark.is_destination {
                painter.circle_stroke(place, 9.0, Stroke::new(2.5, mark.colour));
            } else {
                let square = Rect::from_center_size(place - vec2(0.0, 16.0), vec2(10.0, 10.0));
                painter.rect_filled(square, 0.0, mark.colour);
            }
        }
        if let Some(place) = overlay.highlight {
            let place = view.to_screen(rect, place);
            painter.circle_stroke(place, 15.0, Stroke::new(1.5, STUDIO.text));
        }
    }

    draw_under_trains(&painter, view);

    let mut clicked_train = None;
    let mut clicked_train_distance = TRAIN_CLICK_DISTANCE;
    for (index, train) in trains.unwrap_or_default().iter().enumerate() {
        let middle = view.to_screen(rect, train.middle);
        let width = ((TRAIN_WIDTH * view.pixels_per_metre) as f32).max(SMALLEST_TRAIN_WIDTH);
        let mut distance =
            clicked_position.map_or(f32::INFINITY, |position| position.distance(middle));
        for vehicle in &train.vehicles {
            let body = screen_line(&vehicle.body);
            let colour = vehicle.colour.unwrap_or(train.colour);
            if let (Some(tip), Some(&nose_start)) = (vehicle.nose_tip, body.last()) {
                let tip = view.to_screen(rect, tip);
                let side = (tip - nose_start).normalized().rot90() * (width / 2.0);
                painter.add(Shape::convex_polygon(
                    vec![tip, nose_start + side, nose_start - side],
                    colour,
                    Stroke::NONE,
                ));
            }
            if let Some(position) = clicked_position {
                distance = body
                    .windows(2)
                    .map(|ends| distance_to_segment(position, ends[0], ends[1]))
                    .fold(distance, f32::min);
            }
            painter.line(body, Stroke::new(width, colour));
        }
        if train.vehicles.is_empty() {
            let along = screen_direction(train.heading);
            let across = along.rot90();
            let corner = |forward: f32, sideways: f32| middle + along * forward + across * sideways;
            let outline = if train.has_driver {
                vec![
                    corner(9.0, 0.0),
                    corner(3.0, -5.0),
                    corner(-9.0, -5.0),
                    corner(-9.0, 5.0),
                    corner(3.0, 5.0),
                ]
            } else {
                vec![
                    corner(6.0, -4.0),
                    corner(-6.0, -4.0),
                    corner(-6.0, 4.0),
                    corner(6.0, 4.0),
                ]
            };
            painter.add(Shape::convex_polygon(outline, train.colour, Stroke::NONE));
        }
        if train.is_chosen {
            painter.circle_stroke(middle, 15.0, Stroke::new(1.5, STUDIO.text));
        }
        // The last drawn wins a tie: it is the one seen.
        if clicked_position.is_some() && distance <= clicked_train_distance {
            clicked_train = Some(index);
            clicked_train_distance = distance;
        }
    }

    let bar_start = rect.left_bottom() + vec2(16.0, -20.0);
    let bar_length = (grid_step * view.pixels_per_metre) as f32;
    painter.line_segment(
        [bar_start, bar_start + vec2(bar_length, 0.0)],
        Stroke::new(2.0, STUDIO.text),
    );
    let bar_text = if grid_step >= 1000.0 {
        format!("{} km", grid_step / 1000.0)
    } else {
        format!("{grid_step} m")
    };
    painter.text(
        bar_start + vec2(0.0, -5.0),
        Align2::LEFT_BOTTOM,
        bar_text,
        FontId::proportional(12.0),
        STUDIO.muted,
    );

    let arrow_centre = rect.right_bottom() - vec2(28.0, 30.0);
    let turned = |x: f64, y: f64| arrow_centre + screen_direction(DVec2::new(x, y));
    let (tip, notch) = (turned(0.0, -14.0), turned(0.0, 3.0));
    for side in [turned(6.0, 8.0), turned(-6.0, 8.0)] {
        painter.add(Shape::convex_polygon(
            vec![tip, side, notch],
            STUDIO.muted,
            Stroke::NONE,
        ));
    }
    painter.text(
        turned(0.0, -22.0),
        Align2::CENTER_CENTER,
        "N",
        FontId::proportional(12.0),
        STUDIO.muted,
    );

    let tools_rect =
        Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 24.0));
    let mut tools = ui.new_child(
        UiBuilder::new()
            .max_rect(tools_rect)
            .layout(Layout::left_to_right(Align::Min)),
    );
    tools.spacing_mut().item_spacing.x = 2.0;
    if tools.button("+").on_hover_text("Zoom in").clicked() {
        view.zoom(rect, 1.8, rect.center());
    }
    if tools.button("−").on_hover_text("Zoom out").clicked() {
        view.zoom(rect, 1.0 / 1.8, rect.center());
    }
    let fit_title = if overlay.is_network {
        "Network"
    } else if trains.is_some() {
        "Whole line"
    } else {
        "Whole trip"
    };
    if tools.button(fit_title).clicked() {
        view.request_fit();
        ui.ctx().request_repaint();
    }
    if trains.is_none() && tools.button("North up").clicked() {
        view.north_up();
        ui.ctx().request_repaint();
    }

    let tools_end = tools.min_rect().right_top();
    (
        clicked_platform,
        clicked_train,
        response,
        clicked_station,
        tools_end,
    )
}

/// The stations of a network from far, the largest ones first. Returns the one that was clicked.
fn draw_network(
    painter: &Painter,
    rect: Rect,
    map: &LineMap,
    view: &MapView,
    overlay: &MapOverlay,
    clicked: Option<Pos2>,
) -> Option<String> {
    let mut stations: BTreeMap<&str, (usize, DVec2)> = BTreeMap::new();
    for platform in &map.platforms {
        let known = stations.entry(&platform.station);
        known.or_insert((0, platform.middle)).0 += 1;
    }
    let least = if view.pixels_per_metre < SMALL_STATION_SCALE {
        LARGE_STATION
    } else {
        0
    };
    let mut places: Vec<(&str, usize, Pos2)> = stations
        .into_iter()
        .filter(|(_, (count, _))| *count >= least)
        .map(|(station, (count, place))| (station, count, view.to_screen(rect, place)))
        .filter(|(.., place)| rect.expand(50.0).contains(*place))
        .collect();
    places.sort_by_key(|&(_, count, _)| Reverse(count));
    // Too close to a larger one, a station waits for a nearer view.
    let mut kept: Vec<(&str, usize, Pos2)> = Vec::new();
    for station in places {
        let is_free = |other: &(&str, usize, Pos2)| other.2.distance(station.2) >= STATION_SPACING;
        if kept.iter().all(is_free) {
            kept.push(station);
        }
    }

    // Names avoid the stations and the marks.
    let around = |place: Pos2, size: f32| Rect::from_center_size(place, vec2(size, size));
    let mut taken: Vec<Rect> = kept
        .iter()
        .map(|&(.., place)| around(place, 14.0))
        .collect();
    for mark in overlay.marks {
        let place = view.to_screen(rect, mark.place);
        let centre = if mark.is_destination {
            place
        } else {
            place - vec2(0.0, 16.0)
        };
        taken.push(around(centre, 22.0));
    }
    let mut found = None;
    for (station, count, place) in kept {
        let (radius, colour) = if count >= LARGE_STATION {
            (4.5, STUDIO.text)
        } else {
            (3.0, STUDIO.muted)
        };
        painter.circle(place, radius, VIEWPORT, Stroke::new(2.0, NETWORK_STATION));
        let galley = painter.layout_no_wrap(station.to_owned(), style::heading_font(), colour);
        let size = galley.size();
        let name = [14.0_f32, 26.0]
            .into_iter()
            .flat_map(|gap| {
                [
                    Align2::LEFT_CENTER.anchor_size(place + vec2(gap, 0.0), size),
                    Align2::RIGHT_CENTER.anchor_size(place - vec2(gap, 0.0), size),
                ]
            })
            .chain([
                Align2::CENTER_BOTTOM.anchor_size(place - vec2(0.0, 10.0), size),
                Align2::CENTER_TOP.anchor_size(place + vec2(0.0, 10.0), size),
            ])
            .map(|name| {
                // Above or below, it may slide along the edge of the map.
                let beyond = (name.right() + 4.0 - rect.right()).max(0.0);
                name.translate(vec2(-beyond.min(name.width() / 2.0), 0.0))
            })
            .find(|name| {
                rect.contains_rect(*name) && taken.iter().all(|other| !other.intersects(*name))
            });
        let is_clicked = clicked.is_some_and(|clicked| {
            clicked.distance(place) <= 12.0 || name.is_some_and(|name| name.contains(clicked))
        });
        if is_clicked {
            found = Some(station.to_owned());
        }
        if let Some(name) = name {
            taken.push(name);
            painter.galley(name.min, galley, colour);
        }
    }
    found
}

pub(super) fn distance_to_segment(point: Pos2, start: Pos2, end: Pos2) -> f32 {
    let along = end - start;
    let progress =
        ((point - start).dot(along) / along.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    point.distance(start + along * progress)
}

#[cfg(test)]
mod tests {
    use railer_sim::format::track::TrackFile;

    use super::*;

    #[test]
    fn the_nearest_track_position_is_interpolated_along_its_segment() {
        let segment = |id: u32, north: f64| {
            format!(
                "(id: {id}, start: (east: 0, north: {north}, height: 0, heading_degrees: 90), \
                 layout: [Straight(length: 50)], profile: [Gradient(length: 50, per_mille: 0)])"
            )
        };
        let text = format!(
            "(version: 1, segments: [{}, {}], nodes: [\
             (id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1))), \
             (id: 3, kind: TrackEnd(Start(2))), (id: 4, kind: TrackEnd(End(2)))])",
            segment(1, 0.0),
            segment(2, -8.0)
        );
        let file: TrackFile = railer_sim::format::parse(&text).unwrap();
        let map = LineMap::new(&Track::new(&file).unwrap());
        let nearest = map.nearest_position(DVec2::new(20.0, 5.0), 12.0).unwrap();
        assert_eq!(nearest.segment, SegmentId(2));
        assert!((nearest.distance - 20.0).abs() < 0.001);
        assert!(map.nearest_position(DVec2::new(20.0, 40.0), 12.0).is_none());
    }

    #[test]
    fn a_screen_position_maps_back_to_its_world_point() {
        let view = MapView {
            centre: DVec2::new(1200.0, -450.0),
            pixels_per_metre: 4.0,
            rotation: 0.7,
            request: None,
            is_focused: false,
        };
        let rect = Rect::from_min_size(pos2(280.0, 32.0), vec2(900.0, 500.0));
        let point = DVec2::new(1230.0, -470.0);
        let returned = view.to_world(rect, view.to_screen(rect, point));
        assert!(returned.distance(point) < 0.001, "{returned}");
    }
}
