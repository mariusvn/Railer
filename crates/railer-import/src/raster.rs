//! Elevation, images and land cover maps, resampled to a regular grid of the route.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::thread;

use anyhow::{Context, bail, ensure};
use glam::{DVec2, dvec2};
use railer_sim::format::route::Projection;
use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

use crate::download::Downloader;
use crate::projection::{Area, Converter};
use crate::source::{LandCover, Location, Source, SourceKind};

/// Kept low out of respect for public servers.
const PARALLEL_DOWNLOADS: usize = 4;
/// About 1 GB of elevation with tiles of 2000 pixels.
const MOST_TILES: usize = 64;
const MOST_SAMPLES: usize = 100_000_000;
/// Any other elevation is an undeclared "no data" value.
const PLAUSIBLE_ELEVATIONS: std::ops::RangeInclusive<f32> = -1000.0..=10_000.0;
/// Positions are projected exactly every 32 samples and interpolated in between: the difference is
/// far below a millimetre and it is a thousand times less work.
const CONTROL_STEP: usize = 32;
/// Below this, a pixel is considered outside the interpolation.
const LEAST_WEIGHT: f64 = 1e-6;
/// Per channel, between a pixel of a land cover map and a declared colour.
const COLOUR_TOLERANCE: u8 = 6;
/// GeoTIFF key and value stating that coordinates are those of the pixel centres.
const RASTER_TYPE_KEY: u16 = 1025;
const PIXEL_IS_POINT: u16 = 2;

/// Heights at regular points, rows from north to south. The outer points are on the edges of the
/// area, so that neighbouring grids share them.
#[derive(Clone, Debug)]
pub struct ElevationGrid {
    /// Position of the first point.
    pub west: f64,
    pub north: f64,
    pub spacing: f64,
    pub columns: usize,
    pub rows: usize,
    /// In metres, NaN where the source has no data.
    pub heights: Vec<f32>,
}

/// An image whose pixels fill the area, rows from north to south.
#[derive(Clone, Debug)]
pub struct ImageTile {
    /// North-west corner of the first pixel.
    pub west: f64,
    pub north: f64,
    pub pixel_size: f64,
    pub columns: usize,
    pub rows: usize,
    /// Red, green, blue, alpha. Fully transparent where the source has no data.
    pub pixels: Vec<[u8; 4]>,
}

/// A land cover map whose pixels fill the area, rows from north to south.
#[derive(Clone, Debug)]
pub struct LandCoverGrid {
    /// North-west corner of the first pixel.
    pub west: f64,
    pub north: f64,
    pub pixel_size: f64,
    pub columns: usize,
    pub rows: usize,
    /// `None` where the source has no data, or a colour without a meaning.
    pub pixels: Vec<Option<LandCover>>,
}

/// The points of the route to sample, rows from north to south.
struct Points {
    first: DVec2,
    spacing: f64,
    columns: usize,
    rows: usize,
}

/// When the area is not a multiple of `spacing`, the grid goes a little beyond its south-east.
pub fn import_elevation(
    downloader: &Downloader,
    source: &Source,
    route: &Projection,
    area: &Area,
    spacing: f64,
) -> anyhow::Result<ElevationGrid> {
    let import = || -> anyhow::Result<ElevationGrid> {
        area.validate()?;
        ensure!(
            matches!(
                source.kind,
                SourceKind::WmsElevation { .. } | SourceKind::GeoTiffElevation
            ),
            "kind: expected elevation"
        );
        let points = Points {
            first: dvec2(area.west, area.north),
            spacing,
            columns: steps(area.width(), spacing)? + 1,
            rows: steps(area.height(), spacing)? + 1,
        };
        let heights = resample(downloader, source, route, area, &points)?;
        Ok(ElevationGrid {
            west: area.west,
            north: area.north,
            spacing,
            columns: points.columns,
            rows: points.rows,
            heights,
        })
    };
    import().with_context(|| format!("source `{}`", source.id))
}

