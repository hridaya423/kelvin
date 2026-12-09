use std::path::{Path, PathBuf};

use kelvin_engine::gerber::{OUTDATED_JOB_FILE, UNSELECTED_LAYER};
use kelvin_engine::pcb::layer::F_CU;

use super::load::Kind;
use super::super::keymap::Action;
use super::super::{State, View};

fn corpus(name: &str) -> PathBuf {
    PathBuf::from(crate::test_ref::corpus(&format!("kicad/qa/data/gerbview/{name}")))
}

fn scratch(tag: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("kelvin-gerbview-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn viewer() -> State {
    let mut s = State::blank();
    s.set_view(View::Gerber);
    s
}

fn finish_loading(s: &mut State) {
    let steps = s.gerbview.loading.take().expect("a read was started").recv().expect("the reading thread answers");
    s.install_gerbers(steps, false);
}

fn toast_detail(s: &State, title: &str) -> String {
    s.ui.toasts.iter().find(|toast| toast.title == title).map(|toast| toast.detail.clone()).unwrap_or_else(|| panic!("no toast `{title}` in {:?}", s.ui.toasts.iter().map(|t| &t.title).collect::<Vec<_>>()))
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let offset = out.len() as u32;
        push_u32(&mut out, 0x0403_4b50);
        for field in [20, 0, 0, 0, 0] {
            push_u16(&mut out, field);
        }
        for field in [0, data.len() as u32, data.len() as u32] {
            push_u32(&mut out, field);
        }
        push_u16(&mut out, name.len() as u16);
        push_u16(&mut out, 0);
        out.extend(name.as_bytes());
        out.extend(*data);
        push_u32(&mut central, 0x0201_4b50);
        for field in [20, 20, 0, 0, 0, 0] {
            push_u16(&mut central, field);
        }
        for field in [0, data.len() as u32, data.len() as u32] {
            push_u32(&mut central, field);
        }
        for field in [name.len() as u16, 0, 0, 0, 0] {
            push_u16(&mut central, field);
        }
        push_u32(&mut central, 0);
        push_u32(&mut central, offset);
        central.extend(name.as_bytes());
    }
    let directory = out.len() as u32;
    let (size, count) = (central.len() as u32, entries.len() as u16);
    out.extend(central);
    push_u32(&mut out, 0x0605_4b50);
    for field in [0, 0, count, count] {
        push_u16(&mut out, field);
    }
    push_u32(&mut out, size);
    push_u32(&mut out, directory);
    push_u16(&mut out, 0);
    out
}

