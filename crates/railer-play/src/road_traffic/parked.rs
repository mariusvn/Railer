//! Cars left on the car parks near the track. They never move, and stay as they are for a whole trip.
//!
//! The data has the outline of the car parks but not their bays: rows of bays are laid along the longest
//! side, with lanes between them, wherever a whole bay fits.

use std::collections::BTreeMap;

use glam::{DMat3, DQuat, DVec2, DVec3, dvec2, dvec3};
use railer_scenery::terrain::{GroundSurface, PavedArea, Road};
use railer_scenery::vegetation::{bounds, contains, distance_to_line, edges};

use super::RoadGround;
use crate::dice::{between, roll, share};

/// Metres.
const BAY_LENGTH: f64 = 5.0;
const BAY_WIDTH: f64 = 2.5;
const LANE_WIDTH: f64 = 6.0;
/// Two rows of bays, nose to nose with those of the next lane.
const MODULE_WIDTH: f64 = 2.0 * BAY_LENGTH + LANE_WIDTH;
/// Square metres. Smaller areas are courtyards and pavements.
const SMALLEST_CAR_PARK: f64 = 180.0;
/// Metres from the edge of a road to a parked car, and from the axis of a track.
const ROAD_CLEARANCE: f64 = 0.8;
const TRACK_CLEARANCE: f64 = 4.0;
/// Metres from the axis of a track to the side of a platform, which is often paved like a car park: no car
/// park comes so near.
const PLATFORM_SIDE: f64 = 4.0;
/// Metres between two looks along the side of an area, and how many of them make a platform.
const SIDE_STEP: f64 = 3.0;
const PLATFORM_LOOKS: usize = 3;
/// Metres on each side of a cell.
const CELL_SIZE: f64 = 100.0;
/// Metres from the camera to which they are drawn.
const RANGE: f64 = 330.0;
/// Metres that the camera moves before they are chosen again.
const CHOICE_STEP: f64 = 12.0;
const SEED: u64 = 0x7061_726b;
/// Share of the bays that are taken, by night then by day.
const TAKEN_SHARES: [f64; 2] = [0.3, 0.68];

#[derive(Clone, Copy, Debug)]
pub struct Bay {
    /// x and z in the world, of its middle.
    pub middle: DVec2,
    /// Towards the nose of the car.
    pub direction: DVec2,
    seed: u64,
}

/// Where no car parks.
pub struct Railway<'a> {
    /// Whether a track has its axis this near to a place.
    pub is_track_near: &'a dyn Fn(DVec2, f64) -> bool,
    /// Outlines.
    pub platforms: &'a [Vec<DVec2>],
}

impl Railway<'_> {
    /// From the outline of an area.
    fn is_platform(&self, outline: &[DVec2]) -> bool {
        edges(outline)
            .flat_map(|(from, to)| {
                let count = (from.distance(to) / SIDE_STEP).ceil().max(1.0) as usize;
                (0..count).map(move |step| from.lerp(to, step as f64 / count as f64))
            })
            .filter(|place| (self.is_track_near)(*place, PLATFORM_SIDE))
            .nth(PLATFORM_LOOKS - 1)
            .is_some()
    }
}

/// Every bay near the track of a route, by cell.
#[derive(Default)]
pub struct CarParks {
    cells: BTreeMap<(i32, i32), Vec<Bay>>,
}

fn cell_of(place: DVec2) -> (i32, i32) {
    let cell = (place / CELL_SIZE).floor();
    (cell.x as i32, cell.y as i32)
}

fn surface_of(outline: &[DVec2]) -> f64 {
    let doubled: f64 = edges(outline).map(|(from, to)| from.perp_dot(to)).sum();
    doubled.abs() / 2.0
}