/// When the area is not a multiple of `pixel_size`, the image goes a little beyond its south-east.
pub fn import_image(
    downloader: &Downloader,
    source: &Source,
    route: &Projection,
    area: &Area,
    pixel_size: f64,
) -> anyhow::Result<ImageTile> {
    let import = || -> anyhow::Result<ImageTile> {
        area.validate()?;
        ensure!(
            matches!(
                source.kind,
                SourceKind::WmsImage { .. } | SourceKind::GeoTiffImage
            ),
            "kind: expected an image"
        );
        let points = pixel_centres(area, pixel_size)?;
        let pixels = resample(downloader, source, route, area, &points)?;
        Ok(ImageTile {
            west: area.west,
            north: area.north,
            pixel_size,
            columns: points.columns,
            rows: points.rows,
            pixels,
        })
    };
    import().with_context(|| format!("source `{}`", source.id))
}

/// When the area is not a multiple of `pixel_size`, the map goes a little beyond its south-east.
pub fn import_land_cover(
    downloader: &Downloader,
    source: &Source,
    route: &Projection,
    area: &Area,
    pixel_size: f64,
) -> anyhow::Result<LandCoverGrid> {
    let import = || -> anyhow::Result<LandCoverGrid> {
        area.validate()?;
        ensure!(
            matches!(source.kind, SourceKind::WmsLandCover { .. }),
            "kind: expected a land cover map"
        );
        let palette = source.palette()?;
        let points = pixel_centres(area, pixel_size)?;
        let words: Vec<Word> = resample(downloader, source, route, area, &points)?;
        Ok(LandCoverGrid {
            west: area.west,
            north: area.north,
            pixel_size,
            columns: points.columns,
            rows: points.rows,
            pixels: without_blends(&words, &palette, points.columns),
        })
    };
    import().with_context(|| format!("source `{}`", source.id))
}

/// The nearest declared colour, if it is near enough.
fn match_colour(palette: &[([u8; 3], LandCover)], pixel: [u8; 4]) -> Option<LandCover> {
    let [red, green, blue, alpha] = pixel;
    if alpha == 0 {
        return None;
    }
    palette
        .iter()
        .map(|&(colour, cover)| {
            let differences = [
                colour[0].abs_diff(red),
                colour[1].abs_diff(green),
                colour[2].abs_diff(blue),
            ];
            (differences, cover)
        })
        .filter(|(differences, _)| differences.iter().all(|&gap| gap <= COLOUR_TOLERANCE))
        .min_by_key(|(differences, _)| differences.iter().map(|&gap| u16::from(gap)).sum::<u16>())
        .map(|(_, cover)| cover)
}

/// Services blend colours along the limits when they reduce a map: such a pixel takes the word that
/// most of its neighbours have. An unknown colour that covers more stays without a word.
fn without_blends(
    words: &[Word],
    palette: &[([u8; 3], LandCover)],
    columns: usize,
) -> Vec<Option<LandCover>> {
    const PASSES: usize = 2;
    let mut covers: Vec<Option<LandCover>> = words
        .iter()
        .map(|word| match_colour(palette, word.0))
        .collect();
    let rows = words.len() / columns;
    for _ in 0..PASSES {
        let known = covers.clone();
        for (index, cover) in covers.iter_mut().enumerate() {
            if cover.is_some() || words[index].is_hole() {
                continue;
            }
            let (row, column) = (index / columns, index % columns);
            let neighbours: Vec<LandCover> = (row.saturating_sub(1)..(row + 2).min(rows))
                .flat_map(|row| {
                    (column.saturating_sub(1)..(column + 2).min(columns))
                        .map(move |column| row * columns + column)
                })
                .filter_map(|near| known[near])
                .collect();
            *cover = neighbours
                .iter()
                .copied()
                .max_by_key(|wanted| neighbours.iter().filter(|near| *near == wanted).count());
        }
    }
    covers
}

fn pixel_centres(area: &Area, pixel_size: f64) -> anyhow::Result<Points> {
    Ok(Points {
        first: dvec2(area.west + 0.5 * pixel_size, area.north - 0.5 * pixel_size),
        spacing: pixel_size,
        columns: steps(area.width(), pixel_size)?,
        rows: steps(area.height(), pixel_size)?,
    })
}

