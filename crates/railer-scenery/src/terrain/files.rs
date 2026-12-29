//! Terrain on disk, in `content-packs/routes/<route>/terrain/`.
//!
//! `tile_<east>_<south>.terrain`, little-endian:
//! - `RLTR`, then the version, the number of intervals, the base height in whole metres and the
//!   number of bodies of water, on 4 bytes each;
//! - for each sample, its height above the base on 2 bytes, in 1/64 m: at most 8 mm of error;
//! - with water only: the level of each body on 4 bytes, in 1/64 m, then the body of each sample on 1
//!   byte, 0 when it is dry.
//!
//! `tile_<east>_<south>.png`: aerial image of the tile, square, with a side that is a power of 2.
//!
//! `paving.bin`, beside the folder: see `paving.rs`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};

use super::natural::{NaturalTile, Water};
use super::paving::Paving;
use super::textures::AerialImage;
use super::{BLOCK_QUADS, FINEST_INTERVALS, TileCoordinates};

const SIGNATURE: [u8; 4] = *b"RLTR";
const VERSION: u32 = 1;
const HEADER_SIZE: usize = 20;
const PAVING_FILE: &str = "paving.bin";
/// Steps between two heights in one metre. All tiles round to the same ones, so that the samples
/// shared by two neighbours stay equal.
pub const HEIGHT_STEPS: f64 = 64.0;

pub struct TerrainFolder {
    pub path: PathBuf,
}

struct Header {
    intervals: usize,
    base: i32,
    body_count: usize,
}

impl Header {
    fn decode(bytes: &[u8; HEADER_SIZE]) -> anyhow::Result<Self> {
        let [signature, version, intervals, base, body_count] =
            std::array::from_fn(|field| [0, 1, 2, 3].map(|byte| bytes[field * 4 + byte]));
        ensure!(signature == SIGNATURE, "this is not a terrain tile");
        let version = u32::from_le_bytes(version);
        ensure!(
            version == VERSION,
            "version: this game reads version {VERSION}, got {version}"
        );
        let intervals = u32::from_le_bytes(intervals) as usize;
        ensure!(
            intervals.is_power_of_two() && (BLOCK_QUADS..=FINEST_INTERVALS).contains(&intervals),
            "intervals: expected a power of 2 from {BLOCK_QUADS} to {FINEST_INTERVALS}, got {intervals}"
        );
        let body_count = u32::from_le_bytes(body_count) as usize;
        ensure!(
            body_count <= usize::from(u8::MAX),
            "bodies of water: expected at most {}, got {body_count}",
            u8::MAX
        );
        Ok(Self {
            intervals,
            base: i32::from_le_bytes(base),
            body_count,
        })
    }

    fn sample_count(&self) -> usize {
        (self.intervals + 1).pow(2)
    }
}

impl TerrainFolder {
    fn tile_path(&self, coordinates: TileCoordinates, extension: &str) -> PathBuf {
        let TileCoordinates { east, south } = coordinates;
        self.path.join(format!("tile_{east}_{south}.{extension}"))
    }

    /// The natural tiles, with their number of intervals. None when the folder does not exist.
    pub fn list(&self) -> anyhow::Result<BTreeMap<TileCoordinates, usize>> {
        let mut tiles = BTreeMap::new();
        if !self.path.exists() {
            return Ok(tiles);
        }
        let entries = fs::read_dir(&self.path)
            .with_context(|| format!("cannot read {}", self.path.display()))?;
        for entry in entries {
            let path = entry?.path();
            let Some(coordinates) = path.file_name().and_then(|name| parse_name(name.to_str()?))
            else {
                continue;
            };
            let read = || {
                let mut header = [0; HEADER_SIZE];
                File::open(&path)?.read_exact(&mut header)?;
                Header::decode(&header)
            };
            let header = read().with_context(|| format!("invalid file {}", path.display()))?;
            tiles.insert(coordinates, header.intervals);
        }
        Ok(tiles)
    }

