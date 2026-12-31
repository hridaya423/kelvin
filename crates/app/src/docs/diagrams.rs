use std::cell::OnceCell;

use kelvin_engine::project::book_publish::Diagram;
use rune::render::{Gpu, Offscreen, Renderer};
use rune::{App, AppSpec, Cx, El, Env, Runtime, el};
use rune_kit::{Kit, MarkdownStyle, mermaid};

use crate::theme;

const WIDEST: f32 = 680.0;
const SCALE: f32 = 2.0;
const SIDE_LIMIT: f32 = 8192.0;

#[derive(Default)]
struct Sheet {
    source: String,
}

fn drawing(source: &str) -> Option<mermaid::Drawing> {
    let grey = |level: f32| rune::oklch(level, 0.0, 0.0);
    let mut kit = Kit::neutral(false);
    (kit.c.text_base, kit.c.text_muted) = (grey(0.2), grey(0.35));
    let style = MarkdownStyle::from_kit(&kit).diagram(grey(0.97), grey(0.55), grey(0.45)).diagram_surface(grey(1.0), grey(1.0), grey(0.94)).diagram_hover(rune::Color::TRANSPARENT, false).diagram_min_scale(0.0);
    mermaid::drawing(source, &style, WIDEST)
}

fn view(sheet: &Sheet, _: &mut Cx<Sheet>) -> El {
    el().w_full().h_full().children(drawing(&sheet.source).map(|drawing| drawing.el))
}

fn runtime(source: &str, size: (f32, f32), scale: f32) -> Runtime<Sheet> {
    let spec = AppSpec { fonts: theme::text::FONTS, families: theme::text::FAMILIES, ..AppSpec::new("Kelvin diagram", size, Sheet::default, view) };
    let mut runtime = App::new(spec).headless_runtime(size, Env::new(false, scale));
    runtime.state.source = source.to_owned();
    runtime
}

#[derive(Default)]
pub struct Painter {
    gpu: OnceCell<Option<Gpu>>,
}

impl Painter {
    pub fn draw(&self, source: &str) -> Option<Diagram> {
        let mut measuring = runtime(source, (WIDEST, WIDEST), 1.0);
        measuring.frame(0.0);
        let [width, height] = drawing(source)?.size.map(f32::ceil);
        let scale = SCALE.min(SIDE_LIMIT / width.max(height));
        let mut runtime = runtime(source, (width, height), scale);
        runtime.frame(0.0);
        runtime.frame(1.0);
        let gpu = self.gpu.get_or_init(|| Gpu::try_new(Gpu::instance(), None).ok()).as_ref()?;
        let size = ((width * scale).round() as u32, (height * scale).round() as u32);
        let target = Offscreen::new(&gpu.device, size.0, size.1);
        let mut renderer = Renderer::new(&gpu.device, rune::render::OFFSCREEN_FORMAT);
        renderer.upload_images(&gpu.device, &gpu.queue, &mut runtime.images);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.prepare(&gpu.device, &gpu.queue, &mut runtime.text.atlas, &runtime.instances, size);
        renderer.draw(&mut encoder, &target.view, [1.0; 4]);
        target.copy(&mut encoder);
        renderer.submit(&gpu.queue, encoder);
        let pixels = target.read(&gpu.device);
        Some(Diagram { png: png_of(size, &pixels)?, width: width as u32 })
    }
}

fn png_of((width, height): (u32, u32), pixels: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}