fn steps(length: f64, spacing: f64) -> anyhow::Result<usize> {
    ensure!(
        spacing.is_finite() && spacing > 0.0,
        "spacing: expected a number above 0, got {spacing}"
    );
    let steps = (length / spacing - 1e-6).ceil().max(1.0);
    ensure!(
        steps < MOST_SAMPLES as f64,
        "area: too large for a spacing of {spacing} m"
    );
    Ok(steps as usize)
}

/// What a raster holds. A result that touches a hole is a hole: data is never invented.
trait Sample: Copy + Send + 'static {
    const HOLE: Self;

    /// `corners` never holds a hole and `weights` sum to 1.
    fn blend(corners: [Self; 4], weights: [f64; 4]) -> Self;

    fn is_hole(&self) -> bool;

    fn from_tiff(
        samples: DecodingResult,
        color_type: ColorType,
        no_data: Option<f64>,
    ) -> anyhow::Result<Vec<Self>>;

    /// Width, height and samples of the answer of a WMS.
    fn decode_wms_tile(bytes: &[u8], kind: SourceKind) -> anyhow::Result<(u32, u32, Vec<Self>)>;
}

impl Sample for f32 {
    const HOLE: Self = Self::NAN;

    fn blend(corners: [Self; 4], weights: [f64; 4]) -> Self {
        corners
            .iter()
            .zip(weights)
            .map(|(&corner, weight)| f64::from(corner) * weight)
            .sum::<f64>() as Self
    }

    fn is_hole(&self) -> bool {
        self.is_nan()
    }

    fn from_tiff(
        samples: DecodingResult,
        color_type: ColorType,
        no_data: Option<f64>,
    ) -> anyhow::Result<Vec<Self>> {
        ensure!(
            matches!(color_type, ColorType::Gray(_)),
            "expected a GeoTIFF with a single band, got {color_type:?}"
        );
        let heights: Vec<f32> = match samples {
            DecodingResult::F32(heights) => heights,
            DecodingResult::F64(heights) => {
                heights.into_iter().map(|height| height as f32).collect()
            }
            DecodingResult::I16(heights) => heights.into_iter().map(f32::from).collect(),
            DecodingResult::U16(heights) => heights.into_iter().map(f32::from).collect(),
            DecodingResult::I32(heights) => {
                heights.into_iter().map(|height| height as f32).collect()
            }
            _ => bail!("expected elevation as 16 or 32-bit integers, or as 32 or 64-bit floats"),
        };
        let no_data = no_data.map(|value| value as f32);
        Ok(heights
            .into_iter()
            .map(|height| {
                if Some(height) == no_data || !PLAUSIBLE_ELEVATIONS.contains(&height) {
                    Self::HOLE
                } else {
                    height
                }
            })
            .collect())
    }

    fn decode_wms_tile(bytes: &[u8], kind: SourceKind) -> anyhow::Result<(u32, u32, Vec<Self>)> {
        let mut geotiff = GeoTiff::<Self>::decode(bytes)?;
        if let SourceKind::WmsElevation { lowest_height, .. } = kind {
            for height in &mut geotiff.samples {
                if *height < lowest_height {
                    *height = Self::HOLE;
                }
            }
        }
        Ok((geotiff.columns, geotiff.rows, geotiff.samples))
    }
}

impl Sample for [u8; 4] {
    const HOLE: Self = [0; 4];

    fn blend(corners: [Self; 4], weights: [f64; 4]) -> Self {
        std::array::from_fn(|channel| {
            corners
                .iter()
                .zip(weights)
                .map(|(corner, weight)| f64::from(corner[channel]) * weight)
                .sum::<f64>()
                .round() as u8
        })
    }

    fn is_hole(&self) -> bool {
        self[3] == 0
    }

