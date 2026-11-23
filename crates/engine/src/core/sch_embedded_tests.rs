use serde_json::json;

use super::{Call, Engine};
use crate::sch::embedded::EmbeddedFileType;

fn engine(name: &str) -> (std::path::PathBuf, Engine) {
    let dir = std::env::temp_dir().join(format!("kelvin-sch-embed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("s.kicad_sch"),
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000fe\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n",
    )
    .unwrap();
    let engine = Engine::open(&dir.join("s.kicad_sch")).unwrap();
    (dir, engine)
}

fn run(engine: &mut Engine, command: &str, args: serde_json::Value) -> bool {
    engine.apply_batch(&[Call { command: command.to_string(), args }]).is_ok()
}

fn files(engine: &Engine) -> std::collections::BTreeMap<String, crate::sch::embedded::EmbeddedFile> {
    engine.design().schematic.as_ref().unwrap().embedded_files.0.clone()
}

#[test]
fn a_file_is_embedded_in_the_schematic_extracted_and_removed_and_each_step_undoes() {
    let (dir, mut engine) = engine("flow");
    let data: Vec<u8> = (0..3000u32).map(|index| (index * 7 % 253) as u8).collect();
    std::fs::write(dir.join("part.PDF"), &data).unwrap();
    assert!(run(&mut engine, "sch.add_embedded_file", json!({ "file": "part.PDF" })));
    assert_eq!(files(&engine)["part.PDF"].kind, EmbeddedFileType::Datasheet);
    let out = dir.join("out.pdf");
    engine.extract_schematic_embedded_file("part.PDF", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), data);
    assert!(engine.extract_schematic_embedded_file("missing", &out).is_err());

    assert!(run(&mut engine, "sch.remove_embedded_file", json!({ "name": "part.PDF" })));
    assert!(files(&engine).is_empty());
    engine.undo().unwrap();
    assert!(files(&engine).contains_key("part.PDF"), "undo brings the file back");
    let _ = std::fs::remove_dir_all(&dir);
}
