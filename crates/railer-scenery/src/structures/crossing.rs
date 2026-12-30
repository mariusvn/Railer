//! Level crossings: the road over the rails, its two half barriers, their lights and the relay hut. The
//! road goes along Z, and everything near the rails is laid parallel to them.

use glam::{DVec2, DVec3, EulerRot, Mat4, Quat, Vec3};
use railer_sim::format::structure::{CrossedTrack, LevelCrossing};

use super::materials::{
    BARRIER_GREY, BARRIER_RED, BARRIER_WHITE, CONCRETE, KERB, PANEL, PANEL_TOP, RED_LAMP, ROAD,
    TARGET_BLACK, VERGE,
};
use super::shape::{Shape, WallPlace};
use super::{Level, StructureNode};

/// From the middle of a track, square to it: the edges of the panels, on both sides of the gaps for
/// the flanges.
const PANEL_EDGES: [f64; 4] = [-1.95, -0.83, -0.655, 0.655];
const PANEL_REACH: f64 = 1.95;
/// Below the top of the rails.
const PANEL_DEPTH: f64 = 0.004;
/// The panels are wider than the road, on each side.
const PANEL_MARGIN: f64 = 0.25;
const PANEL_THICKNESS: f64 = 0.16;
/// Metres of track along the sheet of the panels. Across, it goes from one edge to the other.
const PANEL_SHEET: f64 = 4.0;
/// How far the ends of the panels slope out, for what hangs under a train.
const PANEL_RAMP: f64 = 0.14;
/// How much higher the middle of the road is than its edges, for the rain.
const CROWN: f64 = 0.07;
/// Down to below the ground, which is lower beside the ballast than farther on the road.
const VERGE_WIDTH: f64 = 2.2;
const VERGE_DROP: f64 = 1.25;
/// From the middle of the nearest track to a barrier, square to it.
const BARRIER_DISTANCE: f64 = 4.0;
const ARM_HEIGHT: f64 = 0.98;
/// Must match level_crossings.rs in railer-renderer, which lowers the arms.
const RAISED_DEGREES: f64 = 82.0;

/// A line parallel to a track, across the road.
#[derive(Clone, Copy)]
struct Line {
    track: CrossedTrack,
    /// From the middle of the track, square to it.
    offset: f64,
}

impl Line {
    fn forward(self, left: f64) -> f64 {
        let (sine, cosine) = self.track.skew_degrees.to_radians().sin_cos();
        self.track.forward + self.offset / cosine + left * sine / cosine
    }

    fn place(self, left: f64) -> DVec3 {
        let height = self.track.height + self.track.slope * self.offset - PANEL_DEPTH;
        DVec3::new(left, height, self.forward(left))
    }
}

pub fn build(crossing: &LevelCrossing) -> Vec<StructureNode> {
    let mut nodes = vec![StructureNode::new("crossing", Mat4::IDENTITY, |level| {
        let mut shape = Shape::default();
        weather(&mut shape, crossing);
        build_surface(&mut shape, crossing, level);
        for barrier in barriers(crossing) {
            barrier.build_machine(&mut shape, level);
            barrier.build_light(&mut shape, level);
        }
        if let Some([left, forward]) = crossing.hut {
            let ground = crossing.tracks[0].height;
            let middle = DVec3::new(left, ground, forward);
            let half = DVec3::new(1.2, 0.0, 1.2);
            let hut = [middle - half - DVec3::Y, middle + half + DVec3::Y * 2.5];
            shape.block(&CONCRETE, hut[0], hut[1], &[DVec3::NEG_Y, DVec3::Y]);
            let eaves = half + DVec3::new(0.15, 0.0, 0.15);
            if level != Level::Distant {
                // Its door looks at the road, with a grille beside it.
                let side = -left.signum();
                let wall = middle + DVec3::X * side * half.x;
                for (forward, low, high) in [([-0.75, 0.15], 0.05, 2.05), ([0.45, 0.95], 1.5, 1.95)]
                {
                    let ends = [-0.02, 0.03].map(|out| wall.x + out * side);
                    let place = |x: f64, y: f64, z: f64| DVec3::new(x, wall.y + y, wall.z + z);
                    let hidden = [DVec3::X * -side];
                    let door = [
                        place(ends[0].min(ends[1]), low, forward[0]),
                        place(ends[0].max(ends[1]), high, forward[1]),
                    ];
                    shape.block(&BARRIER_GREY, door[0], door[1], &hidden);
                }
            }
            let roof = [
                middle - eaves + DVec3::Y * 2.5,
                middle + eaves + DVec3::Y * 2.65,
            ];
            shape.block(&CONCRETE, roof[0], roof[1], &[]);
        }
        shape
    })];
    for (barrier, name) in barriers(crossing)
        .iter()
        .zip(["half_barrier_1", "half_barrier_2"])
    {
        let transform = Mat4::from_rotation_translation(
            Quat::from_euler(EulerRot::YXZ, barrier.turn as f32, 0.0, 0.0),
            (barrier.foot + DVec3::Y * ARM_HEIGHT).as_vec3(),
        );
        nodes.push(StructureNode::new(name, transform, |level| {
            barrier.build_arm(level)
        }));
    }
    nodes
}

