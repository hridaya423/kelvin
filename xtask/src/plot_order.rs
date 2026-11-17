use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use kelvin_engine::geom::V2;
use kelvin_engine::jobs::{ExportSchPlot, SchPlotFormat};
use kelvin_engine::sch::bbox::kicad_type;
use kelvin_engine::sch::plot::job::open_session;
use kelvin_engine::sch::screen::SchItem;

use crate::plot::svg_element_list;

fn anchor(item: &SchItem) -> Option<V2> {
    match item {
        SchItem::Symbol(symbol) => Some(symbol.position),
        SchItem::Junction(junction) => Some(junction.position),
        SchItem::NoConnect(no_connect) => Some(no_connect.position),
        SchItem::BusEntry(entry) => Some(entry.position),
        SchItem::Line(line) => Some(line.start),
        SchItem::Label(label) => Some(label.text.pos),
        SchItem::Text(text) => Some(text.text.pos),
        SchItem::TextBox(text_box) => Some(text_box.start),
        _ => None,
    }
}

fn label(item: &SchItem) -> String {
    let uuid = item.uuid().to_string();
    match anchor(item) {
        Some(at) => format!("{} ({},{})", &uuid[..8], at.x, at.y),
        None => uuid[..8].to_string(),
    }
}

/// `cargo xtask plot-order <root.kicad_sch> <kicad page.svg>`: for the sheet that the SVG file plots, each item type's
/// order in KiCad's SVG beside Kelvin's plot order, and the first index where they differ. KiCad's position of an item
/// is the place in its SVG of the first element that the item plots and that occurs once in that SVG.
pub fn run(args: &[&str]) -> ExitCode {
    let [schematic, svg] = args else {
        eprintln!("usage: cargo xtask plot-order <root.kicad_sch> <kicad page.svg>");
        return ExitCode::FAILURE;
    };
    let mut job = ExportSchPlot::new(SchPlotFormat::Svg);
    job.plot.filename = schematic.to_string();
    job.plot.plot_drawing_sheet = false;
    let session = match open_session(&job) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let page = Path::new(svg).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let Some(sheet) = session.plot_sheets().into_iter().find(|&sheet| session.unique_file_name(sheet) == page) else {
        eprintln!("no sheet plots to {page}.svg");
        return ExitCode::FAILURE;
    };
    let Ok(text) = fs::read_to_string(svg) else {
        eprintln!("cannot read {svg}");
        return ExitCode::FAILURE;
    };
    let kicad: Vec<String> = svg_element_list(&text.replace('\r', "")).into_iter().map(|(_, element)| element).collect();
    let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, element) in kicad.iter().enumerate() {
        positions.entry(element.as_str()).or_default().push(at);
    }
    let (order, passes) = session.svg_item_passes(sheet);
    let items = &session.schematic.screens[session.schematic.hierarchy[sheet].screen].screen.items;
    let kicad_position = |index: usize| -> Option<usize> {
        let pass = if matches!(items[index], SchItem::Bitmap(_)) { 0 } else { 1 };
        svg_element_list(&passes[index][pass]).iter().find_map(|(_, element)| match positions.get(element.as_str()) {
            Some(found) if found.len() == 1 => Some(found[0]),
            _ => None,
        })
    };
    let mut by_type: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for &index in order.bitmaps.iter().chain(&order.other).chain(&order.junctions) {
        by_type.entry(kicad_type(&items[index])).or_default().push(index);
    }
    let mut equal = true;
    for (kind, kelvin) in &by_type {
        let mut kicad_order: Vec<(Option<usize>, usize)> = kelvin.iter().map(|&index| (kicad_position(index), index)).collect();
        kicad_order.sort_by_key(|&(at, _)| at.unwrap_or(usize::MAX));
        let unknown = kicad_order.iter().filter(|(at, _)| at.is_none()).count();
        let first = kelvin.iter().zip(&kicad_order).position(|(&a, &(_, b))| a != b);
        println!("type {kind}: {} items, {unknown} without a unique element, first difference at {first:?}", kelvin.len());
        if let Some(first) = first {
            equal = false;
            for (at, (&ours, &(_, theirs))) in kelvin.iter().zip(&kicad_order).enumerate().skip(first) {
                let mark = if ours == theirs { ' ' } else { '*' };
                println!("  {mark} {at:3} kelvin #{ours:3} {:32} kicad #{theirs:3} {}", label(&items[ours]), label(&items[theirs]));
            }
        }
    }
    if equal { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
