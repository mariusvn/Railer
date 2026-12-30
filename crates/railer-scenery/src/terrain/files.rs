//! Terrain on disk, in `content-packs/routes/<route>/terrain/`.
//!
//! `tile_<east>_<south>.terrain`, little-endian:
//! - `RLTR`, then the version, the number of intervals, the base height in whole metres and the
//!   number of bodies of water, on 4 bytes each;
//! - the size in bytes of the compressed heights, on 4 bytes;
//! - the compressed heights: for each sample, its height above the base in 1/64 m (at most 8 mm of
//!   error) on 2 bytes, minus the one predicted from its neighbours, west + north - north-west, where
//!   a missing neighbour counts as 0 and, on the first row and column, only the one there is used.
//!   All the low bytes come first, then all the high bytes;
//! - with water only, compressed apart: the level of each body on 4 bytes, in 1/64 m, then the body
//!   of each sample on 1 byte, 0 when it is dry.
//!
//! Compressed means a zlib stream. Version 1, which is still read, has no size and no compression,
//! and the heights are stored as they are.
//!
//! `tile_<east>_<south>.jpg`: aerial image of the tile, square, with a side that is a power of 2.
//! `tile_<east>_<south>.png` instead when some pixels are transparent.
//!
//! `tile_<east>_<south>.land`: `RLLD`, the version on 4 bytes, then what `TileLand::encode` gives, as a
//! zlib stream.
//!
//! `index.txt`: the number of intervals of every tile, so that listing them does not open thousands of
//! files. `list` writes it, and reads again the tiles whose size or date is no longer the same.
//!
//! `paving.bin`, beside the folder: see `paving.rs`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, ensure};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::{ExtendedColorType, ImageDecoder};

use super::land::{LAND_SIDE, TileLand};
use super::natural::{NaturalTile, Water};
use super::paving::Paving;
use super::textures::AerialImage;
use super::{BLOCK_QUADS, FINEST_INTERVALS, TileCoordinates};
use crate::processor_cores::map_in_parallel;

const SIGNATURE: [u8; 4] = *b"RLTR";
const VERSION: u32 = 2;
const HEADER_SIZE: usize = 20;
const LAND_SIGNATURE: [u8; 4] = *b"RLLD";
const LAND_VERSION: u32 = 1;
/// Limits what a file can make the game allocate.
const LARGEST_LAND: u64 = (LAND_SIDE * LAND_SIDE) as u64 + 16_000_000;
const PAVING_FILE: &str = "paving.bin";
const INDEX_FILE: &str = "index.txt";
const INDEX_TITLE: &str = "railer terrain index 1";
const JPEG_QUALITY: u8 = 85;
/// Limits what a file can make the game allocate.
const LARGEST_IMAGE_SIDE: u32 = 8192;
/// Steps between two heights in one metre. All tiles round to the same ones, so that the samples
/// shared by two neighbours stay equal.
pub const HEIGHT_STEPS: f64 = 64.0;

pub struct TerrainFolder {
    pub path: PathBuf,
}

/// A line of the index.
#[derive(Clone, Copy, PartialEq)]
struct IndexedTile {
    intervals: usize,
    /// Of the file, in bytes.
    size: u64,
    /// Of the last change of the file, since 1970.
    nanoseconds: u128,
}

struct Header {
    version: u32,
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
            (1..=VERSION).contains(&version),
            "version: this game reads versions 1 to {VERSION}, got {version}"
        );
        let intervals = u32::from_le_bytes(intervals) as usize;
        ensure!(
            are_valid(intervals),
            "intervals: expected a power of 2 from {BLOCK_QUADS} to {FINEST_INTERVALS}, got {intervals}"
        );
        let body_count = u32::from_le_bytes(body_count) as usize;
        ensure!(
            body_count <= usize::from(u8::MAX),
            "bodies of water: expected at most {}, got {body_count}",
            u8::MAX
        );
        Ok(Self {
            version,
            intervals,
            base: i32::from_le_bytes(base),
            body_count,
        })
    }

    fn sample_count(&self) -> usize {
        (self.intervals + 1).pow(2)
    }

    /// Before compression.
    fn water_size(&self) -> usize {
        if self.body_count > 0 {
            self.body_count * 4 + self.sample_count()
        } else {
            0
        }
    }
}

fn are_valid(intervals: usize) -> bool {
    intervals.is_power_of_two() && (BLOCK_QUADS..=FINEST_INTERVALS).contains(&intervals)
}

