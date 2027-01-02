//! How someone walks among the others.
//!
//! A walker looks at a fan of directions around their way, and at how far they could go in each one before
//! they touch someone, given how everybody moves now. They take the one that brings them nearest to where
//! they go, rather the one they already follow, and slow down for what is left in front of them: nobody
//! walks into anybody, and nobody hesitates between two sides.

use glam::{DVec2, DVec3, dvec2};

use super::boarding::DoorKey;
use super::person::{Frame, Seen};
use super::{PlatformGround, turn_between};

/// Metres between the middles of two persons who touch.
pub const BODY_WIDTH: f64 = 0.46;
/// The same between the seats and in a door, where people squeeze.
const TIGHT_BODY_WIDTH: f64 = 0.36;
/// Metres ahead that a walker looks at.
const HORIZON: f64 = 3.0;
/// Metres around a walker beyond which nobody matters.
pub const NEIGHBOUR_RANGE: f64 = 4.5;
/// Radians from the way, on each side.
const LOOKS: [f64; 7] = [0.0, 0.2, 0.42, 0.66, 0.92, 1.22, 1.57];
/// Of the directions far from the one already followed, and of those on the left.
const CHANGE_COST: f64 = 0.35;
const LEFT_COST: f64 = 0.05;
/// Metres per second between two persons who walk together.
const SAME_PACE: f64 = 0.35;
/// Seconds that a walker keeps before whoever is in front.
const REACTION: f64 = 0.45;
/// Metres ahead where something in the way counts.
const WALL_LOOKS: [f64; 5] = [0.25, 0.5, 0.8, 1.2, 1.7];
/// Metres from the edge of the platform that nobody crosses while they step aside.
const LEAST_ACROSS: f64 = 0.55;

/// What is free to walk on.
#[derive(Clone, Copy)]
pub enum Space<'a> {
    Platform(&'a PlatformGround),
    /// Between the seats, or through a door: straight on, or not at all.
    Straight,
}

pub struct Walk<'a> {
    pub id: u64,
    /// In the axes shared with the neighbours.
    pub here: DVec3,
    /// Headings of the way, then of the last step.
    pub wanted: f64,
    pub course: f64,
    /// Metres per second, without anybody.
    pub pace: f64,
    /// To the next corner.
    pub distance: f64,
    pub space: Space<'a>,
    /// The door that they wait for with others, and the metres left to it.
    pub line: Option<(DoorKey, f64)>,
    /// From 1 to 0 for someone who has been stuck for too long, and ends up squeezing through.
    pub width_share: f64,
}

/// What to do during a tick.
#[derive(Clone, Copy, Debug)]
pub struct Course {
    pub heading: f64,
    /// Metres per second.
    pub speed: f64,
    /// Who is straight ahead, and close.
    pub blocker: Option<u64>,
    /// In line behind someone: waiting is fine.
    pub is_in_line: bool,
    pub is_wall_ahead: bool,
}

/// Someone else, from the walker.
struct Neighbour {
    id: u64,
    offset: DVec2,
    velocity: DVec2,
    reach: f64,
    is_before_in_line: bool,
    /// When nothing else tells two persons apart.
    is_first: bool,
}

fn direction_of(heading: f64) -> DVec2 {
    dvec2(heading.sin(), heading.cos())
}

/// Metres that can be walked before two persons touch. `velocity` is that of the walker.
fn free_way(neighbour: &Neighbour, velocity: DVec2, pace: f64) -> f64 {
    let Neighbour { offset, reach, .. } = neighbour;
    let relative = velocity - neighbour.velocity;
    let approach = relative.dot(*offset);
    let gap = offset.length_squared() - reach * reach;
    // Already one in the other, at the same pace: the one behind lets the other one go.
    if gap <= 0.0 && approach.abs() < SAME_PACE * reach && neighbour.velocity != DVec2::ZERO {
        let ahead = offset.dot(velocity);
        let is_behind = if ahead.abs() > 0.02 {
            ahead > 0.0
        } else {
            neighbour.is_first
        };
        return if is_behind {
            pace * REACTION * 0.5
        } else {
            f64::INFINITY
        };
    }
    if approach <= 1e-9 {
        return f64::INFINITY;
    }
    if gap <= 0.0 {
        return 0.0;
    }
    let square = relative.length_squared();
    let discriminant = approach * approach - square * gap;
    if discriminant <= 0.0 {
        return f64::INFINITY;
    }
    pace * (approach - discriminant.sqrt()) / square
}

/// Of the axes of a platform around the walker: the same turn changes nothing to what is near.
struct Floor<'a> {
    ground: &'a PlatformGround,
    place: DVec2,
    along: DVec2,
    outward: DVec2,
    is_off: bool,
}

impl<'a> Floor<'a> {
    fn new(ground: &'a PlatformGround, here: DVec3) -> Self {
        let place = ground.locate(here);
        let plan = |vector: DVec3| dvec2(vector.x, vector.z);
        let outward = -plan(ground.towards_track(place.x));
        let ahead = ground.position(place + dvec2(0.5, 0.0)) - ground.position(place);
        Self {
            ground,
            place,
            along: plan(ahead).normalize_or(outward.perp()),
            outward,
            // Just out of a train, or pushed somewhere: nothing holds them back.
            is_off: !ground.is_free(place) || place.y < LEAST_ACROSS,
        }
    }

    /// Metres before something is in the way.
    fn free_way(&self, direction: DVec2, reach: f64) -> f64 {
        if self.is_off {
            return f64::INFINITY;
        }
        let step = dvec2(direction.dot(self.along), direction.dot(self.outward));
        let blocked = WALL_LOOKS
            .iter()
            .take_while(|look| **look < reach + 0.1)
            .find(|look| {
                let place = self.place + step * **look;
                !self.ground.is_free(place) || place.y < LEAST_ACROSS
            });
        blocked.map_or(f64::INFINITY, |look| (look - 0.25).max(0.0))
    }
}

