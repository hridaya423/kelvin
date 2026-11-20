// Port of KiCad 10.0.8 eeschema/tools/sch_line_wire_bus_tool.cpp (UnfoldBus, doUnfoldBus, the unfold steps of
// doDrawSegments, and finishSegments for an unfold).

use serde_json::{Value, json};

use crate::geom::V2;
use crate::geom::seg::Seg;
use crate::sch::common::unescape_string;
use crate::sch::connectivity::connection::{ConnId, ConnectionType};
use crate::sch::connectivity::design::Design as Resolver;
use crate::kiid::Kiid;
use crate::sch::format::mils_to_iu;
use crate::sch::items::{BusEntry, LineLayer};
use crate::sch::label::{Label, LabelKind, SpinStyle, set_spin_style};
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::queries::QueryDef;
use super::{CommandError, Engine, sch_connection, sch_create, sch_wire};

pub(super) const BUS_MEMBERS: QueryDef = QueryDef {
    name: "bus.members",
    title: "List bus members",
    description: "The members that KiCad's Unfold from Bus menu lists for a bus line: each member's full local name,                   and, for a member that is itself a bus, its own members. `ui` is the name unescaped for display.",
    args: &[
        ArgDef::new("bus", ArgKind::Id, "The bus line.").required(),
        ArgDef::new("page", ArgKind::Text, "The page number of the sheet, for a file that several sheets use."),
    ],
    run: bus_members,
};

fn bus_members(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let id = args.id("bus");
    let found = design.documents().into_iter().find_map(|doc| match doc {
        DocId::Screen(screen) => {
            design.screen(doc).items.iter().position(|item| matches!(item, SchItem::Line(line) if line.uuid == id && line.layer == LineLayer::Bus)).map(|index| (screen, index))
        }
        _ => None,
    });
    let (screen_index, index) = found.ok_or_else(|| CommandError::argument("bus", format!("{id} is not a bus")))?;
    let schematic = design.schematic();
    let page = args.opt_text("page");
    let sheet = schematic
        .hierarchy
        .iter()
        .position(|path| path.screen == screen_index && page.is_none_or(|page| path.page_number == page))
        .ok_or_else(|| CommandError::argument("page", "no sheet of the document has that page number".to_string()))?;
    let resolver = Resolver::new(schematic, Vec::new(), design.text_vars.clone());
    let graph = sch_connection::recalculate(design, &resolver);
    let Some(item) = graph.table.first[screen_index][index] else { return Ok(json!({ "members": [] })) };
    let Some(conn) = graph.connection(item, sheet).filter(|&conn| graph.conns.is_bus(conn)) else { return Ok(json!({ "members": [] })) };
    let describe = |member: ConnId| {
        let name = graph.conns.full_local_name(member);
        let nested: Vec<Value> = if graph.conns.kind(member) == ConnectionType::Bus {
            graph.conns.members(member).into_iter().map(|sub| entry(&graph.conns.full_local_name(sub), Vec::new())).collect()
        } else {
            Vec::new()
        };
        entry(&name, nested)
    };
    Ok(json!({ "members": graph.conns.members(conn).into_iter().map(describe).collect::<Vec<_>>() }))
}

fn entry(name: &str, members: Vec<Value>) -> Value {
    json!({ "name": name, "ui": unescape_string(name), "members": members })
}

pub(super) const BUS_UNFOLD: CommandDef = CommandDef {
    name: "bus.unfold",
    title: "Unfold from bus",
    description: "Breaks a member out of a bus, as KiCad's unfold tool does: a wire-to-bus entry on the bus at the point \
                  nearest to at, leaning towards the first point; a label with the member's name at the first point, \
                  where the first click places it; and a wire from the entry through the points, finished as wire.add \
                  finishes one. The member is a net name of the bus, as the unfold menu shows it.",
    args: &[
        ArgDef::new("bus", ArgKind::Id, "The bus line.").required(),
        ArgDef::new("member", ArgKind::Text, "The net name of the member.").required(),
        ArgDef::new("at", ArgKind::Point, "The cursor when the tool starts, in nanometres.").required(),
        ArgDef::new("points", ArgKind::Anchors, "The clicks, each [x, y] in nanometres or a pin REF:PIN: the label's point first, then the wire's corners.")
            .required(),
    ],
    kicad_actions: &["eeschema.InteractiveDrawingLineWireBus.unfoldBus"],
    run: bus_unfold,
};

