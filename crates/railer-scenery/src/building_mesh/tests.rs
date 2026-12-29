use std::collections::HashMap;

use railer_sim::format::scenery::SceneryId;
use railer_sim::format::track::TrackFile;
use serde::Deserialize;

use super::footprint::signed_area;
use super::*;

fn build_building_meshes(
    buildings: &[Arc<GeneratedBuilding>],
    track: &Track,
    ground_height: impl Fn(f64, f64) -> Option<f64>,
) -> Vec<StaticMesh> {
    let points = track_points(track);
    build_some_buildings(buildings, buildings.len(), &points, true, ground_height)
}

#[derive(Deserialize)]
struct SourceBuilding {
    identifier: String,
    usage: String,
    height: f64,
    rings: Vec<Vec<[f64; 2]>>,
}

fn generated(id: u32, rings: &[Vec<[f64; 2]>], height: f64, usage: &str) -> Arc<GeneratedBuilding> {
    Arc::new(GeneratedBuilding {
        id: SceneryId(id),
        footprint: rings[0].clone(),
        holes: rings[1..].to_vec(),
        height,
        usage: Some(usage.to_owned()),
        source: None,
        is_edited: false,
    })
}

/// A straight track along north, starting at the given place.
fn track_at(east: f64, north: f64) -> Track {
    let text = format!(
        "(
            version: 1,
            segments: [(
                id: 1,
                start: (east: {east}, north: {north}, height: 5, heading_degrees: 0),
                layout: [Straight(length: 100)],
                profile: [Gradient(length: 100, per_mille: 0)],
            )],
            nodes: [(id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1)))],
        )"
    );
    let file: TrackFile = railer_sim::format::parse(&text).unwrap();
    Track::new(&file).unwrap()
}

/// A C-shaped outline, which turns counter-clockwise, and its clockwise courtyard.
fn courtyard_rings() -> Vec<Vec<[f64; 2]>> {
    vec![
        vec![
            [0.0, 0.0],
            [30.0, 0.0],
            [30.0, 8.0],
            [14.0, 8.0],
            [14.0, 16.0],
            [30.0, 16.0],
            [30.0, 24.0],
            [0.0, 24.0],
        ],
        vec![[4.0, 9.0], [4.0, 15.0], [10.0, 15.0], [10.0, 9.0]],
    ]
}

fn triangles(mesh: &StaticMesh) -> impl Iterator<Item = [DVec3; 3]> {
    mesh.indices.as_chunks::<3>().0.iter().map(|corners| {
        [0, 1, 2].map(|corner| {
            let vertex = &mesh.vertices[corners[corner] as usize];
            DVec3::from_array(vertex.position.map(f64::from)) + mesh.origin
        })
    })
}

fn assert_triangles_face_their_normals(mesh: &StaticMesh, name: &str) {
    for (corners, indices) in triangles(mesh).zip(mesh.indices.as_chunks::<3>().0) {
        assert!(corners.iter().all(|corner| corner.is_finite()), "{name}");
        let area_normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let vertex_normal = mesh.vertices[indices[0] as usize].normal;
        let agreement = area_normal.dot(DVec3::from_array(vertex_normal.map(f64::from)));
        let double_area = area_normal.length();
        // Slivers are too thin for their direction to be known. Small pieces under the eaves are
        // twisted, but must still be visible from their own side.
        let least_agreement = if double_area < 0.1 { 0.0 } else { 0.7 };
        assert!(
            double_area < 0.01 || agreement > least_agreement * double_area,
            "{name}: a triangle faces the wrong way"
        );
    }
}

