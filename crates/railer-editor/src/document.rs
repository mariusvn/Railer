//! The route being edited, with its undo steps.

use std::sync::Arc;

use anyhow::Context;
use railer_sim::format::ContentFile;
use railer_sim::format::route::RouteFile;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::TrackFile;
use railer_sim::format::yard::YardFile;

/// The four files of a route. Cloning shares them: a change only copies the file it touches, and
/// in the scenery only the elements it touches.
// shortcut: a change of the track copies every segment, about 3 kB each. Share them like the
// elements of the scenery once a route has thousands of segments.
#[derive(Clone)]
pub struct RouteContent {
    pub route: Arc<RouteFile>,
    pub track: Arc<TrackFile>,
    pub scenery: Arc<SceneryFile>,
    /// Without any siding when the route has no such file.
    pub yard: Arc<YardFile>,
}

impl RouteContent {
    pub fn validate(&self) -> anyhow::Result<()> {
        self.route.validate().context("route")?;
        self.track.validate().context("track")?;
        self.scenery.validate().context("scenery")?;
        self.scenery.validate_on(&self.track).context("scenery")?;
        self.validate_yard()
    }

    fn validate_yard(&self) -> anyhow::Result<()> {
        self.yard.validate().context("yard")?;
        self.yard.validate_on_file(&self.track).context("yard")
    }

    /// The same, for a change of a valid content: a hundred thousand buildings that stayed the same
    /// are not checked again at each step of a drag.
    fn validate_change_of(&self, valid: &Self) -> anyhow::Result<()> {
        self.route.validate().context("route")?;
        self.track.validate().context("track")?;
        if !Arc::ptr_eq(&self.scenery, &valid.scenery) {
            self.scenery
                .validate_change_of(&valid.scenery)
                .context("scenery")?;
        }
        self.scenery.validate_on(&self.track).context("scenery")?;
        self.validate_yard()
    }

    pub fn is_empty(&self) -> bool {
        self.track.segments.is_empty() && self.scenery.ids().next().is_none()
    }
}

#[derive(Clone)]
struct Version {
    content: RouteContent,
    /// Never used twice, so that undoing back to the saved version is not an unsaved change.
    revision: u64,
}

struct Step {
    name: String,
    /// The version to go back to.
    other: Version,
    /// Of a continuous movement, such as a drag.
    gesture: Option<u64>,
}

pub struct Document {
    current: Version,
    last_revision: u64,
    saved_revision: Option<u64>,
    undo_steps: Vec<Step>,
    redo_steps: Vec<Step>,
}

impl Document {
    pub fn new(content: RouteContent, is_saved: bool) -> Self {
        Self {
            current: Version {
                content,
                revision: 1,
            },
            last_revision: 1,
            saved_revision: is_saved.then_some(1),
            undo_steps: Vec::new(),
            redo_steps: Vec::new(),
        }
    }

    pub fn content(&self) -> &RouteContent {
        &self.current.content
    }

    pub fn revision(&self) -> u64 {
        self.current.revision
    }

    pub fn is_saved(&self) -> bool {
        self.saved_revision == Some(self.current.revision)
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = Some(self.current.revision);
    }

    pub fn undo_name(&self) -> Option<&str> {
        self.undo_steps.last().map(|step| step.name.as_str())
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.redo_steps.last().map(|step| step.name.as_str())
    }

    /// All or nothing: when `edit` or the validation fails, the document stays as it was.
    ///
    /// Changes that follow each other with the same `gesture` make a single step. Each one starts
    /// from the content before the gesture and replaces the previous one, so nothing accumulates
    /// during a drag.
    pub fn change(
        &mut self,
        name: &str,
        gesture: Option<u64>,
        edit: impl FnOnce(&mut RouteContent) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let started_step = self
            .undo_steps
            .last()
            .filter(|step| gesture.is_some() && step.gesture == gesture);
        let is_continued = started_step.is_some();
        let base = started_step.map_or(&self.current, |step| &step.other);
        let mut content = base.content.clone();
        edit(&mut content)?;
        content.validate_change_of(&base.content)?;

        self.last_revision += 1;
        let changed = Version {
            content,
            revision: self.last_revision,
        };
        let previous = std::mem::replace(&mut self.current, changed);
        if !is_continued {
            self.undo_steps.push(Step {
                name: name.to_owned(),
                other: previous,
                gesture,
            });
        }
        self.redo_steps.clear();
        Ok(())
    }

    /// Returns the name of the step, or nothing when there is none left.
    pub fn undo(&mut self) -> Option<&str> {
        travel(
            &mut self.current,
            &mut self.undo_steps,
            &mut self.redo_steps,
        )
    }

    pub fn redo(&mut self) -> Option<&str> {
        travel(
            &mut self.current,
            &mut self.redo_steps,
            &mut self.undo_steps,
        )
    }
}

fn travel<'a>(
    current: &mut Version,
    from: &mut Vec<Step>,
    to: &'a mut Vec<Step>,
) -> Option<&'a str> {
    // A movement never goes on after an undo.
    if let Some(step) = from.last_mut() {
        step.gesture = None;
    }
    let mut step = from.pop()?;
    if let Some(next) = from.last_mut() {
        next.gesture = None;
    }
    std::mem::swap(current, &mut step.other);
    to.push(step);
    to.last().map(|step| step.name.as_str())
}

#[cfg(test)]
mod tests {
    use railer_sim::format::scenery::{GeneratedBuilding, SceneryId};
    use railer_sim::format::terrain_layers::{TerrainBox, TerrainLayer, TerrainShape};

    use super::*;
    use crate::test_support::sample_content;

    #[test]
    fn an_id_stays_unique_when_buildings_are_not_checked_again() {
        let id = SceneryId(9000);
        let mut document = Document::new(sample_content("Test"), true);
        document
            .change("Add a building", None, |content| {
                let building = GeneratedBuilding {
                    id,
                    footprint: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]],
                    holes: Vec::new(),
                    height: 6.0,
                    source: None,
                    is_edited: false,
                    usage: None,
                };
                Arc::make_mut(&mut content.scenery)
                    .buildings
                    .push(Arc::new(building));
                Ok(())
            })
            .unwrap();
        let result = document.change("Add a layer", None, |content| {
            let layer = TerrainLayer {
                id,
                name: "Hill".to_owned(),
                is_visible: true,
                group: None,
                shape: TerrainShape::Ellipse(TerrainBox {
                    centre: [0.0, 0.0],
                    width: 10.0,
                    length: 10.0,
                    heading_degrees: 0.0,
                }),
                effects: Vec::new(),
            };
            Arc::make_mut(&mut content.scenery)
                .terrain_layers
                .push(Arc::new(layer));
            Ok(())
        });
        assert!(result.is_err());
    }
}
