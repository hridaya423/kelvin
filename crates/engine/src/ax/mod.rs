mod check;
mod edit;
mod error;
mod find;
mod names;
mod reference;
mod summary;
pub mod toon;

use std::sync::{Arc, OnceLock};

use serde_json::Value;

use crate::core::{Author, Call, Engine, RevisionCache};
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::pcb::board::Board;
use crate::pcb::item_bbox::footprint_bbox;

pub use check::{Checked, Report, RuleGroup, Scope, Spot, Totals};
pub use edit::{Changed, Edited, LISTED_CHANGES, named, undone};
pub use error::{AxError, Fault};
pub use find::{Around, Cell, DEFAULT_LIMIT, DEFAULT_RADIUS_MM, Found, Glob, Kind, Place, Query, Row};
pub use names::{Names, SymbolAt};
pub use reference::{Doc, DocArg, engine_docs, search};
pub use summary::{BoardFacts, Inspected, NetFacts, PadFacts, PadRow, PartFacts, SchematicFacts, SheetRow, Status, Summary, SymbolFacts};

#[derive(Debug, Default)]
pub struct Cache {
    names: RevisionCache<Names>,
    drc: RevisionCache<Totals>,
    erc: RevisionCache<Totals>,
    margin: RevisionCache<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    pub tool: &'static str,
    pub why: &'static str,
    pub args: Vec<(&'static str, Value)>,
}

impl Hint {
    pub fn new(tool: &'static str, why: &'static str) -> Hint {
        Hint { tool, why, args: Vec::new() }
    }

    pub fn arg(mut self, name: &'static str, value: impl Into<Value>) -> Hint {
        self.args.push((name, value.into()));
        self
    }
}

pub struct Ax<'e> {
    engine: &'e Engine,
    names: Arc<Names>,
}

impl Engine {
    pub fn ax(&self) -> Ax<'_> {
        Ax { engine: self, names: self.ax_cache.names.get(self.revision(), || Names::build(self)) }
    }

    fn ax_cache(&self) -> &Cache {
        &self.ax_cache
    }
}

impl<'e> Ax<'e> {
    pub fn names(&self) -> &Names {
        &self.names
    }

    pub fn summary(&self) -> Summary {
        summary::summary(self.engine, &self.names)
    }

    pub fn inspect(&self, name: &str) -> Result<(Inspected, Vec<Hint>), AxError> {
        summary::inspect(self.engine, &self.names, name)
    }

    pub fn find(&self, query: &Query) -> Result<Found, AxError> {
        find::find(self.engine, &self.names, query)
    }

    pub fn near(&self, place: &Place, radius_mm: f64, limit: usize) -> Result<Around, AxError> {
        find::near(self.engine, &self.names, place, radius_mm, limit)
    }

    pub fn drc(&self, scope: &Scope, per_rule: usize) -> Result<Report, AxError> {
        check::drc(self.engine, &self.names, scope, per_rule)
    }

    pub fn erc(&self, per_rule: usize) -> Result<Report, AxError> {
        check::erc(self.engine, &self.names, per_rule)
    }

    pub fn resolve(&self, calls: &[Call]) -> Result<Vec<Call>, AxError> {
        edit::resolve(self.engine, &self.names, calls)
    }

    pub fn scope(&self, area: Option<[f64; 4]>, near: Option<&Place>, radius: Option<f64>, parts: &[String]) -> Result<Scope, AxError> {
        if radius.is_some() && near.is_none() {
            return Err(AxError::argument("radius", "radius needs near", "pass near: \"U1\" or near: [x, y] with it"));
        }
        match (area, near, parts.is_empty()) {
            (None, None, true) => Ok(Scope::Board),
            (Some([x1, y1, x2, y2]), None, true) => Ok(Scope::Area(Box2I::by_corners(V2::new(nm(x1), nm(y1)), V2::new(nm(x2), nm(y2))))),
            (None, Some(place), true) => {
                let mut area = self.place_box(place)?;
                let radius = nm(radius.unwrap_or(DEFAULT_RADIUS_MM));
                area.inflate(radius, radius);
                Ok(Scope::Area(area))
            }
            (None, None, false) => Ok(Scope::Parts(parts.to_vec())),
            _ => Err(AxError::argument("box", "box, near and parts each pick the area", "pass one of them")),
        }
    }

    pub fn place_box(&self, place: &Place) -> Result<Box2I, AxError> {
        let board = self.engine.design().board.as_ref().map(|(_, board)| &**board).ok_or_else(AxError::no_board)?;
        find::place_box(board, &self.names, place)
    }

    pub fn net_box(&self, net: &str) -> Result<Box2I, AxError> {
        let board = self.engine.design().board.as_ref().map(|(_, board)| &**board).ok_or_else(AxError::no_board)?;
        find::net_box(board, &self.names, net)
    }

    pub fn outline(&self) -> Option<Box2I> {
        self.engine.design().board.as_ref().and_then(|(_, board)| summary::outline(board))
    }
}

pub fn edit(engine: &mut Engine, calls: &[Call], preview: bool, author: Author) -> Result<Edited, AxError> {
    let names = engine.ax().names;
    edit::edit(engine, &names, calls, preview, author)
}

impl Names {
    pub fn part_boxes(&self, board: &Board) -> &[Box2I] {
        self.part_boxes
            .get_or_init(|| board.footprints.iter().map(|footprint| footprint_bbox(board, footprint, false).unwrap_or_else(|| Box2I::by_corners(footprint.pos, footprint.pos))).collect())
    }
}

pub(crate) type PartBoxes = OnceLock<Vec<Box2I>>;

pub fn mm(nm: i64) -> f64 {
    (nm as f64 / 100.0).round() / 10_000.0
}

pub fn sch_mm(iu: i64) -> f64 {
    iu as f64 / 10_000.0
}

pub fn nm(mm: f64) -> i32 {
    (mm * 1e6).round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

pub fn nm_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let split = text.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = text.split_at(split);
    let number: f64 = number.trim().parse().ok().filter(|n: &f64| n.is_finite())?;
    let per_unit = match unit.trim() {
        "nm" => 1.0,
        "um" | "µm" => 1e3,
        "mm" => 1e6,
        "mil" | "mils" => 25_400.0,
        "in" => 25_400_000.0,
        _ => return None,
    };
    Some((number * per_unit).round() as i64)
}
