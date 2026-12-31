//! `content/shop.ron`: what a company may buy.

use std::collections::HashSet;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::{ContentFile, ensure_positive, from_ron};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShopFile {
    pub version: u32,
    pub items: Vec<ShopItem>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShopItem {
    pub id: String,
    pub name: String,
    /// File of content/consists.
    pub consist: String,
    pub price: f64,
    /// One short sentence.
    pub description: String,
}

impl ShopItem {
    fn validate(&self) -> anyhow::Result<()> {
        for (field, text) in [
            ("id", &self.id),
            ("name", &self.name),
            ("consist", &self.consist),
            ("description", &self.description),
        ] {
            ensure!(!text.trim().is_empty(), "{field}: expected some text");
        }
        ensure_positive("price", self.price)
    }
}

impl ContentFile for ShopFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        let mut ids = HashSet::new();
        for item in &self.items {
            item.validate()
                .with_context(|| format!("item {:?}", item.id))?;
            ensure!(
                ids.insert(item.id.as_str()),
                "id: {:?} is used by two items",
                item.id
            );
        }
        Ok(())
    }
}
