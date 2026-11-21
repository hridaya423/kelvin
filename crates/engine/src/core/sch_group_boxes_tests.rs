use std::sync::atomic::{AtomicUsize, Ordering};

use super::sch_edit::group_boxes;
use super::Engine;

const ROOT: &str = "dddddddd-0000-4000-8000-0000000000ff";
const CHILD: &str = "dddddddd-0000-4000-8000-0000000000fe";
const TEXT: &str = "dddddddd-0000-4000-8000-000000000011";
const GROUP: &str = "dddddddd-0000-4000-8000-000000000012";

fn sheet(name: &str, at: f64, id: u32) -> String {
    format!(
        "(sheet (at {at} 25.4) (size 25.4 12.7) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (fields_autoplaced yes) (stroke (width 0.1524) (type solid)) (fill (color 0 0 0 0.0)) (uuid \"dddddddd-0000-4000-8000-0000000003{id:02x}\") (property \"Sheetname\" \"{name}\" (at {at} 24.7 0) (effects (font (size 1.27 1.27)) (justify left bottom))) (property \"Sheetfile\" \"child.kicad_sch\" (at {at} 38.6 0) (effects (font (size 1.27 1.27)) (justify left top))) (instances (project \"t\" (path \"/{ROOT}\" (page \"{}\")))))",
        id + 1
    )
}

fn engine() -> Engine {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("kelvin-group-boxes-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&dir).unwrap();
    let head = |uuid: &str| format!("(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{uuid}\") (paper \"A4\") (lib_symbols)");
    std::fs::write(
        dir.join("child.kicad_sch"),
        format!("{} (text \"${{SHEETNAME}}\" (exclude_from_sim no) (at 50.8 50.8 0) (effects (font (size 1.27 1.27)) (justify left bottom)) (uuid \"{TEXT}\")) (group \"g\" (uuid \"{GROUP}\") (members \"{TEXT}\")) (embedded_fonts no))\n", head(CHILD)),
    )
    .unwrap();
    let root = dir.join("t.kicad_sch");
    std::fs::write(&root, format!("{} {} {} (embedded_fonts no))\n", head(ROOT), sheet("A", 25.4, 1), sheet("LONGERSHEETNAME", 76.2, 2))).unwrap();
    Engine::open(&root).unwrap()
}

#[test]
fn a_sheet_used_twice_gives_each_instance_the_group_box_of_its_own_resolved_text() {
    let engine = engine();
    let design = engine.design();
    assert_eq!(design.schematic().hierarchy.len(), 3);
    let width = |sheet: usize| {
        let boxes = group_boxes(design, sheet);
        assert_eq!(boxes.len(), 1);
        boxes[0].1.width()
    };
    let (short, long) = (width(0), width(1));
    assert!(long > short * 5, "{short} {long}");
}
