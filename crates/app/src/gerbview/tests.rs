use std::path::{Path, PathBuf};

use kelvin_engine::gerber::{OUTDATED_JOB_FILE, UNSELECTED_LAYER};
use kelvin_engine::pcb::layer::F_CU;

use super::load::Kind;
#[cfg(windows)]
use super::pick;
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
    let (Some(plot), Some(drill)) = (corpus("clear_polarity_plane.gbr"), corpus("excellon/repeat_holes.drl")) else { return crate::test_skip::skipped() };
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
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return crate::test_skip::skipped() };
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
    let (Some(plot), Some(drill)) = (corpus("clear_polarity_plane.gbr"), corpus("excellon/repeat_holes.drl")) else { return crate::test_skip::skipped() };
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
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return crate::test_skip::skipped() };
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
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return crate::test_skip::skipped() };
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
        return crate::test_skip::skipped();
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

fn highlight_ids(s: &State) -> (Vec<String>, Vec<String>) {
    use super::super::palette::Target;
    use super::super::palette::menu::{Pick, Row, rows};
    let rows = rows(s);
    let [Row::Submenu { title: "Highlight", rows: sub }, Row::Separator, Row::Submenu { title: "Zoom", .. }, Row::Submenu { title: "Grid", .. }] = rows.as_slice() else { panic!("the context menu of the viewer is the submenu Highlight, a rule and the submenus Zoom and Grid: {rows:?}") };
    let mut ids = Vec::new();
    let mut labels = Vec::new();
    for row in sub {
        if let Row::Item { label, pick: Pick::Run(Target::Command(action)), .. } = row {
            ids.push(s.keymap.binding(*action).id.to_owned());
            labels.push(label.clone());
        }
    }
    (ids, labels)
}

#[test]
fn the_context_menu_of_the_viewer_offers_the_highlight_entries_that_the_selected_item_allows_in_the_order_of_the_kicad_source_and_the_clear_entry_last() {
    let source = Path::new("D:/kelvin/ref/kicad/gerbview/tools/gerbview_selection_tool.cpp");
    let Some(plot) = Some(Path::new("D:/kelvin/ref/kicad/demos/tiny_tapeout/pcba/gerber/v0p9p4/tinytapeout-demo-F_Cu.gbr")).filter(|path| path.is_file() && source.is_file()) else { return crate::test_skip::skipped() };
    let mut kicad: Vec<String> = Vec::new();
    for line in std::fs::read_to_string(source).unwrap().lines() {
        if let Some(at) = line.find("GERBVIEW_ACTIONS::highlight") {
            let name: String = line[at + "GERBVIEW_ACTIONS::".len()..].chars().take_while(|c| c.is_alphanumeric()).collect();
            kicad.push(format!("gerbview.Control.{name}"));
        }
    }
    assert_eq!(kicad.len(), 5, "the source names five highlight actions: {kicad:?}");

    let mut s = viewer();
    s.open_gerber_list(vec![plot.to_path_buf()], Kind::Gerber);
    finish_loading(&mut s);
    assert_eq!(highlight_ids(&s).0, [kicad[4].clone()], "with no item selected the menu holds the clear entry only");

    let image = &s.gerbview.files[0].image;
    let rich = (0..image.items.len())
        .find(|&i| {
            let item = &image.items[i];
            let attributes = super::net_attributes(image, item);
            !item.clear
                && attributes.is_some_and(|a| !a.net_name.is_empty() && !a.component.is_empty())
                && image.apertures.get(&item.dcode).is_some_and(|a| !a.function.is_empty() && !matches!(item.shape, kelvin_engine::gerber::Shape::Region { .. }))
        })
        .expect("the copper plot has an item with a net, a component and an aperture function");
    s.gerbview.selected = Some((0, rich));
    let (ids, labels) = highlight_ids(&s);
    assert_eq!(ids, kicad, "the five entries come in the order of the source");
    let (net, component) = {
        let image = &s.gerbview.files[0].image;
        let attributes = super::net_attributes(image, &image.items[rich]).unwrap();
        (attributes.net_name.clone(), attributes.component.clone())
    };
    assert_eq!(labels[0], format!("Highlight Items of Component '{component}'"));
    assert_eq!(labels[1], format!("Highlight Items of Net '{}'", kelvin_engine::font::strings::unescape_string(&net)));
    assert!(labels[2].starts_with("Highlight Aperture Type '"), "{}", labels[2]);
    assert!(labels[3].starts_with("Highlight DCode D"), "{}", labels[3]);

    let region = (0..s.gerbview.files[0].image.items.len()).find(|&i| matches!(s.gerbview.files[0].image.items[i].shape, kelvin_engine::gerber::Shape::Region { .. }) && !s.gerbview.files[0].image.items[i].clear);
    if let Some(region) = region {
        s.gerbview.selected = Some((0, region));
        let (ids, _) = highlight_ids(&s);
        assert!(!ids.contains(&kicad[2]) && !ids.contains(&kicad[3]), "a region has no aperture: {ids:?}");
        assert_eq!(ids.last(), Some(&kicad[4]));
    }
}