    fn from_tiff(
        samples: DecodingResult,
        color_type: ColorType,
        _no_data: Option<f64>,
    ) -> anyhow::Result<Vec<Self>> {
        match (samples, color_type) {
            (DecodingResult::U8(samples), ColorType::RGB(8)) => Ok(samples
                .as_chunks::<3>()
                .0
                .iter()
                .map(|&[red, green, blue]| [red, green, blue, u8::MAX])
                .collect()),
            (DecodingResult::U8(samples), ColorType::RGBA(8)) => {
                Ok(samples.as_chunks::<4>().0.to_vec())
            }
            (_, color_type) => {
                bail!("expected a GeoTIFF in 8-bit RGB or RGBA, got {color_type:?}")
            }
        }
    }

    fn decode_wms_tile(bytes: &[u8], _kind: SourceKind) -> anyhow::Result<(u32, u32, Vec<Self>)> {
        let image = image::load_from_memory(bytes)
            .context("expected a PNG or JPEG image")?
            .into_rgba8();
        let (columns, rows) = image.dimensions();
        Ok((columns, rows, image.pixels().map(|pixel| pixel.0).collect()))
    }
}

/// A pixel of a land cover map. Its colour is a word: the nearest pixel is taken, never a blend.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Word([u8; 4]);

impl Sample for Word {
    const HOLE: Self = Self([0; 4]);

    fn blend(corners: [Self; 4], weights: [f64; 4]) -> Self {
        let (nearest, _) = corners
            .into_iter()
            .zip(weights)
            .max_by(|(_, first), (_, second)| first.total_cmp(second))
            .expect("there are four corners");
        nearest
    }

    fn is_hole(&self) -> bool {
        self.0.is_hole()
    }

    fn from_tiff(
        samples: DecodingResult,
        color_type: ColorType,
        no_data: Option<f64>,
    ) -> anyhow::Result<Vec<Self>> {
        let pixels = <[u8; 4]>::from_tiff(samples, color_type, no_data)?;
        Ok(pixels.into_iter().map(Self).collect())
    }

    fn decode_wms_tile(bytes: &[u8], kind: SourceKind) -> anyhow::Result<(u32, u32, Vec<Self>)> {
        let (columns, rows, pixels) = <[u8; 4]>::decode_wms_tile(bytes, kind)?;
        Ok((columns, rows, pixels.into_iter().map(Self).collect()))
    }
}

struct GeoTiff<S> {
    columns: u32,
    rows: u32,
    /// North-west corner of the first pixel.
    corner: DVec2,
    pixel_size: DVec2,
    samples: Vec<S>,
}

impl<S: Sample> GeoTiff<S> {
    fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        let mut decoder = Decoder::new(Cursor::new(bytes)).context("expected a GeoTIFF")?;
        let (columns, rows) = decoder.dimensions()?;
        let scale = decoder
            .get_tag_f64_vec(Tag::ModelPixelScaleTag)
            .context("expected a GeoTIFF with a pixel size (ModelPixelScale)")?;
        let tie_point = decoder
            .get_tag_f64_vec(Tag::ModelTiepointTag)
            .context("expected a GeoTIFF with a position (ModelTiepoint)")?;
        let (&[scale_x, scale_y, ..], &[column, row, _, east, north, ..]) =
            (scale.as_slice(), tie_point.as_slice())
        else {
            bail!("expected a GeoTIFF with 2 pixel sizes and a tie point of 6 numbers");
        };
        ensure!(
            scale_x > 0.0 && scale_y > 0.0,
            "expected a GeoTIFF with pixel sizes above 0, got {scale_x} and {scale_y}"
        );
        let pixel_size = dvec2(scale_x, scale_y);
        let mut corner = dvec2(east - column * scale_x, north + row * scale_y);
        let keys = decoder
            .get_tag_u16_vec(Tag::GeoKeyDirectoryTag)
            .unwrap_or_default();
        if keys
            .as_chunks::<4>()
            .0
            .iter()
            .any(|&[key, _, _, value]| key == RASTER_TYPE_KEY && value == PIXEL_IS_POINT)
        {
            corner += dvec2(-0.5, 0.5) * pixel_size;
        }
        let no_data = decoder
            .get_tag_ascii_string(Tag::GdalNodata)
            .ok()
            .and_then(|text| text.trim_matches(['\0', ' ']).parse().ok());

