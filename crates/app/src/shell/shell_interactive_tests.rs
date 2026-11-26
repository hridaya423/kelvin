use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

use super::palette::form::{self, Input};
use super::send_input::{close_explorer_windows, key_press, type_text, wait_for_explorer_window, wait_for_window};
use super::{State, View, open};
use crate::dialogs::page_settings::{BOARD, chosen, file_options};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
#[ignore = "opens the file dialog of Windows on the desktop of the user and types into it with SendInput: run C:/kelvin-build/run-interactive-tests.cmd one interactive_browse_for_a_drawing_sheet_file; do not touch the keyboard for 15 seconds"]
fn interactive_browse_for_a_drawing_sheet_file_takes_the_path_that_is_typed_into_the_dialog_and_embeds_it() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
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
