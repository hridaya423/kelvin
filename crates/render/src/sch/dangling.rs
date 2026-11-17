// Port of KiCad 10.0.8 eeschema/sch_screen.cpp (TestDanglingEnds) with the GetEndPoints and UpdateDanglingState
// functions of eeschema/sch_line.cpp, eeschema/sch_label.cpp, eeschema/sch_symbol.cpp and eeschema/sch_sheet.cpp:
// the dangling state that the painter reads, from geometry alone.

use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::seg::Seg;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::lib_symbol::LibItem;
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sch::symbol::{Symbol, Transform};
use kelvin_engine::sch::LibSymbol;

use super::context::SheetContext;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EndType {
    Pin,
    Label,
    SheetLabel,
    Wire,
    Bus,
    Junction,
    NoConnect,
    WireEntry,
}

struct End {
    kind: EndType,
    item: (usize, usize),
    position: V2,
}

#[derive(Clone, Debug, Default)]
pub struct Dangling {
    lines: HashMap<Kiid, (bool, bool)>,
    labels: HashSet<Kiid>,
    pins: HashSet<(Kiid, usize)>,
}

/// `TRANSFORM::TransformCoordinate`.
pub fn transform_coordinate(t: &Transform, p: V2) -> V2 {
    V2::new(t.x1 * p.x + t.y1 * p.y, t.x2 * p.x + t.y2 * p.y)
}

