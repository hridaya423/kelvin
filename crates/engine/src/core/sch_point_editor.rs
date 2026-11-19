// Port of KiCad 10.0.8 eeschema/tools/sch_point_editor.cpp (addCorner, removeCorner, removeCornerCondition).

use crate::geom::seg::Seg;
use crate::kiid::Kiid;
use crate::sch::screen::SchItem;
use crate::sch::shape::ShapeKind;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::{CommandError, sch_create};

const ARGS: &[ArgDef] = &[
    ArgDef::new("id", ArgKind::Id, "The graphic polyline or the rule area.").required(),
    ArgDef::new("at", ArgKind::Point, "The corner in nanometres, a multiple of 100.").required(),
];

pub(super) const SHAPE_ADD_CORNER: CommandDef = CommandDef {
    name: "shape.add_corner",
    title: "Add corner",
    description: "Adds a corner to a graphic polyline or a rule area, as KiCad's point editor does: the corner divides \
                  the segment nearest to the point, the first one of equal distances. A rule area's outline is closed, \
                  so its last segment returns to the first corner; a polyline's is open.",
    args: ARGS,
    kicad_actions: &["eeschema.PointEditor.addCorner"],
    run: shape_add_corner,
};

pub(super) const SHAPE_REMOVE_CORNER: CommandDef = CommandDef {
    name: "shape.remove_corner",
    title: "Remove corner",
    description: "Removes the corner at the point from a graphic polyline with more than two corners or a rule area \
                  with more than three, as KiCad's point editor does. When the first corner also closes the outline \
                  as the last one, the new first corner closes it.",
    args: ARGS,
    kicad_actions: &["eeschema.PointEditor.removeCorner"],
    run: shape_remove_corner,
};

/// The corners of a graphic polyline or a rule area, and whether the outline is closed, as the parser leaves it.
fn corners(commit: &Commit, id: Kiid) -> Result<(DocId, Vec<crate::geom::V2>, bool), CommandError> {
    let doc = commit.find(id)?;
    let found = match doc {
        DocId::Screen(_) => commit.design().screen(doc).items.iter().find(|item| item.uuid() == id),
        DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => None,
    };
    match found {
        Some(SchItem::Shape(shape)) if shape.kind == ShapeKind::Poly => Ok((doc, shape.points.clone(), false)),
        Some(SchItem::RuleArea(area)) => Ok((doc, area.polyline.points.clone(), true)),
        _ => Err(CommandError::argument("id", format!("{id} is not a graphic polyline or a rule area"))),
    }
}

fn store(commit: &mut Commit, doc: DocId, id: Kiid, points: Vec<crate::geom::V2>) -> Result<(), CommandError> {
    commit.modify(doc, id, |item| match item {
        Item::Sch(SchItem::Shape(shape)) => shape.points = points,
        Item::Sch(SchItem::RuleArea(area)) => area.polyline.points = points,
        _ => {}
    })
}

/// `SCH_POINT_EDITOR::addCorner`.
fn shape_add_corner(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let (doc, mut points, closed) = corners(commit, id)?;
    if points.is_empty() {
        return Err(CommandError::Refused(format!("{id} has no corners")));
    }
    let at = sch_create::point_iu("at", args.point("at"))?;
    let segments = if closed { points.len() } else { points.len() - 1 };
    let mut nearest = (i32::MAX, 0);
    for index in 0..segments {
        let distance = Seg::new(points[index], points[(index + 1) % points.len()]).distance(at);
        if distance < nearest.0 {
            nearest = (distance, index);
        }
    }
    points.insert(nearest.1 + 1, at);
    store(commit, doc, id, points)
}

