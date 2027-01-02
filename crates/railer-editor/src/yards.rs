//! Yards: the tracks of depots, workshops and goods yards, and the trains that stand on them.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, bail, ensure};
use glam::DVec2;
use railer_import::laying::edit::{TURNOUTS, Turnout, insert_switch, join_segments};
use railer_play::catalogue::load_consist_vehicles;
use railer_play::simulation::LoadedVehicle;
use railer_scenery::platform_mesh::{BesideTrack, TrackChords};
use railer_sim::format::track::{
    LayoutElement, NodeId, NodeKind, Platform, Segment, SegmentEnd, SegmentId, Side, Signal,
    SignalId, SignalKind, SignalMount, TrackFile, TravelDirection,
};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{Siding, SidingId, YardFile};
use railer_sim::track::Track;
use railer_sim::yard_ways::sidings_out_of_reach;
use serde::{Deserialize, Serialize};

use super::commands::remove_segment;
use super::document::RouteContent;
use super::signals::{Network, leaving_by};
use super::survey::{self, Survey, plan};

/// Between the middles of two tracks of a yard, and from the line to the first one, in metres.
const SPACING: f64 = 5.0;
/// Between the middles of two tracks that meet, where vehicles on both no longer touch, in metres.
const CLEAR_SPACING: f64 = 3.5;
/// From the last vehicle to the end of a track, in metres.
const END_MARGIN: f64 = 2.0;
/// Past the last switch, before the rest is taken away, in metres.
const LADDER_MARGIN: f64 = 5.0;
/// Per mille, along the line beside a new yard: about 15 cm between the heights of both.
const LARGEST_GRADIENT_CHANGE: f64 = 0.5;
pub const MOST_TRACKS: usize = 16;
const SHORTEST_TRACK: f64 = 20.0;
const LONGEST_TRACK: f64 = 2000.0;
/// From a new track to a yard or to a station whose name it takes, in metres.
const LARGEST_SITE_DISTANCE: f64 = 3000.0;
/// Metres between the axes of a new track and of one that was there.
const LEAST_TRACK_GAP: f64 = 3.4;
/// Metres between two tracks where one goes over the other.
const LEAST_HEADROOM: f64 = 5.0;
const CLEARANCE_STEP: f64 = 5.0;
/// From a stop signal of the line to the first switch of a new yard, in metres.
const SIGNAL_DISTANCE: f64 = 30.0;
/// Metres from the first switch of a yard to the stretch where trains turn back, and its length. It is looked
/// for farther, by steps, when something is in the way.
const EXIT_GAP: f64 = 10.0;
const EXIT_LENGTH: f64 = 140.0;
const EXIT_STEP: f64 = 20.0;
const EXIT_STEPS: u32 = 50;
/// Metres from the middle of a level crossing where a train may stand.
const CROSSING_CLEARANCE: f64 = 15.0;
/// For a locomotive and 4 wagons, in metres.
const SHORTEST_EXIT: f64 = 85.0;
const EXIT_NAME: &str = " exit";
/// A file of `content/consists`: a locomotive and 4 wagons.
const USUAL_TRAIN: &str = "bb63500_4_wagons";
const USUAL_SITE: &str = "Yard";
/// Between two trains that stand on the same track, in metres.
const TRAIN_MARGIN: f64 = 5.0;

/// What a track of a yard is for.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SidingUse {
    /// Contracts leave wagons there and take them away.
    #[default]
    Wagons,
    /// The trains of the player are bought and left there.
    Depot,
    /// Nothing stands there: to run round a train, or on the main line.
    KeptClear,
}

impl SidingUse {
    pub const ALL: [Self; 3] = [Self::Wagons, Self::Depot, Self::KeptClear];

    pub fn of(siding: &Siding) -> Self {
        match (siding.is_kept_clear, siding.is_depot) {
            (true, _) => Self::KeptClear,
            (false, true) => Self::Depot,
            (false, false) => Self::Wagons,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Wagons => "Wagons",
            Self::Depot => "Depot",
            Self::KeptClear => "Kept clear",
        }
    }

    pub(super) fn apply(self, siding: &mut Siding) {
        siding.is_depot = self == Self::Depot;
        siding.is_kept_clear = self == Self::KeptClear;
    }
}

