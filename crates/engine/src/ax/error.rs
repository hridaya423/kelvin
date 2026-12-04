use std::fmt;

use serde::Serialize;

use super::Hint;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    NoDesign,
    NoBoard,
    NoSchematic,
    NotFound,
    Ambiguous,
    BadArgument,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AxError {
    pub error: Fault,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub cause: String,
    pub hint: String,
    #[serde(skip)]
    pub next: Vec<Hint>,
    #[serde(skip)]
    pub choices: Vec<String>,
}

impl AxError {
    pub fn new(error: Fault, target: Option<&str>, cause: impl Into<String>, hint: impl Into<String>) -> AxError {
        AxError { error, target: target.map(str::to_owned), cause: cause.into(), hint: hint.into(), next: Vec::new(), choices: Vec::new() }
    }

    pub fn choices(mut self, choices: Vec<String>) -> AxError {
        self.choices = choices;
        self
    }

    pub fn then(mut self, hint: Hint) -> AxError {
        self.next.push(hint);
        self
    }

    pub fn argument(name: &str, cause: impl Into<String>, hint: impl Into<String>) -> AxError {
        AxError::new(Fault::BadArgument, Some(name), cause, hint)
    }

    pub fn no_board() -> AxError {
        AxError::new(Fault::NoBoard, None, "the open design has no board", "open a .kicad_pro or .kicad_pcb that has a board")
    }

    pub fn no_schematic() -> AxError {
        AxError::new(Fault::NoSchematic, None, "the open design has no schematic", "open a .kicad_pro or .kicad_sch that has a schematic")
    }
}

impl fmt::Display for AxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.target {
            Some(target) => write!(f, "{target}: {}; {}", self.cause, self.hint),
            None => write!(f, "{}; {}", self.cause, self.hint),
        }
    }
}

impl std::error::Error for AxError {}
