//! Whether a train can go from any siding of a route to any other one, for the editor.

use std::collections::BTreeSet;

use anyhow::Context;

use crate::format::vehicle::VehicleFile;
use crate::format::yard::{Siding, SidingId, YardFile};
use crate::track::{Direction, Path, Track, TrackPosition};
use crate::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use crate::world::World;

const TRAIN: TrainId = TrainId(1);
/// Kilometres per hour.
const SPEED: f64 = 60.0;

/// The sidings that this train can never reach from the first depot, or else from the first siding, or can
/// never leave to go there, whatever its stops on others. Those shorter than the train are left out.
pub fn sidings_out_of_reach(
    track: Track,
    yard: &YardFile,
    vehicles: &[&VehicleFile],
) -> anyhow::Result<Vec<SidingId>> {
    let length: f64 = vehicles.iter().map(|vehicle| vehicle.shape.length).sum();
    let sidings: Vec<&Siding> = yard
        .sidings
        .iter()
        .filter(|siding| siding.length() > length)
        .collect();
    let depot = sidings.iter().find(|siding| siding.is_depot);
    let Some(first) = depot.or(sidings.first()).map(|siding| siding.id) else {
        return Ok(Vec::new());
    };
    let mut world = World::new(track);
    let mut ways: Vec<(SidingId, SidingId)> = Vec::new();
    for from in &sidings {
        let train = train_in_middle(&world.track, from, length, vehicles)
            .with_context(|| format!("no train can stand on {}", from.name))?;
        world.trains.insert(TRAIN, train);
        let others = sidings.iter().filter(|to| to.id != from.id);
        let reached = others.filter(|to| world.plan_shunting(TRAIN, &(**to).into(), SPEED).is_ok());
        ways.extend(reached.map(|to| (from.id, to.id)));
    }
    let backwards: Vec<_> = ways.iter().map(|&(from, to)| (to, from)).collect();
    let (after, before) = (reached_from(first, &ways), reached_from(first, &backwards));
    let ids = sidings.iter().map(|siding| siding.id);
    Ok(ids
        .filter(|id| !after.contains(id) || !before.contains(id))
        .collect())
}

fn reached_from(first: SidingId, ways: &[(SidingId, SidingId)]) -> BTreeSet<SidingId> {
    let mut reached = BTreeSet::from([first]);
    let mut waiting = vec![first];
    while let Some(present) = waiting.pop() {
        for &(_, to) in ways.iter().filter(|&&(from, _)| from == present) {
            if reached.insert(to) {
                waiting.push(to);
            }
        }
    }
    reached
}

fn train_in_middle(
    track: &Track,
    siding: &Siding,
    length: f64,
    vehicles: &[&VehicleFile],
) -> anyhow::Result<Train> {
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    let front = TrackPosition {
        segment: siding.segment,
        distance: (siding.start_distance + siding.end_distance + length) / 2.0,
    };
    let origin = TrackPosition {
        distance: 0.0,
        ..front
    };
    let path = Path::find(track, origin, Direction::Forward, &[front])?;
    Train::new(path, front.distance, vehicles, &start)
}