fn build_surface(shape: &mut Shape, crossing: &LevelCrossing, level: Level) {
    let half = crossing.road_width / 2.0;
    let line = |track: &CrossedTrack, offset: f64| Line {
        track: *track,
        offset,
    };
    let wide = half + PANEL_MARGIN;
    for (index, track) in crossing.tracks.iter().enumerate() {
        let before = index
            .checked_sub(1)
            .and_then(|index| crossing.tracks.get(index));
        let after = crossing.tracks.get(index + 1);
        // Two tracks closer than usual share the room between them.
        let reach = |other: Option<&CrossedTrack>| {
            other.map_or(PANEL_REACH, |other| {
                let gap =
                    (other.forward - track.forward).abs() * track.skew_degrees.to_radians().cos();
                PANEL_REACH.min(gap / 2.0 - 0.05)
            })
        };
        let [_, near_rail, inner, inner_end] = PANEL_EDGES;
        for [from, to] in [
            [-reach(before), near_rail],
            [inner, inner_end],
            [-near_rail, reach(after)],
        ] {
            let ends = [line(track, from), line(track, to)];
            build_panel(shape, ends, wide);
        }
        if let Some(after) = after {
            let gap = [
                line(track, reach(Some(after))),
                line(after, -reach(Some(after))),
            ];
            build_gap(shape, gap, half);
        }
    }
    let ends = [
        (
            line(&crossing.tracks[0], -PANEL_REACH),
            crossing.road_ends[0],
            -1.0,
        ),
        (
            line(&crossing.tracks[crossing.tracks.len() - 1], PANEL_REACH),
            crossing.road_ends[1],
            1.0,
        ),
    ];
    for (start, end, outward) in ends {
        Approach {
            start,
            end,
            outward,
            half,
        }
        .build(shape, level);
    }
}

/// The dirt of the hut and of the bases runs down from their tops, and the wheels follow the road.
fn weather(shape: &mut Shape, crossing: &LevelCrossing) {
    let top = crossing.tracks[0].height + 2.5;
    let locate = |place: DVec3| WallPlace {
        along: [place.z, place.x],
        forward: DVec3::Z,
    };
    shape.weather(locate, move |_| top, 0.0);
}

