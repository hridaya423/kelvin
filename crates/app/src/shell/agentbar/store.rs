use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const KEPT_TURNS: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Running,
    Answered,
    Stopped,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub agent: String,
    pub prompt: String,
    pub steps: Vec<String>,
    pub reply: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub project: String,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub sessions: BTreeMap<String, String>,
    #[serde(default)]
    pub turns: Vec<Turn>,
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

pub fn file_for(store: &Path, project: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let stem = project.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    store.join(format!("{stem}-{:016x}.json", fnv(&canonical.to_string_lossy())))
}

impl Conversation {
    pub fn load(file: &Path, project: &Path) -> Conversation {
        let fresh = || Conversation { project: project.to_string_lossy().into_owned(), ..Conversation::default() };
        match std::fs::read_to_string(file) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| fresh()),
            Err(_) => fresh(),
        }
    }

    pub fn save(&mut self, file: &Path) -> std::io::Result<()> {
        if self.turns.len() > KEPT_TURNS {
            self.turns.drain(..self.turns.len() - KEPT_TURNS);
        }
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temporary = file.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&temporary, serde_json::to_string_pretty(self).expect("conversations serialize") + "\n")?;
        std::fs::rename(&temporary, file)
    }
}
