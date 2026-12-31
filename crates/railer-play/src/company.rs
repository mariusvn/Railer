//! A company of the career: one folder each in `companies`, beside the saves, with what it owns and
//! has done in `company.ron`, and its world in `world.save`, in the form of a saved trip.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, ensure};
use railer_sim::train::VehicleId;
use serde::{Deserialize, Serialize};

use crate::saves::{read_header, write_file};
use crate::settings::settings_path;
use crate::trip_request::{HandlingChoice, parse_clock_time};

pub const COMPANY_ROUTE: &str = "avignon_narbonne";
/// Where a new company opens its map.
pub const COMPANY_STATION: &str = "Nîmes";
pub const COMPANY_START_TIME: &str = "07:00";
const VERSION: u32 = 1;
const COMPANY_FILE: &str = "company.ron";
const WORLD_FILE: &str = "world.save";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Company {
    pub name: String,
    pub handling: HandlingChoice,
    pub money: f64,
    pub purchases: Vec<Purchase>,
    pub done: Vec<DoneContract>,
    /// Grows at each save. The world is saved with it, to tell when the two files differ.
    #[serde(default)]
    pub save_count: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Purchase {
    pub item: String,
    /// In the present world.
    pub vehicles: Vec<VehicleId>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DoneContract {
    pub title: String,
    /// Of the load, from 1 down to 0.
    #[serde(default)]
    pub condition: f64,
    pub total: f64,
    pub end_seconds: f64,
    pub is_given_up: bool,
}

/// A line of the list of companies.
pub struct CompanySummary {
    pub file: PathBuf,
    pub name: String,
    pub money: f64,
    pub contract_count: usize,
    pub saved_at: SystemTime,
    /// Station near the train, or None on the map.
    pub place: Option<String>,
    pub clock_seconds: f64,
}

#[derive(Deserialize, Serialize)]
struct CompanyFile {
    version: u32,
    company: Company,
}

fn companies_directory() -> anyhow::Result<PathBuf> {
    let settings = settings_path().context("this system gives no configuration folder")?;
    Ok(settings.with_file_name("companies"))
}

/// The file of a company that does not exist yet, in a folder named after it.
pub fn new_company_file(name: &str) -> anyhow::Result<PathBuf> {
    ensure!(!name.trim().is_empty(), "Give the company a name");
    let slug: String = name
        .trim()
        .chars()
        .take(40)
        .map(|character| match character {
            _ if character.is_ascii_alphanumeric() => character.to_ascii_lowercase(),
            _ => '_',
        })
        .collect();
    let directory = companies_directory()?;
    // The prefix keeps names such as `con` usable as folders.
    let mut folder = directory.join(format!("company_{slug}"));
    let mut number = 2;
    while folder.exists() {
        folder = directory.join(format!("company_{slug}_{number}"));
        number += 1;
    }
    Ok(folder.join(COMPANY_FILE))
}

pub fn world_file(company_file: &Path) -> PathBuf {
    company_file.with_file_name(WORLD_FILE)
}

pub fn write_company(file: &Path, company: &Company) -> anyhow::Result<()> {
    write_file(file, &encode_company(company)?)
}

/// The contents of `company.ron`.
pub fn encode_company(company: &Company) -> anyhow::Result<Vec<u8>> {
    let contents = CompanyFile {
        version: VERSION,
        company: company.clone(),
    };
    let text = ron::ser::to_string_pretty(&contents, ron::ser::PrettyConfig::default())?;
    Ok(text.into_bytes())
}

/// Renames a world that cannot be used to a free name, so that a new one never writes over it.
pub fn set_world_aside(company_file: &Path) -> anyhow::Result<()> {
    let world = world_file(company_file);
    if !world.exists() {
        return Ok(());
    }
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut aside = world.with_file_name(format!("world_{seconds}.save"));
    let mut number = 2;
    while aside.exists() {
        aside = world.with_file_name(format!("world_{seconds}_{number}.save"));
        number += 1;
    }
    fs::rename(&world, &aside).with_context(|| {
        format!(
            "the saved world cannot be set aside: cannot rename {}",
            world.display()
        )
    })?;
    log::warn!("the saved world is kept as {}", aside.display());
    Ok(())
}

pub fn read_company(file: &Path) -> anyhow::Result<Company> {
    let read = || {
        let contents: CompanyFile = ron::from_str(&fs::read_to_string(file)?)?;
        ensure!(
            contents.version == VERSION,
            "version: expected {VERSION}, got {}",
            contents.version
        );
        ensure!(
            contents.company.money.is_finite(),
            "money: expected a number"
        );
        Ok(contents.company)
    };
    read().with_context(|| format!("cannot read {}", file.display()))
}

/// The most recent first. An unreadable one is left out, with a line in the log.
pub fn list_companies() -> Vec<CompanySummary> {
    let Ok(entries) = companies_directory().and_then(|directory| Ok(fs::read_dir(directory)?))
    else {
        return Vec::new();
    };
    let mut companies: Vec<CompanySummary> = entries
        .filter_map(|entry| {
            let file = entry.ok()?.path().join(COMPANY_FILE);
            if !file.is_file() {
                return None;
            }
            let company = read_company(&file)
                .inspect_err(|error| log::warn!("{error:#}"))
                .ok()?;
            let header = read_header(&world_file(&file)).ok();
            let modified = |file: &Path| fs::metadata(file).and_then(|data| data.modified()).ok();
            let saved_at = header
                .as_ref()
                .map(|header| header.saved_at)
                .max(modified(&file))
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Some(CompanySummary {
                name: company.name,
                money: company.money,
                contract_count: company.done.len(),
                saved_at,
                place: header
                    .as_ref()
                    .map(|header| header.place.clone())
                    .filter(|place| !place.is_empty()),
                clock_seconds: header.map_or_else(
                    || parse_clock_time(COMPANY_START_TIME).unwrap_or(0.0),
                    |header| header.clock_seconds,
                ),
                file,
            })
        })
        .collect();
    companies.sort_by_key(|company| std::cmp::Reverse(company.saved_at));
    companies
}

/// Only a company of the list: nothing else is ever deleted.
pub fn delete_company(file: &Path) -> anyhow::Result<()> {
    let directory = companies_directory()?;
    ensure!(
        file.file_name().is_some_and(|name| name == COMPANY_FILE)
            && file.parent().and_then(Path::parent) == Some(directory.as_path()),
        "{}: this is not a company",
        file.display()
    );
    // Its world, and those that were set aside.
    for entry in fs::read_dir(file.parent().context("this is not a company")?)? {
        let path = entry?.path();
        let is_world = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("world"));
        if is_world {
            fs::remove_file(&path).with_context(|| format!("cannot delete {}", path.display()))?;
        }
    }
    fs::remove_file(file).with_context(|| format!("cannot delete {}", file.display()))?;
    if let Some(folder) = file.parent() {
        fs::remove_dir(folder).with_context(|| format!("cannot delete {}", folder.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_company_is_read_back_and_a_damaged_file_refused() {
        let directory = std::env::temp_dir().join(format!("railer_company_{}", std::process::id()));
        let file = directory.join(COMPANY_FILE);
        let company = Company {
            name: "Cévennes Rail".to_owned(),
            handling: HandlingChoice::Manual,
            money: 1234.5,
            purchases: vec![Purchase {
                item: "locomotive".to_owned(),
                vehicles: vec![VehicleId(7)],
            }],
            save_count: 3,
            done: vec![DoneContract {
                title: "Nîmes - Sète".to_owned(),
                condition: 0.9,
                total: 410.0,
                end_seconds: 30_000.0,
                is_given_up: false,
            }],
        };
        write_company(&file, &company).unwrap();
        assert_eq!(read_company(&file).unwrap(), company);

        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, &text[..text.len() / 2]).unwrap();
        assert!(read_company(&file).is_err());
        fs::remove_dir_all(&directory).unwrap();
    }
}
