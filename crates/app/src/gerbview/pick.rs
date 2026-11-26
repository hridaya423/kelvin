// Port of KiCad 10.0.8 gerbview/files.cpp (GERBVIEW_FRAME::LoadFileOrShowDialog: the dialog of Gerber, drill and autodetected files has the flag wxFD_MULTIPLE).

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use rune::{FileDialogOptions, Waker};

use super::load::Kind;

pub struct Picking {
    pub kind: Kind,
    pub receive: Receiver<Vec<PathBuf>>,
}

pub fn pick_files(options: FileDialogOptions, directory: Option<PathBuf>, kind: Kind, wake: Option<Waker>) -> Picking {
    let (send, receive) = channel();
    std::thread::Builder::new()
        .name("kelvin-gerber-dialog".into())
        .spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_title(options.title);
            if let Some(directory) = directory.filter(|directory| directory.is_dir()) {
                dialog = dialog.set_directory(directory);
            }
            for (name, extensions) in options.filters {
                dialog = dialog.add_filter(name, &extensions);
            }
            let _ = send.send(dialog.pick_files().unwrap_or_default());
            if let Some(wake) = wake {
                wake();
            }
        })
        .expect("the file dialog thread starts");
    Picking { kind, receive }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    #[ignore = "opens a file dialog on the desktop of the user and types into it with SendInput: run C:/kelvin-build/run-interactive-tests.cmd one interactive_the_dialog_of_the_viewer; do not touch the keyboard for 15 seconds"]
    fn interactive_the_dialog_of_the_viewer_answers_with_every_file_that_the_user_chooses() {
        use crate::shell::send_input::{key_press, type_text, wait_for_window};
        use std::time::Duration;
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

        let directory = std::env::temp_dir().join(format!("kelvin-interactive-gerber-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let files: Vec<PathBuf> = ["one.gbr", "two.gbr"].iter().map(|name| directory.join(name)).collect();
        for file in &files {
            std::fs::write(file, "G04 test*
M02*
").unwrap();
        }
        let title = "Choose two or more Gerber files";
        let picking = pick_files(FileDialogOptions { title: title.into(), ..FileDialogOptions::default() }, Some(directory.clone()), Kind::Gerber, None);
        assert!(wait_for_window(title, 15), "the dialog of Windows opened");
        type_text(&files.iter().map(|file| format!("\"{}\"", file.display())).collect::<Vec<_>>().join(" "));
        key_press(VK_RETURN);
        let paths = picking.receive.recv_timeout(Duration::from_secs(15)).expect("the dialog answers");
        let _ = std::fs::remove_dir_all(&directory);
        let canonical = |paths: &[PathBuf]| paths.iter().map(|path| path.canonicalize().unwrap_or_else(|_| path.clone())).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(canonical(&paths), canonical(&files), "the dialog answers with both files");
    }
}