#[test]
fn walls_are_closed_and_face_outwards_whatever_the_winding() {
    const GROUND: f64 = 3.0;
    const BOTTOM: f64 = GROUND - FOUNDATION_DEPTH;
    for is_reversed in [false, true] {
        let mut rings = courtyard_rings();
        if is_reversed {
            for ring in &mut rings {
                ring.reverse();
            }
        }
        // Far from the track, so without openings: a plain box with a courtyard.
        let building = generated(1, &rings, 10.0, "Résidentiel");
        let meshes =
            build_building_meshes(&[building], &track_at(5000.0, 0.0), |_, _| Some(GROUND));
        assert_eq!(meshes.len(), 1);

        let key = |corner: DVec3| {
            corner
                .to_array()
                .map(|value| (value * 100.0).round() as i64)
        };
        let mut edge_balance: HashMap<[[i64; 3]; 2], i32> = HashMap::new();
        let mut volume = 0.0;
        for corners in triangles(&meshes[0]) {
            volume += corners[0].dot(corners[1].cross(corners[2])) / 6.0;
            for (start, end) in edges_of(&corners) {
                let is_underside = start.y.max(end.y) < BOTTOM + 0.1;
                if !is_underside {
                    *edge_balance.entry([key(start), key(end)]).or_default() += 1;
                    *edge_balance.entry([key(end), key(start)]).or_default() -= 1;
                }
            }
        }
        assert!(edge_balance.values().all(|balance| *balance == 0));
        // The divergence theorem, without the share of the open underside.
        let area = 30.0 * 24.0 - 16.0 * 8.0 - 36.0;
        let top = GROUND + 10.0 + PARAPET_HEIGHT;
        let expected_volume = area * (top - BOTTOM) + area * BOTTOM / 3.0;
        assert!((volume - expected_volume).abs() < 1.0, "{volume}");
    }
}

#[test]
fn an_l_shaped_house_gets_two_wings_that_cover_it() {
    let outline = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 7.0),
        (6.0, 7.0),
        (6.0, 13.0),
        (0.0, 13.0),
    ]
    .map(DVec2::from);
    let wings = split_into_wings(&outline);
    assert_eq!(wings.len(), 2);
    let areas: Vec<f64> = wings
        .iter()
        .map(|wing| signed_area(&wing.outline))
        .collect();
    assert!((areas[0] - 98.0).abs() < 1e-6 && (areas[1] - 36.0).abs() < 1e-6);
    assert_eq!(wings[1].is_cut, [false, false, false, true]);
}

#[test]
fn buildings_of_frontignan_give_sound_and_stable_meshes() {
    let sources: Vec<SourceBuilding> =
        serde_json::from_str(include_str!("fixtures/frontignan.json")).unwrap();
    let track = track_at(761_461.0, 6_260_900.0);
    let ground =
        |east: f64, north: f64| Some(4.0 + 0.02 * (east - 761_450.0) + (north * 0.1).sin());
    let buildings: Vec<Arc<GeneratedBuilding>> = sources
        .iter()
        .enumerate()
        .map(|(index, source)| generated(index as u32, &source.rings, source.height, &source.usage))
        .collect();

    for (source, building) in sources.iter().zip(&buildings) {
        let meshes = build_building_meshes(std::slice::from_ref(building), &track, ground);
        let name = &source.identifier;
        assert_eq!(meshes.len(), 1, "{name}");
        assert!(meshes[0].indices.len() >= 3 * 10, "{name}");
        assert_triangles_face_their_normals(&meshes[0], name);
    }

    let meshes = build_building_meshes(&buildings, &track, ground);
    let again = build_building_meshes(&buildings, &track, ground);
    for mesh in &meshes {
        assert_triangles_face_their_normals(mesh, "together");
    }
    let triangle_count: usize = meshes.iter().map(|mesh| mesh.indices.len() / 3).sum();
    assert!(triangle_count / buildings.len() < 700, "{triangle_count}");
    assert_eq!(meshes.len(), again.len());
    for (first, second) in meshes.iter().zip(&again) {
        assert_eq!(first.origin, second.origin);
        assert_eq!(first.indices, second.indices);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&first.vertices),
            bytemuck::cast_slice::<_, u8>(&second.vertices)
        );
    }
}