/// The yards by name, in the order of the file, with the tracks of each one.
pub fn sites(yard: &YardFile) -> Vec<(&str, Vec<&Siding>)> {
    let mut sites: Vec<(&str, Vec<&Siding>)> = Vec::new();
    for siding in &yard.sidings {
        match sites.iter_mut().find(|(site, _)| *site == siding.site()) {
            Some((_, sidings)) => sidings.push(siding),
            None => sites.push((siding.site(), vec![siding])),
        }
    }
    sites
}

/// Metres, or nothing when its files cannot be read. They are read once.
pub fn train_length(train: &str) -> Option<f64> {
    static KNOWN_LENGTHS: LazyLock<Mutex<HashMap<String, Option<f64>>>> =
        LazyLock::new(Mutex::default);
    let mut known_lengths = KNOWN_LENGTHS.lock().ok()?;
    if let Some(length) = known_lengths.get(train) {
        return *length;
    }
    let length = load_consist_vehicles(train)
        .inspect_err(|error| log::warn!("train {train}: {error:#}"))
        .ok()
        .map(|(_, vehicles)| vehicles.iter().map(|one| one.file.shape.length).sum());
    known_lengths.insert(train.to_owned(), length);
    length
}

/// The sidings that the usual train of a yard cannot reach or leave. Nothing when it cannot be told.
pub(super) fn sidings_apart(track: &TrackFile, yard: &YardFile) -> HashSet<SidingId> {
    static VEHICLES: LazyLock<Option<Vec<LoadedVehicle>>> = LazyLock::new(|| {
        load_consist_vehicles(USUAL_TRAIN)
            .inspect_err(|error| log::warn!("train {USUAL_TRAIN}: {error:#}"))
            .ok()
            .map(|(_, vehicles)| vehicles)
    });
    let (Some(vehicles), Ok(track)) = (&*VEHICLES, Track::new(track)) else {
        return HashSet::new();
    };
    let files: Vec<&VehicleFile> = vehicles.iter().map(|vehicle| &vehicle.file).collect();
    let apart = sidings_out_of_reach(track, yard, &files).unwrap_or_else(|error| {
        log::warn!("the ways between the sidings are not checked: {error:#}");
        Vec::new()
    });
    apart.into_iter().collect()
}

/// Where a train of this length can stand on a siding, from its start, behind those already there.
pub(super) fn free_place(yard: &YardFile, siding: &Siding, length: f64) -> Option<f64> {
    let mut taken: Vec<(f64, f64)> = yard
        .standing_trains
        .iter()
        .filter(|entry| entry.siding == siding.id)
        .map(|entry| {
            let length = train_length(&entry.train).unwrap_or(0.0);
            (entry.distance, entry.distance + length)
        })
        .collect();
    taken.sort_by(|first, second| first.0.total_cmp(&second.0));
    let mut free_from = TRAIN_MARGIN.min(siding.length() - length);
    if free_from < 0.0 {
        return None;
    }
    for (start, end) in taken {
        if free_from + length + TRAIN_MARGIN <= start {
            break;
        }
        free_from = free_from.max(end + TRAIN_MARGIN);
    }
    (free_from + length <= siding.length()).then_some(free_from)
}

pub(super) fn next_siding_id(yard: &YardFile) -> SidingId {
    let last = yard.sidings.iter().map(|siding| siding.id.0).max();
    SidingId(last.unwrap_or(0) + 1)
}

/// `A` and `12` for the track `Nîmes A12` of the yard `Nîmes`.
fn group_and_number<'a>(siding: &'a Siding, site: &str) -> Option<(&'a str, u32)> {
    if is_exit(siding) {
        return None;
    }
    let place = siding.name.strip_prefix(site)?.strip_prefix(' ')?;
    let group = place.trim_end_matches(|one: char| one.is_ascii_digit());
    // `Nîmes Courbessac A1` is in another yard.
    if group.contains(' ') {
        return None;
    }
    Some((group, place[group.len()..].parse().ok()?))
}

/// The next number after the last track of this yard: `Nîmes A5` after `Nîmes A4`.
pub(super) fn next_name(yard: &YardFile, site: &str) -> String {
    let known: Vec<(&str, u32)> = yard
        .sidings
        .iter()
        .filter_map(|siding| group_and_number(siding, site))
        .collect();
    let group = known.last().map_or("A", |(group, _)| group);
    let numbers = known.iter().filter(|(other, _)| *other == group);
    let last = numbers.map(|(_, number)| *number).max().unwrap_or(0);
    format!("{site} {group}{}", last + 1)
}

