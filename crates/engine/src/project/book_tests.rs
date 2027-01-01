use std::fs;

use super::book::{self, BookError, Chapter, Entry, Link};
use super::book_rename;
use super::book_start;
use super::book_reorder::{self, Place, Shift};

fn chapter(title: &str, page: Option<&str>, depth: usize, number: Option<&str>) -> Entry {
    Entry::Chapter(Chapter { title: title.into(), page: page.map(Into::into), depth, number: number.map(Into::into) })
}

#[test]
fn summary_numbers_parts_drafts_and_suffix_as_mdbook_documents() {
    let text = "# Summary\n\n[Intro](intro.md)\n\n# Design\n\n- [Power](power.md)\n    - [Regulator](power/regulator.md)\n    - [VPP]()\n- [Serial](serial.md)\n\n---\n\n# Build\n\n- [Assembly](assembly.md)\n\n[Changes](changes.md)\n";
    let parsed = book::parse_summary(text);
    assert_eq!(parsed.title.as_deref(), Some("Summary"));
    assert_eq!(
        parsed.entries,
        vec![
            chapter("Intro", Some("Doc/intro.md"), 0, None),
            Entry::Part("Design".into()),
            chapter("Power", Some("Doc/power.md"), 0, Some("1.")),
            chapter("Regulator", Some("Doc/power/regulator.md"), 1, Some("1.1.")),
            chapter("VPP", None, 1, Some("1.2.")),
            chapter("Serial", Some("Doc/serial.md"), 0, Some("2.")),
            Entry::Separator,
            Entry::Part("Build".into()),
            chapter("Assembly", Some("Doc/assembly.md"), 0, Some("3.")),
            chapter("Changes", Some("Doc/changes.md"), 0, None),
        ]
    );
    assert_eq!(book::resolve("Doc/power.md", "../board.kicad_pcb#U3"), Link::Design { file: "board.kicad_pcb".into(), item: Some("U3".into()) });
}

