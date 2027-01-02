//! For the tests of this crate and of the interface of the editor.

use std::ops::Deref;
use std::path::Path;
use std::sync::Arc;

use railer_sim::format::route::RouteFile;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::{
    SegmentId, Sign, SignId, SignKind, Signal, SignalId, SignalKind, SignalMount, TrackFile,
    TravelDirection,
};
use railer_sim::format::yard::YardFile;
use railer_sim::format::{parse, read_file};

use super::Editor;
use super::document::RouteContent;
use super::storage::{self, KnownFiles, RouteFiles, RouteFolders};
use super::workspace::Workspace;

const SCENERY: &str = r#"(
    version: 1,
    objects: [(
        id: 1,
        model: "structures/sete_station",
        position: (30.123456789, 200),
        height: Absolute(metres: 1.5),
        heading_degrees: 12.3,
    )],
    buildings: [(
        id: 2,
        footprint: [(20, 0), (30, 0), (30, 8), (20, 8)],
        height: 6.5,
        source: (source: "ign_buildings", feature: "BATIMENT1"),
    )],
    vegetation: [(
        id: 3,
        outline: [(-50, 0), (-20, 0), (-20, 90)],
        plants: ["reed", "tamarisk"],
        plants_per_hectare: 260,
    )],
    catenary: [(id: 4, segment: 1, start_distance: 20, end_distance: 280, masts: concrete)],
)"#;

/// The test route of the game, with some scenery, a signal and a sign.
pub(crate) fn sample_content(name: &str) -> RouteContent {
    let route = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes/test_route");
    let route_file: RouteFile = read_file(&route.join("route.ron")).unwrap();
    let mut track: TrackFile = read_file(&route.join("track.ron")).unwrap();
    track.signals = vec![Signal {
        id: SignalId(1),
        name: "C1".to_owned(),
        kind: SignalKind::ProtectedStop,
        segment: SegmentId(1),
        distance: 120.0,
        direction: TravelDirection::Forward,
        mount: SignalMount::Left,
        shows_reduced_speed: Some(30),
    }];
    track.signs = vec![Sign {
        id: SignId(1),
        kind: SignKind::SpeedAnnounced(60),
        segment: SegmentId(1),
        distance: 180.0,
        direction: TravelDirection::Backward,
        mount: SignalMount::Right,
    }];
    let scenery: SceneryFile = parse(SCENERY).unwrap();
    RouteContent {
        route: Arc::new(RouteFile {
            name: name.to_owned(),
            ..route_file
        }),
        track: Arc::new(track),
        scenery: Arc::new(scenery),
        yard: Arc::new(YardFile::empty()),
    }
}

/// Saves the sample route in these folders, then opens it.
pub fn open_sample_editor(folders: &TemporaryFolders) -> Editor {
    let content = sample_content("Test");
    let files = RouteFiles::new(&content, &Workspace::default()).unwrap();
    storage::save(folders, &files, &mut KnownFiles::none(), false).unwrap();
    Editor::open_in("test", RouteFolders::clone(folders), None).unwrap()
}

/// Removed at the end of the test.
pub struct TemporaryFolders {
    folders: RouteFolders,
    root: std::path::PathBuf,
}

impl TemporaryFolders {
    pub fn new(test_name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("railer_{test_name}_{}", std::process::id()));
        Self {
            folders: RouteFolders {
                route: root.join("route"),
                pack: root.join("pack"),
                backup: root.join("backup"),
                autosave: root.join("autosave"),
            },
            root,
        }
    }
}

impl Deref for TemporaryFolders {
    type Target = RouteFolders;

    fn deref(&self) -> &RouteFolders {
        &self.folders
    }
}

impl Drop for TemporaryFolders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