fn strip_ids(s: &State, groups: &[super::super::view_strip::Group]) -> Vec<String> {
    groups.iter().flat_map(|group| group.iter().map(|action| s.keymap.binding(*action).id.to_owned())).collect()
}

fn menu_bar_ids(s: &State) -> Vec<String> {
    use super::super::palette::{Target, menubar};
    menubar::groups(s, "").into_iter().flat_map(|group| group.hits).filter_map(|hit| if let Target::Command(action) = hit.target { Some(s.keymap.binding(action).id.to_owned()) } else { None }).collect()
}

#[test]
fn the_tool_strip_of_the_viewer_is_the_toolbar_of_kicad_in_its_order_without_the_actions_that_the_menu_bar_gives() {
    if !super::super::kicad_source::has("gerbview/toolbars_gerber.cpp") {
        return crate::test_skip::skipped();
    }
    let s = viewer();
    let kicad = super::super::kicad_source::toolbar_actions("gerbview/toolbars_gerber.cpp");
    let strip = strip_ids(&s, &super::strip::GROUPS);
    assert_eq!(strip.len(), 18);
    let mut in_ours: Vec<&String> = strip.iter().collect();
    in_ours.sort_by_key(|id| kicad.iter().position(|k| k == *id).unwrap_or_else(|| panic!("{id} is not in the KiCad toolbar")));
    let in_kicad_order: Vec<&String> = kicad.iter().filter(|id| strip.contains(id)).collect();
    assert_eq!(in_kicad_order, in_ours);
    let menu = menu_bar_ids(&s);
    let not_in_menu: Vec<&str> = kicad.iter().filter(|id| !strip.contains(id) && !menu.contains(id)).map(String::as_str).collect();
    super::super::gap_list::check(
        "toolbar actions of the Gerber viewer in no tool strip and no menu (gerbview/tests.rs)",
        &[],
        &not_in_menu,
    );
}

