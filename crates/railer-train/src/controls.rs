use serde::{Deserialize, Serialize};

/// A control the train declares. The game stores its position and knows nothing of its meaning.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ControlDeclaration {
    pub name: String,
    pub title: String,
    /// The system it belongs to, such as "Air". A control and a value with the same group and title
    /// share one row of the systems panel.
    pub group: String,
    /// What supplies it, in plain words, empty when nothing does.
    pub fed_by: String,
    pub kind: ControlKind,
    pub start_position: f64,
    /// False for what only panels and the control API reach, such as isolating cocks.
    pub is_in_cab: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub enum ControlKind {
    /// Any position between the two.
    Lever { lowest: f64, highest: f64 },
    /// The position is the index of the name.
    Switch { positions: Vec<String> },
    /// 0, or 1 for as long as it is held.
    Button,
}