fn bus_unfold(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("bus");
    let doc = commit.find(id)?;
    let design = commit.design();
    let bus = design.screen(doc).items.iter().find_map(|item| match item {
        SchItem::Line(line) if line.uuid == id && line.layer == LineLayer::Bus => Some(line),
        _ => None,
    });
    let bus = bus.ok_or_else(|| CommandError::argument("bus", format!("{id} is not a bus")))?;
    let member = args.text("member");
    if member.is_empty() {
        return Err(CommandError::argument("member", "the member has no name".to_string()));
    }
    let at = sch_create::point_iu("at", args.point("at"))?;
    let mut points = Vec::new();
    for anchor in args.anchors("points") {
        let (anchor_doc, point, _) = sch_create::resolve_anchor(design, Some(doc), "points", anchor)?;
        if anchor_doc != Some(doc) {
            return Err(CommandError::argument("points", "a pin of another sheet is not on the bus's sheet".to_string()));
        }
        points.push(point);
    }
    let &label_at = points.first().ok_or_else(|| CommandError::argument("points", "the label needs the first click".to_string()))?;
    let origin = Seg::new(bus.start, bus.end).nearest_point(at);
    let reach = mils_to_iu(100.0);
    let delta = label_at - origin;
    let mut entry = BusEntry::new();
    entry.position = origin;
    entry.size = V2::new(if delta.x < 0 { -reach } else { reach }, if delta.y < 0 { -reach } else { reach });
    entry.uuid = Kiid::random();
    let wire_start = entry.position + entry.size;
    let mut label = Label::new(LabelKind::Local);
    label.uuid = Kiid::random();
    label.text.text = member.to_string();
    label.text.pos = label_at;
    let size = design.drawing.default_text_size;
    label.text.size = V2::new(size, size);
    let centers = label.centers_vertically();
    set_spin_style(&mut label.text, SpinStyle::Right, centers);
    let corners: Vec<V2> = std::iter::once(wire_start).chain(points).collect();
    let lines = sch_wire::simplify_wire_list(sch_create::polyline(design, doc, LineLayer::Wire, &corners));
    commit.add(doc, Item::Sch(SchItem::BusEntry(entry)))?;
    commit.add(doc, Item::Sch(SchItem::Label(label)))?;
    sch_wire::finish_segments(commit, doc, lines)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::geom::V2;
    use crate::sch::screen::SchItem;

    use super::super::{Call, Engine};

    const BUS: &str = "ffffffff-0000-4000-8000-000000000001";
    const G: i64 = 1_270_000;

    fn engine(test: &str, extra: &str) -> Engine {
        let dir = std::env::temp_dir().join(format!("kelvin-sch-bus-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.kicad_sch");
        std::fs::write(
            &file,
            format!(
                "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\")                  (uuid \"ffffffff-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols)                  (bus (pts (xy 0 0) (xy 25.4 0)) (stroke (width 0) (type default)) (uuid \"{BUS}\")) {extra}(embedded_fonts no))
"
            ),
        )
        .unwrap();
        Engine::open(&file).unwrap()
    }

    fn unfold(engine: &mut Engine, at: [i64; 2], points: &[[i64; 2]]) {
        let args = json!({ "bus": BUS, "member": "D0", "at": [at[0] * G, at[1] * G], "points": points.iter().map(|p| [p[0] * G, p[1] * G]).collect::<Vec<_>>() });
        engine.apply_batch(&[Call { command: "bus.unfold".to_string(), args }]).unwrap();
    }

    fn grid(p: V2) -> (i32, i32) {
        (p.x / 12_700, p.y / 12_700)
    }

    #[test]
    fn the_entry_leans_towards_the_label_and_the_wire_runs_from_its_end() {
        let mut engine = engine("the_entry_leans_towards_the_label", "");
        unfold(&mut engine, [4, 1], &[[6, 6], [10, 6]]);
        unfold(&mut engine, [12, 0], &[[10, -4]]);
        let design = engine.design();
        let items = &design.screen(design.documents()[0]).items;
        let mut entries: Vec<((i32, i32), (i32, i32))> = Vec::new();
        let mut labels = Vec::new();
        let mut wires = Vec::new();
        for item in items {
            match item {
                SchItem::BusEntry(entry) => entries.push((grid(entry.position), grid(entry.size))),
                SchItem::Label(label) => labels.push((label.text.text.clone(), grid(label.text.pos))),
                SchItem::Line(line) if line.uuid.to_string() != BUS => wires.push((grid(line.start), grid(line.end))),
                _ => {}
            }
        }
        entries.sort();
        labels.sort();
        wires.sort();
        assert_eq!(entries, [((4, 0), (2, 2)), ((12, 0), (-2, -2))]);
        assert_eq!(labels, [("D0".to_string(), (6, 6)), ("D0".to_string(), (10, -4))]);
        assert_eq!(wires, [((6, 2), (6, 6)), ((6, 6), (10, 6)), ((10, -2), (10, -4))]);
    }

    #[test]
    fn a_labelled_vector_bus_lists_its_members_and_a_plain_bus_none() {
        let label = "(label \"D[0..2]\" (at 0 0 0) (effects (font (size 1.27 1.27))) (uuid \"ffffffff-0000-4000-8000-000000000002\")) ";
        let engine = engine("a_labelled_vector_bus_lists_its_members", label);
        let listed = engine.query("bus.members", &json!({ "bus": BUS })).unwrap();
        let names: Vec<&str> = listed["members"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["D0", "D1", "D2"]);
        let plain = self::engine("a_plain_bus_has_no_members", "");
        assert!(plain.query("bus.members", &json!({ "bus": BUS })).unwrap()["members"].as_array().unwrap().is_empty());
    }
}
