//! Structures whose shape is computed from a few numbers: bridges, level crossings, walls, tunnel mouths.
//!
//! They belong to a [`super::scenery::PlacedObject`], whose position and heading are their axes. In
//! these axes, points are `[left, up, forward]` in metres, as in the models of vehicles.

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::{ensure_finite, ensure_not_negative, ensure_positive};

/// The models of the generated structures are named after this folder, which does not exist.
pub const GENERATED_FOLDER: &str = "generated/";

const STEEPEST_SKEW_DEGREES: f64 = 75.0;
/// Of an edge of a deck, in metres.
const SHORTEST_EDGE: f64 = 1.0;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum Structure {
    Bridge(Bridge),
    LevelCrossing(LevelCrossing),
    RetainingWall(RetainingWall),
    TunnelPortal(TunnelPortal),
    Tunnel(Tunnel),
}

/// Under or over the line: what it carries follows its path, and what passes below gives the angle of
/// its two ends.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    pub carries: Carried,
    /// At the top of the rails or of the road, from one end of the deck to the other.
    pub path: Vec<[f64; 3]>,
    /// From the path to each edge.
    pub left: f64,
    pub right: f64,
    /// How far each end is from square to the path. Positive when its left corner is farther forward.
    pub skew_degrees: [f64; 2],
    pub style: BridgeStyle,
    /// Of the deck, from the road or the bottom of the ballast to its underside. At the crown of an
    /// arch.
    pub depth: f64,
    /// Height of the bottom of the supports, inside the ground.
    pub foot: f64,
    #[serde(default)]
    pub piers: Vec<Pier>,
    pub supports: Masonry,
    #[serde(default)]
    pub paint: Paint,
    pub railing: Railing,
    #[serde(default)]
    pub wing_walls: WingWalls,
    /// Distances along the path between which screens protect the wires below.
    #[serde(default)]
    pub screens: Option<[f64; 2]>,
    /// A road somewhere else, whose heights are those over the ground at its origin: it has no wires to
    /// leave room for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_away_from_line: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum Carried {
    Track,
    /// Width of the footways on the left and on the right.
    Road {
        footways: [f64; 2],
    },
    Footpath,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum BridgeStyle {
    ConcreteSlab,
    ConcreteBeams,
    SteelGirders,
    /// The deck hangs between two girders that rise beside it.
    SteelTrough,
    /// The same between two trusses, of this height.
    SteelTruss {
        height: f64,
    },
    /// Vaults between the supports. Their rise is a share of their span, up to 0.5 for a half circle.
    Arches {
        rise: f64,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pier {
    /// Along the path.
    pub distance: f64,
    pub thickness: f64,
    pub kind: PierKind,
    /// From square to the path, as for the ends. Between the angles of both ends by default. Arches never
    /// have their own: their vaults join the piers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skew_degrees: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PierKind {
    Wall,
    Columns,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Masonry {
    Concrete,
    /// Sprayed on the rock.
    Shotcrete,
    /// Cut in regular courses.
    Stone,
    Rubble,
    /// Large, with a rough face.
    RockBlocks,
    Brick,
    DarkBrick,
    /// Left as it was dug.
    Rock,
}

/// Of the steel parts and of the railings.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Paint {
    #[default]
    Grey,
    Green,
    Blue,
    Rust,
    White,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Railing {
    None,
    Rails,
    Balusters,
    /// A solid wall, of the material of the supports.
    Parapet,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum WingWalls {
    None,
    /// In line with the edges of the deck.
    #[default]
    Along,
    /// Turned outwards by 45 degrees.
    Splayed,
}

/// The road goes forward through the origin.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LevelCrossing {
    pub road_width: f64,
    /// `[up, forward]` of both ends of the road.
    pub road_ends: [[f64; 2]; 2],
    /// From the first to the last one along the road.
    pub tracks: Vec<CrossedTrack>,
    /// `[left, forward]` of the middle of the relay hut.
    #[serde(default)]
    pub hut: Option<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrossedTrack {
    /// Where its middle meets the middle of the road.
    pub forward: f64,
    /// Of the rails.
    pub height: f64,
    /// From square to the road. Positive when the track goes forward on the left.
    pub skew_degrees: f64,
    /// Rise per metre along the road, from its cant.
    #[serde(default)]
    pub slope: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetainingWall {
    /// The top edge of its face, which looks to the left.
    pub path: Vec<[f64; 3]>,
    pub foot: f64,
    pub masonry: Masonry,
    /// Between two pilasters. None at zero.
    #[serde(default)]
    pub pilaster_spacing: f64,
    pub railing: Railing,
    #[serde(default)]
    pub paint: Paint,
}

/// Trains enter it forward.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelPortal {
    /// Middle of the opening at the top of the rails, from the face to the end of the lining.
    pub path: Vec<[f64; 3]>,
    pub opening_width: f64,
    pub opening_height: f64,
    /// From the path to the middle of the opening, to the left.
    #[serde(default)]
    pub opening_offset: f64,
    #[serde(default)]
    pub shape: TunnelShape,
    /// At the end of the lining. The same as the opening by default.
    #[serde(default)]
    pub lining_end: Option<TunnelSize>,
    /// Of the whole face.
    pub width: f64,
    pub height: f64,
    pub foot: f64,
    pub masonry: Masonry,
    /// Of the lining. The same as the face by default.
    #[serde(default)]
    pub lining: Option<Masonry>,
    #[serde(default)]
    pub wing_walls: WingWalls,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum TunnelShape {
    #[default]
    Vault,
    Square,
}

/// Of the inside of a tunnel, square to its path.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelSize {
    pub width: f64,
    /// Above the rails.
    pub height: f64,
    /// From the path to its middle, to the left.
    #[serde(default)]
    pub offset: f64,
}

/// The inside of a tunnel, between two mouths.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tunnel {
    /// At the top of the rails.
    pub path: Vec<[f64; 3]>,
    pub shape: TunnelShape,
    /// In order, with one at each end. The size changes evenly from one to the next.
    pub points: Vec<TunnelPoint>,
    /// Between two points, for those that a longer path adds.
    pub point_spacing: f64,
    pub masonry: Masonry,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelPoint {
    /// Along the path.
    pub distance: f64,
    pub size: TunnelSize,
}

impl TunnelSize {
    pub fn lerp(self, other: Self, share: f64) -> Self {
        let mix = |from: f64, to: f64| from + (to - from) * share;
        Self {
            width: mix(self.width, other.width),
            height: mix(self.height, other.height),
            offset: mix(self.offset, other.offset),
        }
    }

    fn validate(self) -> anyhow::Result<()> {
        ensure_positive("width", self.width)?;
        ensure_positive("height", self.height)?;
        ensure_finite("offset", self.offset)
    }
}

impl Tunnel {
    pub fn length(&self) -> f64 {
        path_length(&self.path)
    }

    pub fn size_at(&self, distance: f64) -> TunnelSize {
        let after = self
            .points
            .partition_point(|point| point.distance <= distance)
            .clamp(1, self.points.len() - 1);
        let [first, second] = [self.points[after - 1], self.points[after]];
        let share = (distance - first.distance) / (second.distance - first.distance);
        first.size.lerp(second.size, share.clamp(0.0, 1.0))
    }

    fn validate(&self) -> anyhow::Result<()> {
        const ROUNDING: f64 = 0.02;
        ensure_path(&self.path)?;
        ensure_positive("point_spacing", self.point_spacing)?;
        ensure!(
            self.points.len() >= 2,
            "points: expected one at each end of the path"
        );
        let ends = [self.points[0], self.points[self.points.len() - 1]];
        for (point, expected) in ends.into_iter().zip([0.0, self.length()]) {
            ensure!(
                (point.distance - expected).abs() < ROUNDING,
                "points: expected one at {expected:.3} m, the end of the path, got {}",
                point.distance
            );
        }
        for pair in self.points.windows(2) {
            ensure!(
                pair[1].distance > pair[0].distance,
                "points: expected them in order along the path"
            );
        }
        self.points
            .iter()
            .try_for_each(|point| point.size.validate())
    }
}

impl Structure {
    /// Ending of the name of the model, by which the game knows what surrounds it.
    pub fn model_ending(&self) -> &'static str {
        match self {
            Self::Bridge(Bridge {
                carries: Carried::Track,
                ..
            }) => "_rail_bridge",
            // The wires go down under what ends with road_bridge.
            Self::Bridge(bridge) if bridge.is_away_from_line => "_other_bridge",
            Self::Bridge(_) => "_road_bridge",
            Self::LevelCrossing(_) => "_level_crossing",
            Self::RetainingWall(_) => "_wall",
            Self::TunnelPortal(_) => "_portal",
            Self::Tunnel(_) => "_tunnel",
        }
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        match self {
            Self::Bridge(bridge) => bridge.validate(),
            Self::LevelCrossing(crossing) => crossing.validate(),
            Self::RetainingWall(wall) => {
                ensure_path(&wall.path)?;
                ensure_not_negative("pilaster_spacing", wall.pilaster_spacing)?;
                ensure_below("foot", wall.foot, &wall.path, 0.0)
            }
            Self::TunnelPortal(portal) => portal.validate(),
            Self::Tunnel(tunnel) => tunnel.validate(),
        }
    }
}

impl Bridge {
    /// Of its path.
    pub fn length(&self) -> f64 {
        path_length(&self.path)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure_path(&self.path)?;
        ensure_positive("left", self.left)?;
        ensure_positive("right", self.right)?;
        ensure_positive("depth", self.depth)?;
        for skew in self.skew_degrees {
            ensure_skew(skew)?;
        }
        let length = self.length();
        let [start, end] = self.skew_degrees.map(|skew| skew.to_radians().tan());
        for offset in [self.left, -self.right] {
            ensure!(
                length + offset * (end - start) > SHORTEST_EDGE,
                "skew_degrees: both ends of the bridge meet"
            );
        }
        let mut last = 0.0;
        for pier in &self.piers {
            ensure_positive("piers.thickness", pier.thickness)?;
            if let Some(skew) = pier.skew_degrees {
                ensure_skew(skew).context("piers")?;
            }
            ensure!(
                pier.distance - pier.thickness / 2.0 > last
                    && pier.distance + pier.thickness / 2.0 < length,
                "piers: expected them in order and apart along the path"
            );
            last = pier.distance + pier.thickness / 2.0;
        }
        if let Carried::Road { footways } = self.carries {
            for width in footways {
                ensure_not_negative("footways", width)?;
            }
            ensure!(
                footways[0] + footways[1] + 2.0 < self.left + self.right,
                "footways: no room is left for the road"
            );
        }
        match self.style {
            BridgeStyle::Arches { rise } => ensure!(
                rise > 0.0 && rise <= 0.5,
                "rise: expected a number above 0, up to 0.5"
            ),
            BridgeStyle::SteelTruss { height } => ensure_positive("height", height)?,
            _ => {}
        }
        if let Some([start, end]) = self.screens {
            ensure!(
                0.0 <= start && start < end && end <= length,
                "screens: expected two distances in order along the path"
            );
        }
        ensure_below("foot", self.foot, &self.path, self.depth)
    }
}

impl LevelCrossing {
    fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("road_width", self.road_width)?;
        ensure!(!self.tracks.is_empty(), "tracks: expected at least one");
        let mut last = self.road_ends[0][1];
        for track in &self.tracks {
            ensure_finite("tracks.height", track.height)?;
            ensure_finite("tracks.slope", track.slope)?;
            ensure_skew(track.skew_degrees)?;
            ensure!(
                track.forward > last,
                "tracks: expected them in order between both ends of the road"
            );
            last = track.forward;
        }
        ensure!(
            self.road_ends[1][1] > last,
            "road_ends: expected the last one after the tracks"
        );
        for end in self.road_ends.iter().chain(&self.hut).flatten() {
            ensure_finite("road_ends or hut", *end)?;
        }
        Ok(())
    }
}

impl TunnelPortal {
    pub fn opening(&self) -> TunnelSize {
        TunnelSize {
            width: self.opening_width,
            height: self.opening_height,
            offset: self.opening_offset,
        }
    }

    pub fn lining_masonry(&self) -> Masonry {
        self.lining.unwrap_or(self.masonry)
    }

    pub fn end_of_lining(&self) -> TunnelSize {
        self.lining_end.unwrap_or_else(|| self.opening())
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure_path(&self.path)?;
        self.opening().validate().context("opening")?;
        self.end_of_lining().validate().context("lining_end")?;
        ensure!(
            self.width > self.opening_width + 2.0 * self.opening_offset.abs() + 1.0
                && self.height > self.opening_height + 0.8,
            "width and height: the face must be larger than its opening"
        );
        ensure_below("foot", self.foot, &self.path, 0.0)
    }
}

/// Seen from above.
pub fn path_length(path: &[[f64; 3]]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][2] - pair[0][2]))
        .sum()
}

fn ensure_path(path: &[[f64; 3]]) -> anyhow::Result<()> {
    ensure!(path.len() >= 2, "path: expected at least two points");
    for value in path.iter().flatten() {
        ensure_finite("path", *value)?;
    }
    for pair in path.windows(2) {
        ensure!(path_length(pair) > 0.01, "path: two points are the same");
    }
    Ok(())
}

fn ensure_skew(degrees: f64) -> anyhow::Result<()> {
    ensure!(
        degrees.abs() <= STEEPEST_SKEW_DEGREES,
        "skew_degrees: expected at most {STEEPEST_SKEW_DEGREES} on either side, got {degrees}"
    );
    Ok(())
}

fn ensure_below(name: &str, foot: f64, path: &[[f64; 3]], depth: f64) -> anyhow::Result<()> {
    ensure_finite(name, foot)?;
    let lowest = path.iter().map(|point| point[1]).fold(f64::MAX, f64::min);
    ensure!(
        foot < lowest - depth,
        "{name}: expected it below the structure, got {foot}"
    );
    Ok(())
}
