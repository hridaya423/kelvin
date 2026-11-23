use super::palette::form;
use super::{State, View, open};
use crate::dialogs::sch::bus_migration;

fn two_buses() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-bus-migration-two-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{}").unwrap();
    let label = |text: &str, x: f64, y: f64, id: u32| format!("(label \"{text}\" (at {x} {y} 0) (effects (font (size 1.27 1.27)) (justify left bottom)) (uuid \"dddddddd-0000-4000-8000-0000000001{id:02}\"))");
    let bus = |y: f64, id: u32| format!("(bus (pts (xy 25.4 {y}) (xy 76.2 {y})) (stroke (width 0) (type default)) (uuid \"dddddddd-0000-4000-8000-0000000002{id:02}\"))");
    let items = [bus(25.4, 1), label("DATA[0..7]", 30.48, 25.4, 1), label("ADR[0..7]", 60.96, 25.4, 2), bus(177.8, 2), label("A[0..3]", 30.48, 177.8, 3), label("B[0..3]", 60.96, 177.8, 4)].concat();
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!("(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) {items} (embedded_fonts no))\n"),
    )
    .unwrap();
    dir.join("t.kicad_pro")
}

#[test]
fn migrate_buses_moves_the_view_to_the_driver_of_the_bus_that_the_choice_picks() {
    let path = two_buses();
    let mut s = State::blank();
    s.install(open::open(&path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1000.0, 700.0]);
    bus_migration::open(&mut s);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!(form.pool.len(), 2, "two buses need migration");
    let entries: Vec<String> = form.fields.iter().find(|f| f.def.name == "entry").unwrap().choices().iter().map(|c| c.as_str().unwrap().to_owned()).collect();
    let second = entries.iter().find(|entry| entry.contains("A[0..3]")).expect("the second bus is listed").clone();
    let scale = 1e-3;
    let first_driver = [254_000.0, 254_000.0];
    s.canvases[super::SHEET].jump_to((first_driver, scale));
    s.palette.form.as_mut().unwrap().choose("entry", &second);
    form::changed(&mut s, "entry");
    let after = s.canvases[super::SHEET].center;
    assert!((after[1] - 1_778_000.0).abs() < 1.0e5, "the view moved to the second bus, centre {after:?}");
}
