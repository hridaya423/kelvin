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

    #[test]
    #[ignore = "opens a file dialog on the desktop of the user: run C:/kelvin-build/run-interactive-tests.cmd, choose two files, and the test sees both"]
    fn interactive_the_dialog_of_the_viewer_answers_with_every_file_that_the_user_chooses() {
        let picking = pick_files(FileDialogOptions { title: "Choose two or more Gerber files".into(), ..FileDialogOptions::default() }, None, Kind::Gerber, None);
        let paths = picking.receive.recv().expect("the dialog answers");
        assert!(paths.len() >= 2, "the dialog allows several files: {paths:?}");
    }
}