impl CarParks {
    /// `track_points` are places all along the tracks, and only what is within `reach` of them counts.
    pub fn new<'a>(
        areas: impl Iterator<Item = &'a PavedArea>,
        roads: &[&Road],
        railway: &Railway<'_>,
        track_points: &[DVec2],
        reach: f64,
    ) -> Self {
        let mut near_track: BTreeMap<(i32, i32), Vec<DVec2>> = BTreeMap::new();
        for point in track_points {
            near_track.entry(cell_of(*point)).or_default().push(*point);
        }
        let track_distance = |place: DVec2| {
            let (east, south) = cell_of(place);
            let cells = (reach / CELL_SIZE).ceil() as i32;
            (south - cells..=south + cells)
                .flat_map(|south| (east - cells..=east + cells).map(move |east| (east, south)))
                .filter_map(|cell| near_track.get(&cell))
                .flatten()
                .map(|point| point.distance(place))
                .fold(f64::INFINITY, f64::min)
        };
        let mut car_parks = Self::default();
        for area in areas {
            let is_for_cars = matches!(
                area.surface,
                GroundSurface::Asphalt | GroundSurface::OldAsphalt
            );
            let Some(outline) = area.rings.first().filter(|_| is_for_cars) else {
                continue;
            };
            if outline.len() < 3
                || surface_of(outline) < SMALLEST_CAR_PARK
                || track_distance(outline[0]) > reach
                || railway.is_platform(outline)
            {
                continue;
            }
            for bay in lay_bays(&area.rings, roads, railway.platforms) {
                if !(railway.is_track_near)(bay.middle, TRACK_CLEARANCE) {
                    car_parks
                        .cells
                        .entry(cell_of(bay.middle))
                        .or_default()
                        .push(bay);
                }
            }
        }
        car_parks
    }

    pub fn bay_count(&self) -> usize {
        self.cells.values().map(Vec::len).sum()
    }

    fn near(&self, place: DVec2, range: f64) -> impl Iterator<Item = (f64, &Bay)> {
        let (first, last) = (cell_of(place - range), cell_of(place + range));
        (first.1..=last.1)
            .flat_map(move |south| (first.0..=last.0).map(move |east| (east, south)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .map(move |bay| (bay.middle.distance(place), bay))
            .filter(move |(distance, _)| *distance < range)
    }
}

fn lay_bays(rings: &[Vec<DVec2>], roads: &[&Road], platforms: &[Vec<DVec2>]) -> Vec<Bay> {
    let outline = &rings[0];
    let longest = edges(outline)
        .map(|(from, to)| to - from)
        .max_by(|first, second| first.length_squared().total_cmp(&second.length_squared()));
    let Some(along) = longest.and_then(DVec2::try_normalize) else {
        return Vec::new();
    };
    let across = dvec2(-along.y, along.x);
    let turned: Vec<DVec2> = outline
        .iter()
        .map(|corner| dvec2(corner.dot(along), corner.dot(across)))
        .collect();
    let (low, high) = bounds(&turned);
    let (area_low, area_high) = bounds(outline);
    let margin = 15.0;
    let near_roads: Vec<&Road> = roads
        .iter()
        .copied()
        .filter(|road| {
            let (road_low, road_high) = bounds(&road.shape);
            road_high.cmpge(area_low - margin).all() && road_low.cmple(area_high + margin).all()
        })
        .collect();
    let near_platforms: Vec<&Vec<DVec2>> = platforms
        .iter()
        .filter(|platform| {
            let (low, high) = bounds(platform);
            high.cmpge(area_low).all() && low.cmple(area_high).all()
        })
        .collect();
    let is_free = |corners: &[DVec2; 5]| {
        corners.iter().all(|corner| {
            contains(outline, *corner)
                && !near_platforms
                    .iter()
                    .any(|platform| contains(platform, *corner))
                && !rings[1..].iter().any(|hole| contains(hole, *corner))
                && !near_roads.iter().any(|road| {
                    road.shape.windows(2).any(|ends| {
                        distance_to_line(*corner, ends[0], ends[1])
                            < road.width / 2.0 + ROAD_CLEARANCE
                    })
                })
        })
    };

    let mut bays = Vec::new();
    // Centred, for the edges to have the same room on both sides.
    let depth = high.y - low.y;
    let module_count = (depth / MODULE_WIDTH).floor().max(1.0);
    let first_row = low.y + ((depth - module_count * MODULE_WIDTH) / 2.0).max(0.2);
    let column_count = ((high.x - low.x) / BAY_WIDTH) as usize;
    let first_column = low.x + ((high.x - low.x) - column_count as f64 * BAY_WIDTH) / 2.0;
    for module in 0..module_count as usize {
        let module_start = first_row + module as f64 * MODULE_WIDTH;
        for (row_start, side) in [
            (module_start, -1.0),
            (module_start + BAY_LENGTH + LANE_WIDTH, 1.0),
        ] {
            for column in 0..column_count {
                let place = |right: f64, ahead: f64| {
                    along * (first_column + (column as f64 + right) * BAY_WIDTH)
                        + across * (row_start + ahead * BAY_LENGTH)
                };
                let corners = [
                    place(0.5, 0.5),
                    place(0.0, 0.0),
                    place(1.0, 0.0),
                    place(0.0, 1.0),
                    place(1.0, 1.0),
                ];
                if !is_free(&corners) {
                    continue;
                }
                let middle = corners[0];
                let seed = roll(&[
                    SEED,
                    (middle.x * 10.0).round() as i64 as u64,
                    (middle.y * 10.0).round() as i64 as u64,
                ]);
                // A few drivers reverse into their bay.
                let nose = if share(&[seed, 1]) < 0.2 { -side } else { side };
                bays.push(Bay {
                    middle,
                    direction: across * nose,
                    seed,
                });
            }
        }
    }
    bays
}

/// What a parked car looks like.
pub struct ParkedCar {
    pub id: u64,
    /// In the list of the models.
    pub kind: usize,
    /// Of the middle of the car, on the ground.
    pub middle: DVec3,
    /// From the axes of a car: X to its left, Y up, Z forward.
    pub orientation: DQuat,
}

/// Those around the camera.
#[derive(Default)]
pub struct ParkedCars {
    chosen_from: Option<DVec3>,
    pub cars: Vec<ParkedCar>,
}

impl ParkedCars {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// From other car parks. Those that are drawn stay until then.
    pub fn choose_again(&mut self) {
        self.chosen_from = None;
    }

    /// Chooses again once the camera has moved. `weights` are those of the models, `day_share` is 0 by
    /// night.
    pub fn update(
        &mut self,
        car_parks: &CarParks,
        camera: DVec3,
        (weights, most_cars): (&[u32], usize),
        (density, day_share): (f64, f64),
        ground: &impl RoadGround,
    ) {
        let is_near = |from: DVec3| from.distance(camera) < CHOICE_STEP;
        if self.chosen_from.is_some_and(is_near) {
            return;
        }
        let taken_share =
            TAKEN_SHARES[0] + (TAKEN_SHARES[1] - TAKEN_SHARES[0]) * day_share.clamp(0.0, 1.0);
        let mut bays: Vec<(f64, &Bay)> = car_parks
            .near(dvec2(camera.x, camera.z), RANGE)
            .filter(|(_, bay)| share(&[bay.seed, 2]) < taken_share * density.min(1.3))
            .collect();
        bays.sort_by(|(first, first_bay), (second, second_bay)| {
            first
                .total_cmp(second)
                .then(first_bay.seed.cmp(&second_bay.seed))
        });
        bays.truncate(most_cars);
        let mut is_complete = true;
        self.cars = bays
            .into_iter()
            .filter_map(|(_, bay)| {
                let car = park(bay, weights, ground);
                is_complete &= car.is_some();
                car
            })
            .collect();
        // The ground of some of them is not loaded yet.
        self.chosen_from = is_complete.then_some(camera);
    }
}

fn park(bay: &Bay, weights: &[u32], ground: &impl RoadGround) -> Option<ParkedCar> {
    // Nobody parks exactly in the middle.
    let wobble = |question: u64, reach: f64| between(&[bay.seed, question], -reach, reach);
    let direction = DVec2::from_angle(wobble(3, 0.03)).rotate(bay.direction);
    let side = dvec2(direction.y, -direction.x);
    let middle = bay.middle + direction * wobble(4, 0.25) + side * wobble(5, 0.14);
    let on_ground = |place: DVec2| {
        let height = ground.ground_height(place)?;
        Some(dvec3(place.x, height, place.y))
    };
    let front = on_ground(middle + direction * 1.3)?;
    let rear = on_ground(middle - direction * 1.3)?;
    let left = on_ground(middle + side * 0.75)?;
    let right = on_ground(middle - side * 0.75)?;
    let forward = (front - rear).try_normalize()?;
    let up = forward.cross(left - right).try_normalize()?;
    let axes = DMat3::from_cols(up.cross(forward), up, forward);

    let total: u32 = weights.iter().sum();
    let mut chosen = (share(&[bay.seed, 6]) * f64::from(total)) as u32;
    let kind = weights.iter().position(|weight| {
        let is_chosen = chosen < *weight;
        chosen = chosen.saturating_sub(*weight);
        is_chosen
    })?;
    Some(ParkedCar {
        id: bay.seed >> 24,
        kind,
        middle: (front + rear) / 2.0,
        orientation: DQuat::from_mat3(&axes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery_objects::RoadPiece;

    struct FlatGround;

    impl RoadGround for FlatGround {
        fn ground_height(&self, _place: DVec2) -> Option<f64> {
            Some(2.0)
        }

        fn add_floors_along(&self, _: &RoadPiece<'_>, _: &mut Vec<[DVec3; 3]>) {}
    }

    #[test]
    fn cars_stand_apart_inside_the_car_park() {
        let corner = |along: f64, across: f64| {
            DVec2::from_angle(0.4).rotate(dvec2(along, across)) + dvec2(30.0, -500.0)
        };
        let area = PavedArea {
            surface: GroundSurface::OldAsphalt,
            rings: vec![vec![
                corner(0.0, 0.0),
                corner(60.0, 0.0),
                corner(60.0, 34.0),
                corner(0.0, 34.0),
            ]],
        };
        let track = [DVec2::new(0.0, -500.0)];
        let railway = Railway {
            is_track_near: &|place, reach| track[0].distance(place) < reach,
            platforms: &[],
        };
        let car_parks = CarParks::new([area.clone()].iter(), &[], &railway, &track, 300.0);
        // Two lanes with a row on each side.
        assert!((88..=96).contains(&car_parks.bay_count()));
        let far = [DVec2::new(5000.0, 0.0)];
        assert_eq!(
            CarParks::new([area.clone()].iter(), &[], &railway, &far, 300.0).bay_count(),
            0
        );

        let mut parked = ParkedCars::default();
        let camera = dvec3(0.0, 4.0, -500.0);
        parked.update(&car_parks, camera, (&[3, 1], 200), (1.0, 1.0), &FlatGround);
        assert!((40..=80).contains(&parked.cars.len()));
        for (index, car) in parked.cars.iter().enumerate() {
            let place = dvec2(car.middle.x, car.middle.z);
            assert!(contains(&area.rings[0], place));
            assert!((car.orientation * DVec3::Y).y > 0.999);
            for other in &parked.cars[..index] {
                assert!(other.middle.distance(car.middle) > 2.0);
            }
        }
    }

    #[test]
    fn nobody_parks_on_a_platform() {
        let rectangle = |low: [f64; 2], high: [f64; 2]| {
            let ([west, north], [east, south]) = (low, high);
            [[west, north], [east, north], [east, south], [west, south]]
                .map(DVec2::from)
                .to_vec()
        };
        let area = |outline| PavedArea {
            surface: GroundSurface::OldAsphalt,
            rings: vec![outline],
        };
        // A track from north to south at the east of a platform, with a car park behind it.
        let is_track_near = |place: DVec2, reach: f64| place.x.abs() < reach;
        let track: Vec<DVec2> = (0..30)
            .map(|step| dvec2(0.0, 10.0 * f64::from(step)))
            .collect();
        let count = |outline, platforms: &[Vec<DVec2>]| {
            let railway = Railway {
                is_track_near: &is_track_near,
                platforms,
            };
            CarParks::new([area(outline)].iter(), &[], &railway, &track, 300.0).bay_count()
        };
        let platform = rectangle([-9.7, 0.0], [-1.7, 200.0]);
        assert_eq!(count(platform.clone(), &[]), 0);
        let car_park = rectangle([-26.0, 20.0], [-5.0, 120.0]);
        let all = count(car_park.clone(), &[]);
        let free = count(car_park, &[platform]);
        assert!(free > 20 && free < all, "{free} of {all}");
    }
}
