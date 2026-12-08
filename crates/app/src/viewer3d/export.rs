// Port of KiCad 10.0.8 3d-viewer/3d_viewer/tools/eda_3d_controller.cpp (ExportImage) and 3d-viewer/3d_viewer/eda_3d_viewer_frame.cpp (ExportImage, getExportFileName, captureScreenshot, saveOrCopyImage): the 3D view as a PNG or JPEG file or as an image on the clipboard, at the size of the view.

use std::path::PathBuf;

use kelvin_engine::atomic_file;
use kelvin_render::model3d::{Headless3d, encode_jpeg, encode_png};
use rune::{ClipboardContent, ClipboardImage, FileDialogOptions, Tx};

use crate::shell::State;
use crate::shell::palette::form_export;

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
    fn capture_3d(&mut self, wanted: Option<[u32; 2]>) -> Result<Option<(Vec<u8>, [u32; 2])>, &'static str> {
        let waker = self.waker.clone();
        let viewer = &mut self.viewer3d;
        let Some(built) = &viewer.built else { return Err("There is no 3D view to capture.") };
        let view = [viewer.camera.window_size[0].max(1) as u32, viewer.camera.window_size[1].max(1) as u32];
        let size = wanted.unwrap_or(view);
        let chrome_background = built.raytrace.background != built.kicad_background;
        if viewer.cfg.render_engine != 0 {
            if size == view && !chrome_background {
                return viewer.tracing.finished().map(|(rgba, size)| Some((rgba.to_vec(), size))).ok_or("The ray traced picture is not finished yet.");
            }
            if kelvin_render::model3d::raytrace_buffer::real_buffer((size[0] / 4, size[1] / 4)).is_none() {
                return Err("The ray traced picture needs at least 148 by 148 pixels.");
            }
            let mut camera = viewer.camera.clone();
            camera.set_cur_window_size([size[0] as i32, size[1] as i32]);
            let input = super::raytrace::TraceInput { scene: built.raytrace.scene.clone(), settings: built.raytrace.settings.clone(), background: built.kicad_background };
            viewer.export_tracing.advance(&input, &camera, size, viewer.generation, waker);
            let picture = viewer.export_tracing.finished().map(|(rgba, size)| (rgba.to_vec(), size));
            if picture.is_some() {
                viewer.export_tracing.invalidate();
            }
            return Ok(picture);
        }
        let highlighted = viewer.highlighted_footprints(built, &self.selected);
        let mut camera = viewer.camera.clone();
        if viewer.studio_shown() {
            let Some(gpu) = &viewer.studio_gpu else { return Ok(None) };
            camera.set_cur_window_size([size[0] as i32, size[1] as i32]);
            let (key, instances) = viewer.studio_instances(built, &highlighted);
            let view = kelvin_render::model3d::pbr::View { camera: &camera, preset: viewer.look.preset, key, backdrop: kelvin_render::model3d::pbr::Backdrop::Studio, selection: viewer.selection_color() };
            let mut headless = gpu.offscreen((size[0], size[1]));
            headless.draw(&built.studio, &view, &|| instances.clone());
            return Ok(Some((headless.rgba(), size)));
        }
        camera.set_cur_window_size([size[0] as i32, size[1] as i32]);
        let mut headless = Headless3d::from_lists(built.lists.clone(), (size[0], size[1]));
        let built = viewer.built.as_mut().expect("checked above");
        let screen = [built.adapter.bg_color_top, built.adapter.bg_color_bot];
        [built.adapter.bg_color_top, built.adapter.bg_color_bot] = built.kicad_background;
        headless.draw_frame_highlighted(&built.adapter, &camera, &highlighted);
        [built.adapter.bg_color_top, built.adapter.bg_color_bot] = screen;
        Ok(Some((headless.rgba(), size)))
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
            Ok(Some(picture)) => picture,
            Ok(None) => {
                self.viewer3d.export = Some(request);
                return false;
            }
            Err(message) => {
                self.toast("3D image", message, false);
                return true;
            }
        };
        match request {
            Request::Dialog => unreachable!("the dialog request returns before the capture"),
            Request::Clipboard => self.copy_3d_image(tx, &rgba, size),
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

    fn copy_3d_image(&mut self, tx: &mut Tx, rgba: &[u8], size: [u32; 2]) {
        match ClipboardImage::from_png(encode_png(rgba, (size[0], size[1]))) {
            Some(image) => {
                tx.copy_rich(ClipboardContent::default().with_image(image));
                self.toast("3D image", "The image is on the clipboard.", false);
            }
            None => self.toast("3D image", "Failed to copy image to clipboard", false),
        }
    }

    fn save_3d_image(&mut self, path: PathBuf, rgba: &[u8], size: [u32; 2]) {
        let format = format_of(&path);
        let path = if path.extension().is_none() { path.with_extension("png") } else { path };
        let (rgba, target) = (rgba.to_vec(), path.clone());
        let encode = move || {
            let bytes = match format {
                Format::Png => encode_png(&rgba, (size[0], size[1])),
                Format::Jpeg => encode_jpeg(&rgba, (size[0], size[1]), JPEG_QUALITY),
            };
            atomic_file::write(&target, &bytes)
        };
        let refused = form_export::off_the_frame(self, "3D image", path.clone(), encode, move |s, written| match written {
            Ok(()) => s.toast("3D image saved", path.display().to_string(), false),
            Err(error) => s.toast("3D image not saved", format!("Can't save file: {error}"), false),
        });
        if let Err(refusal) = refused {
            self.toast("3D image not saved", refusal, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast_detail(s: &State, title: &str) -> String {
        s.ui.toasts.iter().find(|toast| toast.title == title).map(|toast| toast.detail.clone()).unwrap_or_else(|| panic!("no toast `{title}`"))
    }

    #[test]
    fn the_export_commands_ask_for_the_dialog_and_for_the_clipboard_and_a_view_that_is_not_built_has_nothing_to_capture() {
        use crate::shell::keymap::Action;
        let mut s = State::blank();
        assert!(s.run_3d(Action::V3dExportImage));
        assert!(s.viewer3d.export == Some(Request::Dialog), "Export Image opens the size dialog first");
        assert!(s.run_3d(Action::V3dCopyToClipboard));
        assert!(s.viewer3d.export == Some(Request::Clipboard), "Copy to clipboard takes the picture at the size of the view");
        assert_eq!(s.capture_3d(None).err(), Some("There is no 3D view to capture."));
        assert_eq!(s.capture_3d(Some([64, 32])).err(), Some("There is no 3D view to capture."));
    }

    #[test]
    fn a_saved_picture_is_a_png_or_a_jpeg_by_its_extension_gets_png_when_it_has_none_and_a_failed_write_says_so() {
        let directory = std::env::temp_dir().join(format!("kelvin-3d-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let rgba: Vec<u8> = (0..4 * 4 * 4).map(|i| (i * 7) as u8).collect();
        let mut s = State::blank();
        s.save_3d_image(directory.join("view.png"), &rgba, [4, 4]);
        s.save_3d_image(directory.join("view.JPG"), &rgba, [4, 4]);
        s.save_3d_image(directory.join("plain"), &rgba, [4, 4]);
        let png = [0x89, b'P', b'N', b'G'];
        assert_eq!(std::fs::read(directory.join("view.png")).unwrap()[..4], png);
        assert_eq!(std::fs::read(directory.join("view.JPG")).unwrap()[..2], [0xFF, 0xD8]);
        assert_eq!(std::fs::read(directory.join("plain.png")).unwrap()[..4], png, "a name without an extension gets .png");
        assert_eq!(std::fs::read(directory.join("view.png")).unwrap(), encode_png(&rgba, (4, 4)));
        assert_eq!(std::fs::read(directory.join("view.JPG")).unwrap(), encode_jpeg(&rgba, (4, 4), JPEG_QUALITY));
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.save_3d_image(directory.join("beside.png"), &rgba, [4, 4]);
        assert!(s.engine.is_none() && s.palette.exports.len() == 1, "the picture is written beside the frame, with or without a project");
        let started = std::time::Instant::now();
        while !s.palette.exports.is_empty() {
            crate::shell::palette::form_export::poll(&mut s);
            assert!(started.elapsed().as_secs() < 60, "the picture was not written");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(std::fs::read(directory.join("beside.png")).unwrap(), std::fs::read(directory.join("view.png")).unwrap());
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "3D image saved"));
        s.save_3d_image(directory.join("missing/view.png"), &rgba, [4, 4]);
        assert!(toast_detail(&s, "3D image not saved").starts_with("Can't save file:"));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn the_ray_traced_view_exports_a_picture_at_the_chosen_size_and_not_at_the_size_of_the_view() {
        use crate::shell::{View, open};
        let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board3d);
        s.start_3d_build(true);
        let started = std::time::Instant::now();
        while s.viewer3d.built.is_none() {
            assert!(started.elapsed().as_secs() < 240, "the 3D view was not built in time");
            s.take_3d_build(f64::MAX);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        s.viewer3d.set_cfg(|cfg| cfg.render_engine = 1);
        s.viewer3d.camera.set_cur_window_size([640, 480]);
        let picture = loop {
            assert!(started.elapsed().as_secs() < 300, "the ray traced picture was not finished in time");
            if let Some(picture) = s.capture_3d(Some([320, 240])).unwrap() {
                break picture;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(s.capture_3d(Some([100, 100])).err(), Some("The ray traced picture needs at least 148 by 148 pixels."), "a picture that is too small for the ray tracer is refused, not waited for");
        assert_eq!(picture.1, [320, 240], "the picture has the chosen size, the view is 640 by 480");
        assert_eq!(picture.0.len(), 320 * 240 * 4);
        assert!(picture.0.chunks(4).any(|pixel| pixel[..3] != picture.0[..3]), "the picture shows the board, not one colour");
    }

    #[test]
    fn an_exported_picture_keeps_kicads_background_while_the_view_shows_the_chrome_ground() {
        use crate::shell::{View, open};
        let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board3d);
        s.start_3d_build(true);
        let started = std::time::Instant::now();
        while s.viewer3d.built.is_none() {
            assert!(started.elapsed().as_secs() < 240, "the 3D view was not built in time");
            s.take_3d_build(f64::MAX);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        s.viewer3d.look.studio = false;
        let built = s.viewer3d.built.as_ref().unwrap();
        let screen = [built.adapter.bg_color_top, built.adapter.bg_color_bot];
        assert_eq!(screen, [s.theme.c.ground.premul_srgb(1.0); 2], "the view shows the chrome ground");
        s.viewer3d.camera.set_cur_window_size([64, 48]);
        let (rgba, _) = s.capture_3d(None).unwrap().unwrap();
        let corner = [rgba[0], rgba[1], rgba[2]];
        assert!(corner.iter().zip([204u8, 204, 229]).all(|(a, b)| a.abs_diff(b) <= 3), "the exported corner {corner:?} is KiCad's background start colour");
        let built = s.viewer3d.built.as_ref().unwrap();
        assert_eq!([built.adapter.bg_color_top, built.adapter.bg_color_bot], screen, "the view keeps the chrome ground after the export");
        let swatches = crate::shell::viewer3d::appearance::colors_as_drawn(&built.adapter);
        let chrome = s.theme.c.ground.premul_srgb(1.0);
        for (layer, drawn) in [(kelvin_engine::settings::layer_ids::LAYER_3D_BACKGROUND_TOP, chrome), (kelvin_engine::settings::layer_ids::LAYER_3D_BACKGROUND_BOTTOM, chrome)] {
            let swatch = &swatches[&layer];
            assert_eq!([swatch.r as f32, swatch.g as f32, swatch.b as f32, swatch.a as f32], drawn, "the background swatch shows what the view shows");
        }
    }

    #[test]
    fn copy_to_the_clipboard_puts_the_picture_as_a_png_of_its_size_on_the_clipboard_and_says_so() {
        let clipboard = rune::clipboard::memory();
        let mut rt = rune::Runtime::new(State::blank(), |_, _| rune::el(), (100.0, 100.0), rune::Env::default());
        rt.use_clipboard(&clipboard);
        let rgba: Vec<u8> = (0..4 * 3 * 4).map(|i| (i * 11) as u8).collect();
        rt.update(|s: &mut State, tx| s.copy_3d_image(tx, &rgba, [4, 3]));
        rt.frame(0.0);
        let content = clipboard.content().expect("the copy reached the clipboard");
        let image = content.image().expect("the clipboard holds an image");
        assert_eq!(image.size(), (4, 3));
        assert_eq!(image.png(), encode_png(&rgba, (4, 3)), "the image is the PNG that Export Image writes");
        rt.update(|s: &mut State, _| assert!(toast_detail(s, "3D image").contains("on the clipboard")));
    }

    #[test]
    #[ignore = "writes an image to the clipboard of the desktop of the user and reads it back (no person needed): run C:/kelvin-build/run-interactive-tests.cmd"]
    fn interactive_copy_to_the_clipboard_leaves_an_image_on_the_clipboard_of_windows() {
        use crate::shell::{View, open};
        let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board3d);
        s.start_3d_build(true);
        let started = std::time::Instant::now();
        while s.viewer3d.built.is_none() {
            assert!(started.elapsed().as_secs() < 240, "the 3D view was not built in time");
            s.take_3d_build(f64::MAX);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        s.viewer3d.look.studio = false;
        s.viewer3d.camera.set_cur_window_size([320, 240]);
        let (rgba, size) = s.capture_3d(None).expect("the capture works").expect("the raster picture is ready at once");
        assert_eq!(size, [320, 240]);

        let memory = rune::clipboard::memory();
        let mut rt = rune::Runtime::new(s, |_, _| rune::el(), (100.0, 100.0), rune::Env::default());
        rt.use_clipboard(&memory);
        rt.update(|s: &mut State, tx| s.copy_3d_image(tx, &rgba, size));
        rt.frame(0.0);
        let png = memory.content().and_then(|content| content.image().map(|image| image.png().to_vec())).expect("the copy reached the clipboard");

        let file = std::env::temp_dir().join(format!("kelvin-copy-3d-{}.png", std::process::id()));
        std::fs::write(&file, &png).unwrap();
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; $f = [System.Drawing.Image]::FromFile('{}'); [System.Windows.Forms.Clipboard]::SetImage($f); $f.Dispose(); $i = [System.Windows.Forms.Clipboard]::GetImage(); if ($i -eq $null) {{ exit 3 }} else {{ Write-Output ('{{0}}x{{1}}' -f $i.Width, $i.Height) }}",
            file.display()
        );
        let output = std::process::Command::new("powershell").args(["-NoProfile", "-STA", "-Command", &script]).output().expect("PowerShell starts");
        let _ = std::fs::remove_file(&file);
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        assert!(output.status.success(), "the clipboard holds no image: {}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(text, "320x240", "Windows reads the picture of Copy 3D image back at its size");
    }

    #[test]
    fn the_extension_picks_the_format_and_png_is_the_default() {
        assert!(matches!(format_of(std::path::Path::new("a.JPG")), Format::Jpeg));
        assert!(matches!(format_of(std::path::Path::new("a.jpeg")), Format::Jpeg));
        assert!(matches!(format_of(std::path::Path::new("a.png")), Format::Png));
        assert!(matches!(format_of(std::path::Path::new("a")), Format::Png));
    }
}
