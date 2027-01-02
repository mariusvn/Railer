//! Prepares the versions of a tile, on any thread: the ground, the buildings and the plants on it, and
//! the sky that is seen from there.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hasher};
use std::sync::Arc;
use std::time::Instant;

use glam::{DVec2, DVec3, Mat4, Vec2, Vec3, Vec3Swizzles};
use railer_sim::format::scenery::GeneratedBuilding;
use railer_sim::format::track::{StructureKind, TrackFile};
use railer_sim::track::Track;

use super::cache::RouteCache;
use super::plan::horizontal;
use super::workers::Job;
use crate::scenery_objects::{LoadedObject, object_instance};
use railer_renderer::{PlantUploader, PlantedTile, TileUploader, UploadBudget, UploadedTile};
use railer_scenery::building_mesh::{self, TRACK_POINT_SPACING};
use railer_scenery::mesh::{PreparedMesh, StaticMesh};
use railer_scenery::sky_visibility::{
    DarkArea, SKY_CELLS_PER_SIDE, SkyCell, SkyGrid, Tree, Triangle, TunnelPoint, compute_canopies,
    compute_cells,
};
use railer_scenery::terrain::{
    DisplayedTile, GroundTrack, LoadedTile, TILE_SIZE, Terrain, TerrainLayers, TerrainSource,
    TileCoordinates, finest_level,
};
use railer_scenery::vegetation::{GroundPhoto, HEIGHT_STEPS, Planter, TileGrass, TilePlants};

/// To be increased when the sky visibility is computed or stored in another way.
const SKY_VERSION: u64 = 3;
/// Metres around a tile, or around what hides the sky, where other things can hide it too.
const SKY_REACH: f64 = 60.0;
/// Metres around a tile where a building can share a wall with one of the tile.
const NEIGHBOUR_REACH: f64 = 60.0;
const TUNNEL_POINT_SPACING: f64 = 2.0;
/// Between two of the `track_points`, so that no dark place is missed.
const STEPS_BETWEEN_TRACK_POINTS: u32 = 10;
/// Metres of paved ground around a structure.
const PAVED_MARGIN: f32 = 5.0;

/// What the tiles of a route are made from.
pub struct TileSource {
    pub terrain: TerrainSource,
    pub terrain_layers: Arc<TerrainLayers>,
    pub ground_track: GroundTrack,
    pub track_points: Vec<DVec3>,
    pub buildings: BTreeMap<TileCoordinates, Vec<Arc<GeneratedBuilding>>>,
    pub planter: Planter,
    pub objects: Vec<LoadedObject>,
    /// At the top of the rails, with the metres to the nearest portal.
    pub tunnels: Vec<(DVec3, f64)>,
    pub cache: RouteCache,
    pub uploader: TileUploader,
    pub plant_uploader: PlantUploader,
    pub budget: Arc<UploadBudget>,
}

#[derive(Clone, Copy)]
pub struct TileRequest {
    pub tile: TileCoordinates,
    /// The version that stays in memory for the whole route.
    pub needs_distant: bool,
    pub needs_details: bool,
}

impl Job for TileRequest {
    type Key = TileCoordinates;

    fn key(&self) -> TileCoordinates {
        self.tile
    }
}

pub struct TileVersion {
    pub is_detailed: bool,
    /// Already on the graphics card.
    pub ground: UploadedTile,
    pub displayed: DisplayedTile,
    pub buildings: Vec<PreparedMesh>,
    /// Already on the graphics card. Only the tall ones in a distant version.
    pub plants: PlantedTile,
    /// Nothing far from the tracks, and for a distant version.
    pub grass: Option<Arc<TileGrass>>,
    /// Nothing where the sky is open everywhere, and for a distant version.
    pub sky: Option<SkyGrid>,
}

/// By tile. A building belongs to the tile of its first corner.
pub fn share_buildings(
    buildings: &[Arc<GeneratedBuilding>],
) -> BTreeMap<TileCoordinates, Vec<Arc<GeneratedBuilding>>> {
    let mut shared: BTreeMap<TileCoordinates, Vec<Arc<GeneratedBuilding>>> = BTreeMap::new();
    for building in buildings {
        shared
            .entry(TileCoordinates::containing(building_place(building)))
            .or_default()
            .push(Arc::clone(building));
    }
    shared
}

