//! Reads the track and the scenery of a route, whole or cut into squares: see [`super::squares`].

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::Context;

use super::imported_scenery::{self, BUILDINGS_FILE, PACK_FILES, VEGETATION_FILE};
use super::network::NetworkFile;
use super::route::RouteFile;
use super::scenery::SceneryFile;
use super::squares::{SquareId, SquareIndexFile, SquareTrackFile, join_scenery, join_tracks};
use super::track::TrackFile;
use super::{ContentFile, parse};
use crate::track::Track;

pub const ROUTE_FILE: &str = "route.ron";
pub const TRACK_FILE: &str = "track.ron";
pub const SCENERY_FILE: &str = "scenery.ron";
pub const SQUARES_FILE: &str = "squares.ron";
pub const NETWORK_FILE: &str = "network.ron";

/// Gives the content of a file by its name, such as `squares/0_1/track.ron`, or None when there is none.
pub type FileReader<'a> = dyn Fn(&str) -> anyhow::Result<Option<Vec<u8>>> + 'a;

/// Whether a file of this name is in the content pack of the route, and not in the route itself.
pub fn is_in_pack(name: &str) -> bool {
    PACK_FILES.iter().any(|file| name.ends_with(file))
}

/// Reads from the folder of a route and that of its content pack.
pub fn read_from<'a>(
    route: &'a Path,
    pack: &'a Path,
) -> impl Fn(&str) -> anyhow::Result<Option<Vec<u8>>> + 'a {
    move |name| read_bytes(&if is_in_pack(name) { pack } else { route }.join(name))
}

/// None for a missing file.
pub fn read_bytes(path: &Path) -> anyhow::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Which squares to read: all of them, or only these. A route that is not cut is always read whole.
pub type Squares<'a> = Option<&'a BTreeSet<SquareId>>;

/// The whole track of a route, from its folder.
pub fn read_track(route: &Path) -> anyhow::Result<TrackFile> {
    let read = read_from(route, route);
    parse_route(&read)
        .and_then(|file| parse_track(&file, &read, None))
        .with_context(|| format!("route {}", route.display()))
}

pub fn parse_route(read: &FileReader) -> anyhow::Result<RouteFile> {
    parse_required(read, ROUTE_FILE)
}

/// Open where it goes on in squares that are left out.
pub fn parse_track(
    route: &RouteFile,
    read: &FileReader,
    squares: Squares,
) -> anyhow::Result<TrackFile> {
    if route.square_side.is_none() {
        return parse_required(read, TRACK_FILE);
    }
    let mut parts = Vec::new();
    for square in parse_index(read)?.squares {
        if square.track.is_some() && is_wanted(square.id, squares) {
            let SquareTrackFile(part) = parse_required(read, &square.id.file(TRACK_FILE))?;
            parts.push(part);
        }
    }
    let track = join_tracks(parts);
    track.validate().context("the squares of the track")?;
    Ok(track)
}

/// With why imported buildings or vegetation are not in it: a route stays usable without them.
pub fn parse_scenery(
    route: &RouteFile,
    read: &FileReader,
    squares: Squares,
) -> anyhow::Result<(SceneryFile, Option<String>)> {
    let mut scenery: SceneryFile =
        parse_optional(read, SCENERY_FILE)?.unwrap_or_else(SceneryFile::empty);
    let mut warnings = Vec::new();
    let is_cut = route.square_side.is_some();
    if is_cut {
        let mut parts = Vec::new();
        for square in parse_index(read)?.squares {
            if square.scenery.is_some() && is_wanted(square.id, squares) {
                let part = parse_square_scenery(square.id, &scenery, read, &mut warnings)?;
                parts.push((square.id, part));
            }
        }
        scenery = join_scenery(scenery, parts);
    }
    // The files of a route that was cut without them stay whole until they are read and saved.
    let read_whole = |name: &str, is_expected: bool| {
        if is_cut && !is_expected {
            return Ok(None);
        }
        read(name)
    };
    let buildings = read_whole(BUILDINGS_FILE, scenery.imported_buildings.is_some())?;
    let vegetation = read_whole(VEGETATION_FILE, scenery.imported_vegetation.is_some())?;
    let contents = [buildings.as_deref(), vegetation.as_deref()];
    if let Err(error) = imported_scenery::merge(&mut scenery, contents) {
        warnings.push(format!("{error:#}"));
    }
    Ok((scenery, (!warnings.is_empty()).then(|| warnings.join("; "))))
}

fn is_wanted(square: SquareId, squares: Squares) -> bool {
    squares.is_none_or(|wanted| wanted.contains(&square))
}

/// `shared` is the scenery that belongs to no square.
fn parse_square_scenery(
    square: SquareId,
    shared: &SceneryFile,
    read: &FileReader,
    warnings: &mut Vec<String>,
) -> anyhow::Result<SceneryFile> {
    let mut part: SceneryFile = parse_required(read, &square.file(SCENERY_FILE))?;
    let mut contents = [None, None];
    for (content, name) in contents.iter_mut().zip(PACK_FILES) {
        *content = read(&square.file(name))?;
    }
    part.deleted_features.clone_from(&shared.deleted_features);
    let contents = contents.each_ref().map(Option::as_deref);
    if let Err(error) = imported_scenery::merge(&mut part, contents) {
        warnings.push(format!("square {square}: {error:#}"));
    }
    part.deleted_features.clear();
    Ok(part)
}

/// Of a route that is cut.
pub fn parse_network(read: &FileReader) -> anyhow::Result<Track> {
    let file: NetworkFile = parse_required(read, NETWORK_FILE)?;
    file.track()
        .with_context(|| format!("invalid file {NETWORK_FILE}"))
}

pub fn parse_index(read: &FileReader) -> anyhow::Result<SquareIndexFile> {
    parse_required(read, SQUARES_FILE)
}

fn parse_required<T: ContentFile>(read: &FileReader, name: &str) -> anyhow::Result<T> {
    parse_optional(read, name)?.with_context(|| format!("invalid file {name}: it is missing"))
}

fn parse_optional<T: ContentFile>(read: &FileReader, name: &str) -> anyhow::Result<Option<T>> {
    let Some(bytes) = read(name)? else {
        return Ok(None);
    };
    std::str::from_utf8(&bytes)
        .context("expected text in UTF-8")
        .and_then(parse)
        .map(Some)
        .with_context(|| format!("invalid file {name}"))
}