/// Between two lines, with the slopes at both ends of the road.
fn build_panel(shape: &mut Shape, [near, far]: [Line; 2], wide: f64) {
    let along_rail = |line: Line, left: f64| left / line.track.skew_degrees.to_radians().cos();
    let place = |line: Line, left: f64| {
        let across = (line.offset + PANEL_REACH) / (2.0 * PANEL_REACH);
        let sheet = DVec2::new(along_rail(line, left) / PANEL_SHEET, across);
        (line.place(left), sheet)
    };
    let corners = [
        place(near, wide),
        place(far, wide),
        place(far, -wide),
        place(near, -wide),
    ];
    shape.mapped_face(&PANEL_TOP, corners);
    let top = corners.map(|(corner, _)| corner);
    let bottom = [
        near.place(wide + PANEL_RAMP),
        far.place(wide + PANEL_RAMP),
        far.place(-wide - PANEL_RAMP),
        near.place(-wide - PANEL_RAMP),
    ]
    .map(|corner| corner - DVec3::Y * PANEL_THICKNESS);
    let forward = DVec3::Z;
    for (first, second, outward) in [
        (0, 1, DVec3::X),
        (1, 2, forward),
        (2, 3, DVec3::NEG_X),
        (3, 0, -forward),
    ] {
        let side = [top[first], top[second], bottom[second], bottom[first]];
        shape.face(&PANEL, &side, outward);
    }
}

/// The road between the panels of two tracks.
fn build_gap(shape: &mut Shape, [near, far]: [Line; 2], half: f64) {
    let top = [
        near.place(half),
        far.place(half),
        far.place(-half),
        near.place(-half),
    ];
    shape.face(&ROAD, &top, DVec3::Y);
    for (first, second, outward) in [(0, 1, DVec3::X), (2, 3, DVec3::NEG_X)] {
        // The grit between the tracks.
        let slope = outward * 0.9 - DVec3::Y * 0.6;
        let side = [
            top[first],
            top[second],
            top[second] + slope,
            top[first] + slope,
        ];
        shape.face(&VERGE, &side, DVec3::Y + outward);
    }
}

/// From 0 to 1, always the same for the same place.
fn chance(place: f64) -> f64 {
    ((place * 12.9898).sin() * 43758.5453).rem_euclid(1.0)
}

/// The road from the panels to one of its ends.
struct Approach {
    start: Line,
    /// `[up, forward]`.
    end: [f64; 2],
    outward: f64,
    half: f64,
}

impl Approach {
    /// Where the road stops, on a parallel of its middle.
    fn end_forward(&self, left: f64) -> f64 {
        // Shorter than its own skew, it stops just after the panels.
        let near = self.start.forward(left) + self.outward * 0.5;
        if self.outward > 0.0 {
            self.end[1].max(near)
        } else {
            self.end[1].min(near)
        }
    }

    /// `share` goes from the panels, 0, to the end of the road, 1.
    fn place(&self, share: f64, left: f64) -> DVec3 {
        let start = self.start.place(left);
        let end = self.end_forward(left);
        // Level with the rails at first, then a slope that ends gently.
        let eased = share * share * (3.0 - 2.0 * share);
        let across = (left / self.half).clamp(-1.0, 1.0);
        let crown = CROWN * across * across * (4.0 * share).min(1.0);
        DVec3::new(
            left,
            start.y + (self.end[0] - start.y) * eased - crown,
            start.z + (end - start.z) * share,
        )
    }

    /// Nobody cuts asphalt straight: how far its edge is from where it should be.
    fn edge(&self, share: f64, side: f64, level: Level) -> f64 {
        if level != Level::Full || share == 0.0 {
            return side * self.half;
        }
        let along = self.place(share, 0.0).z;
        side * (self.half + 0.16 * (chance(along * 1.7 + side) - 0.6))
    }