/// The buildings of the tile, then those of its neighbours that can share a wall with them, and how
/// many the first ones are.
pub fn buildings_around(
    shared: &BTreeMap<TileCoordinates, Vec<Arc<GeneratedBuilding>>>,
    tile: TileCoordinates,
) -> (Vec<Arc<GeneratedBuilding>>, usize) {
    let Some(own_buildings) = shared.get(&tile) else {
        return (Vec::new(), 0);
    };
    let mut buildings = own_buildings.clone();
    for south in tile.south - 1..=tile.south + 1 {
        for east in tile.east - 1..=tile.east + 1 {
            let neighbour = TileCoordinates { east, south };
            if neighbour == tile {
                continue;
            }
            let near_buildings = shared.get(&neighbour).into_iter().flatten();
            buildings.extend(
                near_buildings
                    .filter(|building| tile.distance_to(building_place(building)) < NEIGHBOUR_REACH)
                    .cloned(),
            );
        }
    }
    (buildings, own_buildings.len())
}

/// Metres of wall below the ground, for one that slopes.
const WALL_FOOT: f64 = 1.0;

/// Nothing for a building around the place: whoever got inside can walk out.
pub fn add_walls_near(
    building: &GeneratedBuilding,
    terrain: &Terrain,
    place: DVec3,
    reach: f64,
    solids: &mut Vec<[DVec3; 3]>,
) {
    let point = DVec2::new(place.x, place.z);
    let corners: Vec<DVec2> = building
        .footprint
        .iter()
        .map(|&[east, north]| DVec2::new(east, -north))
        .collect();
    let edges = || {
        let next = corners.iter().cycle().skip(1);
        corners.iter().copied().zip(next.copied())
    };
    let crossing_count = edges()
        .filter(|(start, end)| {
            (start.y > point.y) != (end.y > point.y)
                && point.x < start.x + (point.y - start.y) / (end.y - start.y) * (end.x - start.x)
        })
        .count();
    if crossing_count % 2 == 1 {
        return;
    }
    for (start, end) in edges() {
        let is_near =
            start.min(end).cmple(point + reach).all() && start.max(end).cmpge(point - reach).all();
        let ground = |corner: DVec2| terrain.ground_height(corner.x, -corner.y);
        if let (true, Some(start_ground), Some(end_ground)) = (is_near, ground(start), ground(end))
        {
            let at = |corner: DVec2, height: f64| DVec3::new(corner.x, height, corner.y);
            let foot = start_ground.min(end_ground) - WALL_FOOT;
            let top = start_ground.max(end_ground) + building.height;
            let [low_start, low_end] = [at(start, foot), at(end, foot)];
            let [high_start, high_end] = [at(start, top), at(end, top)];
            solids.push([low_start, low_end, high_end]);
            solids.push([low_start, high_end, high_start]);
        }
    }
}

/// As x and z in the world.
fn building_place(building: &GeneratedBuilding) -> DVec2 {
    let [east, north] = building.footprint[0];
    DVec2::new(east, -north)
}

/// The ground that a structure and its surroundings cover, as x and z in the world. Nothing for a
/// bridge, which goes over the ground.
// shortcut: bridges are known from the name of their model. Say it in the format of the scenery when
// another structure must keep its natural ground.
pub fn paved_outline(LoadedObject { object, shape }: &LoadedObject) -> Option<Vec<DVec2>> {
    const UNPAVED: [&str; 4] = ["bridge", "crossing", "mast", "tank"];
    if object.structure.is_some() || UNPAVED.iter().any(|kind| object.model.ends_with(kind)) {
        return None;
    }
    let instance = object_instance(object, shape, |_| 0.0);
    let [west, _, north] = shape.minimum;
    let [east, _, south] = shape.maximum;
    let (west, east) = (west - PAVED_MARGIN, east + PAVED_MARGIN);
    let (north, south) = (north - PAVED_MARGIN, south + PAVED_MARGIN);
    let corners = [(west, north), (east, north), (east, south), (west, south)];
    Some(
        corners
            .map(|(x, z)| {
                let corner = instance.orientation * Vec3::new(x, 0.0, z);
                horizontal(instance.position + corner.as_dvec3())
            })
            .to_vec(),
    )
}

pub fn list_tunnel_points(
    file: &TrackFile,
    track: &Track,
    ground_track: &GroundTrack,
) -> Vec<(DVec3, f64)> {
    let mut points = Vec::new();
    for structure in &file.structures {
        let Some(segment) = track.segment(structure.segment) else {
            continue;
        };
        if structure.kind != StructureKind::Tunnel {
            continue;
        }
        let length = structure.end_distance - structure.start_distance;
        for step in 0..=(length / TUNNEL_POINT_SPACING) as usize {
            let distance = structure.start_distance + step as f64 * TUNNEL_POINT_SPACING;
            let position = segment.pose_at(distance).position;
            let distance_to_portal = ground_track
                .openings()
                .iter()
                .map(|opening| opening.position.distance(horizontal(position)))
                .fold(f64::INFINITY, f64::min);
            points.push((position, distance_to_portal));
        }
    }
    points
}

