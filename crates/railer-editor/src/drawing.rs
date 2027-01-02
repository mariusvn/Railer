//! The track, its platforms and their furniture in the editor, near the place looked at, by blocks of
//! about 1 km. After a change, one thread finds what each block and platform depends on, other threads
//! build those that are no longer the same, nearest first, and the one of the frames only chooses them
//! and sends them to the graphics card.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::{GeneratedBuilding, PlacedObject, SceneryFile, changed_parts};
use railer_sim::format::track::{Platform, PlatformId, SegmentId};

use super::are_same;
use super::ground::GroundViewer;
use super::survey::Survey;
use railer_play::platform_furniture::{
    BuildingAreas, PlacedPiece, PlatformFurniture, place_pieces,
};
use railer_play::scenery_objects::ObjectShapes;
use railer_renderer::Renderer;
use railer_scenery::mesh::{PreparedMesh, TrackPart};
use railer_scenery::platform_mesh::{TrackChords, build_platform};
use railer_scenery::processor_cores::{give_way, loading_thread_count};
use railer_scenery::signal_placement::place_signals;
use railer_scenery::track_mesh::{
    SupportedSegment, TrackBuilder, TrackMeshes, block_count, block_range, hash_of,
};

/// Metres from the place looked at up to which the track is drawn.
const TRACK_RANGE: f64 = 5000.0;
const TEST_DRIVE_RANGE: f64 = 12_000.0;
/// Beyond the range times this, it is forgotten.
const FORGOTTEN_RANGE_FACTOR: f64 = 1.25;
/// Metres within which a new version must be on the graphics card before the ground follows it.
const NEAR_RANGE: f64 = 1500.0;
/// Spent on uploads at each frame, beyond the first part.
const UPLOAD_BUDGET: Duration = Duration::from_millis(4);
/// Metres around a platform within which a change can move its furniture or its shape.
const PLATFORM_SURROUNDINGS: f64 = 40.0;
/// Metres between the places that give the area of a block.
const BOUNDS_STEP: f64 = 100.0;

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
    /// The last version that was asked for.
    asked: Option<Version>,
    preparation: Option<mpsc::Receiver<Prepared>>,
    preparation_count: u64,
    /// What the parts are built from.
    prepared: Option<Arc<Prepared>>,
    /// That of `prepared`, until its near parts are on the graphics card.
    pending: Option<Version>,
    workers: Option<Workers>,
    last_order: u64,
    /// Keys of the parts that are on the graphics card, or on their way.
    requested: BTreeMap<TrackPart, PartKey>,
    /// Order of the last job of each part, until its result is shown.
    expected: BTreeMap<TrackPart, u64>,
    /// What the graphics card has.
    uploaded: BTreeMap<TrackPart, Uploaded>,
    pieces: BTreeMap<PlatformId, Vec<PlacedPiece>>,
    are_pieces_changed: bool,
}

struct Uploaded {
    order: u64,
    fingerprint: u64,
}

/// What a part depends on in the track, and the last preparation that found a change of the scenery
/// around it.
type PartKey = (u64, u64);

struct Part {
    key: PartKey,
    area: Area,
}

/// As x and z in the world.
#[derive(Clone, Copy)]
struct Area {
    minimum: DVec2,
    maximum: DVec2,
}

struct Prepared {
    version: Version,
    shapes: ObjectShapes,
    parts: BTreeMap<TrackPart, Part>,
    supports: Arc<BTreeMap<SegmentId, SupportedSegment>>,
    level_crossings: Vec<[f64; 2]>,
    chords: Arc<TrackChords>,
    building_areas: Arc<BuildingAreas>,
    signal_feet: Arc<Vec<DVec3>>,
}

impl TrackDrawing {
    /// The version whose near meshes are on the graphics card.
    pub fn shown(&self) -> Option<&Version> {
        self.shown.as_ref()
    }

    /// The track near the place looked at is not that of the last version yet.
    pub fn is_running(&self) -> bool {
        self.preparation.is_some() || self.pending.is_some() || !self.expected.is_empty()
    }