    fn build(&self, shape: &mut Shape, level: Level) {
        let (row_count, columns): (usize, &[f64]) = match level {
            Level::Full => (14, &[-0.75, -0.4, 0.0, 0.4, 0.75]),
            Level::Reduced => (4, &[0.0]),
            Level::Distant => (2, &[]),
        };
        let row = |index: usize| {
            let share = index as f64 / row_count as f64;
            let mut places = vec![self.edge(share, -1.0, level)];
            places.extend(columns.iter().map(|column| column * self.half));
            places.push(self.edge(share, 1.0, level));
            let road: Vec<DVec3> = places.iter().map(|left| self.place(share, *left)).collect();
            let verges = [(road[0], -1.0), (road[road.len() - 1], 1.0)].map(|(edge, side)| {
                let along = edge.z;
                let width = VERGE_WIDTH + 0.5 * (chance(along + side) - 0.5);
                // The bitumen is a little higher than the grit.
                let inner = edge + DVec3::new(side * 0.03, -0.03, 0.0);
                let middle = edge + DVec3::new(side * width * 0.25, -0.08, 0.0);
                let outer = edge + DVec3::new(side * width, -VERGE_DROP, 0.0);
                [edge, inner, middle, outer]
            });
            (road, verges)
        };
        let rows: Vec<_> = (0..=row_count).map(row).collect();
        for pair in rows.windows(2) {
            let [(near, near_verges), (far, far_verges)] = [&pair[0], &pair[1]];
            for column in 0..near.len() - 1 {
                let quad = [near[column], near[column + 1], far[column + 1], far[column]];
                shape.face(&ROAD, &quad, DVec3::Y);
            }
            for (near, far) in near_verges.iter().zip(far_verges) {
                for step in 0..near.len() - 1 {
                    let quad = [near[step], near[step + 1], far[step + 1], far[step]];
                    let side = (near[step + 1].x - near[step].x).signum();
                    shape.face(&VERGE, &quad, DVec3::new(side * 0.2, 1.0, 0.0));
                }
            }
        }
        // What the ground does not hide at both ends.
        for (index, direction) in [(0, -self.outward), (row_count, self.outward)] {
            let (road, verges) = &rows[index];
            for pair in road.windows(2) {
                let down = DVec3::Y * 0.4;
                let end = [pair[0], pair[1], pair[1] - down, pair[0] - down];
                shape.face(&VERGE, &end, DVec3::Z * direction);
            }
            for verge in verges {
                let down = verge[0] - DVec3::Y * VERGE_DROP;
                for pair in verge.windows(2) {
                    shape.face(&VERGE, &[pair[0], pair[1], down], DVec3::Z * direction);
                }
            }
        }
        if level != Level::Distant {
            self.build_kerbs(shape, level);
            self.build_markings(shape);
        }
    }

    /// White blocks with a sloping edge, one metre each.
    fn build_kerbs(&self, shape: &mut Shape, level: Level) {
        const WIDTH: f64 = 0.16;
        const RISE: f64 = 0.11;
        const SLOPE: f64 = 0.04;
        const LENGTH: f64 = 5.0;
        for side in [1.0, -1.0] {
            let left = side * (self.half + 0.09);
            let whole = (self.end_forward(left) - self.start.forward(left)).abs();
            let last = LENGTH.min(whole - 0.6);
            let count = if level == Level::Full {
                (last - 0.4).round().max(1.0) as usize
            } else {
                1
            };
            let length = (last - 0.4) / count as f64;
            for index in 0..count {
                let from = 0.4 + length * index as f64;
                let ends = [from + 0.008, from + length - 0.008].map(|distance| {
                    let base = self.place(distance / whole, left);
                    let at = |across: f64, up: f64| base + DVec3::new(side * across, up, 0.0);
                    [
                        at(0.0, -0.3),
                        at(WIDTH, -0.3),
                        at(WIDTH, RISE - SLOPE),
                        at(WIDTH - SLOPE, RISE),
                        at(SLOPE, RISE),
                        at(0.0, RISE - SLOPE),
                    ]
                });
                shape.solid(&KERB, &ends[0], &ends[1], [true, true]);
            }
        }
    }