/// Of the nearest place of the tile. `position` is x and z in the world.
fn height_at(tile: &DisplayedTile, position: DVec2) -> f64 {
    let corner = tile.coordinates.corner();
    let place = position.clamp(corner, corner + TILE_SIZE);
    tile.height_at(finest_level(tile.intervals), place)
        .unwrap_or(tile.base)
}

impl TileSource {
    /// The distant version comes first.
    pub fn prepare(&self, request: TileRequest) -> anyhow::Result<Vec<TileVersion>> {
        let mut loaded =
            self.terrain
                .load(request.tile, &self.ground_track, &self.terrain_layers)?;
        // The trees are the same in both versions, or they would jump when the details arrive.
        let photo = loaded.textures.image.as_ref();
        let photo = photo.map(|image| Arc::new(GroundPhoto::new(image)));
        let plants = self.planter.plant(&loaded.displayed, photo);
        let mut versions = Vec::new();
        if request.needs_distant {
            for place in &loaded.earthworks {
                log::warn!(
                    "segment {} from {:.0} to {:.0} m: the platform is {:+.1} m from the natural ground",
                    place.segment.0,
                    place.start_distance,
                    place.end_distance,
                    place.height
                );
            }
            versions.push(self.build_version(loaded.distant(), plants.tall_only(), false));
        }
        if request.needs_details {
            if let Some(grass) = &plants.grass {
                grass.prepare();
            }
            loaded
                .textures
                .set_town_shares(&self.planter.town_shares(request.tile));
            if let Some(grass) = &plants.grass {
                loaded.textures.set_ground_shares(grass.ground_shares());
                loaded
                    .textures
                    .set_ground_materials(grass.ground_materials());
            }
            versions.push(self.build_version(loaded, plants, true));
        }
        Ok(versions)
    }

    fn build_version(
        &self,
        mut tile: LoadedTile,
        mut plants: TilePlants,
        is_detailed: bool,
    ) -> TileVersion {
        let buildings = self.build_buildings(&tile.displayed, is_detailed);
        let sky = if is_detailed {
            self.find_sky(&tile.displayed, &buildings, &plants)
        } else {
            None
        };
        if let Some(image) = &mut tile.textures.image {
            image.encode();
        }
        TileVersion {
            is_detailed,
            ground: self.uploader.upload(&tile, u64::MAX, Some(&self.budget)),
            displayed: tile.displayed,
            grass: plants.grass.take(),
            plants: self.plant_uploader.upload(plants, Some(&self.budget)),
            buildings: buildings
                .into_iter()
                .filter_map(PreparedMesh::new)
                .collect(),
            sky,
        }
    }

    fn build_buildings(&self, ground: &DisplayedTile, are_detailed: bool) -> Vec<StaticMesh> {
        let tile = ground.coordinates;
        let (buildings, own_count) = buildings_around(&self.buildings, tile);
        if own_count == 0 {
            return Vec::new();
        }
        building_mesh::build_some_buildings(
            &buildings,
            own_count,
            &self.track_points,
            are_detailed,
            |east, north| Some(height_at(ground, DVec2::new(east, -north))),
        )
    }

    /// Of a detailed tile.
    fn find_sky(
        &self,
        ground: &DisplayedTile,
        buildings: &[StaticMesh],
        plants: &TilePlants,
    ) -> Option<SkyGrid> {
        let trees: Vec<Tree> = plants
            .cells
            .iter()
            .flat_map(|cell| &plants.instances[cell.tall.start as usize..cell.tall.end as usize])
            .filter_map(|plant| {
                let crown = self.plant_uploader.crown(plant.variant)?;
                let scale = plant.scale();
                let foot = f32::from(plant.height) / HEIGHT_STEPS as f32;
                Some(Tree {
                    place: plant.position().as_vec2(),
                    bottom: foot + crown.bottom * scale,
                    top: foot + crown.top * scale,
                    radius: crown.radius * scale,
                })
            })
            .collect();
        let cells = self.find_roofs(ground, buildings);
        let canopies = compute_canopies(&trees);
        (!cells.is_empty() || !canopies.is_empty()).then_some(SkyGrid {
            base: ground.base,
            dark_area: DarkArea::around(&cells),
            cells,
            canopies,
        })
    }

