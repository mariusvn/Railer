//! Downloads and converts real data for the editor. The game and the simulation never depend on it.
//!
//! Everything returned is in route coordinates: metres east (`x`) and north (`y`) of the centre of
//! the route projection. Calls block until the data is there, so they belong on a background thread.

mod download;
mod features;
mod geojson;
mod kilometre_point;
pub mod laying;
mod overpass;
mod projection;
mod raster;
mod source;

pub use download::{DownloadedFiles, Downloader};
pub use features::{
    Building, CurveSection, GradientSection, ImportedFeatures, LineSection, LineShape, PavedArea,
    PlantedArea, RailwayPoint, RailwayPointKind, Road, RunningDirection, Side, SkippedFeature,
    Track, TrackStructure, WaterArea, import_features,
};
pub use kilometre_point::{KilometreReference, parse_kilometre_point};
pub use projection::{Area, Converter};
pub use raster::{
    ElevationGrid, ImageTile, LandCoverGrid, import_elevation, import_image, import_land_cover,
    raster_addresses,
};
pub use source::{
    ElevationContent, FeatureContent, Field, LandCover, Meaning, Paving, Planting, Source,
    SourceFile, SourceKind, Surface,
};
