use std::path::{Path, PathBuf};

use kelvin_engine::gerber::{OUTDATED_JOB_FILE, UNSELECTED_LAYER};
use kelvin_engine::pcb::layer::F_CU;

use super::load::Kind;
use super::{Dialog, dialog_options};
use super::super::keymap::Action;
use super::super::{State, View};

const CORPUS: &str = "D:/kelvin/ref/kicad/qa/data/gerbview";

fn corpus(name: &str) -> Option<PathBuf> {
    Some(Path::new(CORPUS).join(name)).filter(|path| path.is_file())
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
fn each_open_command_asks_for_the_kind_of_file_that_it_names_and_the_dialog_offers_the_extensions_of_that_kind() {
    let mut s = viewer();
    let asked = [
        (Action::GerbOpenAutodetected, "Open Autodetected File(s)", 0),
        (Action::GerbOpenGerber, "Open Gerber File(s)", 12),
        (Action::GerbOpenDrill, "Open NC (Excellon) Drill File(s)", 4),
        (Action::GerbOpenJob, "Open Gerber Job File", 1),
        (Action::GerbOpenZip, "Open Zip File", 1),
    ];
    for (action, title, extensions) in asked {
        s.run(action);
        let dialog = s.gerbview.dialog.take().unwrap_or_else(|| panic!("{action:?} asks for a file"));
        let options = dialog_options(dialog);
        assert_eq!(options.title, title);
        assert_eq!(options.filters.iter().map(|(_, list)| list.len()).sum::<usize>(), extensions, "{title}");
    }
    assert!(matches!(dialog_options(Dialog::Job).filters[0].1[0].as_str(), "gbrjob"));
}

#[test]
fn a_gerber_file_a_drill_file_and_a_file_of_an_unknown_name_each_open_on_a_new_layer_and_a_file_that_is_neither_is_refused() {
    let (Some(plot), Some(drill)) = (corpus("clear_polarity_plane.gbr"), corpus("excellon/repeat_holes.drl")) else { return };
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
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return };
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
    let (Some(plot), Some(drill)) = (corpus("clear_polarity_plane.gbr"), corpus("excellon/repeat_holes.drl")) else { return };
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
fn show_source_names_why_it_cannot_show_the_file_and_starts_the_editor_that_it_is_given_on_the_file_of_the_active_layer() {
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return };
    let mut s = viewer();
    s.run(Action::GerbShowSource);
    assert!(toast_detail(&s, "Show Source").starts_with("No file loaded on the active layer 1"));

    s.open_gerber_list(vec![plot.clone()], Kind::Gerber);
    finish_loading(&mut s);
    s.launch_source("", &plot);
    assert_eq!(s.manager.prompt, Some(crate::project_manager::Prompt::ChooseEditor { files: vec![plot.clone()] }), "no editor: the choice of an editor opens first, then the file");
    s.manager.prompt = None;
    s.launch_source("kelvin-editor", &plot.with_file_name("gone.gbr"));
    assert!(toast_detail(&s, "Show Source").contains("gone.gbr' not found"));
    s.launch_source("kelvin-no-such-editor --wait", &plot);
    assert!(toast_detail(&s, "Show Source").starts_with("kelvin-no-such-editor --wait:"), "the error of the launch names the command");
}

#[test]
fn export_to_pcb_editor_refuses_an_empty_view_and_writes_a_board_from_the_layers_that_are_mapped_and_refuses_an_inner_layer_without_the_copper() {
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return };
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
    s.run_export();
    assert!(s.gerbview.export.is_none(), "the panel closes after the export");
    let file = directory.join("noname.kicad_pcb");
    assert_eq!(toast_detail(&s, "Exported to PCB Editor"), file.display().to_string());
    let board = kelvin_engine::pcb::parse_board(&std::fs::read_to_string(&file).unwrap()).expect("the exported file is a board that the engine reads");
    assert!(!board.drawings.is_empty() || !board.zones.is_empty() || !board.tracks.is_empty(), "the board holds what the layer drew");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_plot_of_a_board_that_the_viewer_shows_leaves_no_folder_in_the_temporary_folder_after_the_state_ends() {
    let project = Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !project.is_file() {
        return;
    }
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