/// The first letter that no track of this yard uses, for several tracks built together.
fn next_group(yard: &YardFile, site: &str) -> String {
    let known: HashSet<&str> = yard
        .sidings
        .iter()
        .filter_map(|siding| Some(group_and_number(siding, site)?.0))
        .collect();
    let mut letters = ('A'..='Z').map(String::from);
    letters
        .find(|letter| !known.contains(letter.as_str()))
        .unwrap_or_else(|| "A".to_owned())
}

/// The name of the nearest yard or station.
pub(super) fn site_near(
    content: &RouteContent,
    segment: SegmentId,
    distance: f64,
) -> anyhow::Result<String> {
    let survey = Survey::new(&content.track)?;
    let place = |segment: SegmentId, distance: f64| -> Option<DVec2> {
        Some(plan(survey.pose(segment, distance)?.position))
    };
    let here = place(segment, distance)
        .with_context(|| format!("segment {} has no place at {distance} m", segment.0))?;
    let yards = content.yard.sidings.iter().map(|one| {
        let middle = f64::midpoint(one.start_distance, one.end_distance);
        (one.site(), one.segment, middle)
    });
    let stations = content.track.platforms.iter().map(|one| {
        let middle = f64::midpoint(one.start_distance, one.end_distance);
        (one.station.as_str(), one.segment, middle)
    });
    let nearest = yards
        .chain(stations)
        .filter_map(|(name, segment, middle)| Some((name, place(segment, middle)?.distance(here))))
        .filter(|(_, metres)| *metres < LARGEST_SITE_DISTANCE)
        .min_by(|first, second| first.1.total_cmp(&second.1));
    Ok(nearest.map_or(USUAL_SITE, |(name, _)| name).to_owned())
}

/// Puts the sidings where a change of the track left them. `pieces` are in the order of the track: a
/// cut makes two of one, and a siding without any is gone with its track. They are on the right when
/// their segment was turned around.
pub(super) fn follow_track(yard: &mut YardFile, pieces: &[(SidingId, Platform)]) {
    let old = yard.clone();
    yard.sidings.clear();
    yard.standing_trains.clear();
    // Where each piece ends, from the start of the siding it comes from.
    let mut places: Vec<(SidingId, SidingId, f64, f64, bool)> = Vec::new();
    for is_first_kept in [true, false] {
        for siding in &old.sidings {
            let mut passed = 0.0;
            let own = pieces.iter().filter(|(id, _)| *id == siding.id);
            for (index, (_, piece)) in own.enumerate() {
                let length = piece.end_distance - piece.start_distance;
                let start = passed;
                passed += length;
                if (index == 0) != is_first_kept {
                    continue;
                }
                let (id, name) = if index == 0 {
                    (siding.id, siding.name.clone())
                } else {
                    (next_siding_id(yard), next_name(yard, siding.site()))
                };
                places.push((siding.id, id, start, length, piece.side == Side::Right));
                yard.sidings.push(Siding {
                    id,
                    name,
                    segment: piece.segment,
                    start_distance: piece.start_distance,
                    end_distance: piece.end_distance,
                    ..*siding
                });
            }
        }
    }
    for entry in &old.standing_trains {
        let own = places.iter().filter(|(id, ..)| *id == entry.siding);
        // The last one that starts before the train.
        let Some(&(_, siding, start, length, is_reversed)) = own
            .filter(|(_, _, start, ..)| *start <= entry.distance)
            .max_by(|first, second| first.2.total_cmp(&second.2))
        else {
            continue;
        };
        let mut distance = entry.distance - start;
        if is_reversed {
            distance = length - distance - train_length(&entry.train).unwrap_or(0.0);
        }
        let mut entry = entry.clone();
        entry.siding = siding;
        entry.distance = distance_within(distance, length);
        entry.is_forward ^= is_reversed;
        yard.standing_trains.push(entry);
    }
}

/// To the centimetre, and never beyond the end.
pub(super) fn distance_within(distance: f64, length: f64) -> f64 {
    rounded_distance(distance.clamp(0.0, length.max(0.0))).min(length.max(0.0))
}

/// To the centimetre, downwards: never past the end of anything.
fn rounded_distance(distance: f64) -> f64 {
    (distance * 100.0 + 1e-6).floor() / 100.0
}