        let color_type = decoder.colortype()?;
        let samples = S::from_tiff(decoder.read_image()?, color_type, no_data)?;
        ensure!(
            samples.len() == columns as usize * rows as usize,
            "expected {columns} x {rows} samples, got {}",
            samples.len()
        );
        Ok(Self {
            columns,
            rows,
            corner,
            pixel_size,
            samples,
        })
    }
}

/// The tiles asked from a WMS, in source coordinates. They are always at the same places, so that
/// neighbouring areas ask for the same ones and find them in the cache.
struct TileLattice {
    /// North-west corner of the first tile.
    corner: DVec2,
    pixel_size: f64,
    tile_pixels: u32,
    tiles_across: usize,
    tiles_down: usize,
}

impl TileLattice {
    /// `pixel_size` is the smallest one the service has.
    fn covering(
        converter: &Converter,
        area: &Area,
        spacing: f64,
        pixel_size: f64,
        tile_pixels: u32,
    ) -> anyhow::Result<Self> {
        let bounds = converter.source_bounds(area)?;
        let units_per_metre = bounds.width() / area.width();
        let pixel_size = pixel_size * pixel_size_factor(spacing * units_per_metre / pixel_size);
        let tile_size = pixel_size * f64::from(tile_pixels);
        // One more pixel on each side, for the interpolation.
        let first_column = ((bounds.west - pixel_size) / tile_size).floor();
        let last_column = ((bounds.east + pixel_size) / tile_size).floor();
        let first_row = ((bounds.south - pixel_size) / tile_size).floor();
        let last_row = ((bounds.north + pixel_size) / tile_size).floor();
        Ok(Self {
            corner: dvec2(first_column, last_row + 1.0) * tile_size,
            pixel_size,
            tile_pixels,
            tiles_across: (last_column - first_column) as usize + 1,
            tiles_down: (last_row - first_row) as usize + 1,
        })
    }

    /// Rows go from north to south.
    fn boxes(&self) -> Vec<Area> {
        let tile_size = self.pixel_size * f64::from(self.tile_pixels);
        // Counted in tiles from the origin, so that addresses do not depend on the first one.
        let first_column = (self.corner.x / tile_size).round();
        let first_row = (self.corner.y / tile_size).round();
        let mut boxes = Vec::with_capacity(self.tiles_across * self.tiles_down);
        for row in 0..self.tiles_down {
            for column in 0..self.tiles_across {
                let west = (first_column + column as f64) * tile_size;
                let south = (first_row - row as f64 - 1.0) * tile_size;
                boxes.push(Area {
                    west,
                    south,
                    east: west + tile_size,
                    north: south + tile_size,
                });
            }
        }
        boxes
    }
}

/// Tiles of the same size, side by side, in source coordinates. Rows go from north to south.
struct Mosaic<S> {
    /// North-west corner of the first pixel.
    corner: DVec2,
    pixel_size: DVec2,
    tile_columns: usize,
    tile_rows: usize,
    tiles_across: usize,
    tiles: Vec<Vec<S>>,
}

impl<S: Sample> Mosaic<S> {
    fn load(
        downloader: &Downloader,
        source: &Source,
        converter: &Converter,
        area: &Area,
        spacing: f64,
    ) -> anyhow::Result<Self> {
        match source.kind {
            SourceKind::WmsImage {
                pixel_size,
                tile_pixels,
            }
            | SourceKind::WmsLandCover {
                pixel_size,
                tile_pixels,
            }
            | SourceKind::WmsElevation {
                pixel_size,
                tile_pixels,
                ..
            } => {
                let lattice =
                    TileLattice::covering(converter, area, spacing, pixel_size, tile_pixels)?;
                let mut mosaic = Self::download(downloader, source, &lattice)?;
                if matches!(source.kind, SourceKind::WmsElevation { .. }) {
                    mosaic.widen_holes();
                }
                Ok(mosaic)
            }
            _ => {
                let geotiff = downloader.fetch(source, &[], GeoTiff::decode)?;
                Ok(Self {
                    corner: geotiff.corner,
                    pixel_size: geotiff.pixel_size,
                    tile_columns: geotiff.columns as usize,
                    tile_rows: geotiff.rows as usize,
                    tiles_across: 1,
                    tiles: vec![geotiff.samples],
                })
            }
        }
    }