#[test]
fn a_new_page_nests_under_its_parent_and_leaves_the_rest_of_the_summary_as_written() {
    let summary = "# Summary\r\n\r\n- [Power](power.md)\r\n    - [Regulator](power/regulator.md)\r\n\r\n* [Serial](serial.md)\r\n\r\n[Changes](changes.md)\r\n";
    let nested = book::insert_in_summary(summary, "VPP", "Doc/power/vpp.md", Some("Doc/power.md"));
    assert_eq!(nested, "# Summary\r\n\r\n- [Power](power.md)\r\n    - [Regulator](power/regulator.md)\r\n    - [VPP](power/vpp.md)\r\n\r\n* [Serial](serial.md)\r\n\r\n[Changes](changes.md)\r\n");
    let last = book::insert_in_summary(summary, "Assembly", "Doc/assembly.md", None);
    assert_eq!(last, "# Summary\r\n\r\n- [Power](power.md)\r\n    - [Regulator](power/regulator.md)\r\n\r\n* [Serial](serial.md)\r\n- [Assembly](assembly.md)\r\n\r\n[Changes](changes.md)\r\n");

    let dir = std::env::temp_dir().join(format!("kelvin-book-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("Doc")).unwrap();
    fs::write(dir.join("Doc/SUMMARY.md"), "# Summary\n\n- [Power](power.md)\n- [Pruebas de producción]()\n").unwrap();
    fs::write(dir.join("Doc/power.md"), "# Power\n").unwrap();
    assert_eq!(book::create_page(&dir, "Regulador de 5 V", Some("Doc/power.md")).unwrap().0, "Doc/power/regulador-de-5-v.md");
    assert_eq!(book::create_draft(&dir, "Pruebas de producción").unwrap().0, "Doc/pruebas-de-produccion.md");
    assert_eq!(fs::read_to_string(dir.join("Doc/SUMMARY.md")).unwrap(), "# Summary\n\n- [Power](power/README.md)\n    - [Regulador de 5 V](power/regulador-de-5-v.md)\n- [Pruebas de producción](pruebas-de-produccion.md)\n");
    assert_eq!(fs::read_to_string(dir.join("Doc/power/regulador-de-5-v.md")).unwrap(), "# Regulador de 5 V\n");
    assert!(matches!(book::create_listed(&dir, "Doc/power/README.md", "Power"), Err(BookError::Exists(_))));
    assert_eq!(fs::read_to_string(dir.join("Doc/power/README.md")).unwrap(), "# Power\n");
    assert!(!dir.join("Doc/power.md").exists(), "a page with subpages leads their folder");

    fs::write(dir.join("README.md"), "# Mine\r\n\r\nSee [the site](https://example.com/Doc/).").unwrap();
    assert_eq!(book_start::create_book(&dir, "A \"B\"", "Home", "Documentation").unwrap(), "Doc/README.md");
    let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap();
    assert_eq!(read("README.md"), "# Mine\r\n\r\nSee [the site](https://example.com/Doc/).");
    assert_eq!(read("Doc/SUMMARY.md"), "# Summary\n\n[Home](README.md)\n\n- [Power](power/README.md)\n    - [Regulador de 5 V](power/regulador-de-5-v.md)\n- [Pruebas de producción](pruebas-de-produccion.md)\n");
    assert_eq!(read("book.toml"), "[book]\ntitle = \"A \\\"B\\\"\"\nsrc = \"Doc\"\n\n[build]\nuse-default-preprocessors = false\n\n[preprocessor.links]\n");
    assert!(!book_start::front_leads_here(&dir).unwrap());
    book_start::link_front(&dir, "Documentation").unwrap();
    assert_eq!(read("README.md"), "# Mine\r\n\r\nSee [the site](https://example.com/Doc/).\r\n\r\n[Documentation](Doc/README.md)\r\n");
    assert!(book_start::front_leads_here(&dir).unwrap());
    let before = [read("README.md"), read("Doc/SUMMARY.md"), read("book.toml"), read("Doc/README.md")];
    book_start::create_book(&dir, "Other", "Other", "Other").unwrap();
    assert_eq!([read("README.md"), read("Doc/SUMMARY.md"), read("book.toml"), read("Doc/README.md")], before, "a file that exists stays as it is");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_renamed_page_takes_its_subpages_and_every_link_to_them_along() {
    let dir = std::env::temp_dir().join(format!("kelvin-book-rename-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("Doc/power")).unwrap();
    fs::write(dir.join("README.md"), "# Board\n\nSee [power](Doc/power.md#consumo) and [5 V](Doc/power/regulator.md).\n").unwrap();
    fs::write(dir.join("Doc/SUMMARY.md"), "# Summary\n\n- [Power](power.md)\n    - [5 V](power/regulator.md)\n- [Assembly](assembly.md)\n").unwrap();
    fs::write(dir.join("Doc/power.md"), "# Power\n\nThe [regulator](power/regulator.md), the [assembly](assembly.md).\n").unwrap();
    fs::write(dir.join("Doc/power/regulator.md"), "# 5 V\n\nBack to [power](../power.md), on to [assembly](../assembly.md).\n").unwrap();
    fs::write(dir.join("Doc/assembly.md"), "# Assembly\n\nAfter [Power](power.md \"the rails\").\n").unwrap();

    assert_eq!(book_rename::rename_page(&dir, "Doc/power.md", "Alimentación").unwrap().of("Doc/power.md"), "Doc/alimentacion.md");

    let read = |page: &str| fs::read_to_string(dir.join(page)).unwrap();
    assert_eq!(read("README.md"), "# Board\n\nSee [power](Doc/alimentacion.md#consumo) and [5 V](Doc/alimentacion/regulator.md).\n");
    assert_eq!(read("Doc/SUMMARY.md"), "# Summary\n\n- [Alimentación](alimentacion.md)\n    - [5 V](alimentacion/regulator.md)\n- [Assembly](assembly.md)\n");
    assert_eq!(read("Doc/alimentacion.md"), "# Alimentación\n\nThe [regulator](alimentacion/regulator.md), the [assembly](assembly.md).\n");
    assert_eq!(read("Doc/alimentacion/regulator.md"), "# 5 V\n\nBack to [power](../alimentacion.md), on to [assembly](../assembly.md).\n");
    assert_eq!(read("Doc/assembly.md"), "# Assembly\n\nAfter [Power](alimentacion.md \"the rails\").\n");
    assert!(!dir.join("Doc/power.md").exists() && !dir.join("Doc/power").exists());
    assert!(matches!(book_rename::rename_page(&dir, "Doc/assembly.md", "Alimentación"), Err(BookError::Exists(_))));
    assert_eq!(read("Doc/assembly.md"), "# Assembly\n\nAfter [Power](alimentacion.md \"the rails\").\n");

    fs::write(dir.join("Doc/assembly.md"), "# Assembly\n\nAfter [Power](alimentacion.md), fit [U3](../board.kicad_pcb#U3), see [the sheet][s] and [none]().\n\n[s]: ../docs/sheet.pdf\n").unwrap();
    fs::create_dir_all(dir.join("Doc/assembly")).unwrap();
    fs::write(dir.join("Doc/assembly/tools.md"), "# Tools\n\nFor [assembly](../assembly.md).\n").unwrap();
    let before = ["Doc/SUMMARY.md", "Doc/alimentacion.md", "Doc/alimentacion/regulator.md", "Doc/assembly.md", "Doc/assembly/tools.md"].map(|page| (page, read(page)));
    let chapter = |page: &str| book::read(&dir).unwrap().chapters().find(|chapter| chapter.page.as_deref() == Some(page)).cloned().unwrap();
    book_reorder::place_chapter(&dir, &chapter("Doc/assembly.md"), &chapter("Doc/alimentacion.md"), Place::LastUnder).unwrap();
    assert_eq!(read("Doc/SUMMARY.md"), "# Summary\n\n- [Alimentación](alimentacion.md)\n    - [5 V](alimentacion/regulator.md)\n    - [Assembly](alimentacion/assembly.md)\n");
    assert_eq!(read("Doc/alimentacion/assembly.md"), "# Assembly\n\nAfter [Power](../alimentacion.md), fit [U3](../../board.kicad_pcb#U3), see [the sheet][s] and [none]().\n\n[s]: ../../docs/sheet.pdf\n");
    assert_eq!(read("Doc/alimentacion/assembly/tools.md"), "# Tools\n\nFor [assembly](../assembly.md).\n");
    assert!(read("Doc/alimentacion.md").contains("the [assembly](alimentacion/assembly.md)") && read("Doc/alimentacion/regulator.md").contains("on to [assembly](assembly.md)"));
    assert!(!dir.join("Doc/assembly.md").exists() && !dir.join("Doc/assembly").exists());

    fs::write(dir.join("Doc/assembly.md"), "mine").unwrap();
    assert!(matches!(book_reorder::move_chapter(&dir, &chapter("Doc/alimentacion/assembly.md"), Shift::Out), Err(BookError::Exists(_))));
    assert_eq!(read("Doc/assembly.md"), "mine");
    fs::remove_file(dir.join("Doc/assembly.md")).unwrap();
    book_reorder::move_chapter(&dir, &chapter("Doc/alimentacion/assembly.md"), Shift::Out).unwrap();
    for (page, text) in before {
        assert_eq!(read(page), text, "{page} is as it was before the page went in and out");
    }
    book_reorder::move_chapter(&dir, &chapter("Doc/alimentacion/regulator.md"), Shift::Out).unwrap();
    assert!(dir.join("Doc/regulator.md").exists() && !dir.join("Doc/alimentacion").exists(), "no empty folder stays");

    book_reorder::place_chapter(&dir, &chapter("Doc/assembly.md"), &chapter("Doc/regulator.md"), Place::LastUnder).unwrap();
    assert_eq!(read("Doc/SUMMARY.md"), "# Summary\n\n- [Alimentación](alimentacion.md)\n- [5 V](regulator/README.md)\n    - [Assembly](regulator/assembly.md)\n");
    assert_eq!(read("Doc/regulator/README.md"), "# 5 V\n\nBack to [power](../alimentacion.md), on to [assembly](assembly.md).\n");
    assert_eq!(read("Doc/alimentacion.md"), "# Alimentación\n\nThe [regulator](regulator/README.md), the [assembly](regulator/assembly.md).\n");
    book_rename::rename_page(&dir, "Doc/regulator/README.md", "Rail").unwrap();
    assert_eq!(read("Doc/SUMMARY.md"), "# Summary\n\n- [Alimentación](alimentacion.md)\n- [Rail](rail/README.md)\n    - [Assembly](rail/assembly.md)\n");
    assert_eq!(read("Doc/alimentacion.md"), "# Alimentación\n\nThe [regulator](rail/README.md), the [assembly](rail/assembly.md).\n");
    assert!(read("Doc/rail/README.md").starts_with("# Rail\n") && dir.join("Doc/rail/assembly/tools.md").exists() && !dir.join("Doc/regulator").exists());

    fn files(folder: &std::path::Path, held: &mut Vec<(std::path::PathBuf, String)>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { files(&path, held) } else { held.push((path.clone(), fs::read_to_string(&path).unwrap())) }
        }
        held.sort();
    }
    let state = || {
        let mut held = Vec::new();
        files(&dir, &mut held);
        held
    };
    use super::book_edit::{self, Delete, Edit, Move, NewPage, Rename};
    let to = |page: &str, under: Option<&str>| Edit::Move(Move { page: page.into(), under: under.map(Into::into), before: None, after: None });
    let first = Edit::Create(NewPage { title: "Notes".into(), text: "Read [5 V](../rail/README.md).".into(), under: Some("Doc/alimentacion.md".into()) });
    for edit in [first, to("Doc/rail/README.md", Some("Doc/alimentacion.md")), to("Doc/rail/assembly.md", None), Edit::Rename(Rename { page: "Doc/rail/README.md".into(), title: "Five volts".into() }), Edit::Delete(Delete { page: "Doc/rail/assembly.md".into() })] {
        let start = state();
        let told = book_edit::preview(&dir, "Board", &edit).unwrap();
        assert_eq!(state(), start, "a preview writes nothing: {edit:?}");
        assert!(told.fits(&dir).unwrap());
        assert_eq!(book_edit::apply(&dir, "Board", &edit).unwrap(), told, "the preview says what happens");
        assert_ne!(state(), start);
        told.undo(&dir).unwrap();
        assert_eq!(state(), start, "undo restores every file: {edit:?}");
    }
    let parent = Edit::Delete(Delete { page: "Doc/rail/README.md".into() });
    assert!(matches!(book_edit::apply(&dir, "Board", &parent), Err(BookError::Refused(_))), "a page with subpages stays");
    assert_eq!(book_edit::linking(&dir, "Doc/rail/assembly.md").unwrap(), ["Doc/alimentacion.md", "Doc/rail/README.md", "Doc/rail/assembly/tools.md"]);
    assert_eq!(book_reorder::without("# S\n\n[Intro](intro.md)\n\n- [A](a.md)\n- [B](b.md)\n", "](intro.md)").unwrap(), "# S\n\n- [A](a.md)\n- [B](b.md)\n");
    assert!(matches!(book_edit::apply(&dir, "Board", &to("Doc/rail/README.md", Some("Doc/rail/assembly.md"))), Err(BookError::Refused(_))));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_page_moves_in_the_index_with_its_subpages_and_every_other_line_stays() {
    let summary = "# Summary\n\n[Intro](intro.md)\n\n- [Power](power.md)\n    - [5 V](power/regulator.md)\n- [Assembly](assembly.md)\n- [Tests]()\n\n---\n\n[Licence](licence.md)";
    let down = book_reorder::moved(summary, "](power.md)", Shift::Down).unwrap();
    assert_eq!(down, "# Summary\n\n[Intro](intro.md)\n\n- [Assembly](assembly.md)\n- [Power](power.md)\n    - [5 V](power/regulator.md)\n- [Tests]()\n\n---\n\n[Licence](licence.md)");
    assert_eq!(book_reorder::moved(&down, "](power.md)", Shift::Up).unwrap(), summary);
    for (page, shift) in [("](power.md)", Shift::Up), ("[Tests]()", Shift::Down), ("](power/regulator.md)", Shift::Up), ("](licence.md)", Shift::Up), ("](intro.md)", Shift::Down)] {
        assert_eq!(book_reorder::moved(summary, page, shift), None, "{page} has no place to go");
    }

    let nested = "# Summary\n\n- [Power](power.md)\n  - [5 V](power/regulator.md)\n    - [Noise](noise.md)\n- [Assembly](assembly.md)\n\n# Build\n\n- [Tests]()\n";
    let inside = book_reorder::moved(nested, "](assembly.md)", Shift::In).unwrap();
    assert_eq!(inside, "# Summary\n\n- [Power](power.md)\n  - [5 V](power/regulator.md)\n    - [Noise](noise.md)\n  - [Assembly](assembly.md)\n\n# Build\n\n- [Tests]()\n");
    assert_eq!(book_reorder::moved(&inside, "](assembly.md)", Shift::Out).unwrap(), nested);
    assert_eq!(
        book_reorder::placed(nested, "](power/regulator.md)", "[Tests]()", Place::LastUnder).unwrap(),
        "# Summary\n\n- [Power](power.md)\n- [Assembly](assembly.md)\n\n# Build\n\n- [Tests]()\n    - [5 V](power/regulator.md)\n      - [Noise](noise.md)\n"
    );
    assert_eq!(
        book_reorder::placed(nested, "[Tests]()", "](power.md)", Place::FirstUnder).unwrap(),
        "# Summary\n\n- [Power](power.md)\n  - [Tests]()\n  - [5 V](power/regulator.md)\n    - [Noise](noise.md)\n- [Assembly](assembly.md)\n\n# Build\n\n"
    );
    assert_eq!(book_reorder::placed(nested, "](power.md)", "](noise.md)", Place::After), None, "a page cannot go under itself");

    use super::book_changes::{Change, changes};
    let old = "# Power\n\nThe rail.\n\n- one\n- two\n    - deep\n- three\n\n```text\na\n\nb\n```\n";
    let new = "# Power\n\nThe rail.\n\n- one\n- 2\n- three\n\n```text\na\n\nb\n```\n\nEnd.";
    assert_eq!(
        changes(old, new),
        vec![
            Change::Same("# Power\n\nThe rail.\n\n- one\n".into()),
            Change::Removed("- two\n    - deep\n".into()),
            Change::Added("- 2\n".into()),
            Change::Same("- three\n\n```text\na\n\nb\n```\n\n".into()),
            Change::Added("End.".into()),
        ]
    );
}