    /// Once per frame. `is_urgent` waits until this very version is shown around the place looked at.
    /// The models of its objects must be loaded.
    pub fn update(
        &mut self,
        version: &Version,
        viewer: &GroundViewer,
        is_urgent: bool,
        shapes: &mut ObjectShapes,
        renderer: &mut Renderer,
    ) {
        loop {
            if let Some(workers) = &self.workers {
                workers.queue.lock().focus = viewer.focus;
            }
            self.collect_preparation(is_urgent);
            self.follow_viewer(viewer, renderer);
            self.upload(is_urgent, renderer);
            self.show_pending(viewer.focus, renderer);
            self.show_furniture(shapes, renderer);
            self.ask(version, shapes);
            if !is_urgent || !self.is_running() {
                return;
            }
        }
    }

    /// Whether a change of the scenery can change something of the track.
    fn concerns_track(
        &self,
        old: &Arc<SceneryFile>,
        new: &Arc<SceneryFile>,
        shapes: &ObjectShapes,
    ) -> bool {
        !Arc::ptr_eq(old, new)
            && changes(old, new, shapes).any(|(area, changes_segments)| {
                let is_beside_platform = || {
                    self.prepared.as_ref().is_some_and(|prepared| {
                        prepared.parts.iter().any(|(part, known)| {
                            matches!(part, TrackPart::Platform(_)) && known.area.overlaps(area)
                        })
                    })
                };
                changes_segments || is_beside_platform()
            })
    }

    /// One preparation at a time, and only once the last one is shown: the next one is for the last of
    /// the versions that came meanwhile.
    fn ask(&mut self, version: &Version, shapes: &ObjectShapes) {
        // The ground follows what changes nothing here in the same frame.
        let follows_at_once = self
            .shown
            .as_ref()
            .is_some_and(|shown| !self.concerns_track(&shown.scenery, &version.scenery, shapes));
        if follows_at_once && let Some(shown) = &mut self.shown {
            shown.scenery = Arc::clone(&version.scenery);
        }
        if self.preparation.is_some() || self.pending.is_some() {
            return;
        }
        let is_same = self.asked.as_ref().is_some_and(|asked| {
            Arc::ptr_eq(&asked.survey.file, &version.survey.file)
                && !self.concerns_track(&asked.scenery, &version.scenery, shapes)
        });
        self.asked = Some(version.clone());
        if is_same {
            return;
        }
        self.preparation_count += 1;
        let (sender, receiver) = mpsc::channel();
        let (version, shapes) = (version.clone(), shapes.clone());
        let (old, number) = (self.prepared.clone(), self.preparation_count);
        thread::spawn(move || {
            give_way();
            // The editor may be closed.
            let _ = sender.send(Prepared::new(version, shapes, old.as_deref(), number));
        });
        self.preparation = Some(receiver);
    }

    fn collect_preparation(&mut self, is_urgent: bool) {
        let Some(preparation) = &self.preparation else {
            return;
        };
        let result = if is_urgent {
            preparation.recv().map_err(TryRecvError::from)
        } else {
            preparation.try_recv()
        };
        let prepared = match result {
            Ok(prepared) => prepared,
            Err(TryRecvError::Empty) => return,
            // It panicked, and would again.
            Err(TryRecvError::Disconnected) => {
                log::error!("the track is not drawn again: its thread stopped unexpectedly");
                self.preparation = None;
                return;
            }
        };
        self.preparation = None;
        // What is gone stays on the screen until the rest of its version is there.
        let parts = &prepared.parts;
        self.requested.retain(|part, _| parts.contains_key(part));
        self.expected.retain(|part, _| parts.contains_key(part));
        if let Some(workers) = &self.workers {
            workers
                .queue
                .lock()
                .jobs
                .retain(|part, _| parts.contains_key(part));
        }
        self.pending = Some(prepared.version.clone());
        let old = self.prepared.replace(Arc::new(prepared));
        free_elsewhere(old);
    }

