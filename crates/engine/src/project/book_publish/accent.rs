use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::{PublishError, Result, io_error};

const FOLDER: &str = ".kelvin";
const FILE: &str = "docs.json";
const KEY: &str = "accent";
const READABLE: f64 = 4.5;
const STEPS: u32 = 50;
const PAPER: Accent = Accent([255, 255, 255]);
const NIGHT: Accent = Accent([28, 28, 28]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent(pub [u8; 3]);

pub const ACCENTS: [(&str, Accent); 7] = [
    ("Orange", Accent([184, 92, 40])),
    ("Red", Accent([179, 55, 46])),
    ("Purple", Accent([138, 79, 168])),
    ("Blue", Accent([47, 98, 181])),
    ("Teal", Accent([31, 122, 128])),
    ("Green", Accent([46, 125, 79])),
    ("Gray", Accent([74, 74, 82])),
];

impl Default for Accent {
    fn default() -> Accent {
        ACCENTS[0].1
    }
}

impl Accent {
    pub fn parse(text: &str) -> Option<Accent> {
        let text = text.trim();
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
        Some(Accent([red, green, blue]))
    }

    pub fn hex(self) -> String {
        let [red, green, blue] = self.0;
        format!("#{red:02X}{green:02X}{blue:02X}")
    }

    fn luminance(self) -> f64 {
        let [red, green, blue] = self.0.map(|part| {
            let part = f64::from(part) / 255.0;
            if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    fn contrast(self, other: Accent) -> f64 {
        let (one, two) = (self.luminance() + 0.05, other.luminance() + 0.05);
        one.max(two) / one.min(two)
    }

    fn readable_on(self, ground: Accent, toward: f64) -> Accent {
        let mixed = |step: u32| {
            let share = f64::from(step) / f64::from(STEPS);
            Accent(self.0.map(|part| (f64::from(part) * (1.0 - share) + toward * share).round() as u8))
        };
        (0..=STEPS).map(mixed).find(|color| color.contrast(ground) >= READABLE).unwrap_or(self)
    }

    pub(super) fn on_paper(self) -> Accent {
        self.readable_on(PAPER, 0.0)
    }

    pub(super) fn at_night(self) -> Accent {
        self.readable_on(NIGHT, 255.0)
    }

    fn file(dir: &Path) -> PathBuf {
        dir.join(FOLDER).join(FILE)
    }

    fn settings(file: &Path) -> Result<Map<String, Value>> {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
            Err(error) => return Err(io_error(file)(error)),
        };
        serde_json::from_str(&text).map_err(|error| io_error(file)(error.into()))
    }

    pub fn remembered(dir: &Path) -> Result<Accent> {
        let settings = Accent::settings(&Accent::file(dir))?;
        Ok(settings.get(KEY).and_then(Value::as_str).and_then(Accent::parse).unwrap_or_default())
    }

    pub fn remember(self, dir: &Path) -> Result<()> {
        if Accent::remembered(dir)? == self {
            return Ok(());
        }
        let file = Accent::file(dir);
        let mut settings = Accent::settings(&file)?;
        settings.insert(KEY.to_owned(), Value::String(self.hex()));
        let folder = dir.join(FOLDER);
        fs::create_dir_all(&folder).map_err(io_error(&folder))?;
        crate::atomic_file::write(&file, format!("{:#}\n", Value::Object(settings)).as_bytes()).map_err(io_error(&file))
    }
}