/// The lib pins that `SCH_SYMBOL::UpdatePins` gives a symbol: every unit, the symbol's body style.
pub fn symbol_pins<'l>(symbol: &Symbol, lib: &'l LibSymbol) -> impl Iterator<Item = (usize, &'l kelvin_engine::sch::lib_symbol::Pin)> + 'l {
    let body_style = symbol.body_style;
    lib.items.iter().enumerate().filter_map(move |(k, item)| match item {
        LibItem::Pin(pin) if !(pin.body_style != 0 && body_style != 0 && body_style != pin.body_style) => Some((k, pin)),
        _ => None,
    })
}

/// `TestSegmentHit`.
fn test_segment_hit(p: V2, start: V2, end: V2, dist: i32) -> bool {
    let (xmin, xmax) = (start.x.min(end.x), start.x.max(end.x));
    let (ymin, ymax) = (start.y.min(end.y), start.y.max(end.y));
    let delta = start - p;
    if ymin - p.y > dist || p.y - ymax > dist || xmin - p.x > dist || p.x - xmax > dist {
        return false;
    }
    if start.x == end.x && p.y > ymin && p.y < ymax {
        return delta.x.abs() <= dist;
    }
    if start.y == end.y && p.x > xmin && p.x < xmax {
        return delta.y.abs() <= dist;
    }
    let square = i64::from(dist + 1) * i64::from(dist + 1);
    Seg::new(start, end).squared_distance(p) < square
}

impl Dangling {
    pub fn compute(sheet: &SheetContext) -> Dangling {
        let items = sheet.items();
        let lib = |symbol: &Symbol| sheet.screen.lib_symbols.get(&symbol.sch_symbol_library_name());
        let mut ends: Vec<End> = Vec::new();
        for (k, item) in items.iter().enumerate() {
            match item {
                SchItem::Line(line) if line.layer != LineLayer::Notes => {
                    let kind = if line.layer == LineLayer::Bus { EndType::Bus } else { EndType::Wire };
                    ends.push(End { kind, item: (k, 0), position: line.start });
                    ends.push(End { kind, item: (k, 0), position: line.end });
                }
                SchItem::Label(label) => ends.push(End { kind: EndType::Label, item: (k, 0), position: label.text.pos }),
                SchItem::Junction(junction) => ends.push(End { kind: EndType::Junction, item: (k, 0), position: junction.position }),
                SchItem::NoConnect(nc) => ends.push(End { kind: EndType::NoConnect, item: (k, 0), position: nc.position }),
                SchItem::BusEntry(entry) => {
                    ends.push(End { kind: EndType::WireEntry, item: (k, 0), position: entry.position });
                    ends.push(End { kind: EndType::WireEntry, item: (k, 0), position: entry.position + entry.size });
                }
                SchItem::Sheet(s) => {
                    for (j, pin) in s.pins.iter().enumerate() {
                        ends.push(End { kind: EndType::SheetLabel, item: (k, j + 1), position: pin.text.pos });
                    }
                }
                SchItem::Symbol(symbol) => {
                    let Some(lib) = lib(symbol) else { continue };
                    let unit = sheet.unit_selection(symbol);
                    for (_, pin) in symbol_pins(symbol, lib) {
                        if pin.unit != 0 && unit != 0 && unit != pin.unit {
                            continue;
                        }
                        let position = transform_coordinate(&symbol.transform, pin.position) + symbol.position;
                        ends.push(End { kind: EndType::Pin, item: (k, 0), position });
                    }
                }
                _ => {}
            }
        }
        let mut by_position: HashMap<V2, Vec<usize>> = HashMap::new();
        for (k, end) in ends.iter().enumerate() {
            by_position.entry(end.position).or_default().push(k);
        }
        let at = |p: V2| by_position.get(&p).into_iter().flatten().map(|&k| &ends[k]);
        let mut out = Dangling::default();
        for (k, item) in items.iter().enumerate() {
            match item {
                SchItem::Line(line) if line.layer != LineLayer::Notes => {
                    let wire = line.layer == LineLayer::Wire;
                    let connects = |end: &End| {
                        end.item.0 != k
                            && if wire {
                                end.kind != EndType::Bus
                            } else {
                                end.kind != EndType::Wire && end.kind != EndType::Pin
                            }
                    };
                    let start = !at(line.start).any(connects);
                    let end = !at(line.end).any(connects);
                    out.lines.insert(line.uuid, (start, end));
                }
                SchItem::Label(label) => {
                    if label_dangling(items, at(label.text.pos), (k, 0), label.text.pos) {
                        out.labels.insert(label.uuid);
                    }
                }
                SchItem::Sheet(s) => {
                    for (j, pin) in s.pins.iter().enumerate() {
                        if label_dangling(items, at(pin.text.pos), (k, j + 1), pin.text.pos) {
                            out.labels.insert(pin.uuid);
                        }
                    }
                }
                SchItem::Symbol(symbol) => {
                    let Some(lib) = lib(symbol) else { continue };
                    for (index, pin) in symbol_pins(symbol, lib) {
                        let position = transform_coordinate(&symbol.transform, pin.position) + symbol.position;
                        let connected = at(position).any(|end| {
                            end.item.0 != k
                                && matches!(end.kind, EndType::Pin | EndType::Label | EndType::SheetLabel | EndType::Wire | EndType::NoConnect | EndType::Junction)
                        });
                        if !connected {
                            out.pins.insert((symbol.uuid, index));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    pub fn line_ends(&self, line: Kiid) -> (bool, bool) {
        self.lines.get(&line).copied().unwrap_or((false, false))
    }

    pub fn is_label_dangling(&self, label: Kiid) -> bool {
        self.labels.contains(&label)
    }

    pub fn is_pin_dangling(&self, symbol: Kiid, lib_item: usize) -> bool {
        self.pins.contains(&(symbol, lib_item))
    }
}

/// `SCH_LABEL_BASE::UpdateDanglingState`. Each sheet pin is its own end item, as each is its own item in KiCad.
fn label_dangling<'e>(items: &[SchItem], mut here: impl Iterator<Item = &'e End>, me: (usize, usize), pos: V2) -> bool {
    if here.any(|end| end.item != me && matches!(end.kind, EndType::Pin | EndType::NoConnect | EndType::Label | EndType::SheetLabel)) {
        return false;
    }
    for layer in [LineLayer::Bus, LineLayer::Wire] {
        for item in items {
            if let SchItem::Line(line) = item {
                if line.layer == layer && test_segment_hit(pos, line.start, line.end, 1) {
                    return false;
                }
            }
        }
    }
    true
}
