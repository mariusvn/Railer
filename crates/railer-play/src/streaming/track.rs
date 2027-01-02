//! The track around the camera, by blocks of about 1 km. They are there as far as the ground that
//! carries them, so that none is ever seen to appear or to leave before it.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::DVec2;
use railer_renderer::Renderer;
use railer_scenery::mesh::TrackPart;
use railer_scenery::track_mesh::{TrackBlocks, TrackMeshes};

use super::Hurry;
use super::plan::{horizontal, keeps_distant};
use super::workers::{Job, Workers};

/// Of a frame, for the blocks sent to the graphics card.
const TIME_PER_FRAME: Duration = Duration::from_millis(1);

impl Job for TrackPart {
    type Key = Self;

    fn key(&self) -> Self {
        *self
    }
}

pub struct TrackStream {
    workers: TrackWorkers,
    blocks: BTreeMap<TrackPart, Block>,
    arriving: VecDeque<(TrackPart, TrackMeshes)>,
}

struct Block {
    /// Along it.
    places: [DVec2; 3],
    state: BlockState,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BlockState {
    Missing,
    /// Built, and still to be sent.
    Arriving,
    Shown,
    Failed,
}

impl Block {
    fn distance_to(&self, place: DVec2) -> f64 {
        self.places
            .iter()
            .map(|known| known.distance(place))
            .fold(f64::INFINITY, f64::min)
    }

    fn is_missing(&self) -> bool {
        matches!(self.state, BlockState::Missing | BlockState::Arriving)
    }
}

impl TrackStream {
    pub fn new(track: TrackBlocks) -> Self {
        let (workers, blocks) = start(track);
        Self {
            workers,
            blocks,
            arriving: VecDeque::new(),
        }
    }

    /// Goes on from another part of the same network. The blocks that both have stay.
    pub fn follow(&mut self, track: TrackBlocks, renderer: &mut Renderer) {
        let (workers, blocks) = start(track);
        let old = std::mem::replace(&mut self.blocks, blocks);
        self.workers = workers;
        for (part, block) in old {
            let Some(known) = self.blocks.get_mut(&part) else {
                if block.state == BlockState::Shown {
                    renderer.remove_track_part(part);
                }
                continue;
            };
            known.state = block.state;
        }
        let blocks = &self.blocks;
        self.arriving.retain(|(part, _)| blocks.contains_key(part));
    }

    pub fn set_hurried(&self, is_hurried: bool) {
        self.workers.set_hurried(is_hurried);
    }

    /// Those that the game waits for.
    pub fn missing_count(&self, hurry: &Hurry) -> usize {
        self.blocks
            .values()
            .filter(|block| block.is_missing() && is_hurried_for(block, hurry))
            .count()
    }

    pub fn shown_count(&self) -> usize {
        let states = self.blocks.values().map(|block| block.state);
        states.filter(|state| *state == BlockState::Shown).count()
    }

    pub fn count(&self) -> usize {
        self.blocks.len()
    }

    /// Runs once per frame. `hurried_time` replaces the usual time while the game waits.
    pub fn show_arriving(&mut self, hurried_time: Option<Duration>, renderer: &mut Renderer) {
        let start = Instant::now();
        let longest = hurried_time.unwrap_or(TIME_PER_FRAME);
        while let Some((part, built)) = self.workers.take_ready() {
            let state = match built {
                Ok(meshes) => {
                    self.arriving.push_back((part, meshes));
                    BlockState::Arriving
                }
                Err(error) => {
                    log::error!("a part of the track is missing: {error:#}");
                    BlockState::Failed
                }
            };
            self.set_state(part, state);
        }
        while start.elapsed() < longest {
            let Some((part, meshes)) = self.arriving.pop_front() else {
                break;
            };
            renderer.add_track_part(part, meshes);
            self.set_state(part, BlockState::Shown);
        }
    }

    fn set_state(&mut self, part: TrackPart, state: BlockState) {
        if let Some(block) = self.blocks.get_mut(&part) {
            block.state = state;
        }
    }

    /// Asks for what is missing, the nearest first, and forgets what is too far.
    pub fn plan(&mut self, camera: DVec2, hurry: Option<&Hurry>, renderer: &mut Renderer) {
        let is_wanted = |block: &Block, is_there: bool| {
            keeps_distant(is_there, block.distance_to(camera))
                || hurry.is_some_and(|hurry| is_hurried_for(block, hurry))
        };
        // One at a time: removing its meshes goes through those of the whole track.
        let far = self
            .blocks
            .iter_mut()
            .find(|(_, block)| block.state == BlockState::Shown && !is_wanted(block, true));
        if let Some((part, block)) = far {
            renderer.remove_track_part(*part);
            block.state = BlockState::Missing;
        }
        let mut requests: Vec<(f64, TrackPart)> = self
            .blocks
            .iter()
            .filter(|(_, block)| block.state == BlockState::Missing && is_wanted(block, false))
            .map(|(part, block)| {
                let urgency = hurry.map_or_else(
                    || block.distance_to(camera),
                    |hurry| hurry.distance_to(|place| block.distance_to(place)),
                );
                (urgency, *part)
            })
            .collect();
        requests.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        let parts = requests.into_iter().map(|(_, part)| part).collect();
        self.workers.request(parts);
    }
}

type TrackWorkers = Workers<TrackPart, TrackMeshes>;

/// None of them is shown.
fn start(track: TrackBlocks) -> (TrackWorkers, BTreeMap<TrackPart, Block>) {
    let blocks = track.blocks().map(|(part, places)| {
        let block = Block {
            places: places.map(horizontal),
            state: BlockState::Missing,
        };
        (part, block)
    });
    let blocks = blocks.collect();
    let track = Arc::new(track);
    (Workers::start(move |part| Ok(track.build(part))), blocks)
}

fn is_hurried_for(block: &Block, hurry: &Hurry) -> bool {
    hurry.distance_to(|place| block.distance_to(place)) < hurry.ranges.track
}
