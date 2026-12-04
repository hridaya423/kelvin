use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

use super::palette::form::{self, Input};
use super::send_input::{close_explorer_windows, key_press, process_window_titles, type_text, wait_for_explorer_window, wait_for_process_window_title, wait_for_window};
use super::{State, View, open};
use crate::dialogs::page_settings::{BOARD, chosen, file_options};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
#[ignore = "opens the file dialog of Windows on the desktop of the user and types into it with SendInput: run C:/kelvin-build/run-interactive-tests.cmd one interactive_browse_for_a_drawing_sheet_file; do not touch the keyboard for 15 seconds"]
fn interactive_browse_for_a_drawing_sheet_file_takes_the_path_that_is_typed_into_the_dialog_and_embeds_it() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let file = std::env::temp_dir().join(format!("kelvin-interactive-sheet-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();

    let options = file_options(&s);
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new().set_title(options.title.clone());
        if let Some(directory) = options.directory.clone() {
            dialog = dialog.set_directory(directory);
        }
        for (name, extensions) in options.filters {
            dialog = dialog.add_filter(name, &extensions);
        }
        let _ = send.send(dialog.pick_file());
    });
    assert!(wait_for_window(&file_options(&s).title, 15), "the dialog of Windows opened");
    type_text(&file.to_string_lossy());
    key_press(VK_RETURN);
    let picked = receive.recv_timeout(Duration::from_secs(15)).expect("the dialog answered").expect("the dialog returned a file");
    assert_eq!(picked.canonicalize().unwrap(), file.canonicalize().unwrap());

    crate::dialogs::open(&mut s, &BOARD);
    let field = s.palette.form.as_mut().unwrap().fields.iter_mut().find(|f| f.def.name == "embed_drawing_sheet").unwrap();
    field.input = Input::Toggle(Some(true));
    chosen(&mut s, &picked);
    assert_eq!(s.palette.form.as_ref().unwrap().values()["drawing_sheet"], json!(format!("kicad-embed://{}", file.file_name().unwrap().to_string_lossy())));
    form::apply(&mut s);
    assert!(s.engine.as_ref().unwrap().design().pcb().embedded_files.contains_key(&*file.file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_file(&file);
}

#[test]
#[ignore = "opens a window of the file explorer on the desktop of the user: run C:/kelvin-build/run-interactive-tests.cmd one interactive_open_theme_folder; the test closes the window again"]
fn interactive_open_theme_folder_opens_the_colors_folder_of_the_settings_in_the_file_explorer() {
    let base = std::env::temp_dir().join(format!("kelvin-theme-folder-{}", std::process::id())).join("10.0");
    let folder = super::layers_panel::colors::theme_folder(Some(base.clone())).expect("the folder is known");
    std::fs::create_dir_all(&folder).unwrap();
    let title = folder.file_name().unwrap().to_string_lossy().into_owned();
    assert!(crate::project_manager::files::open_in_system(folder.as_os_str()), "the explorer started");
    let shown = wait_for_explorer_window(&title, 15);
    close_explorer_windows(&title);
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
    assert!(shown, "a window of the file explorer shows the folder {title}");
}

fn kelvin_app() -> PathBuf {
    let own = std::env::current_exe().unwrap();
    let beside = own.with_file_name("kelvin-app.exe");
    let above = own.parent().and_then(Path::parent).map(|directory| directory.join("kelvin-app.exe"));
    let staged = PathBuf::from(std::env::var("KELVIN_PACKAGE").unwrap_or_else(|_| "D:/kelvin/package/stage-3d".to_owned())).join("bin").join("kelvin-app.exe");
    std::env::var_os("KELVIN_APP").map(PathBuf::from).into_iter().chain([beside]).chain(above).chain([staged]).find(|program| program.is_file()).expect("kelvin-app.exe is found: set KELVIN_APP")
}

#[test]
#[ignore = "starts a second kelvin-app on the desktop of the user for up to 60 seconds and ends it by its process id: run C:/kelvin-build/run-interactive-tests.cmd one interactive_edit_drawing_sheet; KELVIN_APP names a kelvin-app.exe built from this branch (default: beside the test program, then the staged package)"]
fn interactive_edit_drawing_sheet_starts_a_second_kelvin_with_the_title_of_the_sheet_file() {
    let name = format!("kelvin-ds-{}", std::process::id());
    let scratch = std::env::temp_dir().join(&name);
    let home = scratch.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let file = scratch.join(format!("{name}.kicad_wks"));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let (_, arguments) = crate::project_manager::files::drawing_sheet_editor_command(Some(&file)).expect("the command is built");
    let mut command = std::process::Command::new(kelvin_app());
    command.args(arguments).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    for variable in ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_CONFIG_HOME"] {
        command.env(variable, &home);
    }
    let mut child = command.spawn().expect("the second kelvin starts");
    let wanted = super::drawing_sheet_editor::window_title(&name, false);
    let shown = wait_for_process_window_title(child.id(), &wanted, 60);
    let titles = process_window_titles(child.id());
    let running = child.try_wait().unwrap().is_none();
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&scratch);
    println!("interactive: titles of the second process {titles:?}, still running before the end: {running}");
    assert!(shown, "the second kelvin shows a window titled {wanted:?}; its windows: {titles:?}");
}