impl Walk<'_> {
    fn neighbours(&self, space: Frame, others: &[Seen]) -> Vec<Neighbour> {
        let is_tight = matches!(self.space, Space::Straight);
        let width = if is_tight {
            TIGHT_BODY_WIDTH
        } else {
            BODY_WIDTH
        };
        others
            .iter()
            .filter(|other| other.id != self.id && other.space == space && !other.is_sitting)
            .filter_map(|other| {
                let offset = other.position - self.here;
                let level = dvec2(offset.x, offset.z);
                if offset.y.abs() > 1.2 || level.length_squared() > NEIGHBOUR_RANGE.powi(2) {
                    return None;
                }
                let order = match (self.line, other.line) {
                    (Some((door, left)), Some((other_door, other_left))) if door == other_door => {
                        Some((other_left, other.id) < (left, self.id))
                    }
                    _ => None,
                };
                // Those behind make way.
                if order == Some(false) {
                    return None;
                }
                let is_before_in_line = order == Some(true);
                let velocity = dvec2(other.velocity.x, other.velocity.z);
                // Two persons who meet turn their shoulders.
                let meets = velocity.dot(direction_of(self.wanted)) < -0.3;
                let width = if meets { TIGHT_BODY_WIDTH } else { width };
                let share = if is_before_in_line {
                    1.0
                } else {
                    self.width_share.min(other.width_share)
                };
                Some(Neighbour {
                    id: other.id,
                    offset: level,
                    velocity,
                    reach: width * share,
                    is_before_in_line,
                    is_first: other.id < self.id,
                })
            })
            .collect()
    }

    /// Among `others`, those of `space`.
    pub fn choose(&self, space: Frame, others: &[Seen]) -> Course {
        let neighbours = self.neighbours(space, others);
        let goal = self.distance.min(HORIZON);
        let floor = match self.space {
            Space::Platform(ground) => Some(Floor::new(ground, self.here)),
            Space::Straight => None,
        };
        // The others, then what stands on the platform.
        let free = |heading: f64| {
            let direction = direction_of(heading);
            let nearest = neighbours
                .iter()
                .map(|other| {
                    let way = free_way(other, direction * self.pace, self.pace);
                    (way, Some(other))
                })
                .min_by(|(first, _), (second, _)| first.total_cmp(second))
                .filter(|(way, _)| *way < goal)
                .unwrap_or((goal, None));
            let wall = floor
                .as_ref()
                .map_or(f64::INFINITY, |floor| floor.free_way(direction, goal));
            (nearest.0, nearest.1, wall)
        };
        let (way, blocker, wall) = free(self.wanted);
        let straight = Course {
            heading: self.wanted,
            speed: self.speed_for(way.min(wall), goal),
            blocker: blocker.filter(|_| way < 0.5).map(|other| other.id),
            is_in_line: blocker.is_some_and(|other| other.is_before_in_line),
            is_wall_ahead: wall < goal,
        };
        if way.min(wall) >= goal || floor.is_none() {
            return straight;
        }
        let sides = LOOKS[1..].iter().flat_map(|look| [-look, *look]);
        let (_, heading, way) = std::iter::once(0.0)
            .chain(sides)
            .map(|look| {
                let heading = self.wanted + look;
                let (way, _, wall) = free(heading);
                let way = way.min(wall).min(goal);
                let change = turn_between(self.course, heading);
                let left = if look > 0.0 { LEFT_COST } else { 0.0 };
                let missed = goal * goal + way * way - 2.0 * goal * way * look.cos();
                let cost = missed + goal * goal * (CHANGE_COST * change * change).min(1.0) + left;
                (cost, heading, way)
            })
            .min_by(|(first, ..), (second, ..)| first.total_cmp(second))
            .unwrap_or((0.0, self.wanted, way));
        Course {
            heading,
            speed: self.speed_for(way, goal),
            ..straight
        }
    }

    /// Metres that they can walk in this direction without touching anybody.
    pub fn reach(&self, heading: f64, space: Frame, others: &[Seen]) -> f64 {
        let velocity = direction_of(heading) * self.pace;
        self.neighbours(space, others)
            .iter()
            .map(|other| free_way(other, velocity, self.pace))
            .fold(f64::INFINITY, f64::min)
    }

    fn speed_for(&self, way: f64, goal: f64) -> f64 {
        if way >= goal {
            self.pace
        } else {
            self.pace.min(way / REACTION)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    #[test]
    fn two_persons_face_to_face_stop_before_they_touch() {
        let other = Seen {
            id: 2,
            space: Frame::World,
            position: dvec3(0.0, 0.0, 1.0),
            velocity: dvec3(0.0, 0.0, -1.0),
            is_walking: true,
            is_sitting: false,
            line: None,
            width_share: 1.0,
        };
        let walk = Walk {
            id: 1,
            here: DVec3::ZERO,
            wanted: 0.0,
            course: 0.0,
            pace: 1.0,
            distance: 5.0,
            space: Space::Straight,
            line: None,
            width_share: 1.0,
        };
        // Each one walks half of what is between them.
        let reach = walk.reach(0.0, Frame::World, &[other]);
        assert!(
            (reach - (1.0 - TIGHT_BODY_WIDTH) / 2.0).abs() < 1e-9,
            "{reach}"
        );
        let course = walk.choose(Frame::World, &[other]);
        assert!(course.speed < 1.0 && course.blocker == Some(2));
        // Nobody is in the way of who walks away.
        assert!(walk.reach(std::f64::consts::PI, Frame::World, &[other]) > 5.0);
    }
}
