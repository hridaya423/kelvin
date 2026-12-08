#[cfg(feature = "mem-probe")]
mod kprobe;
mod autosave;
mod navlib;
mod report_dialog;
mod board_statistics;
mod embedded_files;
mod generators_dialog;
mod syntax_help;
mod update_notice;
mod bom_dialog;
mod database_settings;
mod image_converter;
mod pcm_dialog;
mod check_job;
mod destination_dialog;
mod job_settings;
mod remote_panel;
mod remote_symbols;
mod render_job;
mod sim_model_dialog;
mod advanced_config_dialog;
mod configure_paths;
mod footprint_assignment;
mod footprint_viewer;
mod symbol_viewer;
mod library_tables;
mod dialogs;
mod fields_table;
mod fp_fields;
mod pad_table;
mod lib_properties;
mod pin_table;
mod symbol_checker;
mod lib_fields;
mod lib_links;
mod preferences;
mod calculator;
mod setup;
mod project_manager;
mod shell;
mod test_ref;
#[cfg(all(test, windows))]
mod package_window_tests;
#[cfg(all(test, windows))]
mod interactive_bench;
mod simulator;
mod start_wizard;
mod support;
mod intro;
mod theme;
mod vcs;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

use kelvin_app::canvas::CanvasCompositor;
use rune::AppSpec;
use rune::compose::{Compositor, DeviceKey, Frame};

use shell::{State, Viewer3dGpu};

#[cfg(feature = "mem-probe")]
#[global_allocator]
static ALLOCATOR: kprobe::Counting = kprobe::Counting;

struct ShellCompositor {
    canvas: CanvasCompositor<State>,
    viewer3d: Viewer3dGpu,
    drawn: bool,
    adapter: Option<(DeviceKey, u64)>,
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
        self.viewer3d.render(f);
        let (device, queue) = (f.device, f.queue);
        let viewer3d = &mut self.viewer3d;
        self.canvas.render_with(f, &mut |pass, site| {
            viewer3d.composite(device, queue, pass, site);
        });
        if !self.drawn {
            self.drawn = true;
            if let Some(started) = shell::STARTED.get() {
                eprintln!("kelvin: first frame {:.0} ms after start", started.elapsed().as_secs_f64() * 1000.0);
                kelvin_engine::trace::mark("first frame");
            }
        }
        let key = f.device_key();
        let adapter = match self.adapter {
            Some((held, adapter)) if held == key => adapter,
            _ => {
                let mut hasher = DefaultHasher::new();
                format!("{:?}", f.device.adapter_info()).hash(&mut hasher);
                hasher.finish()
            }
        };
        self.adapter = Some((key, adapter));
        shell::after_frame(f.rt, adapter);
        #[cfg(feature = "mem-probe")]
        kprobe::frame(f.device);
        #[cfg(windows)]
        remote_panel::host::frame(f.rt);
    }
}

fn main() {
    #[cfg(feature = "mem-probe")]
    kprobe::start();
    let _ = shell::STARTED.set(Instant::now());
    kelvin_engine::cache::hold_writes();
    kelvin_engine::trace::mark("main");
    #[cfg(windows)]
    if let Some(base) = kelvin_engine::project::pcm::user_cache_base() {
        kelvin_render::keep_compiled_shaders_in(base.join("kelvin").join("10.0").join("shaders"));
    }
    if !std::env::args().any(|argument| argument == "--scene" || argument == "--snap") {
        preferences::adapter::apply_at_start();
    }
    if std::env::args().any(|argument| argument == "--scene") {
        kelvin_engine::offline::forbid_network();
    } else if std::env::args().any(|argument| argument == "--snap") {
        kelvin_engine::cache::turn_off();
    }
    let spec = AppSpec {
        min_size: Some((960.0, 640.0)),
        scenes: shell::SCENES,
        fonts: theme::text::FONTS,
        families: theme::text::FAMILIES,
        setup: Some(shell::setup),
        poll: Some(shell::poll),
        on_key: Some(shell::on_key),
        hold: Some(shell::holds),
        hold_input: Some(shell::holds_input),
        ..AppSpec::new("Kelvin", (1440.0, 900.0), shell::init, shell::view)
    };
    let app = rune::App::new(spec).modifier_keys().guard_close(shell::leaving::holds, shell::leaving::asked).on_close(shell::leaving::left).on_quit(shell::leaving::left);
    shell::leaving::connect(&app.handle());
    #[cfg(windows)]
    let app = {
        let handle = app.handle();
        remote_panel::host::connect(std::rc::Rc::new(move || handle.wake()));
        app.on_window(remote_panel::host::on_window)
    };
    app.compositor(ShellCompositor { canvas: CanvasCompositor::new(shell::canvases, shell::workspace::parked_scenes), viewer3d: Viewer3dGpu::default(), drawn: false, adapter: None }).run();
}