/// `SCH_POINT_EDITOR::removeCorner` with `removeCornerCondition`; the edited point is the first corner at the point.
fn shape_remove_corner(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let (doc, mut points, closed) = corners(commit, id)?;
    let minimum = if closed { 3 } else { 2 };
    if points.len() <= minimum {
        return Err(CommandError::Refused(format!("{id} has {} corners, the fewest it can have", points.len())));
    }
    let at = sch_create::point_iu("at", args.point("at"))?;
    let index = points.iter().position(|&point| point == at).ok_or_else(|| CommandError::argument("at", "no corner is at the point".to_string()))?;
    let last = points.len() - 1;
    if index == 0 && points[0] == points[last] {
        points.remove(0);
        points[last - 1] = points[0];
    } else {
        points.remove(index);
    }
    store(commit, doc, id, points)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::geom::V2;
    use crate::sch::screen::SchItem;

    use super::super::{Call, Engine};

    const G: i32 = 12_700;
    const POLY: &str = "dddddddd-0000-4000-8000-000000000001";
    const AREA: &str = "dddddddd-0000-4000-8000-000000000002";

    fn pts(points: &[(i32, i32)]) -> String {
        points.iter().map(|&(x, y)| format!("(xy {} {})", f64::from(x * G) / 10_000.0, f64::from(y * G) / 10_000.0)).collect::<Vec<_>>().join(" ")
    }

    fn engine(name: &str, poly: &[(i32, i32)], area: &[(i32, i32)]) -> Engine {
        let dir = std::env::temp_dir().join(format!("kelvin-sch-corner-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.kicad_sch");
        let shape = |points: &[(i32, i32)], id: &str| {
            format!("(polyline (pts {}) (stroke (width 0) (type default)) (fill (type none)) (uuid \"{id}\"))", pts(points))
        };
        std::fs::write(
            &file,
            format!(
                "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
                 (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) {} \
                 (rule_area (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) {}) (embedded_fonts no))\n",
                shape(poly, POLY),
                shape(area, AREA)
            ),
        )
        .unwrap();
        Engine::open(&file).unwrap()
    }

    fn edit(engine: &mut Engine, command: &str, id: &str, at: (i32, i32)) -> bool {
        let args = json!({ "id": id, "at": [i64::from(at.0 * G) * 100, i64::from(at.1 * G) * 100] });
        engine.apply_batch(&[Call { command: command.to_string(), args }]).is_ok()
    }

    fn corners(engine: &Engine, id: &str) -> Vec<(i32, i32)> {
        let design = engine.design();
        let points = design.screen(design.documents()[0]).items.iter().find_map(|item| match item {
            SchItem::Shape(shape) if shape.uuid.to_string() == id => Some(shape.points.clone()),
            SchItem::RuleArea(area) if area.polyline.uuid.to_string() == id => Some(area.polyline.points.clone()),
            _ => None,
        });
        points.unwrap().iter().map(|&V2 { x, y }| (x / G, y / G)).collect()
    }

    #[test]
    fn a_corner_divides_the_nearest_segment() {
        let mut engine = engine("nearest", &[(0, 0), (10, 0), (10, 10)], &[(0, 0), (10, 0), (10, 10), (0, 10)]);
        assert!(edit(&mut engine, "shape.add_corner", POLY, (5, 1)));
        assert_eq!(corners(&engine, POLY), [(0, 0), (5, 1), (10, 0), (10, 10)]);
        assert!(edit(&mut engine, "shape.add_corner", AREA, (0, 5)));
        assert_eq!(corners(&engine, AREA), [(0, 0), (10, 0), (10, 10), (0, 10), (0, 5)]);
    }

    #[test]
    fn a_corner_goes_only_above_the_minimum() {
        let mut engine = engine("minimum", &[(0, 0), (10, 0)], &[(0, 0), (10, 0), (10, 10)]);
        assert!(!edit(&mut engine, "shape.remove_corner", POLY, (0, 0)));
        assert!(!edit(&mut engine, "shape.remove_corner", AREA, (0, 0)));
        assert!(edit(&mut engine, "shape.add_corner", AREA, (5, 5)));
        assert!(!edit(&mut engine, "shape.remove_corner", AREA, (3, 3)));
        assert!(edit(&mut engine, "shape.remove_corner", AREA, (10, 0)));
        assert_eq!(corners(&engine, AREA), [(0, 0), (10, 10), (5, 5)]);
    }

    #[test]
    fn the_new_first_corner_closes_the_outline() {
        let mut engine = engine("closing", &[(0, 0), (10, 0), (10, 10), (0, 0)], &[(0, 0), (10, 0), (10, 10)]);
        assert!(edit(&mut engine, "shape.remove_corner", POLY, (0, 0)));
        assert_eq!(corners(&engine, POLY), [(10, 0), (10, 10), (10, 0)]);
    }
}