impl TerrainFolder {
    fn tile_path(&self, coordinates: TileCoordinates, extension: &str) -> PathBuf {
        let TileCoordinates { east, south } = coordinates;
        self.path.join(format!("tile_{east}_{south}.{extension}"))
    }

    /// The natural tiles, with their number of intervals. None when the folder does not exist.
    pub fn list(&self) -> anyhow::Result<BTreeMap<TileCoordinates, usize>> {
        if !self.path.exists() {
            return Ok(BTreeMap::new());
        }
        let index = self.read_index();
        let mut tiles = BTreeMap::new();
        let mut changed = Vec::new();
        let entries = fs::read_dir(&self.path)
            .with_context(|| format!("cannot read {}", self.path.display()))?;
        for entry in entries {
            let entry = entry?;
            let Some(coordinates) = entry.file_name().to_str().and_then(parse_name) else {
                continue;
            };
            let metadata = entry.metadata()?;
            let nanoseconds = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_nanos();
            let known = index
                .get(&coordinates)
                .filter(|known| known.size == metadata.len() && known.nanoseconds == nanoseconds);
            let tile = known.copied().unwrap_or(IndexedTile {
                intervals: 0,
                size: metadata.len(),
                nanoseconds,
            });
            if known.is_none() {
                changed.push(coordinates);
            }
            tiles.insert(coordinates, tile);
        }
        let read = map_in_parallel(&changed, |tile| self.read_intervals(*tile));
        for (coordinates, intervals) in changed.iter().zip(read) {
            if let Some(tile) = tiles.get_mut(coordinates) {
                tile.intervals = intervals?;
            }
        }
        if tiles != index
            && let Err(error) = self.write_index(&tiles)
        {
            log::warn!("the terrain will be slow to list again: {error:#}");
        }
        Ok(tiles
            .into_iter()
            .map(|(coordinates, tile)| (coordinates, tile.intervals))
            .collect())
    }

    fn read_intervals(&self, coordinates: TileCoordinates) -> anyhow::Result<usize> {
        let path = self.tile_path(coordinates, "terrain");
        let read = || {
            let mut header = [0; HEADER_SIZE];
            File::open(&path)?.read_exact(&mut header)?;
            Header::decode(&header)
        };
        let header = read().with_context(|| format!("invalid file {}", path.display()))?;
        Ok(header.intervals)
    }

    /// Without the lines that are not valid: their tiles are read again.
    fn read_index(&self) -> BTreeMap<TileCoordinates, IndexedTile> {
        let text = fs::read_to_string(self.path.join(INDEX_FILE)).unwrap_or_default();
        let mut lines = text.lines();
        if lines.next() != Some(INDEX_TITLE) {
            return BTreeMap::new();
        }
        lines.filter_map(parse_index_line).collect()
    }