    /// Asks for the parts that are wanted, and drops those that are too far.
    fn follow_viewer(&mut self, viewer: &GroundViewer, renderer: &mut Renderer) {
        let Some(prepared) = self.prepared.clone() else {
            return;
        };
        let focus = viewer.focus;
        // Zero during a test drive.
        let range = if viewer.metres_per_point == 0.0 {
            TEST_DRIVE_RANGE
        } else {
            TRACK_RANGE
        };
        let far: Vec<TrackPart> = self
            .uploaded
            .keys()
            .chain(self.requested.keys())
            .copied()
            .filter(|part| prepared.distance(*part, focus) > range * FORGOTTEN_RANGE_FACTOR)
            .filter(|part| prepared.parts.contains_key(part))
            .collect();
        for part in far {
            self.forget(part, renderer);
        }
        if let Some(workers) = &self.workers {
            workers.queue.lock().jobs.retain(|part, _| {
                let is_wanted = prepared.distance(*part, focus) <= range;
                if !is_wanted {
                    self.requested.remove(part);
                    self.expected.remove(part);
                }
                is_wanted
            });
        }
        let missing: Vec<TrackPart> = prepared
            .parts
            .iter()
            .filter(|(part, known)| {
                self.requested.get(part) != Some(&known.key) && known.area.distance(focus) <= range
            })
            .map(|(part, _)| *part)
            .collect();
        if missing.is_empty() {
            return;
        }
        self.last_order += 1;
        let workers = self.workers.get_or_insert_with(|| Workers::start(focus));
        let mut waiting = workers.queue.lock();
        for part in missing {
            self.requested.insert(part, prepared.parts[&part].key);
            self.expected.insert(part, self.last_order);
            let job = (self.last_order, Arc::clone(&prepared));
            waiting.jobs.insert(part, job);
        }
        drop(waiting);
        workers.queue.has_jobs.notify_all();
    }

    fn forget(&mut self, part: TrackPart, renderer: &mut Renderer) {
        self.requested.remove(&part);
        self.expected.remove(&part);
        if let Some(workers) = &self.workers {
            workers.queue.lock().jobs.remove(&part);
        }
        if self.uploaded.remove(&part).is_some() {
            renderer.remove_track_part(part);
        }
        if let TrackPart::Platform(platform) = part {
            self.are_pieces_changed |= self.pieces.remove(&platform).is_some();
        }
    }

    fn upload(&mut self, is_urgent: bool, renderer: &mut Renderer) {
        let start = Instant::now();
        while !self.expected.is_empty() {
            let Some(workers) = &self.workers else {
                return;
            };
            let result = if is_urgent {
                workers.results.recv().map_err(TryRecvError::from)
            } else {
                workers.results.try_recv()
            };
            let built = match result {
                Ok(built) => built,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    log::error!("the track is not drawn again: its threads stopped unexpectedly");
                    self.expected.clear();
                    return;
                }
            };
            let part = built.part;
            let Some(&expected) = self.expected.get(&part) else {
                // Forgotten since.
                continue;
            };
            if expected == built.order {
                self.expected.remove(&part);
            }
            let Some(content) = built.content else {
                continue;
            };
            // Another thread may have been faster with a newer version.
            let known = self.uploaded.get(&part);
            if known.is_some_and(|known| known.order >= built.order) {
                continue;
            }
            if known.is_none_or(|known| known.fingerprint != content.fingerprint) {
                renderer.remove_track_part(part);
                renderer.add_track_part(part, content.meshes);
            }
            let uploaded = Uploaded {
                order: built.order,
                fingerprint: content.fingerprint,
            };
            self.uploaded.insert(part, uploaded);
            if let TrackPart::Platform(platform) = part {
                self.pieces.insert(platform, content.pieces);
                self.are_pieces_changed = true;
            }
            if !is_urgent && start.elapsed() >= UPLOAD_BUDGET {
                return;
            }
        }
    }

    fn show_pending(&mut self, focus: DVec2, renderer: &mut Renderer) {
        let Some(prepared) = self.prepared.clone() else {
            return;
        };
        let is_near = |part: &TrackPart| prepared.distance(*part, focus) <= NEAR_RANGE;
        if self.pending.is_none() || self.expected.keys().any(is_near) {
            return;
        }
        let gone: Vec<TrackPart> = self
            .uploaded
            .keys()
            .filter(|part| !prepared.parts.contains_key(part))
            .copied()
            .collect();
        for part in gone {
            self.forget(part, renderer);
        }
        let old = std::mem::replace(&mut self.shown, self.pending.take());
        free_elsewhere(old);
        self.are_pieces_changed = true;
    }

    fn show_furniture(&mut self, shapes: &mut ObjectShapes, renderer: &mut Renderer) {
        let Some(shown) = &self.shown else {
            return;
        };
        if !self.are_pieces_changed || self.pending.is_some() {
            return;
        }
        self.are_pieces_changed = false;
        let track = &shown.survey.track;
        let pieces: Vec<Vec<PlacedPiece>> = track
            .platforms()
            .iter()
            .map(|platform| self.pieces.get(&platform.id).cloned().unwrap_or_default())
            .collect();
        self.furniture.show(track, &pieces, shapes, renderer);
    }
}

