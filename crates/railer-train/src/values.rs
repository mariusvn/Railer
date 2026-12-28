use crate::CabLamp;
use serde::{Deserialize, Serialize};

/// A value the train publishes at each step.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ValueDeclaration {
    pub name: String,
    pub title: String,
    /// The system it belongs to, such as "Air". A control and a value with the same group and title
    /// share one row of the systems panel.
    pub group: String,
    /// What supplies it, in plain words, empty when nothing does.
    pub fed_by: String,
    pub kind: ValueKind,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum ValueKind {
    Number { unit: String },
    Flag,
    Lamp,
    Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub enum Value {
    #[default]
    Missing,
    Number(f64),
    Flag(bool),
    Lamp(CabLamp),
    Text(ShortText),
}

/// Up to 8 ASCII characters. Enough for the display of a speed control.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub struct ShortText([u8; 8]);

impl ShortText {
    /// Drops what does not fit, and shows `?` for what is not ASCII.
    pub fn new(text: &str) -> Self {
        let mut bytes = [0; 8];
        for (byte, character) in bytes.iter_mut().zip(text.chars()) {
            *byte = if character.is_ascii() {
                character as u8
            } else {
                b'?'
            };
        }
        Self(bytes)
    }

    pub fn as_str(&self) -> &str {
        let length = self.0.iter().position(|&byte| byte == 0).unwrap_or(8);
        std::str::from_utf8(&self.0[..length]).unwrap_or_default()
    }
}