    fn write_index(&self, tiles: &BTreeMap<TileCoordinates, IndexedTile>) -> anyhow::Result<()> {
        let mut text = format!("{INDEX_TITLE}\n");
        for (TileCoordinates { east, south }, tile) in tiles {
            let IndexedTile {
                intervals,
                size,
                nanoseconds,
            } = tile;
            text += &format!("{east} {south} {intervals} {size} {nanoseconds}\n");
        }
        replace_file(&self.path.join(INDEX_FILE), text.as_bytes())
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
                let heights_size = if header.version == 1 {
                    header.sample_count() as i64 * 2
                } else {
                    let mut size = [0; 4];
                    file.read_exact(&mut size)?;
                    u32::from_le_bytes(size).into()
                };
                file.seek(SeekFrom::Current(heights_size))?;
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

    /// Nothing without any map. Says which direct neighbours have a file, not what is in it.
    pub fn read_land(&self, coordinates: TileCoordinates) -> anyhow::Result<Option<TileLand>> {
        let path = self.tile_path(coordinates, "land");
        if !path.exists() {
            return Ok(None);
        }
        let read = || {
            let bytes = fs::read(&path)?;
            let (header, content) = bytes
                .split_first_chunk::<8>()
                .context("the file is too short")?;
            let [signature, version] =
                [0, 4].map(|first| [0, 1, 2, 3].map(|byte| header[first + byte]));
            ensure!(signature == LAND_SIGNATURE, "this is not a land file");
            let version = u32::from_le_bytes(version);
            ensure!(
                version == LAND_VERSION,
                "version: this game reads version {LAND_VERSION}, got {version}"
            );
            let mut content_bytes = Vec::new();
            ZlibDecoder::new(content)
                .take(LARGEST_LAND)
                .read_to_end(&mut content_bytes)
                .context("the compressed data is damaged")?;
            let mut land = TileLand::decode(&content_bytes)?;
            land.has_neighbours = coordinates
                .direct_neighbours()
                .map(|neighbour| self.tile_path(neighbour, "land").exists());
            Ok(Some(land))
        };
        read().with_context(|| format!("invalid file {}", path.display()))
    }

    pub fn write_land(&self, coordinates: TileCoordinates, land: &TileLand) -> anyhow::Result<()> {
        let path = self.tile_path(coordinates, "land");
        let mut bytes = LAND_SIGNATURE.to_vec();
        bytes.extend(LAND_VERSION.to_le_bytes());
        compress(&land.encode())
            .and_then(|content| {
                bytes.extend(content);
                replace_file(&path, &bytes)
            })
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
        let mut path = self.tile_path(coordinates, "jpg");
        let is_jpeg = path.exists();
        if !is_jpeg {
            path = self.tile_path(coordinates, "png");
            if !path.exists() {
                return Ok(None);
            }
        }
        let read = if is_jpeg { read_jpeg } else { read_png };
        read(&path)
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
        let is_opaque = pixels.iter().all(|pixel| pixel[3] == u8::MAX);
        let (extension, other_extension) = if is_opaque {
            ("jpg", "png")
        } else {
            ("png", "jpg")
        };
        let path = self.tile_path(coordinates, extension);
        let encode = || {
            ensure!(
                pixels.len() as u64 == u64::from(side).pow(2),
                "expected {side}x{side} pixels, got {}",
                pixels.len()
            );
            let mut bytes = Vec::new();
            if is_opaque {
                let colors: Vec<u8> = pixels
                    .iter()
                    .flat_map(|&[red, green, blue, _]| [red, green, blue])
                    .collect();
                JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY).encode(
                    &colors,
                    side,
                    side,
                    ExtendedColorType::Rgb8,
                )?;
            } else {
                let mut encoder = png::Encoder::new(&mut bytes, side, side);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder.write_header()?;
                writer.write_image_data(pixels.as_flattened())?;
                writer.finish()?;
            }
            anyhow::Ok(bytes)
        };
        encode()
            .and_then(|bytes| replace_file(&path, &bytes))
            .with_context(|| format!("cannot write {}", path.display()))?;
        let other_path = self.tile_path(coordinates, other_extension);
        match fs::remove_file(&other_path) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(error).with_context(|| format!("cannot remove {}", other_path.display()))
            }
            _ => Ok(()),
        }
    }
}

fn read_jpeg(path: &Path) -> anyhow::Result<AerialImage> {
    let decoder = JpegDecoder::new(BufReader::new(File::open(path)?))?;
    let (width, height) = decoder.dimensions();
    ensure!(
        decoder.color_type() == image::ColorType::Rgb8,
        "expected red, green and blue on 8 bits, got {:?}",
        decoder.color_type()
    );
    ensure!(
        width == height && width.is_power_of_two() && width <= LARGEST_IMAGE_SIDE,
        "expected a square image whose side is a power of 2 up to {LARGEST_IMAGE_SIDE}, got {width}x{height}"
    );
    let mut colors = vec![0; decoder.total_bytes() as usize];
    decoder.read_image(&mut colors)?;
    let texels = colors
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[red, green, blue]| [red, green, blue, u8::MAX])
        .collect();
    Ok(AerialImage::new(width as usize, texels))
}

fn read_png(path: &Path) -> anyhow::Result<AerialImage> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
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