/// A whole yard to build beside a straight track.
#[derive(Clone, Copy, Debug)]
pub struct YardPlan {
    pub segment: SegmentId,
    /// Of the first switch, along the segment.
    pub distance: f64,
    /// Whether the yard goes towards the end of the segment.
    pub is_forward: bool,
    /// Seen from the first switch, towards the yard.
    pub side: Side,
    pub track_count: usize,
    /// Of the shortest track, where vehicles can stand, in metres.
    pub length: f64,
    pub is_open_at_both_ends: bool,
}

impl YardPlan {
    /// Why it cannot be built there.
    pub fn check(&self, track: &TrackFile) -> anyhow::Result<()> {
        let shape = YardShape::new(self.track_count, self.length, self.is_open_at_both_ends)?;
        ensure_straight(track, self, shape.total_length)
    }
}

/// The lines of a yard, as metres along the track from the first switch, and metres beside it.
pub struct YardShape {
    turnout: Turnout,
    /// From the first switch to that of each track, along the track that leads to all of them.
    switches: Vec<f64>,
    /// Along the line, where each track is parallel to it.
    starts: Vec<f64>,
    /// Along the line, from the first switch to the last one, or to the end of the tracks.
    pub total_length: f64,
    is_open_at_both_ends: bool,
}

impl YardShape {
    pub fn new(
        track_count: usize,
        length: f64,
        is_open_at_both_ends: bool,
    ) -> anyhow::Result<Self> {
        ensure!(
            (1..=MOST_TRACKS).contains(&track_count),
            "track_count: expected 1 to {MOST_TRACKS}, got {track_count}"
        );
        ensure!(
            (SHORTEST_TRACK..=LONGEST_TRACK).contains(&length),
            "length: expected {SHORTEST_TRACK} to {LONGEST_TRACK} m, got {length}"
        );
        // The tightest one, as in real yards.
        let turnout = TURNOUTS[0];
        let angle = turnout.tangent;
        let (arc_along, arc_beside) = (
            turnout.radius * angle.sin(),
            turnout.radius * (1.0 - angle.cos()),
        );
        let arc = turnout.radius * angle;
        let (mut switches, mut starts) = (Vec::new(), Vec::new());
        for index in 1..=track_count {
            let straight = (SPACING * index as f64 - 2.0 * arc_beside) / angle.sin();
            switches.push(arc + straight);
            starts.push(2.0 * arc_along + straight * angle.cos());
        }
        let mut shape = Self {
            turnout,
            switches,
            starts,
            total_length: 0.0,
            is_open_at_both_ends,
        };
        let last_start = shape.starts[track_count - 1] + shape.clearance();
        shape.total_length = if is_open_at_both_ends {
            2.0 * last_start + length
        } else {
            last_start + length + END_MARGIN
        };
        Ok(shape)
    }

    fn arc(&self) -> f64 {
        self.turnout.radius * self.turnout.tangent
    }

    /// From where a track is parallel to the line, to where its vehicles no longer touch those that go on
    /// to the next tracks.
    fn clearance(&self) -> f64 {
        let angle = self.turnout.tangent;
        let beside = self.turnout.radius * (angle.sin() * angle.tan() - (1.0 - angle.cos()));
        (CLEAR_SPACING - beside) / angle.tan()
    }

    /// Where vehicles can stand on each track, along the line.
    pub fn stretches(&self) -> impl Iterator<Item = (f64, f64)> {
        self.starts.iter().map(|start| {
            let start = start + self.clearance();
            let end = if self.is_open_at_both_ends {
                self.total_length - start
            } else {
                self.total_length - END_MARGIN
            };
            (start, end)
        })
    }

    /// For the eyes: curves are drawn with straight lines.
    pub fn lines(&self) -> Vec<Vec<[f64; 2]>> {
        let angle = self.turnout.tangent;
        let half_arc = self.turnout.radius * (angle / 2.0).tan();
        let mut lines = Vec::new();
        for (index, start) in self.starts.iter().enumerate() {
            let beside = SPACING * (index + 1) as f64;
            let mut line = vec![
                [0.0, 0.0],
                [half_arc, 0.0],
                [start - half_arc, beside],
                [self.total_length, beside],
            ];
            if self.is_open_at_both_ends {
                line.pop();
                let other_end: Vec<[f64; 2]> = line
                    .iter()
                    .rev()
                    .map(|[along, beside]| [self.total_length - along, *beside])
                    .collect();
                line.extend(other_end);
            }
            lines.push(line);
        }
        lines
    }

