//! `content/signalling/<country>.ron`: what the signals of a country show, and what it means.

use std::collections::HashSet;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::track::{Side, SignalKind};
use super::{ContentFile, ensure_positive, from_ron};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignallingFile {
    pub version: u32,
    /// To go from one position to the other, once a route is asked.
    pub switch_seconds: f64,
    /// Metres per second squared. A block shorter than the distance this takes from the speed of the
    /// line has to be announced one signal earlier.
    pub warning_deceleration: f64,
    /// Where the signals of the usual direction of a track stand. A block signal on the other side
    /// stays closed until a route leads to it.
    pub usual_side: Side,
    pub aspects: Vec<Aspect>,
    /// Tried in order: the first one that fits gives the aspect.
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Aspect {
    pub name: String,
    pub lamps: Vec<Lamp>,
    /// Missing when the driver may go on.
    #[serde(default)]
    pub stop: Option<StopRule>,
    /// Kilometres per hour, at this signal and through the switches after it.
    #[serde(default)]
    pub speed: Option<u32>,
    /// Kilometres per hour, to reach at the next signal.
    #[serde(default)]
    pub speed_at_next: Option<u32>,
    #[serde(default)]
    pub next_may_be_closed: bool,
    /// Sounds and lights a lamp in the cab, for the driver to acknowledge.
    #[serde(default)]
    pub is_repeated: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    /// Such as `red_1`. The models name their lamps in the same way.
    pub name: String,
    #[serde(default)]
    pub is_flashing: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StopRule {
    /// Never pass it without an order.
    Absolute,
    /// Stop, then go on slowly enough to stop before anything seen on the track.
    ThenOnSight,
}

/// In `SignallingFile::aspects`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AspectIndex(pub usize);

/// All the conditions that are given are needed.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub aspect: String,
    /// Empty for all of them.
    #[serde(default)]
    pub kinds: Vec<SignalKind>,
    #[serde(default)]
    pub route: Option<RouteCondition>,
    #[serde(default)]
    pub block: Option<BlockCondition>,
    /// The next signal shows one of these. Empty for any of them, or no next signal.
    #[serde(default)]
    pub next: Vec<String>,
    /// The next block is too short to stop in from the speed of the line.
    #[serde(default)]
    pub next_is_short: bool,
    /// Kilometres per hour. The route takes the diverging branch of a switch, limited to this speed
    /// at most.
    #[serde(default)]
    pub diverging_speed: Option<u32>,
    /// The signal has the lamps for this speed.
    #[serde(default)]
    pub shows_reduced_speed: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum RouteCondition {
    /// No route is set from this signal. For a block signal: trains run the other way.
    Closed,
    Set,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum BlockCondition {
    Free,
    Occupied,
}

impl SignallingFile {
    pub fn aspect_index(&self, name: &str) -> Option<AspectIndex> {
        self.aspects
            .iter()
            .position(|aspect| aspect.name == name)
            .map(AspectIndex)
    }
}

impl Rule {
    /// Fits every signal of this kind that has got this far.
    fn is_last_resort(&self, kind: SignalKind) -> bool {
        (self.kinds.is_empty() || self.kinds.contains(&kind))
            && self.route.is_none()
            && self.block.is_none()
            && self.next.is_empty()
            && !self.next_is_short
            && self.diverging_speed.is_none()
            && self.shows_reduced_speed.is_none()
    }
}

impl ContentFile for SignallingFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("switch_seconds", self.switch_seconds)?;
        ensure_positive("warning_deceleration", self.warning_deceleration)?;

        let mut aspect_names = HashSet::new();
        for (index, aspect) in self.aspects.iter().enumerate() {
            let name = aspect.name.as_str();
            ensure!(
                !name.trim().is_empty(),
                "aspect {}: name: expected some text",
                index + 1
            );
            ensure!(
                aspect_names.insert(name),
                "aspect {name:?}: this name is used twice"
            );
            ensure!(
                !aspect.lamps.is_empty(),
                "aspect {name:?}: lamps: expected at least one"
            );
            let mut lamp_names = HashSet::new();
            for lamp in &aspect.lamps {
                ensure!(
                    !lamp.name.trim().is_empty() && lamp_names.insert(lamp.name.as_str()),
                    "aspect {name:?}: lamps: {:?} is empty or used twice",
                    lamp.name
                );
            }
            ensure!(
                aspect.speed != Some(0) && aspect.speed_at_next != Some(0),
                "aspect {name:?}: speed and speed_at_next: expected a number above 0"
            );
        }

        for (index, rule) in self.rules.iter().enumerate() {
            let ensure_known = |name: &str| -> anyhow::Result<()> {
                ensure!(
                    aspect_names.contains(name),
                    "aspect {name:?} does not exist"
                );
                Ok(())
            };
            ensure_known(&rule.aspect)
                .and_then(|()| rule.next.iter().try_for_each(|name| ensure_known(name)))
                .with_context(|| format!("rule {}", index + 1))?;
        }
        for kind in [
            SignalKind::Block,
            SignalKind::ProtectedStop,
            SignalKind::Shunting,
        ] {
            ensure!(
                self.rules.iter().any(|rule| rule.is_last_resort(kind)),
                "rules: expected a last one without conditions for signals of kind {kind:?}"
            );
        }
        Ok(())
    }
}
