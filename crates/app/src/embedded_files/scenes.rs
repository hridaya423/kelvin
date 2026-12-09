use kelvin_engine::core::Call;
use serde_json::json;

use crate::shell::{State, View};

pub fn open(s: &mut State) {
    s.set_view(View::Board);
    let dir = std::env::temp_dir().join(format!("kelvin-embedded-scene-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scene embedded_files open: create fixture directory");
    for (name, size) in [("pic_programmer_datasheet.pdf", 12_000usize), ("lm7805.step", 40_000), ("notes.txt", 300)] {
        let path = dir.join(name);
        std::fs::write(&path, vec![0x6b_u8; size]).expect("scene embedded_files open: write fixture file");
        s.engine_call(Call { command: "board.add_embedded_file".into(), args: json!({ "file": path.to_string_lossy() }) });
    }
    s.open_embedded_files();
    s.embedded_files_select("lm7805.step");
}

pub fn footprint(s: &mut State) {
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    let Some(document) = s.footprint_editor.open.clone() else { return };
    let dir = std::env::temp_dir().join(format!("kelvin-embedded-scene-fp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scene embedded_files footprint: create fixture directory");
    let path = dir.join("soic8_datasheet.pdf");
    std::fs::write(&path, vec![0x6b_u8; 9_000]).expect("scene embedded_files footprint: write fixture file");
    s.engine_call(Call { command: "footprint.add_embedded_file".into(), args: json!({ "document": document, "file": path.to_string_lossy() }) });
    s.engine_call(Call { command: "footprint.set_embedded_fonts".into(), args: json!({ "document": document, "embed": true }) });
    s.open_document_embedded_files();
    s.embedded_files_select("soic8_datasheet.pdf");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::keymap::Action;

    #[test]
    fn the_changes_of_the_dialog_reach_the_board_at_ok_and_cancel_drops_them() {
        let project = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
        let mut s = State::blank();
        s.install(crate::shell::open::open(project, s.look(), None).unwrap());
        s.set_view(View::Board);
        let dir = std::env::temp_dir().join(format!("kelvin-embedded-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"first").unwrap();
        std::fs::write(dir.join("b.ttf"), b"second").unwrap();
        let held = |s: &State| s.engine.as_ref().unwrap().design().pcb().embedded_files.keys().cloned().collect::<Vec<_>>();
        s.run(Action::EmbeddedFiles);
        s.embedded_files_add(&dir.join("a.pdf"));
        s.embedded_files_add(&dir.join("b.ttf"));
        s.embedded_files_select("b.ttf");
        s.embedded_files_remove();
        s.embedded_files_set_fonts(true);
        assert_eq!(s.embedded_file_list(), vec![("a.pdf".to_owned(), "Datasheet")], "a file added and removed again leaves no trace");
        s.embedded_files_extract(&dir.join("out.pdf"));
        assert!(std::fs::read(dir.join("out.pdf")).is_err(), "no file is selected after the removal");
        s.embedded_files_select("a.pdf");
        s.embedded_files_extract(&dir.join("out.pdf"));
        assert_eq!(std::fs::read(dir.join("out.pdf")).unwrap(), b"first", "a staged file extracts from its source");
        assert!(held(&s).is_empty(), "the board holds nothing before OK");
        s.close_embedded_files();
        assert!(held(&s).is_empty() && !s.engine.as_ref().unwrap().design().pcb().embedded_fonts, "Cancel drops the changes");
        s.run(Action::EmbeddedFiles);
        s.embedded_files_add(&dir.join("a.pdf"));
        s.embedded_files_set_fonts(true);
        s.close_embedded_files_ok();
        assert_eq!(held(&s), ["a.pdf"]);
        assert!(s.engine.as_ref().unwrap().design().pcb().embedded_fonts);
        s.run(Action::EmbeddedFiles);
        s.embedded_files_select("a.pdf");
        s.embedded_files_remove();
        assert_eq!(held(&s), ["a.pdf"], "a removal waits for OK");
        s.close_embedded_files_ok();
        assert!(held(&s).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_dialog_lists_adds_extracts_and_removes_the_files_of_the_board_and_of_the_schematic() {
        let project = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
        let mut s = State::blank();
        s.install(crate::shell::open::open(project, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.run(Action::EmbeddedFiles);
        assert!(s.embedded_files.is_some());
        let dir = std::env::temp_dir().join(format!("kelvin-embedded-dialog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"datasheet bytes").unwrap();
        s.embedded_files_add(&dir.join("a.pdf"));
        assert_eq!(s.embedded_file_list(), vec![("a.pdf".to_owned(), "Datasheet")]);
        assert_eq!(s.embedded_files.as_ref().unwrap().selected.as_deref(), Some("a.pdf"), "the added file is selected");
        s.embedded_files_extract(&dir.join("out.pdf"));
        assert_eq!(std::fs::read(dir.join("out.pdf")).unwrap(), b"datasheet bytes");
        s.embedded_files_remove();
        assert!(s.embedded_file_list().is_empty());
        assert_eq!(s.embedded_fonts(), Some(false));
        s.embedded_files_set_fonts(true);
        assert_eq!(s.embedded_fonts(), Some(true));

        s.close_embedded_files();
        let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
        s.open_footprint_embedded_files(&[footprint.to_string()]);
        s.embedded_files_add(&dir.join("a.pdf"));
        assert_eq!(s.embedded_file_list(), vec![("a.pdf".to_owned(), "Datasheet")]);
        s.embedded_files_extract(&dir.join("fp.pdf"));
        assert_eq!(std::fs::read(dir.join("fp.pdf")).unwrap(), b"datasheet bytes");
        assert_eq!(s.embedded_fonts(), Some(false), "a footprint of the board has its own flag");
        s.embedded_files_remove();
        assert!(s.embedded_file_list().is_empty());

        s.close_embedded_files();
        s.set_view(View::Schematic);
        s.run(Action::EmbeddedFiles);
        assert_eq!(s.embedded_fonts(), Some(false));
        s.embedded_files_set_fonts(true);
        assert_eq!(s.embedded_fonts(), Some(true));
        s.embedded_files_add(&dir.join("a.pdf"));
        assert_eq!(s.embedded_file_list(), vec![("a.pdf".to_owned(), "Datasheet")]);
        assert!(s.engine.as_ref().unwrap().design().pcb().embedded_files.is_empty(), "the schematic list is separate");

        s.close_embedded_files();
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        if s.footprint_editor.board.is_some() {
            s.run(Action::EmbeddedFiles);
            assert!(s.embedded_files.as_ref().is_some_and(|dialog| matches!(dialog.target, crate::embedded_files::Target::Footprint(_))));
            s.embedded_files_add(&dir.join("a.pdf"));
            assert_eq!(s.embedded_file_list(), vec![("a.pdf".to_owned(), "Datasheet")]);
            s.embedded_files_extract(&dir.join("fp.pdf"));
            assert_eq!(std::fs::read(dir.join("fp.pdf")).unwrap(), b"datasheet bytes");
            s.embedded_files_remove();
            assert!(s.embedded_file_list().is_empty());
        }

        s.close_embedded_files();
        s.show_symbol_editor();
        s.open_library_symbol("Device:R".into(), true);
        if s.symbol_editor.open.is_some() {
            s.run(Action::EmbeddedFiles);
            assert!(s.embedded_files.as_ref().is_some_and(|dialog| matches!(dialog.target, crate::embedded_files::Target::Symbol(_))));
            s.embedded_files_add(&dir.join("a.pdf"));
            assert_eq!(s.embedded_file_list(), vec![("a.pdf".to_owned(), "Datasheet")]);
            s.embedded_files_extract(&dir.join("sym.pdf"));
            assert_eq!(std::fs::read(dir.join("sym.pdf")).unwrap(), b"datasheet bytes");
            s.embedded_files_remove();
            assert!(s.embedded_file_list().is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
