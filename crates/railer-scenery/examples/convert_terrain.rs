//! Converts a terrain folder to the current formats: `cargo run --release -p railer-scenery --example convert_terrain -- <terrain folder> <new folder>`

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use anyhow::{Context, bail, ensure};
use railer_scenery::terrain::{TerrainFolder, TileCoordinates};

#[derive(Default)]
struct Totals {
    photos: usize,
    difference_sum: f64,
}

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [old_argument, new_argument] = arguments.as_slice() else {
        bail!("usage: convert_terrain <terrain folder> <new folder>");
    };
    let old_path = PathBuf::from(old_argument);
    ensure!(
        old_path.is_dir(),
        "the terrain folder {} does not exist",
        old_path.display()
    );
    let old_path = old_path.canonicalize()?;
    let new_path = PathBuf::from(new_argument);
    ensure!(
        !new_path.exists() || new_path.canonicalize()? != old_path,
        "the new folder is the terrain folder itself"
    );

    let old_folder = TerrainFolder { path: old_path };
    let new_folder = TerrainFolder { path: new_path };
    let coordinates: Vec<TileCoordinates> = old_folder.list()?.into_keys().collect();
    let totals = convert_all(&old_folder, &new_folder, &coordinates)?;
    let average_difference = totals.difference_sum / totals.photos.max(1) as f64;
    println!("tiles: {}", coordinates.len());
    println!("photos: {}", totals.photos);
    println!(
        "size of the old folder: {} bytes",
        folder_size(&old_folder.path)?
    );
    println!(
        "size of the new folder: {} bytes",
        folder_size(&new_folder.path)?
    );
    println!("average colour difference: {average_difference:.3} on 255 per channel");
    Ok(())
}

fn convert_all(
    old_folder: &TerrainFolder,
    new_folder: &TerrainFolder,
    coordinates: &[TileCoordinates],
) -> anyhow::Result<Totals> {
    let next_place = AtomicUsize::new(0);
    let finished_count = AtomicUsize::new(0);
    let has_failed = AtomicBool::new(false);
    let work = || -> anyhow::Result<Totals> {
        let mut totals = Totals::default();
        while !has_failed.load(Ordering::Relaxed) {
            let Some(&coordinate) = coordinates.get(next_place.fetch_add(1, Ordering::Relaxed))
            else {
                break;
            };
            match convert_tile(old_folder, new_folder, coordinate) {
                Ok(Some(difference)) => {
                    totals.photos += 1;
                    totals.difference_sum += difference;
                }
                Ok(None) => {}
                Err(error) => {
                    has_failed.store(true, Ordering::Relaxed);
                    return Err(error.context(format!("tile {coordinate:?}")));
                }
            }
            let finished = finished_count.fetch_add(1, Ordering::Relaxed) + 1;
            if finished % 500 == 0 {
                println!("{finished} / {} tiles", coordinates.len());
            }
        }
        Ok(totals)
    };

    let worker_count = thread::available_parallelism()?.get();
    let worker_totals = thread::scope(|scope| {
        let workers: Vec<_> = (0..worker_count).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a conversion thread panicked"))
            .collect::<anyhow::Result<Vec<Totals>>>()
    })?;
    Ok(worker_totals
        .into_iter()
        .fold(Totals::default(), |mut sum, totals| {
            sum.photos += totals.photos;
            sum.difference_sum += totals.difference_sum;
            sum
        }))
}

fn convert_tile(
    old_folder: &TerrainFolder,
    new_folder: &TerrainFolder,
    coordinates: TileCoordinates,
) -> anyhow::Result<Option<f64>> {
    let natural_tile = old_folder.read_natural(coordinates)?;
    if new_folder.read_natural(coordinates).is_err() {
        new_folder.write_natural(coordinates, &natural_tile)?;
    }
    ensure!(
        new_folder.read_natural(coordinates)? == natural_tile,
        "the copy of the natural tile differs"
    );

    let Some(original_image) = old_folder.read_image(coordinates)? else {
        return Ok(None);
    };
    let pixel_count = original_image.side * original_image.side;
    let original_pixels = original_image
        .texels
        .get(..pixel_count)
        .context("the photo is cut")?;
    if !matches!(new_folder.read_image(coordinates), Ok(Some(_))) {
        new_folder.write_image(coordinates, original_image.side as u32, original_pixels)?;
    }
    let copied_image = new_folder
        .read_image(coordinates)?
        .context("the copy of the photo is missing")?;
    ensure!(
        copied_image.side == original_image.side,
        "the copy of the photo has side {}, expected {}",
        copied_image.side,
        original_image.side
    );
    let copied_pixels = copied_image
        .texels
        .get(..pixel_count)
        .context("the copy of the photo is cut")?;
    Ok(Some(mean_difference(original_pixels, copied_pixels)))
}

fn mean_difference(first: &[[u8; 4]], second: &[[u8; 4]]) -> f64 {
    let total: u64 = first
        .iter()
        .zip(second)
        .flat_map(|(first_pixel, second_pixel)| {
            (0..3).map(|channel| u64::from(first_pixel[channel].abs_diff(second_pixel[channel])))
        })
        .sum();
    total as f64 / (first.len() * 3).max(1) as f64
}

fn folder_size(path: &Path) -> anyhow::Result<u64> {
    if !path.exists() {
        return Ok(0);
    }
    let mut size = 0;
    for entry in fs::read_dir(path)? {
        size += entry?.metadata()?.len();
    }
    Ok(size)
}