    /// The line where drivers stop, and the one between both lanes. The paint is a skin on the road.
    fn build_markings(&self, shape: &mut Shape) {
        const SKIN: f64 = 0.014;
        const STOP: f64 = BARRIER_DISTANCE - PANEL_REACH + 1.5;
        if self.half < 2.4 {
            return;
        }
        let whole = |left: f64| (self.end_forward(left) - self.start.forward(left)).abs();
        let at = |distance: f64, left: f64| {
            self.place((distance / whole(left)).min(1.0), left) + DVec3::Y * SKIN
        };
        // Who comes to the crossing drives on the right.
        let lane = self.outward;
        for index in 0..4 {
            let edges = [index, index + 1]
                .map(|index| lane * (0.15 + (self.half - 0.35) * f64::from(index) / 4.0));
            let quad = [
                at(STOP, edges[0]),
                at(STOP, edges[1]),
                at(STOP + 0.5, edges[1]),
                at(STOP + 0.5, edges[0]),
            ];
            shape.face(&KERB, &quad, DVec3::Y);
        }
        let last = whole(0.0) - 0.3;
        let count = (last - 0.3).max(1.0).ceil() as usize;
        for index in 0..count {
            let ends =
                [index, index + 1].map(|index| 0.3 + (last - 0.3) * index as f64 / count as f64);
            let quad = [
                at(ends[0], 0.05),
                at(ends[1], 0.05),
                at(ends[1], -0.05),
                at(ends[0], -0.05),
            ];
            shape.face(&KERB, &quad, DVec3::Y);
        }
    }
}

/// On the right of the road for who comes to it.
struct Barrier {
    foot: DVec3,
    /// Towards who comes to it, along the road: -1 or 1.
    facing: f64,
    /// Around Y, in radians, to be parallel to the track.
    turn: f64,
    reach: f64,
    /// 1 for an arm that goes to the left.
    side: f64,
}

fn barriers(crossing: &LevelCrossing) -> [Barrier; 2] {
    let half = crossing.road_width / 2.0;
    let last = crossing.tracks[crossing.tracks.len() - 1];
    [(crossing.tracks[0], -1.0), (last, 1.0)].map(|(track, facing)| {
        // A driver who goes forward has the right side of the road on -X.
        let left = facing * (half + 0.9);
        let line = Line {
            track,
            offset: facing * BARRIER_DISTANCE,
        };
        let skew = track.skew_degrees.to_radians();
        Barrier {
            foot: DVec3::new(left, track.height, line.forward(left)),
            facing,
            // From X towards Z.
            turn: -skew,
            reach: (half + 0.7) / skew.cos(),
            side: -facing,
        }
    })
}

impl Barrier {
    /// Grey cabinet with a rounded lid.
    fn build_machine(&self, shape: &mut Shape, level: Level) {
        let at = |x: f64, y: f64, z: f64| self.foot + DVec3::new(x, y, z);
        shape.block(
            &CONCRETE,
            at(-0.45, -1.0, -0.4),
            at(0.45, 0.08, 0.4),
            &[DVec3::NEG_Y],
        );
        shape.block(
            &BARRIER_GREY,
            at(-0.24, 0.08, -0.2),
            at(0.24, 0.78, 0.2),
            &[DVec3::NEG_Y, DVec3::Y],
        );
        let lid: &[(f64, f64)] = if level == Level::Distant {
            &[(-0.27, 0.78), (0.27, 0.78), (0.27, 1.15), (-0.27, 1.15)]
        } else {
            &[
                (-0.27, 0.78),
                (0.27, 0.78),
                (0.27, 1.08),
                (0.15, 1.18),
                (-0.15, 1.18),
                (-0.27, 1.08),
            ]
        };
        let outline: Vec<DVec3> = lid.iter().map(|(z, y)| at(-0.32, *y, *z)).collect();
        shape.prism(&BARRIER_GREY, &outline, DVec3::X * 0.64, [true, true]);
    }