    /// A switch on the line, a track that leaves by it, and a switch on this one for each track of the
    /// yard. `straights` are their lengths once they are parallel to the line. Returns the tracks, from the
    /// nearest to the line.
    fn build_ladder(
        &self,
        track: &TrackFile,
        (segment, distance, is_forward): (SegmentId, f64, bool),
        side: Side,
        straights: &[f64],
    ) -> anyhow::Result<(TrackFile, Vec<SegmentId>)> {
        let arc = self.arc();
        let ladder_length = self.switches[self.switches.len() - 1] + LADDER_MARGIN;
        let (mut track, mut ladder) = insert_switch(
            track,
            segment,
            distance,
            is_forward,
            side,
            self.turnout,
            ladder_length,
        )?;
        let mut sidings = Vec::new();
        let mut passed = 0.0;
        for (switch, straight) in self.switches.iter().zip(straights) {
            let siding;
            (track, siding) = insert_switch(
                &track,
                ladder,
                switch - passed,
                true,
                side.opposite(),
                self.turnout,
                arc + straight,
            )?;
            sidings.push(siding);
            passed = *switch;
            ladder = through_segment(&track, siding).context("the switch of a track is missing")?;
        }
        // Nothing is left after the last track.
        remove_segment(&mut track, ladder)?;
        Ok((track, sidings))
    }
}

/// The track that goes straight on at the switch by which this one leaves.
fn through_segment(track: &TrackFile, diverging_segment: SegmentId) -> Option<SegmentId> {
    track.nodes.iter().find_map(|node| match node.kind {
        NodeKind::Switch {
            through, diverging, ..
        } if diverging == SegmentEnd::Start(diverging_segment) => Some(match through {
            SegmentEnd::Start(segment) | SegmentEnd::End(segment) => segment,
        }),
        _ => None,
    })
}

/// A track of a new yard, with where vehicles can stand on it.
pub(super) struct NewTrack {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
}

/// Returns the new tracks, from the nearest to the line.
pub(super) fn build_yard(
    track: &TrackFile,
    plan: &YardPlan,
) -> anyhow::Result<(TrackFile, Vec<NewTrack>)> {
    let shape = YardShape::new(plan.track_count, plan.length, plan.is_open_at_both_ends)?;
    ensure_straight(track, plan, shape.total_length)?;
    let YardPlan {
        segment,
        distance,
        is_forward,
        side,
        ..
    } = *plan;
    ensure_no_platform(track, plan, shape.total_length)?;
    let before = track;
    let end = if plan.is_open_at_both_ends {
        shape.total_length / 2.0
    } else {
        shape.total_length
    };
    let straights: Vec<f64> = shape.starts.iter().map(|start| end - start).collect();
    let place = (segment, distance, is_forward);
    let (mut track, mut segments) = shape.build_ladder(track, place, side, &straights)?;
    if plan.is_open_at_both_ends {
        // The same again from the other end. The first switch cut the line.
        let first_ladder = first_segment_of_ladder(&track, segment, is_forward)?;
        let line = through_segment(&track, first_ladder).context("the line is missing")?;
        let distance = if is_forward {
            shape.total_length
        } else {
            distance - shape.total_length
        };
        let place = (line, distance, !is_forward);
        let others;
        (track, others) = shape.build_ladder(&track, place, side.opposite(), &straights)?;
        for (first, second) in segments.iter().zip(others) {
            track = join_segments(&track, *first, second)
                .context("the tracks from both ends do not meet")?;
        }
    }
    let margin = shape.arc() + shape.clearance();
    let tracks = segments
        .drain(..)
        .map(|id| {
            let found = track.segments.iter().find(|segment| segment.id == id);
            let length = found.context("a track of the yard is missing")?.length();
            let end_margin = if plan.is_open_at_both_ends {
                margin
            } else {
                END_MARGIN
            };
            Ok(NewTrack {
                segment: id,
                start_distance: rounded_distance(margin),
                end_distance: rounded_distance(length - end_margin),
            })
        })
        .collect::<anyhow::Result<_>>()?;
    ensure_clear_of_tracks(before, &track, plan)?;
    Ok((track, tracks))
}

