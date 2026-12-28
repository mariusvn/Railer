//! The track, its platforms and their furniture in the editor. After each change, another thread builds
//! them all again, because a segment can change another one through a switch or a portal, and only the
//! parts that are no longer the same go to the graphics card.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::thread;

use railer_sim::format::scenery::SceneryFile;

use super::are_same;
use super::survey::Survey;
use crate::platform_furniture::{PlacedPiece, PlatformFurniture, place_pieces};
use crate::platform_mesh::{build_platform, list_chords};
use crate::processor_cores::{give_way, loading_thread_count};
use crate::renderer::{PreparedMesh, Renderer, TrackPart};
use crate::scenery_objects::ObjectShapes;
use crate::signal_placement::place_signals;
use crate::track_mesh::{TrackBuilder, TrackMeshes};

/// A state of the route.
#[derive(Clone)]
pub struct Version {
    pub survey: Arc<Survey>,
    pub scenery: Arc<SceneryFile>,
}

/// Keeps what the graphics card has up to date.
#[derive(Default)]
pub struct TrackDrawing {
    pub furniture: PlatformFurniture,
    shown: Option<Version>,
    /// Of the parts that are on the graphics card.
    fingerprints: BTreeMap<TrackPart, u64>,
    job: Option<Job>,
}

struct Job {
    version: Version,
    receiver: mpsc::Receiver<BuiltTrack>,
}

/// Made by a job.
#[derive(Default)]
struct BuiltTrack {
    /// Of all the parts.
    fingerprints: BTreeMap<TrackPart, u64>,
    /// Without those that the graphics card already has.
    new_parts: Vec<(TrackPart, TrackMeshes)>,
    /// A list for each platform of the track.
    furniture: Vec<Vec<PlacedPiece>>,
}

impl Version {
    /// Whether they give the same meshes and the same furniture.
    fn looks_like(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.survey.file, &other.survey.file)
            && (Arc::ptr_eq(&self.scenery, &other.scenery)
                || (are_same(&self.scenery.objects, &other.scenery.objects)
                    && are_same(&self.scenery.buildings, &other.scenery.buildings)))
    }
}

