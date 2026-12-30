//! One structure of each kind, with the angles and the sizes that are hard: for the tests, and for the
//! pictures of `examples/draw_structures.rs`.

use railer_sim::format::structure::{
    Bridge, BridgeStyle, Carried, CrossedTrack, LevelCrossing, Masonry, Paint, Pier, PierKind,
    Railing, RetainingWall, Structure, Tunnel, TunnelPoint, TunnelPortal, TunnelShape, TunnelSize,
    WingWalls,
};

fn under_line() -> Bridge {
    Bridge {
        carries: Carried::Track,
        path: vec![[0.0, 0.0, -4.0], [0.0, 0.0, 4.0]],
        left: 5.4,
        right: 3.6,
        skew_degrees: [0.0; 2],
        style: BridgeStyle::ConcreteSlab,
        depth: 0.55,
        foot: -6.0,
        piers: Vec::new(),
        supports: Masonry::Stone,
        paint: Paint::Grey,
        railing: Railing::Rails,
        wing_walls: WingWalls::Along,
        screens: None,
        is_away_from_line: false,
    }
}

fn over_line() -> Bridge {
    let columns = |distance: f64| Pier {
        distance,
        thickness: 0.8,
        kind: PierKind::Columns,
        skew_degrees: None,
    };
    Bridge {
        carries: Carried::Road {
            footways: [1.4, 1.4],
        },
        path: vec![[0.0, 7.0, -20.0], [0.0, 7.2, 0.0], [0.0, 7.0, 20.0]],
        left: 5.0,
        right: 5.0,
        skew_degrees: [28.0; 2],
        style: BridgeStyle::ConcreteBeams,
        depth: 1.0,
        foot: -1.0,
        piers: vec![columns(13.5), columns(26.5)],
        supports: Masonry::Concrete,
        paint: Paint::Green,
        railing: Railing::Balusters,
        wing_walls: WingWalls::Along,
        screens: Some([12.0, 28.0]),
        is_away_from_line: false,
    }
}

/// On an arc to the left, level.
fn curved_path(length: f64, radius: f64, height: f64) -> Vec<[f64; 3]> {
    let count = (length / 3.0).ceil();
    (0..=count as usize)
        .map(|index| {
            let angle = length * (index as f64 / count - 0.5) / radius;
            [radius * (1.0 - angle.cos()), height, radius * angle.sin()]
        })
        .collect()
}

