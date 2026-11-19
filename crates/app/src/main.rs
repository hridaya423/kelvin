mod dialogs;
mod setup;
mod project_manager;
mod shell;
mod theme;

use std::time::Instant;

use kelvin_app::canvas::CanvasCompositor;
use rune::AppSpec;
use rune::compose::{Compositor, Frame};

use shell::State;

struct ShellCompositor {
    canvas: CanvasCompositor<State>,
}

impl Compositor<State> for ShellCompositor {
    fn features(&self) -> wgpu::Features {
        self.canvas.features()
    }

    fn animating(&self) -> bool {
        self.canvas.animating()
    }

    fn summary(&mut self, device: &wgpu::Device) -> Option<String> {
        self.canvas.summary(device)
    }

    fn render(&mut self, f: &mut Frame<'_, State>) {
        self.canvas.render(f);
        shell::frame_drawn(&mut f.rt.state);
    }
}

fn main() {
    let _ = shell::STARTED.set(Instant::now());
    let spec = AppSpec {
        min_size: Some((960.0, 640.0)),
        scenes: shell::SCENES,
        fonts: theme::text::FONTS,
        families: theme::text::FAMILIES,
        setup: Some(shell::setup),
        poll: Some(shell::poll),
        on_key: Some(shell::on_key),
        ..AppSpec::new("Kelvin", (1440.0, 900.0), shell::init, shell::view)
    };
    rune::App::new(spec).compositor(ShellCompositor { canvas: CanvasCompositor::new(shell::canvases) }).run();
}