    fn download(
        downloader: &Downloader,
        source: &Source,
        lattice: &TileLattice,
    ) -> anyhow::Result<Self> {
        let &TileLattice {
            tile_pixels,
            tiles_across,
            tiles_down,
            ..
        } = lattice;
        ensure!(
            tiles_across.saturating_mul(tiles_down) <= MOST_TILES,
            "area: needs {tiles_across} x {tiles_down} downloads, the limit is {MOST_TILES}. Expected a smaller area or a larger spacing"
        );
        let boxes = lattice.boxes();
        let mut tiles = Vec::with_capacity(boxes.len());
        for group in boxes.chunks(PARALLEL_DOWNLOADS) {
            let results: Vec<_> = thread::scope(|scope| {
                let downloads: Vec<_> = group
                    .iter()
                    .map(|tile| {
                        scope.spawn(move || {
                            download_tile::<S>(downloader, source, tile, tile_pixels)
                        })
                    })
                    .collect();
                downloads
                    .into_iter()
                    .map(|download| download.join().expect("a download thread panicked"))
                    .collect()
            });
            for tile in results {
                tiles.push(tile?);
            }
        }
        Ok(Self {
            corner: lattice.corner,
            pixel_size: DVec2::splat(lattice.pixel_size),
            tile_columns: tile_pixels as usize,
            tile_rows: tile_pixels as usize,
            tiles_across,
            tiles,
        })
    }

    /// Drops the pixels around the holes. A height next to a hole can be slightly blended with the
    /// "no data" value, by a few metres, which no threshold can detect.
    fn widen_holes(&mut self) {
        let columns = (self.tiles_across * self.tile_columns) as i64;
        let rows = (self.tiles.len() / self.tiles_across * self.tile_rows) as i64;
        let mut blended = Vec::new();
        for row in 0..rows {
            for column in 0..columns {
                if self.pixel(column, row).is_hole() {
                    blended.extend(
                        (-1..=1)
                            .flat_map(|y| (-1..=1).map(move |x| (column + x, row + y)))
                            .filter(|&(column, row)| !self.pixel(column, row).is_hole()),
                    );
                }
            }
        }
        for (column, row) in blended {
            if let Some((tile, index)) = self.location(column, row) {
                self.tiles[tile][index] = S::HOLE;
            }
        }
    }

    /// Bilinear interpolation between pixel centres.
    fn sample(&self, position: DVec2) -> S {
        let column = (position.x - self.corner.x) / self.pixel_size.x - 0.5;
        let row = (self.corner.y - position.y) / self.pixel_size.y - 0.5;
        let (left, top) = (column.floor(), row.floor());
        let (right_weight, bottom_weight) = (column - left, row - top);
        let (left, top) = (left as i64, top as i64);
        let weights = [
            (1.0 - right_weight) * (1.0 - bottom_weight),
            right_weight * (1.0 - bottom_weight),
            (1.0 - right_weight) * bottom_weight,
            right_weight * bottom_weight,
        ];
        let mut corners = [
            self.pixel(left, top),
            self.pixel(left + 1, top),
            self.pixel(left, top + 1),
            self.pixel(left + 1, top + 1),
        ];
        let weighted_corners = || corners.iter().copied().zip(weights);
        if weighted_corners().any(|(corner, weight)| corner.is_hole() && weight > LEAST_WEIGHT) {
            return S::HOLE;
        }
        // A hole that does not count is replaced, because NaN times 0 is still NaN.
        let (heaviest, _) = weighted_corners()
            .max_by(|(_, first), (_, second)| first.total_cmp(second))
            .expect("there are four corners");
        for corner in &mut corners {
            if corner.is_hole() {
                *corner = heaviest;
            }
        }
        S::blend(corners, weights)
    }