pub fn samples() -> Vec<(&'static str, Structure)> {
    let wall = |distance: f64, thickness: f64| Pier {
        distance,
        thickness,
        kind: PierKind::Wall,
        skew_degrees: None,
    };
    let columns = |distance: f64| Pier {
        distance,
        thickness: 0.8,
        kind: PierKind::Columns,
        skew_degrees: None,
    };
    let bridges = [
        ("under_slab", under_line()),
        (
            "under_slab_skewed",
            Bridge {
                skew_degrees: [-55.0; 2],
                path: vec![[0.0, 0.0, -7.0], [0.0, 0.0, 7.0]],
                ..under_line()
            },
        ),
        (
            "under_beams_curved",
            Bridge {
                path: curved_path(30.0, 400.0, 0.0),
                skew_degrees: [30.0; 2],
                style: BridgeStyle::ConcreteBeams,
                depth: 1.1,
                piers: vec![wall(15.0, 0.8)],
                supports: Masonry::Concrete,
                wing_walls: WingWalls::Splayed,
                railing: Railing::Balusters,
                ..under_line()
            },
        ),
        (
            "under_trough",
            Bridge {
                path: vec![[0.0, 0.0, -8.0], [0.0, 0.0, 8.0]],
                left: 2.9,
                right: 2.9,
                skew_degrees: [20.0; 2],
                style: BridgeStyle::SteelTrough,
                depth: 0.6,
                supports: Masonry::Rubble,
                paint: Paint::Green,
                ..under_line()
            },
        ),
        (
            "under_truss",
            Bridge {
                path: vec![[0.0, 0.0, -20.0], [0.0, 0.0, 20.0]],
                left: 5.2,
                right: 5.2,
                style: BridgeStyle::SteelTruss { height: 6.8 },
                depth: 0.9,
                foot: -9.0,
                paint: Paint::Rust,
                ..under_line()
            },
        ),
        (
            "under_arch",
            Bridge {
                path: vec![[0.0, 0.0, -5.0], [0.0, 0.0, 5.0]],
                skew_degrees: [18.0; 2],
                style: BridgeStyle::Arches { rise: 0.5 },
                depth: 0.6,
                foot: -7.5,
                railing: Railing::Parapet,
                ..under_line()
            },
        ),
        (
            "under_viaduct",
            Bridge {
                path: curved_path(66.0, 500.0, 0.0),
                left: 4.4,
                right: 4.4,
                style: BridgeStyle::Arches { rise: 0.42 },
                depth: 0.7,
                foot: -12.0,
                piers: [1.0, 2.0, 3.0, 4.0]
                    .map(|index| wall(13.2 * index, 1.8))
                    .to_vec(),
                ..under_line()
            },
        ),
        ("over_beams", over_line()),
        (
            "over_crest_skewed",
            Bridge {
                path: (0..=10)
                    .map(|index| {
                        let along = f64::from(index) / 10.0;
                        let height = 5.6 + 0.6 * along + 7.0 * along * (1.0 - along);
                        [0.0, height, -30.0 + 60.0 * along]
                    })
                    .collect(),
                skew_degrees: [-60.0; 2],
                piers: vec![columns(22.0), columns(42.0)],
                railing: Railing::Rails,
                screens: None,
                ..over_line()
            },
        ),
        (
            "over_steel_curved",
            Bridge {
                path: curved_path(44.0, 120.0, 7.4),
                skew_degrees: [-35.0, -20.0],
                style: BridgeStyle::SteelGirders,
                piers: vec![wall(22.0, 0.9)],
                paint: Paint::Blue,
                railing: Railing::Rails,
                ..over_line()
            },
        ),
        (
            "over_slab_narrow",
            Bridge {
                carries: Carried::Road {
                    footways: [0.0, 0.0],
                },
                path: vec![[0.0, 6.6, -6.0], [0.0, 6.6, 6.0]],
                left: 2.1,
                right: 2.1,
                skew_degrees: [0.0; 2],
                style: BridgeStyle::ConcreteSlab,
                depth: 0.6,
                piers: Vec::new(),
                screens: Some([1.0, 11.0]),
                ..over_line()
            },
        ),
        (
            "over_arch",
            Bridge {
                path: vec![[0.0, 7.4, -8.0], [0.0, 7.4, 8.0]],
                skew_degrees: [40.0; 2],
                left: 4.0,
                right: 4.0,
                carries: Carried::Road {
                    footways: [0.8, 0.8],
                },
                style: BridgeStyle::Arches { rise: 0.3 },
                depth: 0.8,
                piers: Vec::new(),
                supports: Masonry::Brick,
                railing: Railing::Parapet,
                wing_walls: WingWalls::Splayed,
                screens: None,
                ..over_line()
            },
        ),
        (
            "over_footbridge",
            Bridge {
                carries: Carried::Footpath,
                path: vec![[0.0, 7.0, -14.0], [0.0, 7.0, 14.0]],
                left: 1.4,
                right: 1.4,
                skew_degrees: [0.0; 2],
                style: BridgeStyle::SteelTruss { height: 1.6 },
                depth: 0.35,
                piers: vec![wall(14.0, 0.6)],
                paint: Paint::White,
                screens: None,
                ..over_line()
            },
        ),
    ];
    let turned = |distance: f64, thickness: f64, kind: PierKind| Pier {
        distance,
        thickness,
        kind,
        skew_degrees: Some(-38.0),
    };
    let turned = [
        (
            "over_turned_columns",
            Bridge {
                skew_degrees: [5.0, 0.0],
                piers: vec![
                    turned(12.0, 0.8, PierKind::Columns),
                    turned(28.0, 0.8, PierKind::Columns),
                ],
                screens: None,
                ..over_line()
            },
        ),
        (
            "over_turned_wide",
            Bridge {
                left: 13.0,
                right: 11.0,
                skew_degrees: [0.0; 2],
                piers: vec![
                    turned(9.0, 0.8, PierKind::Columns),
                    turned(30.0, 0.8, PierKind::Wall),
                ],
                screens: None,
                ..over_line()
            },
        ),
        (
            "over_turned_wall",
            Bridge {
                skew_degrees: [0.0; 2],
                piers: vec![turned(20.0, 0.9, PierKind::Wall)],
                screens: None,
                ..over_line()
            },
        ),
    ];
    let mut samples: Vec<_> = bridges
        .into_iter()
        .chain(turned)
        .map(|(name, bridge)| (name, Structure::Bridge(bridge)))
        .collect();
    let track = |forward: f64, skew_degrees: f64, slope: f64| CrossedTrack {
        forward,
        height: 0.0,
        skew_degrees,
        slope,
    };
    for (name, road_width, tracks) in [
        ("crossing_square", 5.1, vec![track(0.0, 0.0, 0.0)]),
        (
            "crossing_skewed",
            6.0,
            vec![track(-2.2, -38.0, 0.04), track(2.4, -38.0, 0.04)],
        ),
        (
            "crossing_four_tracks",
            8.5,
            vec![
                track(-6.0, 15.0, 0.0),
                track(-2.2, 15.0, 0.0),
                track(2.2, 18.0, 0.0),
                track(7.5, 20.0, 0.0),
            ],
        ),
    ] {
        let last = tracks[tracks.len() - 1].forward;
        let first = tracks[0].forward;
        samples.push((
            name,
            Structure::LevelCrossing(LevelCrossing {
                road_width,
                road_ends: [[-0.3, first - 14.0], [-0.2, last + 14.0]],
                hut: Some([road_width / 2.0 + 4.0, first - 6.0]),
                tracks,
            }),
        ));
    }
    samples.push((
        "wall",
        Structure::RetainingWall(RetainingWall {
            path: curved_path(30.0, 80.0, 0.0),
            foot: -4.0,
            masonry: Masonry::Rubble,
            pilaster_spacing: 5.0,
            railing: Railing::Rails,
            paint: Paint::Grey,
        }),
    ));
    let size = |width: f64, height: f64, offset: f64| TunnelSize {
        width,
        height,
        offset,
    };
    let points = |sizes: [TunnelSize; 3]| {
        (0..)
            .zip(sizes)
            .map(|(index, size)| TunnelPoint {
                distance: 30.0 * f64::from(index),
                size,
            })
            .collect()
    };
    let sizes = [
        size(8.4, 6.6, 0.0),
        size(11.0, 7.4, 0.8),
        size(5.0, 6.0, -0.6),
    ];
    for (name, shape, masonry) in [
        ("tunnel_stone", TunnelShape::Vault, Masonry::Stone),
        ("tunnel_brick", TunnelShape::Vault, Masonry::Brick),
        ("tunnel_dark_brick", TunnelShape::Vault, Masonry::DarkBrick),
        ("tunnel_rubble", TunnelShape::Vault, Masonry::Rubble),
        (
            "tunnel_rock_blocks",
            TunnelShape::Vault,
            Masonry::RockBlocks,
        ),
        ("tunnel_rock", TunnelShape::Vault, Masonry::Rock),
        ("tunnel_shotcrete", TunnelShape::Vault, Masonry::Shotcrete),
        ("tunnel_square", TunnelShape::Square, Masonry::Concrete),
    ] {
        samples.push((
            name,
            Structure::Tunnel(Tunnel {
                path: vec![[0.0, 0.0, -30.0], [0.0, 0.0, 0.0], [0.0, 0.0, 30.0]],
                shape,
                points: points(sizes),
                point_spacing: 30.0,
                masonry,
            }),
        ));
    }
    let portal = |name: &str| -> TunnelPortal {
        let is_square = name == "portal_square";
        TunnelPortal {
            path: curved_path(24.0, 600.0, 0.0),
            opening_width: 8.4,
            opening_height: 6.6,
            opening_offset: if is_square { 0.7 } else { 0.0 },
            shape: if is_square {
                TunnelShape::Square
            } else {
                TunnelShape::Vault
            },
            lining_end: is_square.then_some(size(9.6, 7.0, 0.2)),
            width: 13.0,
            height: 9.0,
            foot: -1.5,
            masonry: if is_square {
                Masonry::RockBlocks
            } else {
                Masonry::Stone
            },
            lining: is_square.then_some(Masonry::DarkBrick),
            wing_walls: WingWalls::Splayed,
        }
    };
    for name in ["portal", "portal_square"] {
        samples.push((name, Structure::TunnelPortal(portal(name))));
    }
    samples
}
