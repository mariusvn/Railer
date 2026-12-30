//! Structures whose shape is computed from a few numbers. See the skill `procedural-structures` for the
//! rules they follow.
//!
//! One node is drawn at once: a structure has one for itself and one for its railings, and one more for
//! each part that moves. A tunnel has one for each piece of its length.

mod bridge;
mod crossing;
pub mod fitting;
mod materials;
pub mod preview;
mod railing;
pub mod samples;
pub mod shape;
#[cfg(test)]
mod tests;
mod tunnel;
mod tunnel_portal;
mod wall;
pub mod way;

use glam::Mat4;
use railer_sim::format::structure::Structure;

use shape::Shape;

/// How much of a structure is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Level {
    Full,
    Reduced,
    /// Its silhouette.
    Distant,
}

pub const LEVELS: [Level; 3] = [Level::Full, Level::Reduced, Level::Distant];

pub struct StructureNode {
    pub name: &'static str,
    /// From the axes of the node to those of the structure.
    pub transform: Mat4,
    /// In the order of `LEVELS`.
    pub levels: [Shape; 3],
}

impl StructureNode {
    fn new(name: &'static str, transform: Mat4, build: impl Fn(Level) -> Shape) -> Self {
        Self {
            name,
            transform,
            levels: LEVELS.map(build),
        }
    }
}

/// `structure` comes from a valid file. Only what draws something is returned.
pub fn build(structure: &Structure) -> Vec<StructureNode> {
    let pair = |build: &dyn Fn(Level) -> [Shape; 2]| {
        let mut shapes = LEVELS.map(build);
        let mut take = |index: usize| {
            shapes
                .each_mut()
                .map(|pair| std::mem::take(&mut pair[index]))
        };
        let [main, railings] = [take(0), take(1)];
        vec![
            StructureNode {
                name: "structure",
                transform: Mat4::IDENTITY,
                levels: main,
            },
            StructureNode {
                name: "railings",
                transform: Mat4::IDENTITY,
                levels: railings,
            },
        ]
    };
    let mut nodes = match structure {
        Structure::Bridge(bridge) => pair(&|level| bridge::build(bridge, level)),
        Structure::LevelCrossing(crossing) => crossing::build(crossing),
        Structure::RetainingWall(wall) => pair(&|level| wall::build(wall, level)),
        Structure::TunnelPortal(portal) => {
            vec![StructureNode::new("portal", Mat4::IDENTITY, |level| {
                tunnel_portal::build(portal, level)
            })]
        }
        Structure::Tunnel(tunnel) => tunnel::chunks(tunnel)
            .iter()
            .map(|chunk| {
                StructureNode::new("tunnel", Mat4::IDENTITY, |level| {
                    tunnel::build(tunnel, chunk, level)
                })
            })
            .collect(),
    };
    nodes.retain(|node| !node.levels[0].vertices.is_empty());
    nodes
}