/// Freeing what describes a long route takes too long for a frame.
fn free_elsewhere(old: impl Send + 'static) {
    thread::spawn(move || drop(old));
}

impl Area {
    fn around(places: impl Iterator<Item = DVec2>, margin: f64) -> Self {
        let mut area = Self {
            minimum: DVec2::INFINITY,
            maximum: DVec2::NEG_INFINITY,
        };
        for place in places {
            area.minimum = area.minimum.min(place);
            area.maximum = area.maximum.max(place);
        }
        area.minimum -= margin;
        area.maximum += margin;
        area
    }

    fn distance(self, place: DVec2) -> f64 {
        place.distance(place.max(self.minimum).min(self.maximum))
    }

    fn overlaps(self, other: Self) -> bool {
        self.minimum.cmple(other.maximum).all() && other.minimum.cmple(self.maximum).all()
    }
}

/// From east and north to x and z.
fn on_the_world([east, north]: [f64; 2]) -> DVec2 {
    DVec2::new(east, -north)
}

fn flat(position: DVec3) -> DVec2 {
    DVec2::new(position.x, position.z)
}

/// The models that change the catenary.
fn changes_segments(object: &PlacedObject) -> bool {
    object.model.ends_with("level_crossing") || object.model.ends_with("_road_bridge")
}

/// Where the objects and the buildings differ, and whether the segments depend on what changed there.
fn changes<'a>(
    old: &'a SceneryFile,
    new: &'a SceneryFile,
    shapes: &'a ObjectShapes,
) -> impl Iterator<Item = (Area, bool)> + 'a {
    let objects = changed_parts(&old.objects, &new.objects)
        .into_iter()
        .flatten()
        .map(move |object| {
            let radius = shapes.get(&object.model).map_or(0.0, |shape| shape.radius);
            let area = Area::around([on_the_world(object.position)].into_iter(), radius);
            (area, changes_segments(object))
        });
    let buildings = changed_parts(&old.buildings, &new.buildings)
        .into_iter()
        .flatten()
        .map(|building: &Arc<GeneratedBuilding>| {
            let corners = building.footprint.iter().copied().map(on_the_world);
            (Area::around(corners, 0.0), false)
        });
    objects.chain(buildings)
}