    /// From the cache when nothing changed. Empty where no roof hides the sky.
    fn find_roofs(&self, ground: &DisplayedTile, buildings: &[StaticMesh]) -> Vec<SkyCell> {
        let tile = ground.coordinates;
        let corner = DVec3::new(tile.corner().x, ground.base, tile.corner().y);
        let mut triangles = self.object_triangles(ground, corner);
        let tunnels: Vec<TunnelPoint> = self
            .tunnels
            .iter()
            .filter(|(position, _)| tile.distance_to(horizontal(*position)) < SKY_REACH)
            .map(|(position, distance_to_portal)| TunnelPoint {
                rail: (*position - corner).as_vec3(),
                distance_to_portal: *distance_to_portal as f32,
            })
            .collect();
        if triangles.is_empty() && tunnels.is_empty() {
            return Vec::new();
        }
        let cover_count = triangles.len();
        let corners = || triangles.iter().flatten().map(|corner| corner.xz());
        let low = corners().fold(Vec2::INFINITY, Vec2::min) - SKY_REACH as f32;
        let high = corners().fold(Vec2::NEG_INFINITY, Vec2::max) + SKY_REACH as f32;
        triangles.extend(
            buildings
                .iter()
                .flat_map(|mesh| mesh_triangles(mesh, corner))
                .filter(|[first, ..]| first.xz().cmpge(low).all() && first.xz().cmple(high).all()),
        );

        let tracks: Vec<Vec2> = self
            .track_points
            .windows(2)
            .filter(|pair| tile.distance_to(horizontal(pair[0])) < TRACK_POINT_SPACING)
            .filter(|pair| pair[0].distance(pair[1]) < TRACK_POINT_SPACING + 1.0)
            .flat_map(|pair| {
                (0..STEPS_BETWEEN_TRACK_POINTS).map(move |step| {
                    let share = f64::from(step) / f64::from(STEPS_BETWEEN_TRACK_POINTS);
                    (pair[0].lerp(pair[1], share) - corner).as_vec3().xz()
                })
            })
            .collect();

        let mut hasher = DefaultHasher::new();
        hasher.write_u64(SKY_VERSION);
        hasher.write(bytemuck::cast_slice(&tracks));
        hasher.write(bytemuck::cast_slice(&triangles));
        hasher.write(bytemuck::cast_slice(&ground.heights));
        for TunnelPoint {
            rail,
            distance_to_portal,
        } in &tunnels
        {
            hasher.write(bytemuck::bytes_of(&rail.extend(*distance_to_portal)));
        }
        let name = format!("sky_{}_{}.bin", tile.east, tile.south);
        let bytes = self.cache.read_or_compute(&name, hasher.finish(), || {
            let start = Instant::now();
            let cells = compute_cells(triangles, cover_count, &tunnels, &tracks, |position| {
                let place = tile.corner() + position.as_dvec2();
                (height_at(ground, place) - ground.base) as f32
            });
            log::info!(
                "sky visibility of tile {} {} computed in {:.0} ms",
                tile.east,
                tile.south,
                start.elapsed().as_secs_f64() * 1000.0
            );
            bytemuck::cast_slice(&cells.unwrap_or_default()).to_vec()
        });
        let mut cells: Vec<SkyCell> = bytemuck::pod_collect_to_vec(&bytes);
        if cells.len() != SKY_CELLS_PER_SIDE * SKY_CELLS_PER_SIDE {
            cells.clear();
        }
        cells
    }

    /// Of the models that can hide the sky above this tile, from `corner`.
    fn object_triangles(&self, ground: &DisplayedTile, corner: DVec3) -> Vec<Triangle> {
        let mut triangles = Vec::new();
        for LoadedObject { object, shape } in &self.objects {
            let instance = object_instance(object, shape, |position| {
                height_at(ground, DVec2::new(position.x, -position.y))
            });
            let distance = ground
                .coordinates
                .distance_to(horizontal(instance.position));
            if distance > shape.radius + SKY_REACH {
                continue;
            }
            let transform = Mat4::from_rotation_translation(
                instance.orientation,
                (instance.position - corner).as_vec3(),
            );
            triangles.extend(
                shape
                    .triangles
                    .iter()
                    .map(|triangle| triangle.map(|corner| transform.transform_point3(corner))),
            );
        }
        triangles
    }
}

fn mesh_triangles(mesh: &StaticMesh, corner: DVec3) -> impl Iterator<Item = Triangle> {
    let origin = (mesh.origin - corner).as_vec3();
    mesh.indices.as_chunks::<3>().0.iter().map(move |indices| {
        indices.map(|index| origin + Vec3::from(mesh.vertices[index as usize].position))
    })
}