/// Where trains that leave the yard turn back, on the line before the first switch: they only do it on a
/// track of the list. Away from platforms and from `crossings`, as east and north. Nothing when
/// there is no room, or when such a track is there already.
pub(super) fn exit_of_yard(
    before: &TrackFile,
    after: &TrackFile,
    yard: &YardFile,
    plan: &YardPlan,
    crossings: &[DVec2],
) -> Option<NewTrack> {
    let (known, track) = (Track::new(before).ok()?, Track::new(after).ok()?);
    let line = known.segment(plan.segment)?;
    let away = if plan.is_forward { -1.0 } else { 1.0 };
    let last = (line.length() - END_MARGIN).max(END_MARGIN);
    let chords = TrackChords::new(&track);
    // The switches cut the line: its pieces have other names.
    let locate = |distance: f64| {
        let place = line.pose_at(distance).position;
        let beside = chords.tracks_beside(&track, place, 0.5);
        let nearest = beside
            .into_iter()
            .min_by(|first, second| first.offset.abs().total_cmp(&second.offset.abs()));
        nearest.map(|one| (one.segment, one.distance))
    };
    let (segment, switch) = locate(plan.distance + away * EXIT_GAP)?;
    let is_known = |siding: &Siding, start: f64, end: f64| {
        siding.segment == segment && siding.start_distance < end && start < siding.end_distance
    };
    for step in 0..EXIT_STEPS {
        let near = plan.distance + away * (EXIT_GAP + f64::from(step) * EXIT_STEP);
        let far = (near + away * EXIT_LENGTH).clamp(END_MARGIN, last);
        let (from, to) = (near.min(far), near.max(far));
        if to - from < SHORTEST_EXIT || near < END_MARGIN || near > last {
            return None;
        }
        let has_platform = before.platforms.iter().any(|platform| {
            platform.segment == plan.segment
                && platform.start_distance < to
                && from < platform.end_distance
        });
        let count = ((to - from) / CLEARANCE_STEP).ceil() as usize;
        let has_crossing = (0..=count).any(|index| {
            let place = line.pose_at(from + (to - from) * index as f64 / count as f64);
            let place = survey::plan(place.position);
            crossings
                .iter()
                .any(|one| one.distance(place) < CROSSING_CLEARANCE)
        });
        if has_platform || has_crossing {
            continue;
        }
        let (Some((near_segment, near)), Some((far_segment, far))) = (locate(near), locate(far))
        else {
            return None;
        };
        if (near_segment, far_segment) != (segment, segment) {
            return None;
        }
        let (start, end) = (near.min(far), near.max(far));
        // Of a yard nearby, or of this one before it was made again.
        let (low, high) = (start.min(switch), end.max(switch));
        if yard
            .sidings
            .iter()
            .any(|siding| is_known(siding, low, high))
        {
            return None;
        }
        return Some(NewTrack {
            segment,
            start_distance: rounded_distance(start),
            end_distance: rounded_distance(end),
        });
    }
    None
}

pub(super) fn register_exit(yard: &mut YardFile, site: &str, exit: &NewTrack) {
    let is_known = |name: &str| yard.sidings.iter().any(|siding| siding.name == name);
    let names = (1..).map(|number| match number {
        1 => format!("{site}{EXIT_NAME}"),
        _ => format!("{site}{EXIT_NAME}{number}"),
    });
    let Some(name) = { names }.find(|name| !is_known(name)) else {
        return;
    };
    yard.sidings.push(Siding {
        id: next_siding_id(yard),
        name,
        segment: exit.segment,
        start_distance: exit.start_distance,
        end_distance: exit.end_distance,
        is_depot: false,
        is_kept_clear: true,
    });
}

/// Where trains turn back, and not where a locomotive runs round its wagons.
pub(super) fn is_exit(siding: &Siding) -> bool {
    let name = siding
        .name
        .trim_end_matches(|one: char| one.is_ascii_digit());
    siding.is_kept_clear && name.ends_with(EXIT_NAME)
}

/// Of the line, on the side of the yard.
fn ensure_no_platform(track: &TrackFile, plan: &YardPlan, length: f64) -> anyhow::Result<()> {
    let (side, start, end) = if plan.is_forward {
        (plan.side, plan.distance, plan.distance + length)
    } else {
        (plan.side.opposite(), plan.distance - length, plan.distance)
    };
    let platform = track.platforms.iter().find(|platform| {
        platform.segment == plan.segment
            && platform.side == side
            && platform.start_distance < end
            && platform.end_distance > start
    });
    if let Some(platform) = platform {
        bail!(
            "the yard would go through platform {} of {}: choose the other side",
            platform.track,
            platform.station
        );
    }
    Ok(())
}

