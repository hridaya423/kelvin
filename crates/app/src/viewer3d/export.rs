// Port of KiCad 10.0.8 3d-viewer/3d_viewer/tools/eda_3d_controller.cpp (ExportImage) and 3d-viewer/3d_viewer/eda_3d_viewer_frame.cpp (ExportImage, getExportFileName, captureScreenshot, saveOrCopyImage): the 3D view as a PNG or JPEG file or as an image on the clipboard, at the size of the view.

use std::path::PathBuf;

use kelvin_render::model3d::{Headless3d, encode_jpeg, encode_png};
use rune::{ClipboardContent, ClipboardImage, FileDialogOptions, Tx};

use crate::shell::State;

const JPEG_QUALITY: u8 = 90;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Dialog,
    File([u32; 2]),
    Clipboard,
}

enum Format {
    Png,
    Jpeg,
}

fn format_of(path: &std::path::Path) -> Format {
    match path.extension().and_then(|extension| extension.to_str()).map(str::to_lowercase).as_deref() {
        Some("jpg" | "jpeg") => Format::Jpeg,
        _ => Format::Png,
    }
}

impl State {
    fn capture_3d(&mut self, wanted: Option<[u32; 2]>) -> Result<(Vec<u8>, [u32; 2]), &'static str> {
        let viewer = &self.viewer3d;
        let Some(built) = &viewer.built else { return Err("There is no 3D view to capture.") };
        let view = [viewer.camera.window_size[0].max(1) as u32, viewer.camera.window_size[1].max(1) as u32];
        let size = wanted.unwrap_or(view);
        if viewer.cfg.render_engine != 0 {
            return viewer.tracing.finished().map(|(rgba, size)| (rgba.to_vec(), size)).ok_or("The ray traced picture is not finished yet.");
        }
        let highlighted = viewer.highlighted_footprints(built, &self.selected);
        let mut camera = viewer.camera.clone();
        camera.set_cur_window_size([size[0] as i32, size[1] as i32]);
        let mut headless = Headless3d::from_lists(built.lists.clone(), (size[0], size[1]));
        headless.draw_frame_highlighted(&built.adapter, &camera, &highlighted);
        Ok((headless.rgba(), size))
    }

    pub fn request_3d_export(&mut self, request: Request) {
        self.viewer3d.export = Some(request);
    }

    pub fn take_3d_export(&mut self, tx: &mut Tx) -> bool {
        let viewer = &self.viewer3d;
        if viewer.export.is_none() || (viewer.built.is_none() && viewer.running.is_some()) || (viewer.built.is_some() && viewer.camera.window_size[0] <= 0) {
            return false;
        }
        let Some(request) = self.viewer3d.export.take() else { return false };
        let wanted = match request {
            Request::Dialog => {
                self.open_export_dialog();
                return true;
            }
            Request::File(size) => Some(size),
            Request::Clipboard => None,
        };
        let (rgba, size) = match self.capture_3d(wanted) {
            Ok(picture) => picture,
            Err(message) => {
                self.toast("3D image", message, false);
                return true;
            }
        };
        match request {
            Request::Dialog => unreachable!("the dialog request returns before the capture"),
            Request::Clipboard => {
                match ClipboardImage::from_png(encode_png(&rgba, (size[0], size[1]))) {
                    Some(image) => {
                        tx.copy_rich(ClipboardContent::default().with_image(image));
                        self.toast("3D image", "The image is on the clipboard.", false);
                    }
                    None => self.toast("3D image", "Failed to copy image to clipboard", false),
                }
            }
            Request::File(_) => {
                let directory = self.engine.as_ref().and_then(|engine| engine.project.as_ref()).and_then(|project| project.path.parent().map(PathBuf::from));
                let options = FileDialogOptions { title: "3D Image File Name".into(), directory, file_name: Some("board.png".into()), ..Default::default() }
                    .filter("PNG files", &["png"])
                    .filter("JPEG files", &["jpg", "jpeg"]);
                tx.save_file(options, move |s: &mut State, result, _| {
                    if let Ok(Some(path)) = result {
                        s.save_3d_image(path, &rgba, size);
                    }
                });
            }
        }
        true
    }

    fn save_3d_image(&mut self, path: PathBuf, rgba: &[u8], size: [u32; 2]) {
        let format = format_of(&path);
        let path = if path.extension().is_none() { path.with_extension("png") } else { path };
        let bytes = match format {
            Format::Png => encode_png(rgba, (size[0], size[1])),
            Format::Jpeg => encode_jpeg(rgba, (size[0], size[1]), JPEG_QUALITY),
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => self.toast("3D image saved", path.display().to_string(), false),
            Err(error) => self.toast("3D image not saved", format!("Can't save file: {error}"), false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_picks_the_format_and_png_is_the_default() {
        assert!(matches!(format_of(std::path::Path::new("a.JPG")), Format::Jpeg));
        assert!(matches!(format_of(std::path::Path::new("a.jpeg")), Format::Jpeg));
        assert!(matches!(format_of(std::path::Path::new("a.png")), Format::Png));
        assert!(matches!(format_of(std::path::Path::new("a")), Format::Png));
    }
}