fn parse_index_line(line: &str) -> Option<(TileCoordinates, IndexedTile)> {
    let mut fields = line.split(' ');
    let coordinates = TileCoordinates {
        east: fields.next()?.parse().ok()?,
        south: fields.next()?.parse().ok()?,
    };
    let tile = IndexedTile {
        intervals: fields.next()?.parse().ok()?,
        size: fields.next()?.parse().ok()?,
        nanoseconds: fields.next()?.parse().ok()?,
    };
    are_valid(tile.intervals).then_some((coordinates, tile))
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

    let mut bytes = Vec::new();
    bytes.extend(SIGNATURE);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend((tile.intervals as u32).to_le_bytes());
    bytes.extend((base as i32).to_le_bytes());
    bytes.extend((levels.len() as u32).to_le_bytes());
    let mut steps = Vec::with_capacity(tile.heights.len());
    for &height in &tile.heights {
        let step = (f64::from(height - base) * HEIGHT_STEPS).round();
        ensure!(
            (0.0..=f64::from(u16::MAX)).contains(&step),
            "heights: expected less than {} m between the lowest and the highest",
            f64::from(u16::MAX) / HEIGHT_STEPS
        );
        steps.push(step as u16);
    }
    let side = tile.intervals + 1;
    let (mut low_bytes, high_bytes): (Vec<u8>, Vec<u8>) = (0..steps.len())
        .map(|sample| {
            let difference = steps[sample].wrapping_sub(predicted_step(&steps, sample, side));
            let [low, high] = difference.to_le_bytes();
            (low, high)
        })
        .unzip();
    low_bytes.extend(high_bytes);
    let heights = compress(&low_bytes)?;
    bytes.extend((heights.len() as u32).to_le_bytes());
    bytes.extend(heights);
    if !levels.is_empty() {
        let mut water = Vec::with_capacity(levels.len() * 4 + bodies.len());
        for &level in levels {
            water.extend(((f64::from(level) * HEIGHT_STEPS).round() as i32).to_le_bytes());
        }
        water.extend(bodies);
        bytes.extend(compress(&water)?);
    }
    Ok(bytes)
}

/// From the samples before this one, in rows of `side`.
fn predicted_step(steps: &[u16], sample: usize, side: usize) -> u16 {
    let has_west = !sample.is_multiple_of(side);
    let has_north = sample >= side;
    let west = if has_west { steps[sample - 1] } else { 0 };
    let north = if has_north { steps[sample - side] } else { 0 };
    let north_west = if has_west && has_north {
        steps[sample - side - 1]
    } else {
        0
    };
    west.wrapping_add(north).wrapping_sub(north_west)
}

fn compress(bytes: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

/// Stops just after the expected size, whatever the stream holds.
fn decompress(bytes: &[u8], expected_size: usize) -> anyhow::Result<Vec<u8>> {
    let mut content = Vec::with_capacity(expected_size + 1);
    ZlibDecoder::new(bytes)
        .take(expected_size as u64 + 1)
        .read_to_end(&mut content)
        .context("the compressed data is damaged")?;
    ensure!(
        content.len() == expected_size,
        "compressed data: {expected_size} bytes were expected, the file holds another length"
    );
    Ok(content)
}

fn decode_natural(bytes: &[u8]) -> anyhow::Result<NaturalTile> {
    let (header, content) = bytes
        .split_first_chunk::<HEADER_SIZE>()
        .context("the file is too short")?;
    let header = Header::decode(header)?;
    let sample_count = header.sample_count();
    let (steps, water): (Vec<u16>, &[u8]) = if header.version == 1 {
        let (heights, water) = content
            .split_at_checked(sample_count * 2)
            .context("the file is cut")?;
        let steps = heights
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&step| u16::from_le_bytes(step))
            .collect();
        (steps, water)
    } else {
        let (size, content) = content.split_first_chunk().context("the file is cut")?;
        let (heights, water) = content
            .split_at_checked(u32::from_le_bytes(*size) as usize)
            .context("the file is cut")?;
        let differences = decompress(heights, sample_count * 2).context("heights")?;
        let (low_bytes, high_bytes) = differences.split_at(sample_count);
        let side = header.intervals + 1;
        let mut steps: Vec<u16> = Vec::with_capacity(sample_count);
        for (sample, (&low, &high)) in low_bytes.iter().zip(high_bytes).enumerate() {
            let difference = u16::from_le_bytes([low, high]);
            steps.push(predicted_step(&steps, sample, side).wrapping_add(difference));
        }
        (steps, water)
    };
    Ok(NaturalTile {
        intervals: header.intervals,
        heights: steps
            .into_iter()
            .map(|step| header.base as f32 + from_steps(step.into()))
            .collect(),
        water: decode_water(&header, water)?,
    })
}

/// `bytes` is what follows the heights in the file.
fn decode_water(header: &Header, bytes: &[u8]) -> anyhow::Result<Option<Water>> {
    let body_count = header.body_count;
    let expected_size = header.water_size();
    let decompressed;
    let bytes = if header.version > 1 && body_count > 0 {
        decompressed = decompress(bytes, expected_size).context("water")?;
        &decompressed[..]
    } else {
        bytes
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