    pub fn read_natural(&self, coordinates: TileCoordinates) -> anyhow::Result<NaturalTile> {
        let path = self.tile_path(coordinates, "terrain");
        fs::read(&path)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| decode_natural(&bytes))
            .with_context(|| format!("invalid file {}", path.display()))
    }

    /// Without the ground, which takes most of the file. Nothing when the tile is dry.
    pub fn read_water(&self, coordinates: TileCoordinates) -> anyhow::Result<Option<Water>> {
        let path = self.tile_path(coordinates, "terrain");
        let read = || {
            let mut file = File::open(&path)?;
            let mut header = [0; HEADER_SIZE];
            file.read_exact(&mut header)?;
            let header = Header::decode(&header)?;
            let mut bytes = Vec::new();
            if header.body_count > 0 {
                file.seek(SeekFrom::Current(header.sample_count() as i64 * 2))?;
                file.read_to_end(&mut bytes)?;
            }
            decode_water(&header, &bytes)
        };
        read().with_context(|| format!("invalid file {}", path.display()))
    }

    pub fn write_natural(
        &self,
        coordinates: TileCoordinates,
        tile: &NaturalTile,
    ) -> anyhow::Result<()> {
        let path = self.tile_path(coordinates, "terrain");
        encode_natural(tile)
            .and_then(|bytes| replace_file(&path, &bytes))
            .with_context(|| format!("cannot write {}", path.display()))
    }

    /// Empty when nothing was imported yet.
    pub fn read_paving(&self) -> anyhow::Result<Paving> {
        let path = self.path.with_file_name(PAVING_FILE);
        if !path.exists() {
            return Ok(Paving::default());
        }
        fs::read(&path)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Paving::decode(&bytes))
            .with_context(|| {
                format!(
                    "invalid file {}: import the roads and the paved areas again",
                    path.display()
                )
            })
    }

    pub fn write_paving(&self, paving: &Paving) -> anyhow::Result<()> {
        let path = self.path.with_file_name(PAVING_FILE);
        replace_file(&path, &paving.encode())
            .with_context(|| format!("cannot write {}", path.display()))
    }

    /// Nothing when the tile has no image.
    pub fn read_image(&self, coordinates: TileCoordinates) -> anyhow::Result<Option<AerialImage>> {
        let path = self.tile_path(coordinates, "png");
        if !path.exists() {
            return Ok(None);
        }
        let read = || {
            let mut reader = png::Decoder::new(BufReader::new(File::open(&path)?)).read_info()?;
            let mut pixels = vec![
                0;
                reader
                    .output_buffer_size()
                    .context("the image is too large")?
            ];
            let frame = reader.next_frame(&mut pixels)?;
            ensure!(
                (frame.color_type, frame.bit_depth) == (png::ColorType::Rgba, png::BitDepth::Eight),
                "expected red, green, blue and alpha on 8 bits, got {:?} on {:?}",
                frame.color_type,
                frame.bit_depth
            );
            ensure!(
                frame.width == frame.height && frame.width.is_power_of_two(),
                "expected a square image whose side is a power of 2, got {}x{}",
                frame.width,
                frame.height
            );
            Ok(AerialImage::new(
                frame.width as usize,
                pixels.as_chunks::<4>().0.to_vec(),
            ))
        };
        read()
            .map(Some)
            .with_context(|| format!("invalid file {}", path.display()))
    }

    /// The pixels fill the tile, rows from north to south. They are transparent where the image has
    /// no data.
    pub fn write_image(
        &self,
        coordinates: TileCoordinates,
        side: u32,
        pixels: &[[u8; 4]],
    ) -> anyhow::Result<()> {
        let path = self.tile_path(coordinates, "png");
        let encode = || {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, side, side);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(pixels.as_flattened())?;
            writer.finish()?;
            anyhow::Ok(bytes)
        };
        encode()
            .and_then(|bytes| replace_file(&path, &bytes))
            .with_context(|| format!("cannot write {}", path.display()))
    }
}

fn parse_name(name: &str) -> Option<TileCoordinates> {
    let (east, south) = name
        .strip_prefix("tile_")?
        .strip_suffix(".terrain")?
        .split_once('_')?;
    Some(TileCoordinates {
        east: east.parse().ok()?,
        south: south.parse().ok()?,
    })
}

/// Goes through a temporary file, so that a crash never leaves half a file.
fn replace_file(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let temporary_path = path.with_added_extension("tmp");
    let mut file = File::create(&temporary_path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary_path, path)?;
    Ok(())
}

fn encode_natural(tile: &NaturalTile) -> anyhow::Result<Vec<u8>> {
    let lowest = tile.heights.iter().copied().fold(f32::INFINITY, f32::min);
    ensure!(lowest.is_finite(), "heights: expected finite numbers");
    let base = lowest.floor();
    let (levels, bodies): (&[f32], &[u8]) = match &tile.water {
        Some(water) => (&water.levels, &water.bodies),
        None => (&[], &[]),
    };

    let mut bytes = Vec::with_capacity(HEADER_SIZE + tile.heights.len() * 3 + levels.len() * 4);
    bytes.extend(SIGNATURE);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend((tile.intervals as u32).to_le_bytes());
    bytes.extend((base as i32).to_le_bytes());
    bytes.extend((levels.len() as u32).to_le_bytes());
    for &height in &tile.heights {
        let steps = (f64::from(height - base) * HEIGHT_STEPS).round();
        ensure!(
            (0.0..=f64::from(u16::MAX)).contains(&steps),
            "heights: expected less than {} m between the lowest and the highest",
            f64::from(u16::MAX) / HEIGHT_STEPS
        );
        bytes.extend((steps as u16).to_le_bytes());
    }
    for &level in levels {
        bytes.extend(((f64::from(level) * HEIGHT_STEPS).round() as i32).to_le_bytes());
    }
    bytes.extend(bodies);
    Ok(bytes)
}

fn decode_natural(bytes: &[u8]) -> anyhow::Result<NaturalTile> {
    let (header, content) = bytes
        .split_first_chunk::<HEADER_SIZE>()
        .context("the file is too short")?;
    let header = Header::decode(header)?;
    let (heights, water) = content
        .split_at_checked(header.sample_count() * 2)
        .context("the file is cut")?;
    Ok(NaturalTile {
        intervals: header.intervals,
        heights: heights
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&height| header.base as f32 + from_steps(u16::from_le_bytes(height).into()))
            .collect(),
        water: decode_water(&header, water)?,
    })
}

fn decode_water(header: &Header, bytes: &[u8]) -> anyhow::Result<Option<Water>> {
    let body_count = header.body_count;
    let expected_size = if body_count > 0 {
        body_count * 4 + header.sample_count()
    } else {
        0
    };
    ensure!(
        bytes.len() == expected_size,
        "water: expected {expected_size} bytes, got {}",
        bytes.len()
    );
    let (levels, bodies) = bytes.split_at(body_count * 4);
    ensure!(
        bodies.iter().all(|&body| usize::from(body) <= body_count),
        "water: a sample is in a body that does not exist"
    );
    Ok((body_count > 0).then(|| Water {
        levels: levels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&level| from_steps(i32::from_le_bytes(level)))
            .collect(),
        bodies: bodies.to_vec(),
        shares: Vec::new(),
    }))
}

fn from_steps(steps: i32) -> f32 {
    (f64::from(steps) / HEIGHT_STEPS) as f32
}