impl Prepared {
    /// `number` is larger than that of `old`.
    fn new(version: Version, shapes: ObjectShapes, old: Option<&Self>, number: u64) -> Self {
        let Version { survey, scenery } = &version;
        let track = &survey.track;
        let level_crossings: Vec<[f64; 2]> = scenery
            .objects
            .iter()
            .filter(|object| object.model.ends_with("level_crossing"))
            .map(|object| object.position)
            .collect();
        let same_track =
            old.filter(|old| Arc::ptr_eq(&old.version.survey.file, &version.survey.file));
        let builder = TrackBuilder::new(Arc::clone(&survey.file), Arc::clone(track), scenery);
        let known_supports = same_track.filter(|old| old.level_crossings == level_crossings);
        let mut placement = None;
        let (chords, signal_feet) = match same_track {
            Some(old) => (Arc::clone(&old.chords), Arc::clone(&old.signal_feet)),
            None => {
                let placed = placement.insert(place_signals(track));
                (
                    Arc::new(TrackChords::new(track)),
                    Arc::new(std::mem::take(&mut placed.feet)),
                )
            }
        };
        let same_buildings =
            old.filter(|old| are_same(&old.version.scenery.buildings, &version.scenery.buildings));
        let building_areas = match same_buildings {
            Some(old) => Arc::clone(&old.building_areas),
            None => Arc::new(BuildingAreas::new(scenery)),
        };
        let supports = match known_supports {
            Some(old) => Arc::clone(&old.supports),
            None => {
                let placement = placement.unwrap_or_else(|| place_signals(track));
                let supports = builder.place_supports(placement.sight_lines);
                Arc::new(
                    supports
                        .into_iter()
                        .map(|supported| (supported.id, supported))
                        .collect(),
                )
            }
        };

        let segment_hashes: BTreeMap<SegmentId, u64> = survey
            .file
            .segments
            .iter()
            .map(|segment| (segment.id, hash_of(segment)))
            .collect();
        let mut parts = BTreeMap::new();
        for (segment, geometry) in track.segments() {
            let Some(supported) = supports.get(&segment) else {
                continue;
            };
            let length = geometry.length();
            for block in 0..block_count(length) {
                let range = block_range(length, block);
                let step_count = ((range.end - range.start) / BOUNDS_STEP).ceil().max(1.0);
                let places = (0..=step_count as usize).map(|step| {
                    let share = step as f64 / step_count;
                    let distance = range.start + (range.end - range.start) * share;
                    flat(geometry.pose_at(distance).position)
                });
                let part = Part {
                    key: (builder.block_key(supported, block, &segment_hashes), 0),
                    area: Area::around(places, 0.0),
                };
                parts.insert(TrackPart::Segment { segment, block }, part);
            }
        }

        let changed_areas: Vec<Area> = old.map_or_else(Vec::new, |old| {
            changes(&old.version.scenery, scenery, &shapes)
                .map(|(area, _)| area)
                .collect()
        });
        for platform in track.platforms() {
            let Some(area) = platform_area(survey, platform) else {
                continue;
            };
            let id = TrackPart::Platform(platform.id);
            let is_changed = changed_areas.iter().any(|changed| changed.overlaps(area));
            let stamp = old
                .and_then(|old| old.parts.get(&id))
                .filter(|_| !is_changed)
                .map_or(number, |known| known.key.1);
            let track_key = platform_key(
                survey,
                platform,
                area,
                &parts,
                &segment_hashes,
                &signal_feet,
            );
            let part = Part {
                key: (track_key, stamp),
                area,
            };
            parts.insert(id, part);
        }

        Self {
            version,
            shapes,
            parts,
            supports,
            level_crossings,
            chords,
            building_areas,
            signal_feet,
        }
    }

    /// From the place to the nearest point of the area of the part.
    fn distance(&self, part: TrackPart, place: DVec2) -> f64 {
        self.parts
            .get(&part)
            .map_or(f64::INFINITY, |known| known.area.distance(place))
    }

    fn build(&self, part: TrackPart) -> (TrackMeshes, Vec<PlacedPiece>) {
        let Version { survey, scenery } = &self.version;
        let track = &survey.track;
        match part {
            TrackPart::Segment { segment, block } => {
                let builder =
                    TrackBuilder::new(Arc::clone(&survey.file), Arc::clone(track), scenery);
                let meshes = self
                    .supports
                    .get(&segment)
                    .map(|supported| builder.build_block(supported, block));
                (meshes.unwrap_or_default(), Vec::new())
            }
            TrackPart::Platform(id) => {
                let Some(platform) = track.platform(id) else {
                    return Default::default();
                };
                let meshes = build_platform(track, &self.chords, platform);
                let meshes = TrackMeshes {
                    equipment: meshes.into_iter().filter_map(PreparedMesh::new).collect(),
                    ..TrackMeshes::default()
                };
                let pieces = place_pieces(
                    track,
                    &self.chords,
                    platform,
                    scenery,
                    &self.building_areas,
                    &self.shapes,
                    &self.signal_feet,
                );
                (meshes, pieces)
            }
        }
    }
}