    /// Red light in a black disc, over its bell and its plate, turned to the road.
    fn build_light(&self, shape: &mut Shape, level: Level) {
        let (disc_sides, post_sides) = match level {
            Level::Full => (16, 8),
            Level::Reduced => (8, 6),
            Level::Distant => (6, 4),
        };
        // Farther from the road and from the track than the machine.
        let foot = self.foot + DVec3::new(-self.side * 0.15, 0.0, self.facing * 0.75);
        let out = DVec3::Z * self.facing;
        shape.cylinder(
            &BARRIER_GREY,
            [foot - DVec3::Y, foot + DVec3::Y * 2.35],
            0.055,
            post_sides,
            [false, true],
        );
        let lamp = foot + DVec3::Y * 2.3;
        let mut disc = |material, from: f64, to: f64, radius: f64, has_back: bool| {
            let ends = [lamp + out * from, lamp + out * to];
            shape.cylinder(material, ends, radius, disc_sides, [has_back, true]);
        };
        disc(&BARRIER_WHITE, 0.06, 0.09, 0.31, true);
        disc(&TARGET_BLACK, 0.09, 0.11, 0.26, false);
        disc(&RED_LAMP, 0.11, 0.13, 0.1, false);
        if level == Level::Full {
            let bell = foot + DVec3::Y * 1.83;
            let ends = [bell + out * 0.05, bell + out * 0.18];
            shape.cylinder(&BARRIER_GREY, ends, 0.12, 12, [true, true]);
        }
        let plate = [
            foot + DVec3::new(-0.38, 1.1, self.facing * 0.08 - 0.01),
            foot + DVec3::new(0.38, 1.6, self.facing * 0.08 + 0.01),
        ];
        shape.block(&BARRIER_WHITE, plate[0], plate[1], &[]);
    }

    /// Drawn raised, around its axis. The game turns it around Z, to the side where its end leans.
    fn build_arm(&self, level: Level) -> Shape {
        const STRIPE: f64 = 0.45;
        let mut shape = Shape::default();
        let (sine, cosine) = RAISED_DEGREES.to_radians().sin_cos();
        let raised = |along: f64, up: f64, forward: f64| {
            let (x, y) = (along * cosine - up * sine, along * sine + up * cosine);
            DVec3::new(x * self.side, y, forward)
        };
        let section = |along: f64, half_height: f64| {
            [
                raised(along, -half_height, -0.03),
                raised(along, -half_height, 0.03),
                raised(along, half_height, 0.03),
                raised(along, half_height, -0.03),
            ]
        };
        let count = if level == Level::Distant {
            2
        } else {
            (self.reach / STRIPE).round() as usize
        };
        // Thinner towards its end.
        let half_height = |along: f64| 0.075 - 0.035 * along / self.reach;
        let place = |index: usize| 0.3 + (self.reach - 0.3) * index as f64 / count as f64;
        for index in 0..count {
            let [from, to] = [place(index), place(index + 1)];
            let material = if index % 2 == 0 {
                &BARRIER_WHITE
            } else {
                &BARRIER_RED
            };
            let ends = [
                section(from, half_height(from)),
                section(to, half_height(to)),
            ];
            shape.solid(
                material,
                &ends[0],
                &ends[1],
                [index == 0, index + 1 == count],
            );
        }
        // The two plates that hold it, with their counterweights.
        for plate in [-0.36, 0.36] {
            for (along, up, half_thickness) in [
                ([-0.75, 0.4], [-0.1, 0.1], 0.02),
                ([-0.95, -0.55], [-0.3, 0.14], 0.05),
            ] {
                let outline = |forward: f64| {
                    [
                        raised(along[0], up[0], forward),
                        raised(along[1], up[0], forward),
                        raised(along[1], up[1], forward),
                        raised(along[0], up[1], forward),
                    ]
                };
                let sides = [plate - half_thickness, plate + half_thickness];
                shape.solid(
                    &BARRIER_GREY,
                    &outline(sides[0]),
                    &outline(sides[1]),
                    [true, true],
                );
            }
        }
        let axle = [Vec3::NEG_Z, Vec3::Z].map(|side| side.as_dvec3() * 0.34);
        shape.cylinder(&BARRIER_GREY, axle, 0.05, 6, [false; 2]);
        // Between the plates and the arm.
        let brace = [raised(0.35, 0.0, -0.34), raised(0.35, 0.0, 0.34)];
        shape.cylinder(&BARRIER_GREY, brace, 0.04, 6, [false; 2]);
        shape
    }
}
