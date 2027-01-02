//! `content/routes/<route>/yard.ron`: the sidings where vehicles may be left, and the trains that stand on them.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::track::{Segment, SegmentId, TrackFile};
use super::{ContentFile, ensure_not_negative, from_ron};
use crate::track::Track;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct YardFile {
    pub version: u32,
    pub sidings: Vec<Siding>,
    #[serde(default)]
    pub standing_trains: Vec<StandingTrainEntry>,
}

/// A stretch of track where vehicles may be left, and where a trip may end without a platform.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Siding {
    pub id: SidingId,
    pub name: String,
    pub segment: SegmentId,
    /// Distances run from the start of the segment, in metres.
    pub start_distance: f64,
    pub end_distance: f64,
    /// Where the trains of the player are left.
    #[serde(default)]
    pub is_depot: bool,
    /// Never a destination, and no wagon is made there: to run round, or on the main line.
    #[serde(default)]
    pub is_kept_clear: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StandingTrainEntry {
    /// A file of `content/consists`, without its extension.
    pub train: String,
    pub siding: SidingId,
    /// From the start of the siding to the nearest buffers, in metres.
    pub distance: f64,
    /// The front of the vehicles looks towards the end of the segment.
    pub is_forward: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SidingId(pub u32);

impl Siding {
    pub fn length(&self) -> f64 {
        self.end_distance - self.start_distance
    }

    /// `Nîmes` for `Nîmes A1`.
    pub fn site(&self) -> &str {
        self.name
            .rsplit_once(' ')
            .map_or(self.name.as_str(), |(site, _)| site)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        ensure_not_negative("start_distance", self.start_distance)?;
        ensure_not_negative("end_distance", self.end_distance)?;
        ensure!(
            self.start_distance < self.end_distance,
            "end_distance: expected a distance above start_distance {}, got {}",
            self.start_distance,
            self.end_distance
        );
        Ok(())
    }
}

impl StandingTrainEntry {
    fn validate(&self, sidings: &HashMap<SidingId, &Siding>) -> anyhow::Result<()> {
        ensure!(
            !self.train.trim().is_empty(),
            "train: expected the name of a file in content/consists"
        );
        let siding = sidings.get(&self.siding).with_context(|| {
            format!(
                "siding: expected the id of a siding of this file, got {}",
                self.siding.0
            )
        })?;
        ensure_not_negative("distance", self.distance)?;
        ensure!(
            self.distance <= siding.length(),
            "distance: {} m is beyond the end of siding {:?}, which is {} m long",
            self.distance,
            siding.name,
            siding.length()
        );
        Ok(())
    }
}

impl YardFile {
    pub fn empty() -> Self {
        Self {
            version: Self::VERSION,
            sidings: Vec::new(),
            standing_trains: Vec::new(),
        }
    }

    /// Checks the sidings against the segments of the track they are on.
    pub fn validate_on(&self, track: &Track) -> anyhow::Result<()> {
        self.validate_lengths(|segment| Some(track.segment(segment)?.length()))
    }

    /// The same, for the editor.
    pub fn validate_on_file(&self, track: &TrackFile) -> anyhow::Result<()> {
        self.validate_lengths(|id| {
            let mut segments = track.segments.iter();
            segments
                .find(|segment| segment.id == id)
                .map(Segment::length)
        })
    }

    fn validate_lengths(&self, length_of: impl Fn(SegmentId) -> Option<f64>) -> anyhow::Result<()> {
        for siding in &self.sidings {
            let segment_length = length_of(siding.segment).with_context(|| {
                format!(
                    "siding {:?}: segment: expected a segment of the track, got {}",
                    siding.name, siding.segment.0
                )
            })?;
            ensure!(
                siding.end_distance <= segment_length,
                "siding {:?}: end_distance: {} m is past the end of segment {}, which is {segment_length} m long",
                siding.name,
                siding.end_distance,
                siding.segment.0
            );
        }
        Ok(())
    }
}

impl ContentFile for YardFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        let mut siding_ids = HashSet::new();
        let mut siding_names = HashSet::new();
        for siding in &self.sidings {
            siding
                .validate()
                .with_context(|| format!("siding {:?}", siding.name))?;
            ensure!(
                siding_ids.insert(siding.id),
                "id: {} is used by two sidings",
                siding.id.0
            );
            ensure!(
                siding_names.insert(siding.name.as_str()),
                "name: {:?} is used by two sidings",
                siding.name
            );
        }

        let sidings_by_id: HashMap<SidingId, &Siding> = self
            .sidings
            .iter()
            .map(|siding| (siding.id, siding))
            .collect();
        for (index, entry) in self.standing_trains.iter().enumerate() {
            entry
                .validate(&sidings_by_id)
                .with_context(|| format!("standing train {}", index + 1))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    const DEPOT_1: &str =
        r#"(id: 1, name: "Depot 1", segment: 514, start_distance: 25.0, end_distance: 289.7)"#;
    const DEPOT_2: &str =
        r#"(id: 2, name: "Depot 2", segment: 456, start_distance: 25.0, end_distance: 267.0)"#;
    const TRAIN_ON_DEPOT_1: &str =
        r#"(train: "eaos_4_wagons", siding: 1, distance: 202.7, is_forward: true)"#;

    fn yard_with(sidings: &str, standing_trains: &str) -> String {
        format!("(version: 1, sidings: [{sidings}], standing_trains: [{standing_trains}])")
    }

    #[test]
    fn accepts_sidings_and_refuses_faulty_ones() {
        let valid: YardFile = parse(&yard_with(
            &format!("{DEPOT_1}, {DEPOT_2}"),
            TRAIN_ON_DEPOT_1,
        ))
        .unwrap();
        assert_eq!(valid.sidings.len(), 2);

        let cases = [
            (yard_with(&format!("{DEPOT_1}, {DEPOT_1}"), ""), "id:"),
            (
                yard_with(
                    &format!(
                        "{DEPOT_1}, (id: 2, name: \"Depot 1\", segment: 456, start_distance: 25.0, end_distance: 267.0)"
                    ),
                    "",
                ),
                "name:",
            ),
            (
                yard_with(
                    r#"(id: 1, name: " ", segment: 514, start_distance: 25.0, end_distance: 289.7)"#,
                    "",
                ),
                "name:",
            ),
            (
                yard_with(
                    r#"(id: 1, name: "Depot 1", segment: 514, start_distance: -1.0, end_distance: 289.7)"#,
                    "",
                ),
                "start_distance:",
            ),
            (
                yard_with(
                    r#"(id: 1, name: "Depot 1", segment: 514, start_distance: 30.0, end_distance: 20.0)"#,
                    "",
                ),
                "end_distance:",
            ),
            (
                yard_with(
                    DEPOT_1,
                    r#"(train: "eaos_4_wagons", siding: 9, distance: 1.0, is_forward: true)"#,
                ),
                "siding:",
            ),
            (
                yard_with(
                    DEPOT_1,
                    r#"(train: "eaos_4_wagons", siding: 1, distance: 300.0, is_forward: true)"#,
                ),
                "distance:",
            ),
            (
                yard_with(
                    DEPOT_1,
                    r#"(train: " ", siding: 1, distance: 1.0, is_forward: true)"#,
                ),
                "train:",
            ),
        ];
        for (text, field) in cases {
            let error = parse::<YardFile>(&text).unwrap_err();
            let message = format!("{error:#}");
            assert!(
                message.contains(field),
                "{text}\nexpected {field:?} in {message}"
            );
        }
    }
}