#[test]
fn the_tool_strip_of_the_3d_viewer_is_the_toolbar_of_kicad_in_the_same_order() {
    if !super::super::kicad_source::has("3d-viewer/3d_viewer/toolbars_3d.cpp") {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.set_view(View::Board3d);
    let kicad = super::super::kicad_source::toolbar_actions("3d-viewer/3d_viewer/toolbars_3d.cpp");
    assert_eq!(strip_ids(&s, &super::super::viewer3d::strip::GROUPS), kicad);
}

#[test]
fn the_key_h_toggles_the_inactive_layer_view_of_the_viewer_and_the_hotkey_page_lists_the_key() {
    use super::super::keymap::{Action, Area, Scope};
    let mut s = viewer();
    let id = "common.Control.highContrastModeCycle";
    let binding = s.keymap.binds.iter().find(|bind| bind.id == id).expect("the key map has the row");
    assert!(binding.scope.applies(Area::Gerber) && binding.scope != Scope::Everywhere);
    assert_eq!(s.keymap.caps(binding.action), ["H"], "the default key of KiCad");
    let mut page = super::super::keymap::editor::Editor::new();
    let at = page
        .shown
        .iter()
        .find_map(|line| match line {
            super::super::keymap::editor::Line::Hotkey(i, j) if page.columns((*i, *j))[0].starts_with("Inactive Layer View Mode (3-state)") => Some((*i, *j)),
            _ => None,
        })
        .expect("the hotkey page lists the action");
    assert_eq!(page.columns(at)[1], "H");
    page.edit_item(at, 'J' as i32, false);
    if page.conflict.is_some() {
        page.accept_conflict();
    }
    assert_eq!(page.columns(at)[1], "J", "the page changes the key");
    s.run(Action::HighContrastCycle);
    assert!(s.gerbview.high_contrast);
    assert_eq!(s.gerbview_checked(Action::HighContrastToggle), Some(true));
    s.run(Action::HighContrastToggle);
    assert!(!s.gerbview.high_contrast);
}

#[test]
fn each_gerbview_action_of_the_kicad_menu_bar_is_an_entry_of_the_menu_bar_that_runs_a_command() {
    if !super::super::kicad_source::has("gerbview/menubar.cpp") {
        return crate::test_skip::skipped();
    }
    let s = viewer();
    let menu = menu_bar_ids(&s);
    let mut missing = Vec::new();
    let mut seen = 0;
    for line in super::super::kicad_source::read("gerbview/menubar.cpp").lines().map(str::trim) {
        for call in ["Menu->Add( ", "SubMenu->Add( "] {
            if let Some(at) = line.find(call) {
                let identifier = line[at + call.len()..].split([' ', ')', ',']).next().unwrap_or_default();
                if identifier.starts_with("GERBVIEW_ACTIONS::") {
                    seen += 1;
                    let id = super::super::kicad_source::action_id(identifier);
                    if !menu.contains(&id) {
                        missing.push(id);
                    }
                }
            }
        }
    }
    assert!(seen >= 17, "the source names {seen} actions of the viewer");
    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn the_viewer_has_the_grid_list_of_kicad_for_the_viewer_and_the_grid_menu_of_the_context_menu_marks_the_current_one_and_leaves_the_grid_of_the_schematic() {
    use super::super::palette::menu::{Row, rows};
    let mut s = viewer();
    let kicad: Vec<String> = kelvin_engine::settings::app_settings::default_grid_size_list("gerbview").iter().map(|grid| grid.x.clone()).collect();
    assert_eq!(s.ui.grids[super::super::GERBER].len(), kicad.len());
    let last = crate::dialogs::app_settings(kelvin_engine::settings::gerbview_settings::new_gerbview_settings).base.window.inner.grid.last_size_idx as usize;
    assert_eq!(s.grid(), s.ui.grids[super::super::GERBER][last], "the grid of the settings is the current one");
    assert_ne!(s.grid(), s.ui.grids[super::super::SHEET][s.ui.grid[super::super::SHEET]], "not the grid of the schematic");
    let sheet = s.ui.grid[super::super::SHEET];
    s.ui.grid[super::super::GERBER] = 4;
    assert_eq!(s.grid(), 254_000, "10 mil");
    let menu = rows(&s);
    let Some(Row::Submenu { rows: grid, .. }) = menu.iter().find(|row| matches!(row, Row::Submenu { title: "Grid", .. })) else { panic!("the menu has the submenu Grid") };
    assert_eq!(grid.len(), kicad.len());
    let checked: Vec<usize> = grid.iter().enumerate().filter(|(_, row)| matches!(row, Row::Item { checked: Some(true), .. })).map(|(index, _)| index).collect();
    assert_eq!(checked, [4]);
    assert_eq!(s.ui.grid[super::super::SHEET], sheet);
}

#[test]
fn the_zoom_menu_of_the_viewer_lists_the_zoom_factors_of_kicad_marks_those_near_the_current_zoom_and_a_choice_sets_the_zoom_factor() {
    use super::super::palette::menu::{Pick, Row, rows};
    let mut s = viewer();
    let list = kelvin_engine::settings::app_settings::default_zoom_list("gerbview");
    assert_eq!(s.zoom_factors(), list);
    let canvas = &mut s.canvases[super::super::GERBER];
    canvas.jump_to((canvas.center, 0.6 * 91.0 / (1e5 * 25.4)));
    assert!((s.zoom_indicator() - 0.6).abs() < 1e-9, "zoom 1.0 is 91 pixels for an inch");
    let menu = rows(&s);
    let Some(Row::Submenu { rows: zoom, .. }) = menu.iter().find(|row| matches!(row, Row::Submenu { title: "Zoom", .. })) else { panic!("the menu has the submenu Zoom") };
    let labels: Vec<&str> = zoom.iter().map(|row| if let Row::Item { label, .. } = row { label.as_str() } else { "" }).collect();
    assert_eq!(labels.len(), list.len());
    assert_eq!(&labels[..3], ["Zoom: 0.02", "Zoom: 0.04", "Zoom: 0.05"]);
    let checked: Vec<usize> = zoom.iter().enumerate().filter(|(_, row)| matches!(row, Row::Item { checked: Some(true), .. })).map(|(index, _)| index).collect();
    assert_eq!(checked, [7], "only the factor 0.6 is within 10 % of the zoom");
    let Row::Item { pick, .. } = &zoom[9] else { panic!("an entry") };
    assert_eq!(*pick, Pick::ZoomPreset(9));
    s.zoom_preset(9);
    assert!((s.zoom_indicator() - list[9]).abs() < 1e-9);
}

#[test]
fn print_in_the_gerber_view_opens_the_print_card_with_every_layer_checked_and_writes_one_pdf_page_for_each_checked_layer() {
    let (Some(first), Some(second)) = (corpus("clear_polarity_plane.gbr"), corpus("step_and_repeat_block.gbr")) else { return crate::test_skip::skipped() };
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

#[cfg(windows)]
#[test]
fn the_files_that_the_dialog_returns_all_load_as_layers_and_an_empty_answer_loads_nothing() {
    let (Some(first), Some(second)) = (corpus("clear_polarity_plane.gbr"), corpus("step_and_repeat_block.gbr")) else { return crate::test_skip::skipped() };
    let mut s = viewer();
    let (send, receive) = std::sync::mpsc::channel();
    s.gerbview.picking = Some(pick::Picking { kind: Kind::Gerber, receive });
    s.take_picked_gerbers();
    assert!(s.gerbview.picking.is_some() && s.gerbview.loading.is_none(), "no answer yet: the dialog is still open");
    send.send(vec![first, second]).unwrap();
    s.take_picked_gerbers();
    assert!(s.gerbview.picking.is_none());
    finish_loading(&mut s);
    assert_eq!(s.gerbview.loaded(), 2, "both chosen files are layers");

    let (send, receive) = std::sync::mpsc::channel();
    s.gerbview.picking = Some(pick::Picking { kind: Kind::Gerber, receive });
    send.send(Vec::new()).unwrap();
    s.take_picked_gerbers();
    assert!(s.gerbview.picking.is_none() && s.gerbview.loading.is_none(), "a cancelled dialog loads nothing");
}

#[test]
fn the_editor_of_the_preferences_is_started_with_its_own_arguments_and_the_file_of_the_layer_last() {
    let file = Path::new("C:/plots/board-F_Cu.gbr");
    assert_eq!(super::display::editor_command("code --wait --new-window", file), Some(("code".to_owned(), vec!["--wait".to_owned(), "--new-window".to_owned(), "C:/plots/board-F_Cu.gbr".to_owned()])));
    assert_eq!(super::display::editor_command("  notepad  ", file), Some(("notepad".to_owned(), vec!["C:/plots/board-F_Cu.gbr".to_owned()])));
    assert_eq!(super::display::editor_command("", file), None, "no editor in the preferences: the choice of an editor opens first");
    assert_eq!(super::display::editor_command("   ", file), None);
}

#[cfg(windows)]
#[test]
fn show_source_starts_the_editor_with_the_file_of_the_active_layer_as_its_last_argument() {
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return crate::test_skip::skipped() };
    let mut s = viewer();
    s.open_gerber_list(vec![plot.clone()], Kind::Gerber);
    finish_loading(&mut s);
    let copy = std::env::temp_dir().join(format!("kelvin-show-source-{}.gbr", std::process::id()));
    std::fs::copy(&plot, &copy).unwrap();
    s.launch_source("powershell -NoProfile -NonInteractive -Command Remove-Item", &copy);
    assert!(s.ui.toasts.iter().all(|toast| toast.title != "Show Source"), "the editor started without a message");
    let started = std::time::Instant::now();
    while copy.exists() && started.elapsed().as_secs() < 30 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let removed = !copy.exists();
    let _ = std::fs::remove_file(&copy);
    assert!(removed, "the editor program got the file of the layer as its argument and removed it");
}

#[test]
fn the_viewer_draws_its_grid_and_crosshairs_from_the_window_settings_and_snaps_the_cursor_to_the_grid() {
    let Some(plot) = corpus("clear_polarity_plane.gbr") else { return crate::test_skip::skipped() };
    let mut s = viewer();
    s.open_gerber_list(vec![plot], Kind::Gerber);
    finish_loading(&mut s);
    s.canvases[super::super::GERBER].set_viewport([1000.0, 700.0]);
    s.ui.pointer = Some([403.0, 297.0]);
    assert_eq!(super::super::tools::grid(&s).is_some(), s.gerbview.settings.base.window.inner.grid.show);
    s.run(Action::ToggleGrid);
    let shown = s.gerbview.settings.base.window.inner.grid.show;
    assert_eq!(super::super::tools::grid(&s).is_some(), shown, "the action flips the grid of the viewer, not of an editor");
    assert!(s.gerbview.settings.base.window.inner.cursor.always_show_cursor, "KiCad shows crosshairs by default");
    assert!(super::super::tools::cursor(&s).is_some());
    s.run(Action::ToggleCursor);
    assert!(super::super::tools::cursor(&s).is_none(), "no crosshairs until Always Show Crosshairs or a tool asks");
    s.run(Action::ToggleCursor);
    assert!(super::super::tools::cursor(&s).is_some());
    let snapped = super::super::tools::pointer_snapped(&s).unwrap();
    let step = (s.grid() / 10) as i32;
    assert_eq!((snapped.x % step, snapped.y % step), (0, 0), "the cursor sits on a grid point");
}

#[test]
fn the_selection_tool_and_the_crosshair_modes_are_controls_of_the_tool_strip_and_work_in_the_viewer() {
    use super::super::keymap::Action;
    let mut s = viewer();
    let strip = strip_ids(&s, &super::strip::GROUPS);
    for id in ["common.InteractiveSelection.selectionTool", "common.Control.cursorSmallCrosshairs", "common.Control.cursorFullCrosshairs", "common.Control.cursor45Crosshairs"] {
        assert!(strip.iter().any(|shown| shown == id), "{id} is a control of the strip");
    }
    let mode = |s: &State| s.gerbview.settings.base.window.inner.cursor.cross_hair_mode;
    for (action, expected) in [(Action::CursorFullCrosshairs, 1), (Action::Cursor45Crosshairs, 2), (Action::CursorSmallCrosshairs, 0)] {
        s.run(action);
        assert_eq!(mode(&s), expected);
        for (other, shape) in [(Action::CursorSmallCrosshairs, 0), (Action::CursorFullCrosshairs, 1), (Action::Cursor45Crosshairs, 2)] {
            assert_eq!(super::super::palette::menubar::checked(&s, other), Some(shape == expected), "only the control of the active shape is on");
        }
    }
    assert_eq!(super::super::palette::menubar::checked(&s, Action::SelectionTool), Some(true));
    s.run(Action::GerbMeasure);
    assert!(s.gerbview.measure.is_some());
    assert_eq!(super::super::palette::menubar::checked(&s, Action::SelectionTool), Some(false), "the measure tool is the tool in use");
    s.run(Action::SelectionTool);
    assert!(s.gerbview.measure.is_none(), "the selection tool ends the measure tool");
    assert_eq!(super::super::palette::menubar::checked(&s, Action::SelectionTool), Some(true));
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

#[test]
fn a_file_shows_alone_and_the_same_command_brings_the_others_back() {
    let (mut s, directory) = plotted_set("alone");
    let (slot, _) = s.gerbview.roles().into_iter().find(|(_, role)| role.name == "F.Cu").unwrap();
    let file = s.gerbview.slots[slot].unwrap();
    s.show_only_gerber_file(file);
    assert_eq!(shown_names(&s), ["F.Cu"]);
    assert_eq!(s.gerbview.side(), None);
    s.show_only_gerber_file(file);
    assert_eq!(shown_names(&s).len(), 6);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_canvas_draws_the_front_of_the_board_last_and_the_next_layer_command_follows_the_list() {
    let (mut s, directory) = plotted_set("order");
    let rows: Vec<usize> = s.gerbview.roles().into_iter().map(|(slot, _)| slot).collect();
    s.activate_gerber_slot(rows[0]);
    let drawn: Vec<usize> = s.gerbview.draw_order();
    let expected: Vec<usize> = rows.iter().rev().map(|slot| s.gerbview.slots[*slot].unwrap()).collect();
    assert_eq!(drawn, expected, "the bottom of the list is drawn first and the active top row last");
    s.run(Action::GerbLayerNext);
    assert_eq!(s.gerbview.active, rows[1]);
    s.run(Action::GerbLayerPrev);
    s.run(Action::GerbLayerPrev);
    assert_eq!(s.gerbview.active, rows[0], "the first row has no row before it");
    for _ in 0..5 {
        s.run(Action::GerbLayerNext);
    }
    assert_eq!(s.gerbview.active, rows[5]);
    assert!(s.gerbview.other_open, "the folded group opens when the active layer moves into it");
    let _ = std::fs::remove_dir_all(directory);
}