/// `after` is `before` with the yard.
fn ensure_clear_of_tracks(
    before: &TrackFile,
    after: &TrackFile,
    plan: &YardPlan,
) -> anyhow::Result<()> {
    // A route that has other faults is not refused here for them.
    let (Ok(known), Ok(track)) = (Track::new(before), Track::new(after)) else {
        return Ok(());
    };
    let chords = TrackChords::new(&known);
    let switch = known
        .segment(plan.segment)
        .context("the line is missing")?
        .pose_at(plan.distance)
        .position;
    let changed = after
        .segments
        .iter()
        .filter(|segment| !before.segments.contains(segment));
    for segment in changed.filter_map(|segment| track.segment(segment.id)) {
        let count = (segment.length() / CLEARANCE_STEP).ceil().max(1.0) as usize;
        for index in 0..=count {
            let place = segment.pose_at(segment.length() * index as f64 / count as f64);
            let place = place.position;
            let beside = chords.tracks_beside(&known, place, LEAST_TRACK_GAP);
            // The line itself, cut by the switches.
            let is_line = |one: &BesideTrack| one.segment == plan.segment && one.offset.abs() < 0.5;
            if beside.iter().any(is_line) {
                continue;
            }
            let is_taken = beside.iter().any(|one| {
                let height = one.pose.position.y - place.y;
                one.segment != plan.segment && height.abs() < LEAST_HEADROOM
            });
            ensure!(
                !is_taken,
                "the yard would lie on another track, {:.0} m after its first switch: choose the other side",
                place.distance(switch)
            );
        }
    }
    Ok(())
}

/// The one that leaves the line at the switch made by a cut of `segment`, which kept the start of it.
fn first_segment_of_ladder(
    track: &TrackFile,
    segment: SegmentId,
    is_forward: bool,
) -> anyhow::Result<SegmentId> {
    let cut_end = SegmentEnd::End(segment);
    track
        .nodes
        .iter()
        .find_map(|node| match node.kind {
            NodeKind::Switch {
                stem,
                through,
                diverging: SegmentEnd::Start(ladder),
            } if (if is_forward { stem } else { through }) == cut_end => Some(ladder),
            _ => None,
        })
        .context("the first switch of the yard is missing")
}

/// Parallel tracks are only laid beside a straight one, whose gradient they all keep.
fn ensure_straight(track: &TrackFile, plan: &YardPlan, needed: f64) -> anyhow::Result<()> {
    let segment = track
        .segments
        .iter()
        .find(|segment| segment.id == plan.segment)
        .with_context(|| format!("segment {} does not exist", plan.segment.0))?;
    let (from, to) = if plan.is_forward {
        (plan.distance, plan.distance + needed)
    } else {
        (plan.distance - needed, plan.distance)
    };
    ensure!(
        from > 0.0 && to < segment.length(),
        "the yard needs {needed:.0} m of track without any switch, and there are only {:.0} m there",
        if plan.is_forward {
            segment.length() - plan.distance
        } else {
            plan.distance
        }
    );
    let mut start = 0.0;
    for element in &segment.layout {
        let end = start + element.length();
        ensure!(
            matches!(element, LayoutElement::Straight { .. }) || end <= from || to <= start,
            "the yard needs {needed:.0} m of straight track, and there is a curve {:.0} m after its first switch",
            if plan.is_forward {
                (start - from).max(0.0)
            } else {
                (to - end).max(0.0)
            }
        );
        start = end;
    }
    let mut start = 0.0;
    let mut gradients = Vec::new();
    for element in &segment.profile {
        let end = start + element.length();
        if end > from && start < to {
            let (first, last) = element.gradients_per_mille();
            gradients.extend([first, last]);
        }
        start = end;
    }
    let steepest = gradients.iter().copied().fold(f64::MIN, f64::max);
    let gentlest = gradients.iter().copied().fold(f64::MAX, f64::min);
    ensure!(
        steepest - gentlest <= LARGEST_GRADIENT_CHANGE,
        "the yard needs the same gradient all along, and it goes from {gentlest:.1} to {steepest:.1} ‰ there"
    );
    Ok(())
}