#[test]
fn a_gerber_file_a_drill_file_and_a_file_of_an_unknown_name_each_open_on_a_new_layer_and_a_file_that_is_neither_is_refused() {
    let (plot, drill) = (corpus("clear_polarity_plane.gbr"), corpus("excellon/repeat_holes.drl"));
    let directory = scratch("open-list");
    let unknown = directory.join("plot.dat");
    std::fs::copy(&plot, &unknown).unwrap();
    let text = directory.join("notes.dat");
    std::fs::write(&text, "this is not a plot file\n").unwrap();
    let mut s = viewer();

    s.open_gerber_list(vec![plot.clone()], Kind::Gerber);
    finish_loading(&mut s);
    assert_eq!((s.gerbview.loaded(), s.gerbview.files[0].excellon), (1, false));
    assert!(!s.gerbview.files[0].image.items.is_empty());

    s.open_gerber_list(vec![drill], Kind::Excellon);
    finish_loading(&mut s);
    assert_eq!((s.gerbview.loaded(), s.gerbview.files[1].excellon), (2, true), "the drill file takes the next layer");

    s.open_gerber_list(vec![unknown], Kind::Detect);
    finish_loading(&mut s);
    assert_eq!((s.gerbview.loaded(), s.gerbview.files[2].excellon), (3, false), "a file of an unknown name is read as the format that its text has");

    s.open_gerber_list(vec![text.clone()], Kind::Detect);
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 3);
    assert!(toast_detail(&s, "Errors").contains("Not loaded: notes.dat"));

    s.open_gerber_list(vec![directory.join("missing.gbr")], Kind::Gerber);
    finish_loading(&mut s);
    assert!(toast_detail(&s, "Errors").contains("File not found"));
    assert_eq!(s.gerbview.mru, directory, "the folder of the last choice is where the next dialog starts");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_job_file_opens_the_plot_files_that_it_lists_and_an_outdated_job_file_is_refused_with_the_message_of_kicad() {
    let plot = corpus("clear_polarity_plane.gbr");
    let directory = scratch("job");
    std::fs::copy(&plot, directory.join("top.gbr")).unwrap();
    let job = directory.join("board.gbrjob");
    std::fs::write(&job, r#"{"FilesAttributes":[{"Path":"top.gbr"},{"Path":"gone.gbr"}]}"#).unwrap();
    let outdated = directory.join("old.gbrjob");
    std::fs::write(&outdated, "%TF.GenerationSoftware,KiCad*%\n").unwrap();
    let mut s = viewer();

    s.drop_gerbers(&[job]);
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 1, "the listed file that exists is open");
    assert!(s.gerbview.file_at(0).unwrap().name.ends_with("top.gbr"));
    assert!(toast_detail(&s, "Errors").contains("File not found"), "the listed file that is gone is reported");

    s.drop_gerbers(&[outdated]);
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 1);
    assert_eq!(toast_detail(&s, "Messages"), OUTDATED_JOB_FILE);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_zip_archive_opens_its_gerber_and_drill_entries_and_skips_the_job_file_in_it() {
    let (plot, drill) = (corpus("clear_polarity_plane.gbr"), corpus("excellon/repeat_holes.drl"));
    let directory = scratch("zip");
    let (plot, drill) = (std::fs::read(plot).unwrap(), std::fs::read(drill).unwrap());
    let archive = directory.join("fab.zip");
    std::fs::write(&archive, stored_zip(&[("board-F_Cu.gbr", &plot), ("board-PTH.drl", &drill), ("board.gbrjob", b"{}")])).unwrap();
    let mut s = viewer();

    s.drop_gerbers(&[archive]);
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 2);
    let kinds: Vec<(String, bool)> = s.gerbview.files.iter().map(|file| (file.name.clone(), file.excellon)).collect();
    assert!(kinds.contains(&("board-F_Cu.gbr".to_owned(), false)) && kinds.contains(&("board-PTH.drl".to_owned(), true)), "{kinds:?}");
    assert!(toast_detail(&s, "Messages").contains("Skipped file 'board.gbrjob'"));

    let damaged = directory.join("damaged.zip");
    std::fs::write(&damaged, "not a zip archive").unwrap();
    s.drop_gerbers(&[damaged]);
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 2);
    assert!(toast_detail(&s, "Messages").contains("cannot be opened"));
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn export_to_pcb_editor_refuses_an_empty_view_and_writes_a_board_from_the_layers_that_are_mapped_and_refuses_an_inner_layer_without_the_copper() {
    let plot = corpus("clear_polarity_plane.gbr");
    let directory = scratch("export");
    let mut s = viewer();
    s.run(Action::GerbExportToPcbnew);
    assert!(s.gerbview.export.is_none());
    assert!(toast_detail(&s, "Export to PCB Editor").contains("None of the Gerber layers contain any data"));

    let copy = directory.join("plane.gbr");
    std::fs::copy(plot, &copy).unwrap();
    s.open_gerber_list(vec![copy], Kind::Gerber);
    finish_loading(&mut s);
    s.run(Action::GerbExportToPcbnew);
    let export = s.gerbview.export.as_mut().expect("the layer map opens");
    assert_eq!(export.mapping, vec![UNSELECTED_LAYER], "no layer is mapped before the choice");

    export.mapping[0] = F_CU.0 + 6;
    s.run_export();
    assert!(toast_detail(&s, "Export to PCB Editor").contains("not have enough copper layers"));
    assert!(s.gerbview.export.is_some(), "the panel stays open");

    s.gerbview.export.as_mut().unwrap().mapping[0] = F_CU.0;
    s.waker = Some(std::sync::Arc::new(|| {}));
    s.run_export();
    assert!(s.engine.is_none() && s.palette.exports.len() == 1, "the board is converted beside the frame, with no project open");
    let started = std::time::Instant::now();
    while !s.palette.exports.is_empty() {
        crate::shell::palette::form_export::poll(&mut s);
        assert!(started.elapsed().as_secs() < 60, "the export did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(s.gerbview.export.is_none(), "the panel closes after the export");
    let file_image = &s.gerbview.files[s.gerbview.slots[0].unwrap()];
    let layers = [kelvin_engine::gerber::ExportLayer { image: &file_image.image, excellon: file_image.excellon, pcb_layer: F_CU.0 }];
    let expected = kelvin_engine::gerber::export_pcb(&layers, s.gerbview.export_copper);
    assert_eq!(std::fs::read_to_string(directory.join("noname.kicad_pcb")).unwrap(), expected);
    let file = directory.join("noname.kicad_pcb");
    assert_eq!(toast_detail(&s, "Exported to PCB Editor"), file.display().to_string());
    let board = kelvin_engine::pcb::parse_board(&std::fs::read_to_string(&file).unwrap()).expect("the exported file is a board that the engine reads");
    assert!(!board.drawings.is_empty() || !board.zones.is_empty() || !board.tracks.is_empty(), "the board holds what the layer drew");
    assert_eq!(board.drawings.iter().filter(|drawing| drawing.layer() == F_CU).count(), 2, "both drawings sit on the mapped layer");
    assert_eq!(board.tracks.iter().filter(|track| track.layer() == F_CU).count(), 1, "the track sits on the mapped layer");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_plot_of_a_board_that_the_viewer_shows_leaves_no_folder_in_the_temporary_folder_after_the_state_ends() {
    let project = Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let directory = std::env::temp_dir().join(format!("kelvin-gerber-scene-{}", std::process::id()));
    let mut s = State::blank();
    s.open_plotted_board_in_gerber_viewer(project);
    if rune::is_headless() {
        assert!(!directory.exists(), "the files are read at once and the folder goes");
        assert!(!s.gerbview.files.is_empty(), "the plotted layers are in the viewer");
    } else {
        assert!(directory.is_dir(), "the files wait in the folder until the thread reads them");
    }
    drop(s);
    assert!(!directory.exists(), "the folder goes with the state");
}

#[test]
fn print_in_the_gerber_view_opens_the_print_card_with_every_layer_checked_and_writes_one_pdf_page_for_each_checked_layer() {
    let (first, second) = (corpus("clear_polarity_plane.gbr"), corpus("step_and_repeat_block.gbr"));
    let directory = scratch("print");
    let (a, b) = (directory.join("a.gbr"), directory.join("b.gbr"));
    std::fs::copy(&first, &a).unwrap();
    std::fs::copy(&second, &b).unwrap();
    let mut s = viewer();
    s.open_gerber_list(vec![a, b], Kind::Gerber);
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 2);

    s.run(Action::Print);
    assert!(s.palette.form.is_none(), "the schematic and board plot forms are not for this view");
    let print = s.gerbview.print.as_ref().expect("Print opens the card of the viewer");
    assert_eq!((print.checked[..3].to_vec(), print.mirror, print.black_white, print.scale), (vec![true, true, false], false, true, 0), "every loaded layer is checked; 1:1, black and white, not mirrored");

    s.run_gerber_print();
    let pdf = std::fs::read(directory.join("gerber-print.pdf")).expect("Print writes the PDF next to the plot files");
    let text = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with(b"%PDF") && text.contains("/Count 2"), "two pages: {}", &text[..text.len().min(400)]);

    std::fs::remove_file(directory.join("gerber-print.pdf")).unwrap();
    s.gerbview.print.as_mut().unwrap().checked = vec![false; 32];
    s.run_gerber_print();
    assert!(!directory.join("gerber-print.pdf").exists());
    assert_eq!(toast_detail(&s, "Print"), "Nothing to print");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_editor_of_the_preferences_is_started_with_its_own_arguments_and_the_file_of_the_layer_last() {
    let file = Path::new("C:/plots/board-F_Cu.gbr");
    assert_eq!(super::display::editor_command("code --wait --new-window", file), Some(("code".to_owned(), vec!["--wait".to_owned(), "--new-window".to_owned(), "C:/plots/board-F_Cu.gbr".to_owned()])));
    assert_eq!(super::display::editor_command("  notepad  ", file), Some(("notepad".to_owned(), vec!["C:/plots/board-F_Cu.gbr".to_owned()])));
    assert_eq!(super::display::editor_command("", file), None, "no editor in the preferences: the choice of an editor opens first");
    assert_eq!(super::display::editor_command("   ", file), None);
}

fn plotted_set(tag: &str) -> (State, PathBuf) {
    let directory = scratch(tag);
    let files = [
        ("b-B_Cu.gbr", "Copper,L2,Bot"),
        ("b-B_SilkS.gbr", "Legend,Bot"),
        ("b-Edge_Cuts.gbr", "Profile,NP"),
        ("b-F_CrtYd.gbr", "Other,User"),
        ("b-F_Cu.gbr", "Copper,L1,Top"),
        ("b-F_Mask.gbr", "Soldermask,Top"),
    ];
    let paths: Vec<PathBuf> = files
        .iter()
        .map(|(name, function)| {
            let path = directory.join(name);
            std::fs::write(&path, format!("%TF.FileFunction,{function}*%\n%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\nX1000000Y1000000D03*\nM02*\n")).unwrap();
            path
        })
        .collect();
    let mut s = viewer();
    s.open_gerber_list(paths, Kind::Gerber);
    finish_loading(&mut s);
    (s, directory)
}

fn shown_names(s: &State) -> Vec<String> {
    s.gerbview.roles().into_iter().filter(|(slot, _)| s.gerbview.file_at(*slot).is_some_and(|file| file.visible)).map(|(_, role)| role.name).collect()
}

#[test]
fn the_files_are_listed_by_what_they_are_in_the_order_of_the_board_from_top_to_bottom() {
    let (s, directory) = plotted_set("roles");
    let names: Vec<String> = s.gerbview.roles().into_iter().map(|(_, role)| role.name).collect();
    assert_eq!(names, ["F.Mask", "F.Cu", "B.Cu", "B.Silkscreen", "Edge.Cuts", "F_CrtYd"]);
    assert!(s.gerbview.roles().iter().all(|(_, role)| role.extension == "gbr"));
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_side_shows_its_layers_with_the_outline_and_the_back_side_is_seen_from_below() {
    let (mut s, directory) = plotted_set("sides");
    assert_eq!(s.gerbview.side(), Some(super::Side::All));
    s.show_gerber_side(super::Side::Front);
    assert_eq!(shown_names(&s), ["F.Mask", "F.Cu", "Edge.Cuts"]);
    assert_eq!((s.gerbview.side(), s.gerbview.flip), (Some(super::Side::Front), false));
    s.show_gerber_side(super::Side::Back);
    assert_eq!(shown_names(&s), ["B.Cu", "B.Silkscreen", "Edge.Cuts"]);
    assert_eq!((s.gerbview.side(), s.gerbview.flip), (Some(super::Side::Back), true));
    s.show_gerber_side(super::Side::All);
    assert_eq!((shown_names(&s).len(), s.gerbview.flip), (6, false));
    let _ = std::fs::remove_dir_all(directory);
}