/// Nothing without its segment.
fn platform_area(survey: &Survey, platform: &Platform) -> Option<Area> {
    survey.track.segment(platform.segment)?;
    let samples = survey.samples(
        platform.segment,
        platform.start_distance,
        platform.end_distance,
        20.0,
    );
    let places = samples.map(|sample| flat(sample.pose.position));
    Some(Area::around(places, PLATFORM_SURROUNDINGS))
}

/// What the meshes and the furniture of a platform depend on in the track.
fn platform_key(
    survey: &Survey,
    platform: &Platform,
    area: Area,
    blocks: &BTreeMap<TrackPart, Part>,
    segment_hashes: &BTreeMap<SegmentId, u64>,
    signal_feet: &[DVec3],
) -> u64 {
    let platforms = survey.track.platforms();
    let mut hasher = DefaultHasher::new();
    hash_of(platform).hash(&mut hasher);
    for (part, known) in blocks {
        let TrackPart::Segment { segment, .. } = part else {
            continue;
        };
        if !known.area.overlaps(area) {
            continue;
        }
        segment_hashes.get(segment).hash(&mut hasher);
        for other in platforms.iter().filter(|other| other.segment == *segment) {
            hash_of(other).hash(&mut hasher);
        }
    }
    let is_first_of_station = !platforms.iter().any(|other| {
        other.id < platform.id && other.is_furnished && other.station == platform.station
    });
    is_first_of_station.hash(&mut hasher);
    for foot in signal_feet {
        if area.distance(flat(*foot)) == 0.0 {
            hash_of(foot).hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn fingerprint(meshes: &TrackMeshes) -> u64 {
    let mut hasher = DefaultHasher::new();
    meshes.hash(&mut hasher);
    hasher.finish()
}

struct BuiltPart {
    part: TrackPart,
    order: u64,
    /// Nothing when its thread failed.
    content: Option<BuiltContent>,
}

struct BuiltContent {
    fingerprint: u64,
    meshes: TrackMeshes,
    /// Of a platform.
    pieces: Vec<PlacedPiece>,
}

/// Threads stop by themselves when this is dropped.
struct Workers {
    queue: Arc<Queue>,
    results: mpsc::Receiver<BuiltPart>,
}

struct Queue {
    waiting: Mutex<Waiting>,
    has_jobs: Condvar,
}

struct Waiting {
    jobs: BTreeMap<TrackPart, (u64, Arc<Prepared>)>,
    /// As x and z in the world.
    focus: DVec2,
    is_closed: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for the nearest job. Nothing once the queue is closed.
    fn take(&self) -> Option<(TrackPart, u64, Arc<Prepared>)> {
        let mut waiting = self.lock();
        loop {
            if waiting.is_closed {
                return None;
            }
            let focus = waiting.focus;
            let nearest = waiting
                .jobs
                .iter()
                .map(|(part, (_, prepared))| (*part, prepared.distance(*part, focus)))
                .min_by(|(_, first), (_, second)| first.total_cmp(second));
            if let Some((part, _)) = nearest
                && let Some((order, prepared)) = waiting.jobs.remove(&part)
            {
                return Some((part, order, prepared));
            }
            waiting = self
                .has_jobs
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Workers {
    fn start(focus: DVec2) -> Self {
        let queue = Arc::new(Queue {
            waiting: Mutex::new(Waiting {
                jobs: BTreeMap::new(),
                focus,
                is_closed: false,
            }),
            has_jobs: Condvar::new(),
        });
        let (sender, results) = mpsc::channel();
        for _ in 0..loading_thread_count() {
            let (queue, sender) = (Arc::clone(&queue), sender.clone());
            thread::spawn(move || {
                give_way();
                while let Some((part, order, prepared)) = queue.take() {
                    let content = panic::catch_unwind(AssertUnwindSafe(|| {
                        let (meshes, pieces) = prepared.build(part);
                        BuiltContent {
                            fingerprint: fingerprint(&meshes),
                            meshes,
                            pieces,
                        }
                    }))
                    .ok();
                    if content.is_none() {
                        log::error!("{part:?} is not up to date");
                    }
                    let built = BuiltPart {
                        part,
                        order,
                        content,
                    };
                    if sender.send(built).is_err() {
                        break;
                    }
                }
            });
        }
        Self { queue, results }
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        let mut waiting = self.queue.lock();
        waiting.is_closed = true;
        waiting.jobs.clear();
        drop(waiting);
        self.queue.has_jobs.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use railer_sim::format::scenery::SceneryId;
    use railer_sim::format::track::TrackFile;

    use super::super::test_support::sample_content;
    use super::*;
    use railer_scenery::track_mesh::TrackBlocks;

    fn keys(prepared: &Prepared) -> BTreeMap<TrackPart, PartKey> {
        let parts = prepared.parts.iter();
        parts.map(|(part, known)| (*part, known.key)).collect()
    }

    #[test]
    fn only_the_parts_that_changed_are_built_again() {
        let content = sample_content("Test");
        let version_of = |track: TrackFile, scenery: SceneryFile| Version {
            survey: Arc::new(Survey::new(&Arc::new(track)).unwrap()),
            scenery: Arc::new(scenery),
        };
        let shapes = ObjectShapes::default();
        let (track, scenery) = (content.track.as_ref(), content.scenery.as_ref());
        let before = version_of(track.clone(), scenery.clone());
        let first = Prepared::new(before.clone(), shapes.clone(), None, 1);
        assert_eq!(first.parts.len(), 9, "5 segments and 4 platforms");
        // The game builds the same, without threads.
        let survey = &before.survey;
        let sight_lines = place_signals(&survey.track).sight_lines;
        let blocks = TrackBlocks::new(
            Arc::clone(&survey.file),
            Arc::clone(&survey.track),
            &before.scenery,
            sight_lines,
        );
        assert_eq!(blocks.blocks().count(), 5);
        for (part, _) in blocks.blocks() {
            let (built, same) = (first.build(part).0, blocks.build(part));
            assert_eq!(fingerprint(&built), fingerprint(&same), "{part:?}");
        }

        let mut far = scenery.clone();
        let mut building = far.buildings[0].as_ref().clone();
        building.id = SceneryId(100);
        building.footprint = vec![[50_000.0, 0.0], [50_010.0, 0.0], [50_010.0, 10.0]];
        far.buildings.push(Arc::new(building));
        let far = Version {
            survey: Arc::clone(&before.survey),
            scenery: Arc::new(far),
        };
        let drawing = TrackDrawing {
            prepared: Some(Arc::new(Prepared::new(
                before.clone(),
                shapes.clone(),
                None,
                1,
            ))),
            ..TrackDrawing::default()
        };
        assert!(!drawing.concerns_track(&before.scenery, &far.scenery, &shapes));
        let same = Prepared::new(far, shapes.clone(), Some(&first), 2);
        assert_eq!(keys(&same), keys(&first));

        let mut moved = track.clone();
        moved.segments[0].start.east += 1.0;
        let moved = version_of(moved, scenery.clone());
        let second = Prepared::new(moved, shapes, Some(&first), 3);
        let is_new = |part: TrackPart| second.parts[&part].key != first.parts[&part].key;
        let block = |segment| TrackPart::Segment {
            segment: SegmentId(segment),
            block: 0,
        };
        assert!(is_new(block(1)));
        assert!(is_new(TrackPart::Platform(PlatformId(1))));
        assert!(!is_new(block(5)));
    }
}