/// On a route with signals: a shunting signal where each track joins the next switch, and a stop signal on
/// the line before the yard, unless one is there already. `sidings` were just built, on the
/// track that was `before`.
pub(super) fn add_signals(track: &mut TrackFile, sidings: &[Siding], before: &TrackFile) {
    if track.signals.is_empty() {
        return;
    }
    let mut next_id = track.signals.iter().map(|signal| signal.id.0).max();
    let mut add = |track: &mut TrackFile, kind, name: String, segment, distance, direction| {
        let id = next_id.map_or(1, |last| last + 1);
        next_id = Some(id);
        track.signals.push(Signal {
            id: SignalId(id),
            name,
            kind,
            segment,
            distance: rounded_distance(distance),
            direction,
            mount: SignalMount::Left,
            shows_reduced_speed: None,
        });
    };
    let leads_to_switch = |track: &TrackFile, end: SegmentEnd| {
        track.nodes.iter().any(|node| {
            matches!(node.kind, NodeKind::Switch { .. }) && node.kind.segment_ends().contains(&end)
        })
    };
    for siding in sidings {
        let place = siding.name.rsplit(' ').next().unwrap_or_default();
        let ends = [
            (
                SegmentEnd::Start(siding.segment),
                siding.start_distance,
                TravelDirection::Backward,
                "",
            ),
            (
                SegmentEnd::End(siding.segment),
                siding.end_distance,
                TravelDirection::Forward,
                "b",
            ),
        ];
        for (end, distance, direction, suffix) in ends {
            // The last track goes on without a switch of its own, as far as the one before.
            let is_dead_end = track
                .nodes
                .iter()
                .any(|node| node.kind == NodeKind::TrackEnd(end));
            if leads_to_switch(track, end) || !is_dead_end {
                let name = format!("Cv{place}{suffix}");
                let kind = SignalKind::Shunting;
                add(track, kind, name, siding.segment, distance, direction);
            }
        }
    }
    // Those of the yard, and the ones that a signal beyond it no longer protects.
    let known = Network::new(before).unprotected_switches();
    let unprotected = Network::new(track).unprotected_switches();
    let count_of = |list: &[(NodeId, SegmentEnd)], node: NodeId| {
        list.iter().filter(|(other, _)| *other == node).count()
    };
    let is_new = |&&(node, end): &&(NodeId, SegmentEnd)| {
        count_of(&unprotected, node) > count_of(&known, node) && !known.contains(&(node, end))
    };
    for &(_, end) in unprotected.iter().filter(is_new) {
        let (segment, direction) = leaving_by(end);
        let mut segments = track.segments.iter();
        let Some(length) = segments.find(|one| one.id == segment).map(Segment::length) else {
            continue;
        };
        // On a shorter one, the author is told to place it.
        if length > SIGNAL_DISTANCE {
            let before = SIGNAL_DISTANCE.min(length / 2.0);
            let distance = match direction {
                TravelDirection::Forward => length - before,
                TravelDirection::Backward => before,
            };
            let kind = SignalKind::ProtectedStop;
            add(track, kind, String::new(), segment, distance, direction);
        }
    }
}

/// Registers the tracks that were just built. In a yard for wagons open at both ends, the first one is
/// kept clear, for the locomotive to run round its train.
pub(super) fn register_yard(
    yard: &mut YardFile,
    site: &str,
    usage: SidingUse,
    is_open_at_both_ends: bool,
    tracks: &[NewTrack],
) -> Vec<SidingId> {
    let group = next_group(yard, site);
    let keeps_one_clear = usage == SidingUse::Wagons && is_open_at_both_ends && tracks.len() > 1;
    let mut created = Vec::new();
    for (index, new) in tracks.iter().enumerate() {
        let id = next_siding_id(yard);
        let mut siding = Siding {
            id,
            name: format!("{site} {group}{}", index + 1),
            segment: new.segment,
            start_distance: new.start_distance,
            end_distance: new.end_distance,
            is_depot: false,
            is_kept_clear: false,
        };
        let is_kept_clear = keeps_one_clear && index == 0;
        let usage = if is_kept_clear {
            SidingUse::KeptClear
        } else {
            usage
        };
        usage.apply(&mut siding);
        yard.sidings.push(siding);
        created.push(id);
    }
    created
}