    fn pixel(&self, column: i64, row: i64) -> S {
        self.location(column, row)
            .map_or(S::HOLE, |(tile, index)| self.tiles[tile][index])
    }

    /// Tile and index in it, `None` outside the mosaic.
    fn location(&self, column: i64, row: i64) -> Option<(usize, usize)> {
        let column = usize::try_from(column).ok()?;
        let row = usize::try_from(row).ok()?;
        let tile_column = column / self.tile_columns;
        let tile = row / self.tile_rows * self.tiles_across + tile_column;
        (tile_column < self.tiles_across && tile < self.tiles.len()).then(|| {
            let index = row % self.tile_rows * self.tile_columns + column % self.tile_columns;
            (tile, index)
        })
    }
}

/// A coarse grid asks the service for larger pixels, by powers of 2, instead of downloading details
/// that it would skip.
fn pixel_size_factor(wanted_ratio: f64) -> f64 {
    // The tolerance is for projections whose metre is not exactly the metre of the route.
    2.0_f64.powi((wanted_ratio.log2() + 0.05).max(0.0) as i32)
}

fn tile_values(tile: &Area, tile_pixels: u32) -> Vec<(&'static str, String)> {
    let mut values = tile.placeholder_values().to_vec();
    values.push(("width", tile_pixels.to_string()));
    values.push(("height", tile_pixels.to_string()));
    values
}

/// What an import of this area would ask from a WMS, each one for `tile_pixels` x `tile_pixels`
/// pixels. Nothing for the other kinds of sources.
pub fn raster_addresses(
    source: &Source,
    route: &Projection,
    area: &Area,
    spacing: f64,
) -> anyhow::Result<BTreeSet<String>> {
    let (SourceKind::WmsImage {
        pixel_size,
        tile_pixels,
    }
    | SourceKind::WmsLandCover {
        pixel_size,
        tile_pixels,
    }
    | SourceKind::WmsElevation {
        pixel_size,
        tile_pixels,
        ..
    }) = source.kind
    else {
        return Ok(BTreeSet::new());
    };
    let converter = Converter::new(source.projection, route)?;
    let area = with_last_points(area, spacing);
    let lattice = TileLattice::covering(&converter, &area, spacing, pixel_size, tile_pixels)?;
    lattice
        .boxes()
        .iter()
        .map(|tile| -> anyhow::Result<String> {
            match source.request(&tile_values(tile, tile_pixels))? {
                Location::Network(address) => Ok(address.into()),
                Location::File(_) => bail!("address: expected an http or https address"),
            }
        })
        .collect()
}

/// The last points can be up to one step beyond the area.
fn with_last_points(area: &Area, spacing: f64) -> Area {
    Area {
        south: area.south - spacing,
        east: area.east + spacing,
        ..*area
    }
}

fn download_tile<S: Sample>(
    downloader: &Downloader,
    source: &Source,
    tile: &Area,
    tile_pixels: u32,
) -> anyhow::Result<Vec<S>> {
    downloader.fetch(source, &tile_values(tile, tile_pixels), |bytes| {
        let (columns, rows, samples) = S::decode_wms_tile(bytes, source.kind)?;
        ensure!(
            (columns, rows) == (tile_pixels, tile_pixels),
            "expected {tile_pixels} x {tile_pixels} pixels, got {columns} x {rows}"
        );
        Ok(samples)
    })
}

