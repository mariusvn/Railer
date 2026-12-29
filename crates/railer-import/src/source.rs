//! `content/sources/<country>.ron`: where the real data of a country comes from. Adding a country
//! only takes a new file.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, bail, ensure};
use proj4rs::Proj;
use railer_sim::format::ContentFile;
use ron::extensions::Extensions;
use serde::Deserialize;
use url::Url;

const BOUNDING_BOX: [&str; 4] = ["west", "south", "east", "north"];
const LARGEST_TILE_PIXELS: u32 = 8192;
const WGS84: u16 = 4326;
/// Query parameters that carry a secret. A source file is meant to be shared.
const SECRET_PARAMETERS: [&str; 8] = [
    "key",
    "apikey",
    "api_key",
    "api-key",
    "token",
    "access_token",
    "password",
    "secret",
];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceFile {
    pub version: u32,
    pub country: String,
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Unique in the file. Stays the same when the name or the address changes.
    pub id: String,
    pub name: String,
    pub kind: SourceKind,
    /// Address with placeholders in its query, or for the file kinds a path relative to the folder
    /// of the source file.
    ///
    /// `{west}`, `{south}`, `{east}` and `{north}` are in the projection of the source. Their place
    /// in the address sets the axis order the service expects: WMS 1.3.0 wants south before west
    /// for EPSG:4326, but west before south for most national projections.
    /// `{width}` and `{height}` are pixels (WMS). `{start}` and `{count}` are features (WFS).
    pub address: String,
    /// EPSG code of the requests and of the data received.
    pub projection: u16,
    pub licence: String,
    /// Text to display wherever the data is used.
    pub attribution: String,
    /// Which property of the source holds each field. The other properties are ignored.
    #[serde(default)]
    pub fields: BTreeMap<Field, String>,
    /// What the words used by the source mean, for the fields that hold a direction or a side.
    #[serde(default)]
    pub meanings: BTreeMap<String, Meaning>,
    /// What to plant for each word of the field `Category`, for vegetation. For Overpass, the word
    /// is the value of the first tag present among `wetland`, `natural` and `landuse`. The areas
    /// with another word are left out, and listed among the skipped features.
    #[serde(default)]
    pub vegetation: BTreeMap<String, Planting>,
    /// What covers the ground for each word of the field `Category`, for roads and paved areas. For
    /// Overpass, which then only gives paved areas, the word is the value of the tag `surface`, or
    /// without it of the first one present among `area:highway`, `highway`, `railway`, `amenity`
    /// and `place`.
    /// The other words are treated as for `vegetation`.
    #[serde(default)]
    pub paving: BTreeMap<String, Paving>,
    /// What each colour of a land cover map means, written `#RRGGBB`. The pixels of another colour
    /// are left out.
    #[serde(default)]
    pub land_cover: BTreeMap<String, LandCover>,
    /// Announced before the download, for files that do not depend on the area.
    #[serde(default)]
    pub approximate_megabytes: Option<f64>,
    /// Only used by elevation sources.
    #[serde(default)]
    pub elevation: ElevationContent,
    /// Features needed as far as the horizon, such as water, and not only around the track.
    #[serde(default)]
    pub reaches_horizon: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Planting {
    /// Names of species or of mixes, as in the vegetation areas of a route.
    pub plants: Vec<String>,
    pub plants_per_hectare: f64,
    /// Where areas overlap, only the one with the highest priority is planted, then the smallest.
    #[serde(default)]
    pub priority: u8,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Paving {
    pub surface: Surface,
    /// Of the roads whose width is not known, in metres. Not used for areas.
    #[serde(default)]
    pub usual_width: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum Surface {
    Asphalt,
    /// Worn and patched, or macadam.
    OldAsphalt,
    Concrete,
    PavingStones,
    Gravel,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum LandCover {
    Crop,
    PloughedField,
    Grass,
    Vineyard,
    Scrub,
    Broadleaved,
    Conifer,
    BareGround,
    /// Roads, yards and buildings.
    Sealed,
    Water,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
pub enum ElevationContent {
    #[default]
    Ground,
    /// With buildings, trees and most bridges.
    Surface,
    HeightAboveGround,
}

/// Pixel sizes are in the units of the projection.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub enum SourceKind {
    /// Answers in PNG or JPEG.
    WmsImage {
        pixel_size: f64,
        tile_pixels: u32,
    },
    /// Like `WmsImage`, but the answer is a map whose colours are words, listed in `land_cover`.
    WmsLandCover {
        pixel_size: f64,
        tile_pixels: u32,
    },
    /// Answers in GeoTIFF, which states where data is missing. Heights below `lowest_height` are
    /// missing data too: some services blend their "no data" value with the heights around it.
    WmsElevation {
        pixel_size: f64,
        tile_pixels: u32,
        lowest_height: f32,
    },
    GeoTiffImage,
    GeoTiffElevation,
    /// Answers in GeoJSON.
    Wfs {
        content: FeatureContent,
        features_per_request: u32,
    },
    /// Answers in JSON with `out body geom`. Reads the usual OpenStreetMap tags.
    Overpass,
    GeoJson {
        content: FeatureContent,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum FeatureContent {
    Tracks,
    /// Signals and lineside signs.
    Signals,
    LevelCrossings,
    Buildings,
    /// Outlines of canals, lakes, lagoons... The sea comes from the coastlines of Overpass.
    Water,
    /// Outlines of woods, hedges, vineyards...
    Vegetation,
    /// Centre lines, only of those on the ground: the address leaves out bridges and tunnels.
    Roads,
    /// Outlines of car parks, squares...
    PavedAreas,
    Gradients,
    Curves,
    /// The shape of whole lines, on which kilometre points are placed.
    LineShapes,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
pub enum Field {
    Identifier,
    Name,
    /// Code of the source for the type of signal, crossing, vegetation...
    Category,
    Line,
    /// Number of the part, for a line cut in several pieces.
    LinePart,
    Track,
    KilometrePoint,
    EndKilometrePoint,
    /// End of a section, in the projection of the source. Its start is the geometry.
    EndEast,
    EndNorth,
    /// In km/h.
    MaximumSpeed,
    /// In millimetres.
    Gauge,
    /// In volts.
    Voltage,
    Service,
    /// In metres.
    Height,
    Use,
    /// In per mille. Positive uphill, unless `GradientDirection` is given.
    Gradient,
    GradientDirection,
    /// In metres, 0 when straight. Positive to the right, unless `CurveDirection` is given.
    Radius,
    CurveDirection,
    /// Trains concerned, seen along the kilometre points.
    RunningDirection,
    Side,
    /// Whether there is always water. When it means `Intermittent`, the feature is left out.
    Permanence,
    /// In metres.
    Width,
    LaneCount,
    /// From 1 for the main roads of the country to 6 for paths.
    Importance,
    /// 0 on the ground, above it on a bridge, below it in a pipe. Water is only read on the ground.
    Layer,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum Meaning {
    Uphill,
    Downhill,
    Level,
    Left,
    Right,
    Straight,
    Above,
    IncreasingKilometrePoints,
    DecreasingKilometrePoints,
    BothDirections,
    Intermittent,
}

pub(crate) enum Location {
    Network(Url),
    File(PathBuf),
}

impl SourceFile {
    /// The servers that will be contacted, to be shown before the first download. No other server
    /// is: a redirect to another one is refused.
    pub fn hosts(&self) -> BTreeSet<String> {
        self.sources
            .iter()
            .filter_map(|source| Url::parse(&source.address).ok())
            .filter_map(|address| {
                let host = address.host_str()?;
                Some(match address.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host.to_owned(),
                })
            })
            .collect()
    }
}

impl ContentFile for SourceFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        ron::Options::default()
            .with_default_extension(Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(|error| anyhow::anyhow!("line {}: {}", error.span.start.line, error.code))
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure_text("country", &self.country)?;
        let mut identifiers = HashSet::new();
        for source in &self.sources {
            source
                .validate()
                .with_context(|| format!("source `{}`", source.id))?;
            ensure!(
                identifiers.insert(&source.id),
                "source `{}`: id: already used",
                source.id
            );
        }
        Ok(())
    }
}

impl Source {
    fn validate(&self) -> anyhow::Result<()> {
        ensure_text("id", &self.id)?;
        ensure_text("name", &self.name)?;
        ensure_text("licence", &self.licence)?;
        ensure_text("attribution", &self.attribution)?;
        ensure!(
            Proj::from_epsg_code(self.projection).is_ok(),
            "projection: EPSG:{} is not supported",
            self.projection
        );

        let placeholders = placeholders(&self.address)?;
        let expected: BTreeSet<&str> = match self.kind {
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
                ensure!(
                    pixel_size.is_finite() && pixel_size > 0.0,
                    "kind.pixel_size: expected a number above 0, got {pixel_size}"
                );
                ensure!(
                    (1..=LARGEST_TILE_PIXELS).contains(&tile_pixels),
                    "kind.tile_pixels: expected 1 to {LARGEST_TILE_PIXELS}, got {tile_pixels}"
                );
                BOUNDING_BOX
                    .into_iter()
                    .chain(["width", "height"])
                    .collect()
            }
            SourceKind::Wfs {
                features_per_request,
                ..
            } => {
                ensure!(
                    features_per_request > 0,
                    "kind.features_per_request: expected a number above 0"
                );
                BOUNDING_BOX.into_iter().chain(["start", "count"]).collect()
            }
            SourceKind::Overpass => {
                ensure!(
                    self.projection == WGS84,
                    "projection: Overpass only uses EPSG:{WGS84}"
                );
                BOUNDING_BOX.into()
            }
            SourceKind::GeoJson { .. } if !placeholders.is_empty() => BOUNDING_BOX.into(),
            SourceKind::GeoJson { .. }
            | SourceKind::GeoTiffImage
            | SourceKind::GeoTiffElevation => BTreeSet::new(),
        };
        ensure!(
            placeholders == expected,
            "address: expected the placeholders {expected:?}, got {placeholders:?}"
        );
        self.location(&self.address)?;
        self.validate_vegetation()?;
        self.validate_paving()?;
        self.validate_land_cover()?;
        self.validate_fields()
    }

    fn validate_vegetation(&self) -> anyhow::Result<()> {
        let is_required = matches!(
            self.kind,
            SourceKind::Wfs {
                content: FeatureContent::Vegetation,
                ..
            } | SourceKind::GeoJson {
                content: FeatureContent::Vegetation,
            }
        );
        ensure!(
            !(is_required && self.vegetation.is_empty()),
            "vegetation: required for this content"
        );
        ensure!(
            is_required || self.kind == SourceKind::Overpass || self.vegetation.is_empty(),
            "vegetation: not used by this kind of source"
        );
        for (word, planting) in &self.vegetation {
            ensure!(
                !planting.plants.is_empty(),
                "vegetation.{word}: plants: expected at least one"
            );
            ensure!(
                planting.plants_per_hectare.is_finite() && planting.plants_per_hectare > 0.0,
                "vegetation.{word}: plants_per_hectare: expected a number above 0, got {}",
                planting.plants_per_hectare
            );
        }
        Ok(())
    }

    fn validate_paving(&self) -> anyhow::Result<()> {
        let content = match self.kind {
            SourceKind::Wfs { content, .. } | SourceKind::GeoJson { content } => Some(content),
            _ => None,
        };
        let is_required = matches!(
            content,
            Some(FeatureContent::Roads | FeatureContent::PavedAreas)
        );
        ensure!(
            !(is_required && self.paving.is_empty()),
            "paving: required for this content"
        );
        ensure!(
            is_required || self.kind == SourceKind::Overpass || self.paving.is_empty(),
            "paving: not used by this kind of source"
        );
        for (word, paving) in &self.paving {
            ensure!(
                paving
                    .usual_width
                    .map_or(content != Some(FeatureContent::Roads), |width| {
                        width.is_finite() && width > 0.0
                    }),
                "paving.{word}: usual_width: expected a number above 0"
            );
        }
        Ok(())
    }

    fn validate_land_cover(&self) -> anyhow::Result<()> {
        let is_required = matches!(self.kind, SourceKind::WmsLandCover { .. });
        ensure!(
            !(is_required && self.land_cover.is_empty()),
            "land_cover: required for this kind of source"
        );
        ensure!(
            is_required || self.land_cover.is_empty(),
            "land_cover: not used by this kind of source"
        );
        self.palette()?;
        Ok(())
    }

    /// The colours of `land_cover`, as red, green and blue.
    pub(crate) fn palette(&self) -> anyhow::Result<Vec<([u8; 3], LandCover)>> {
        self.land_cover
            .iter()
            .map(|(word, &cover)| {
                let colour = word
                    .strip_prefix('#')
                    .filter(|digits| {
                        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
                    })
                    .and_then(|digits| u32::from_str_radix(digits, 16).ok())
                    .with_context(|| {
                        format!("land_cover: expected a colour written `#RRGGBB`, got {word:?}")
                    })?;
                let [_, red, green, blue] = colour.to_be_bytes();
                Ok(([red, green, blue], cover))
            })
            .collect()
    }

    pub(crate) fn paving(&self, word: &str) -> anyhow::Result<Paving> {
        self.paving
            .get(word)
            .copied()
            .with_context(|| format!("no surface is chosen for {word:?}"))
    }

    pub(crate) fn planting(&self, word: &str) -> anyhow::Result<Planting> {
        self.vegetation
            .get(word)
            .cloned()
            .with_context(|| format!("no plant is chosen for {word:?}"))
    }

    fn validate_fields(&self) -> anyhow::Result<()> {
        let nothing: &[Field] = &[];
        let (required, optional) = match self.kind {
            SourceKind::Wfs { content, .. } | SourceKind::GeoJson { content } => content.fields(),
            _ => (nothing, nothing),
        };
        for field in required {
            ensure!(
                self.fields.contains_key(field),
                "fields.{field:?}: required for this content"
            );
        }
        for (field, property) in &self.fields {
            ensure!(
                required.contains(field) || optional.contains(field),
                "fields.{field:?}: not used by this kind of source"
            );
            ensure!(
                !property.is_empty(),
                "fields.{field:?}: expected the name of a property"
            );
        }
        Ok(())
    }

    /// Replaces the placeholders and checks the result.
    pub(crate) fn request(&self, values: &[(&str, String)]) -> anyhow::Result<Location> {
        let mut address = self.address.clone();
        for (name, value) in values {
            address = address.replace(&format!("{{{name}}}"), value);
        }
        self.location(&address)
    }

    fn location(&self, address: &str) -> anyhow::Result<Location> {
        match Url::parse(address) {
            Ok(url) => {
                check_address(&url)?;
                Ok(Location::Network(url))
            }
            Err(url::ParseError::RelativeUrlWithoutBase)
                if matches!(
                    self.kind,
                    SourceKind::GeoTiffImage
                        | SourceKind::GeoTiffElevation
                        | SourceKind::GeoJson { .. }
                ) =>
            {
                let path = Path::new(address);
                // Any other path could read a private file or contact a Windows network share.
                ensure!(
                    !address.contains(['\\', ':'])
                        && path
                            .components()
                            .all(|component| matches!(component, Component::Normal(_)))
                        && path.file_name().is_some(),
                    "address: expected a path below the folder of the source file, written with `/`, got `{address}`"
                );
                Ok(Location::File(path.to_owned()))
            }
            Err(error) => {
                bail!("address: expected an http or https address, got `{address}` ({error})")
            }
        }
    }
}

impl FeatureContent {
    /// Required, then optional.
    fn fields(self) -> (&'static [Field], &'static [Field]) {
        use Field::*;
        match self {
            Self::Tracks => (
                &[],
                &[
                    Identifier,
                    Name,
                    Line,
                    LinePart,
                    Track,
                    MaximumSpeed,
                    Gauge,
                    Voltage,
                    Service,
                ],
            ),
            Self::Signals | Self::LevelCrossings => (
                &[],
                &[
                    Identifier,
                    Name,
                    Category,
                    Line,
                    LinePart,
                    Track,
                    KilometrePoint,
                    RunningDirection,
                    Side,
                ],
            ),
            Self::Buildings => (&[], &[Identifier, Name, Height, Use]),
            Self::Water => (&[], &[Identifier, Permanence, Layer]),
            Self::Vegetation | Self::PavedAreas => (&[Category], &[Identifier]),
            Self::Roads => (&[Category], &[Identifier, Width, LaneCount, Importance]),
            Self::Gradients => (
                &[Line, KilometrePoint, EndKilometrePoint, Gradient],
                &[
                    Identifier,
                    LinePart,
                    Track,
                    EndEast,
                    EndNorth,
                    GradientDirection,
                ],
            ),
            Self::Curves => (
                &[Line, KilometrePoint, EndKilometrePoint, Radius],
                &[
                    Identifier,
                    LinePart,
                    Track,
                    EndEast,
                    EndNorth,
                    CurveDirection,
                ],
            ),
            Self::LineShapes => (
                &[Line, KilometrePoint, EndKilometrePoint],
                &[Identifier, LinePart, Name],
            ),
        }
    }
}

pub(crate) fn check_address(address: &Url) -> anyhow::Result<()> {
    ensure!(
        matches!(address.scheme(), "http" | "https"),
        "address: expected http or https, got `{}`",
        address.scheme()
    );
    ensure!(
        address.username().is_empty() && address.password().is_none(),
        "address: expected no user name and no password"
    );
    for (name, _) in address.query_pairs() {
        ensure!(
            !SECRET_PARAMETERS.contains(&name.to_lowercase().as_str()),
            "address: expected no secret, got the parameter `{name}`"
        );
    }
    Ok(())
}

fn placeholders(address: &str) -> anyhow::Result<BTreeSet<&str>> {
    let mut names = BTreeSet::new();
    let (before_query, mut rest) = address.split_once('?').unwrap_or((address, ""));
    ensure!(
        !before_query.contains('{'),
        "address: placeholders are only accepted after `?`"
    );
    while let Some((_, after_brace)) = rest.split_once('{') {
        let (name, after_name) = after_brace
            .split_once('}')
            .context("address: `{` without its `}`")?;
        names.insert(name);
        rest = after_name;
    }
    Ok(names)
}

fn ensure_text(name: &str, value: &str) -> anyhow::Result<()> {
    ensure!(!value.trim().is_empty(), "{name}: expected some text");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_addresses_are_refused() {
        let mut source = Source {
            id: "test".to_owned(),
            name: "Test".to_owned(),
            kind: SourceKind::GeoJson {
                content: FeatureContent::Tracks,
            },
            address: String::new(),
            projection: 4326,
            licence: "None".to_owned(),
            attribution: "Nobody".to_owned(),
            fields: BTreeMap::new(),
            meanings: BTreeMap::new(),
            vegetation: BTreeMap::new(),
            paving: BTreeMap::new(),
            land_cover: BTreeMap::new(),
            approximate_megabytes: None,
            elevation: ElevationContent::Ground,
            reaches_horizon: false,
        };
        for accepted in [
            "https://example.org/tracks?box={south},{west},{north},{east}",
            "http://localhost:8080/tracks",
            "folder/tracks.geojson",
        ] {
            source.address = accepted.to_owned();
            source.validate().unwrap();
        }
        for refused in [
            "",
            "ftp://example.org/tracks",
            "file:///C:/tracks.geojson",
            "https://user:password@example.org/tracks",
            "https://example.org/tracks?token=1234",
            "https://example.org/{west}/{south}/{east}/{north}",
            "https://example.org/tracks?west={west}",
            "../tracks.geojson",
            "/tracks.geojson",
            "C:/tracks.geojson",
            r"\\server\share\tracks.geojson",
        ] {
            source.address = refused.to_owned();
            assert!(source.validate().is_err(), "{refused}");
        }
        source.kind = SourceKind::Overpass;
        source.address = "tracks.json?{south},{west},{north},{east}".to_owned();
        assert!(source.validate().is_err(), "Overpass on a local file");
    }
}
