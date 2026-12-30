//! Pictures of the generated structures, without the game nor a graphics card:
//! `cargo run -p railer-scenery --example draw_structures -- <folder> [part of a name] [scenery.ron]`
//!
//! Each picture shows the full detail from three sides, then the two reduced levels, then where the test
//! looks for holes. With a scenery, its
//! structures take the place of the samples.

use std::path::Path;

use anyhow::Context;
use glam::DVec3;
use railer_scenery::processor_cores::map_in_parallel;
use railer_scenery::structures::preview::{Sheets, View, draw, surroundings, triangles_of};
use railer_scenery::structures::samples::samples;
use railer_scenery::structures::{LEVELS, build};
use railer_sim::format::read_file;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::structure::{Carried, Structure};

const CELL: [usize; 2] = [760, 480];

fn views(structure: &Structure, size: f64) -> [View; 3] {
    let view = |eye: [f64; 3], target: [f64; 3], field_of_view: f64| View {
        eye: DVec3::from_array(eye),
        target: DVec3::from_array(target),
        field_of_view,
    };
    let far = size * 0.75 + 6.0;
    match structure {
        Structure::Bridge(bridge) if matches!(bridge.carries, Carried::Track) => {
            let eyes = bridge.foot + 2.7;
            let low = bridge.foot / 2.0;
            [
                view([far, 5.0, -far * 0.8], [0.0, low, 0.0], 45.0),
                view([far * 0.75, eyes, 1.0], [0.0, low + 0.5, 0.0], 60.0),
                view([-9.0, eyes, -4.0], [0.0, -1.2, 2.0], 75.0),
            ]
        }
        Structure::Bridge(_) => [
            view([far, 13.0, -far * 0.8], [0.0, 4.5, 0.0], 45.0),
            view([far * 0.9, 3.0, -2.0], [0.0, 5.0, 0.0], 60.0),
            view([1.0, 9.0, -size * 0.55], [0.0, 7.0, 4.0], 65.0),
        ],
        Structure::LevelCrossing(_) => [
            view([13.0, 9.0, -17.0], [0.0, 0.0, 0.0], 50.0),
            view([-1.5, 1.7, -19.0], [0.0, 1.2, 0.0], 50.0),
            view([0.0, 28.0, -0.1], [0.0, 0.0, 0.0], 50.0),
        ],
        // From the inside.
        Structure::Tunnel(_) => [
            view([1.0, 2.6, -29.0], [0.0, 3.0, 10.0], 70.0),
            view([-1.0, 2.6, 29.0], [0.0, 3.0, -10.0], 70.0),
            view([3.0, 1.8, -6.0], [-4.0, 4.0, 3.0], 80.0),
        ],
        _ => [
            view([18.0, 6.0, -22.0], [0.0, 1.0, 0.0], 45.0),
            view([3.0, 3.0, -30.0], [0.0, 3.0, 0.0], 40.0),
            view([24.0, 12.0, 2.0], [0.0, 0.0, 2.0], 50.0),
        ],
    }
}

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = Path::new(
        arguments
            .first()
            .context("give a folder for the pictures")?,
    );
    let wanted = arguments.get(1).map_or("", String::as_str);
    std::fs::create_dir_all(folder)?;
    let structures: Vec<(String, Structure)> = match arguments.get(2) {
        Some(path) => {
            let scenery: SceneryFile = read_file(Path::new(path))?;
            let generated = scenery.objects.iter().filter_map(|object| {
                let name = object.model.replace('/', "_");
                Some((name, Structure::clone(object.structure.as_ref()?)))
            });
            generated.collect()
        }
        None => samples()
            .into_iter()
            .map(|(name, structure)| (name.to_owned(), structure))
            .collect(),
    };
    let chosen: Vec<_> = structures
        .iter()
        .filter(|(name, _)| name.contains(wanted))
        .collect();
    let sheets = read_sheets();
    let results = map_in_parallel(&chosen, |(name, structure)| {
        draw_sheet(name, structure, &sheets, folder)
    });
    results.into_iter().collect()
}

/// Those that `assets/cad/weathering/paint_sheets.py` left. The walls are plain without them.
fn read_sheets() -> Sheets {
    let mut sheets = Sheets::default();
    for name in [
        "bridge_concrete",
        "weathered_stone",
        "rubble_stone",
        "brick",
        "crossing_road",
        "crossing_panel",
        "masonry_concrete",
        "masonry_shotcrete",
        "masonry_cut_stone",
        "masonry_rubble",
        "masonry_rock_blocks",
        "masonry_brick",
        "masonry_dark_brick",
        "masonry_rock",
    ] {
        let folder = Path::new("build/weathering").join(name);
        if let Ok(picture) = image::open(folder.join("mesh_Default_BaseColor_1024.png")) {
            sheets.insert(format!("{name}_painted"), picture.into_rgb8());
        }
    }
    sheets
}

fn draw_sheet(
    name: &str,
    structure: &Structure,
    sheets: &Sheets,
    folder: &Path,
) -> anyhow::Result<()> {
    let columns = 3;
    let [width, height] = CELL;
    {
        let nodes = build(structure);
        let bounds = nodes[0].levels[0].bounds();
        let size = f64::from((bounds[1].z - bounds[0].z).max(bounds[1].x - bounds[0].x));
        let mut views: Vec<View> = views(structure, size.min(50.0)).into();
        let eyes = [[30.0, 14.0, -12.0], [24.0, 1.8, 3.0], [-5.0, 1.8, -24.0]];
        views.extend(eyes.map(|eye| View {
            eye: DVec3::from_array(eye),
            target: DVec3::ZERO,
            field_of_view: 60.0,
        }));
        let mut sheet = image::RgbImage::new((width * columns) as u32, (height * 3) as u32);
        let mut cells: Vec<(usize, usize)> = (0..columns).map(|view| (0, view)).collect();
        cells.extend([(1, 0), (2, 0), (2, 1), (0, 3), (0, 4), (0, 5)]);
        for (place, (level, view)) in cells.into_iter().enumerate() {
            let mut triangles = triangles_of(&nodes, level);
            triangles.extend(surroundings(structure));
            let picture = draw(&triangles, sheets, &views[view], CELL);
            let corner = [place % columns * width, place / columns * height];
            for (index, pixel) in picture.pixels.iter().enumerate() {
                let (x, y) = (corner[0] + index % width, corner[1] + index / width);
                sheet.put_pixel(x as u32, y as u32, image::Rgb(*pixel));
            }
        }
        sheet.save(folder.join(format!("{name}.png")))?;
        let counts: Vec<usize> = (0..LEVELS.len())
            .map(|level| {
                nodes
                    .iter()
                    .map(|node| node.levels[level].triangle_count())
                    .sum()
            })
            .collect();
        println!("{name}: {counts:?} triangles");
    }
    Ok(())
}
