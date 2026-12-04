mod layout;
mod parts;
pub mod pins;
mod power;
mod rails;
mod signals;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::core::Engine;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::track::BoardTrack;

use super::error::{AxError, Fault};
use super::geometry::arc_points;
use super::names::{Names, pad_label};
use super::{Hint, mm};

pub use rails::{Rail, ground_named, volts_of};

pub const DECOUPLING_REACH_MM: f64 = 6.0;
pub const USB2_SKEW_MM: f64 = 1.27;
pub const SERIAL_SKEW_MM: f64 = 0.127;
pub const DDR_SKEW_MM: f64 = 0.15;
pub const CRYSTAL_LOOP_MM2: f64 = 50.0;
pub const CRYSTAL_REACH_MM: f64 = 10.0;
pub const POWER_TRACK_MM: f64 = 0.2;
pub const POWER_TRACK_LENGTH_MM: f64 = 3.0;
pub const TOMBSTONE_PAD_MM: f64 = 1.0;
pub const DEFAULT_PER_CHECK: usize = 5;

pub const CHECKS: [(&str, &str); 5] = [
    ("power", "rails are nets with power_in or power_out pins or a power symbol; advisory: a rail with one pad, two names for one voltage, power tracks under 0.2 mm and over 3 mm long (Kelvin heuristics)"),
    ("decoupling", "each active part's power_in pin has a capacitor from that rail to ground within 6 mm (Microchip, Decoupling Capacitors: pin to capacitor within one-quarter inch); sockets, connectors and passives are skipped"),
    ("crystal", "advisory: the crystal, its load capacitors and the IC pins on its nets span under 50 mm2, the IC pin within 10 mm (Kelvin heuristics; ST AN2867 gives no number)"),
    ("pairs", "P/N nets routed side by side: USB 2.0 skew 1.27 mm (TI SPRAAR7J: 50 mil), PCIe, SATA, USB 3, HDMI 0.127 mm (SPRAAR7J: 5 mil), DDR strobes and clocks 0.15 mm (Intel Agilex 7 DDR4: under 1 ps, at 6.7 ps/mm); advisory for other pairs"),
    ("thermal", "through-hole leads join pours through thermal reliefs (IPC-2221A 9.1.3), one finding per pour; advisory: two-pad SMD parts with pads up to 1 mm joined solidly on one pad only"),
];

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewArgs {
    #[serde(default)]
    pub checks: Option<Vec<String>>,
    #[serde(default)]
    pub per_rule: Option<usize>,
    #[serde(default)]
    pub pin: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Info,
    Advisory,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub n: usize,
    pub check: &'static str,
    pub severity: Severity,
    pub x: f64,
    pub y: f64,
    pub items: String,
    pub detail: String,
    #[serde(skip)]
    pub at: V2,
    #[serde(skip)]
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckRow {
    pub check: &'static str,
    pub looked_at: usize,
    pub found: usize,
    pub shown: usize,
    pub rule: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct RailRow {
    pub net: String,
    pub volts: Option<f64>,
    pub pads: usize,
    pub fed_by: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Review {
    pub warnings: usize,
    pub infos: usize,
    pub advisories: usize,
    pub checks: Vec<CheckRow>,
    pub findings: Vec<Finding>,
    pub advisory: Vec<Finding>,
    pub rails: Vec<RailRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned: Option<pins::Pinned>,
    #[serde(skip)]
    pub all: Vec<Finding>,
    #[serde(skip)]
    pub next: Vec<Hint>,
}

struct Raw {
    severity: Severity,
    at: V2,
    items: Vec<String>,
    parts: Vec<String>,
    detail: String,
    size: f64,
}

impl Raw {
    fn new(severity: Severity, at: V2, items: Vec<String>, detail: String) -> Raw {
        let parts = items.iter().map(|item| item.split('.').next().unwrap_or(item).to_owned()).collect();
        Raw { severity, at, items, parts, detail, size: 0.0 }
    }

    fn sized(mut self, size: f64) -> Raw {
        self.size = size;
        self
    }
}

struct Pass {
    looked_at: usize,
    found: Vec<Raw>,
}

pub fn review(engine: &Engine, names: &Names, args: &ReviewArgs) -> Result<Review, AxError> {
    let board = engine.design().board.as_ref().map(|(_, board)| &**board).ok_or_else(AxError::no_board)?;
    let wanted: Vec<&'static str> = match &args.checks {
        None => CHECKS.iter().map(|(name, _)| *name).collect(),
        Some(asked) => asked
            .iter()
            .map(|name| {
                CHECKS.iter().find(|(known, _)| known == name).map(|(known, _)| *known).ok_or_else(|| {
                    AxError::new(Fault::BadArgument, Some(name), "no review check has this name", format!("pass any of {}", CHECKS.iter().map(|(known, _)| *known).collect::<Vec<_>>().join(", ")))
                })
            })
            .collect::<Result<_, _>>()?,
    };
    let per_rule = args.per_rule.unwrap_or(DEFAULT_PER_CHECK);
    let design = engine.design();
    let rails = rails::Rails::of(design, board);
    let parts = parts::Parts::of(design, names, board);
    let mut review = Review { warnings: 0, infos: 0, advisories: 0, checks: Vec::new(), findings: Vec::new(), advisory: Vec::new(), rails: Vec::new(), pinned: None, all: Vec::new(), next: Vec::new() };
    for (check, rule) in CHECKS.iter().filter(|(name, _)| wanted.contains(name)) {
        let pass = match *check {
            "power" => {
                let (pass, rows) = power::power(board, &rails, &parts);
                review.rails = rows;
                pass
            }
            "decoupling" => power::decoupling(board, &rails, &parts),
            "crystal" => signals::crystals(board, &rails, &parts),
            "pairs" => signals::pairs(board),
            _ => layout::thermal(board),
        };
        let mut found = pass.found;
        found.sort_by(|a, b| a.severity.cmp(&b.severity).then(b.size.total_cmp(&a.size)).then(a.items.cmp(&b.items)));
        let (mut shown_findings, mut shown_advisory) = (0, 0);
        for raw in found {
            let n = review.all.len() + 1;
            let finding = Finding { n, check, severity: raw.severity, x: mm(raw.at.x.into()), y: mm(raw.at.y.into()), items: raw.items.join(", "), detail: raw.detail, at: raw.at, parts: raw.parts };
            let (count, shown, list) = match finding.severity {
                Severity::Warning => (&mut review.warnings, &mut shown_findings, &mut review.findings),
                Severity::Info => (&mut review.infos, &mut shown_findings, &mut review.findings),
                Severity::Advisory => (&mut review.advisories, &mut shown_advisory, &mut review.advisory),
            };
            *count += 1;
            if *shown < per_rule {
                *shown += 1;
                list.push(finding.clone());
            }
            review.all.push(finding);
        }
        let found = review.all.iter().filter(|finding| finding.check == *check).count();
        review.checks.push(CheckRow { check, looked_at: pass.looked_at, found, shown: shown_findings + shown_advisory, rule });
    }
    if let Some(first) = review.findings.first() {
        let span = 4.0;
        review.next.push(Hint::new("render", "the first finding").arg("box", serde_json::json!([first.x - span, first.y - span, first.x + span, first.y + span])).arg("annotate", serde_json::json!(["refs"])));
    }
    if review.findings.len() + review.advisory.len() < review.all.len() {
        let mut every = Hint::new("check", "every finding of each check").arg("review", true);
        if let Some(checks) = &args.checks {
            every = every.arg("checks", serde_json::json!(checks));
        }
        review.next.push(every.arg("per_rule", review.checks.iter().map(|row| row.found).max().unwrap_or(0)));
    }
    if args.pin == Some(true) {
        review.pinned = Some(pins::pin(engine, names, &review.findings)?);
    }
    Ok(review)
}

fn letters(reference: &str) -> String {
    reference.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_uppercase()
}

fn distance_mm(a: V2, b: V2) -> f64 {
    let (dx, dy) = (f64::from(a.x) - f64::from(b.x), f64::from(a.y) - f64::from(b.y));
    dx.hypot(dy) / 1e6
}

fn round(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

fn track_length_mm(board: &Board, net: i32) -> (f64, usize) {
    let mut length = 0.0;
    let mut vias = 0;
    for track in &board.tracks {
        match track {
            BoardTrack::Track(track) if track.net == net => {
                length += match track.mid {
                    Some(mid) => arc_points(track.start, mid, track.end).windows(2).map(|pair| distance_mm(pair[0], pair[1])).sum(),
                    None => distance_mm(track.start, track.end),
                };
            }
            BoardTrack::Via(via) if via.net == net => vias += 1,
            _ => {}
        }
    }
    (length, vias)
}

fn listed(items: &[String], most: usize) -> String {
    match items.len() {
        n if n <= most => items.join(", "),
        n => format!("{} and {} more", items[..most].join(", "), n - most),
    }
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}