impl TrackDrawing {
    /// The version whose meshes are on the graphics card.
    pub fn shown(&self) -> Option<&Version> {
        self.shown.as_ref()
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// Runs one job at a time: during a drag, only some of the versions are shown. `is_urgent` waits
    /// until this very one is. The models of its objects must be loaded.
    pub fn update(
        &mut self,
        version: &Version,
        is_urgent: bool,
        shapes: &mut ObjectShapes,
        renderer: &mut Renderer,
    ) {
        loop {
            if let Some(job) = self.job.take() {
                let result = if is_urgent {
                    job.receiver.recv().map_err(TryRecvError::from)
                } else {
                    job.receiver.try_recv()
                };
                match result {
                    Ok(built) => self.show(&job.version, built, shapes, renderer),
                    Err(TryRecvError::Empty) => {
                        self.job = Some(job);
                        return;
                    }
                    // It panicked, and would again.
                    Err(TryRecvError::Disconnected) => {
                        log::error!(
                            "the track is not drawn again: its thread stopped unexpectedly"
                        );
                    }
                }
                self.shown = Some(job.version);
            }
            if let Some(shown) = &mut self.shown
                && shown.looks_like(version)
            {
                // The ground also follows the rest of the scenery.
                shown.scenery = Arc::clone(&version.scenery);
                return;
            }
            self.start(version, shapes);
            if !is_urgent {
                return;
            }
        }
    }

    fn start(&mut self, version: &Version, shapes: &ObjectShapes) {
        let (sender, receiver) = mpsc::channel();
        let (built_version, shapes) = (version.clone(), shapes.clone());
        let known = self.fingerprints.clone();
        thread::spawn(move || {
            give_way();
            sender.send(BuiltTrack::new(&built_version, &shapes, &known))
        });
        self.job = Some(Job {
            version: version.clone(),
            receiver,
        });
    }

    fn show(
        &mut self,
        version: &Version,
        built: BuiltTrack,
        shapes: &mut ObjectShapes,
        renderer: &mut Renderer,
    ) {
        for (part, fingerprint) in &self.fingerprints {
            if built.fingerprints.get(part) != Some(fingerprint) {
                renderer.remove_track_part(*part);
            }
        }
        for (part, meshes) in built.new_parts {
            renderer.add_track_part(part, meshes);
        }
        self.fingerprints = built.fingerprints;
        self.furniture
            .show(&version.survey.track, &built.furniture, shapes, renderer);
    }
}

impl BuiltTrack {
    /// `known` has the fingerprints of what the graphics card already has.
    fn new(version: &Version, shapes: &ObjectShapes, known: &BTreeMap<TrackPart, u64>) -> Self {
        let Version { survey, scenery } = version;
        let track = &survey.track;
        // On the threads, which also free the meshes that are not needed.
        let compare = |part: TrackPart, meshes: TrackMeshes| {
            let fingerprint = fingerprint(&meshes);
            let is_known = known.get(&part) == Some(&fingerprint);
            (part, fingerprint, (!is_known).then_some(meshes))
        };
        let (segments, platforms) = thread::scope(|scope| {
            let platforms = scope.spawn(|| {
                give_way();
                let chords = list_chords(track);
                let signal_feet = place_signals(track).feet;
                map_in_parallel(track.platforms(), |platform| {
                    let meshes = build_platform(track, &chords, platform);
                    let meshes = TrackMeshes {
                        equipment: meshes.into_iter().filter_map(PreparedMesh::new).collect(),
                        ..TrackMeshes::default()
                    };
                    let pieces =
                        place_pieces(track, &chords, platform, scenery, shapes, &signal_feet);
                    (compare(TrackPart::Platform(platform.id), meshes), pieces)
                })
            });
            let builder = TrackBuilder::new(&survey.file, track, scenery);
            let segments = map_in_parallel(&builder.place_supports(), |segment| {
                compare(TrackPart::Segment(segment.id), builder.build(segment))
            });
            let platforms = platforms.join().expect("the platforms were not built");
            (segments, platforms)
        });

        let (platforms, furniture): (Vec<_>, Vec<_>) = platforms.into_iter().unzip();
        let mut built = Self {
            furniture,
            ..Self::default()
        };
        for (part, fingerprint, meshes) in segments.into_iter().chain(platforms) {
            built.fingerprints.insert(part, fingerprint);
            built.new_parts.extend(meshes.map(|meshes| (part, meshes)));
        }
        built
    }
}

fn fingerprint(meshes: &TrackMeshes) -> u64 {
    let mut hasher = DefaultHasher::new();
    meshes.hash(&mut hasher);
    hasher.finish()
}

/// In the order of the items.
fn map_in_parallel<Item: Sync, Output: Send>(
    items: &[Item],
    work: impl Fn(&Item) -> Output + Sync,
) -> Vec<Output> {
    let next_index = AtomicUsize::new(0);
    let work_on_some = || {
        give_way();
        let mut outputs = Vec::new();
        loop {
            let index = next_index.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return outputs;
            };
            outputs.push((index, work(item)));
        }
    };
    let mut outputs: Vec<(usize, Output)> = thread::scope(|scope| {
        let threads: Vec<_> = (0..loading_thread_count().min(items.len()))
            .map(|_| scope.spawn(work_on_some))
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().expect("a part of the track was not built"))
            .collect()
    });
    outputs.sort_by_key(|(index, _)| *index);
    outputs.into_iter().map(|(_, output)| output).collect()
}

#[cfg(test)]
mod tests {
    use railer_sim::format::track::{PlatformId, SegmentId, TrackFile};

    use super::super::test_support::sample_content;
    use super::*;
    use crate::track_mesh::build_track_meshes;

    #[test]
    fn only_the_parts_that_changed_are_new() {
        let content = sample_content("Test");
        let version_of = |track: TrackFile| Version {
            survey: Arc::new(Survey::new(&Arc::new(track)).unwrap()),
            scenery: Arc::clone(&content.scenery),
        };
        let shapes = ObjectShapes::default();
        let before = version_of(content.track.as_ref().clone());
        let first = BuiltTrack::new(&before, &shapes, &BTreeMap::new());
        assert_eq!(first.new_parts.len(), 9, "5 segments and 4 platforms");
        assert_eq!(first.furniture.len(), 4);
        // The game builds the same, without threads.
        let survey = &before.survey;
        for (segment, meshes) in build_track_meshes(&survey.file, &survey.track, &before.scenery) {
            let part = TrackPart::Segment(segment);
            assert_eq!(first.fingerprints[&part], fingerprint(&meshes), "{part:?}");
        }

        let same = BuiltTrack::new(&before, &shapes, &first.fingerprints);
        assert!(same.new_parts.is_empty());

        let mut moved = content.track.as_ref().clone();
        moved.segments[0].start.east += 1.0;
        let second = BuiltTrack::new(&version_of(moved), &shapes, &first.fingerprints);
        let is_new = |wanted: TrackPart| second.new_parts.iter().any(|(part, _)| *part == wanted);
        assert!(is_new(TrackPart::Segment(SegmentId(1))));
        assert!(is_new(TrackPart::Platform(PlatformId(1))));
        assert!(!is_new(TrackPart::Segment(SegmentId(5))));
    }
}