fn resample<S: Sample>(
    downloader: &Downloader,
    source: &Source,
    route: &Projection,
    area: &Area,
    points: &Points,
) -> anyhow::Result<Vec<S>> {
    let &Points {
        first,
        spacing,
        columns,
        rows,
    } = points;
    ensure!(
        columns.saturating_mul(rows) <= MOST_SAMPLES,
        "area: {columns} x {rows} samples is above the limit of {MOST_SAMPLES}"
    );
    let converter = Converter::new(source.projection, route)?;
    let area = with_last_points(area, spacing);
    let mosaic = Mosaic::load(downloader, source, &converter, &area, spacing)?;

    let control_columns = columns / CONTROL_STEP + 2;
    let control_rows = rows / CONTROL_STEP + 2;
    let mut control_points = Vec::with_capacity(control_columns * control_rows);
    for row in 0..control_rows {
        for column in 0..control_columns {
            let offset = dvec2(column as f64, -(row as f64)) * CONTROL_STEP as f64 * spacing;
            control_points.push(converter.route_to_source(first + offset)?);
        }
    }

    let mut samples = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        let north_control = row / CONTROL_STEP * control_columns;
        let row_ratio = (row % CONTROL_STEP) as f64 / CONTROL_STEP as f64;
        for column in 0..columns {
            let north_west = north_control + column / CONTROL_STEP;
            let south_west = north_west + control_columns;
            let column_ratio = (column % CONTROL_STEP) as f64 / CONTROL_STEP as f64;
            let north =
                control_points[north_west].lerp(control_points[north_west + 1], column_ratio);
            let south =
                control_points[south_west].lerp(control_points[south_west + 1], column_ratio);
            samples.push(mosaic.sample(north.lerp(south, row_ratio)));
        }
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 x 2 tiles of 2 x 2 pixels of 1 m. Heights grow by 1 per column and by 10 per row.
    fn mosaic() -> Mosaic<f32> {
        Mosaic {
            corner: dvec2(0.0, 4.0),
            pixel_size: DVec2::ONE,
            tile_columns: 2,
            tile_rows: 2,
            tiles_across: 2,
            tiles: vec![
                vec![0.0, 1.0, 10.0, 11.0],
                vec![2.0, 3.0, 12.0, 13.0],
                vec![20.0, 21.0, 30.0, 31.0],
                vec![22.0, 23.0, 32.0, 33.0],
            ],
        }
    }

    #[test]
    fn sampling_crosses_tiles() {
        let height = mosaic().sample(dvec2(1.7, 2.2));
        assert!((height - 14.2).abs() < 1e-4, "{height}");
    }

    #[test]
    fn holes_are_widened_and_never_filled() {
        let mut mosaic = mosaic();
        mosaic.tiles[3][3] = f32::NAN;
        mosaic.widen_holes();
        assert!(mosaic.sample(dvec2(2.0, 2.0)).is_nan());
        // Exactly on the last column of pixels before the hole.
        assert_eq!(mosaic.sample(dvec2(1.5, 2.0)), 16.0);
    }

    #[test]
    fn colours_are_matched_and_never_blended() {
        let (crop, water) = (Word([222, 207, 85, 255]), Word([51, 117, 161, 255]));
        let mosaic = Mosaic {
            corner: dvec2(0.0, 1.0),
            pixel_size: DVec2::ONE,
            tile_columns: 2,
            tile_rows: 1,
            tiles_across: 1,
            tiles: vec![vec![crop, water]],
        };
        assert_eq!(mosaic.sample(dvec2(0.9, 0.5)), crop);
        assert_eq!(mosaic.sample(dvec2(1.1, 0.5)), water);

        let palette = [([222, 207, 85], LandCover::Crop)];
        let matched = |pixel| match_colour(&palette, pixel);
        assert_eq!(matched([218, 210, 85, 255]), Some(LandCover::Crop));
        assert_eq!(matched([215, 207, 85, 255]), None);
        assert_eq!(matched([222, 207, 85, 0]), None);

        let blend = Word([136, 162, 123, 255]);
        let known = Some(LandCover::Crop);
        assert_eq!(
            without_blends(&[crop, blend, crop], &palette, 3),
            [known; 3]
        );
        assert_eq!(
            without_blends(&[Word::HOLE, crop], &palette, 2),
            [None, known]
        );
    }

    #[test]
    fn coarse_grids_ask_for_larger_pixels() {
        for (ratio, factor) in [
            (0.5, 1.0),
            (1.0, 1.0),
            (1.99, 2.0),
            (3.0, 2.0),
            (64.0, 64.0),
        ] {
            assert_eq!(pixel_size_factor(ratio), factor, "{ratio}");
        }
    }
}
