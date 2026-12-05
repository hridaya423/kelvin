use std::f64::consts::TAU;
use std::time::Instant;

use kelvin_app::canvas::{self, Canvas, CanvasCompositor};
use kelvin_engine::geom::V2;
use kelvin_render::{Camera, Corners, Emphasis, LayerId, LayerStyle, Scene, Shape};
use rune::compose::{Compositor, Frame};
use rune::tok::{self, type_};
use rune::{AppSpec, Cx, Drag, El, LiveText, Tx, col, el, text};

const MM: i32 = 1_000_000;
const BOARD_MIN: V2 = V2::new(20 * MM, 20 * MM);
const BOARD_MAX: V2 = V2::new(320 * MM, 220 * MM);
const WINDOW: (f32, f32) = (1280.0, 800.0);
const SEGMENTS: usize = 1_000_000;

struct Spike {
    canvas: Canvas,
    primitives: usize,
    layers: usize,
    timing: LiveText,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.unit() * f64::from(hi - lo)) as i32
    }

    fn point(&mut self) -> V2 {
        V2::new(self.range(BOARD_MIN.x, BOARD_MAX.x), self.range(BOARD_MIN.y, BOARD_MAX.y))
    }
}

fn style(rgb: [u8; 3], opacity: f32) -> LayerStyle {
    LayerStyle { color: rgb.map(|c| f32::from(c) / 255.0), opacity, visible: true }
}

fn polar(center: V2, radius: f64, angle: f64) -> V2 {
    V2::new(center.x + (radius * angle.cos()).round() as i32, center.y + (radius * angle.sin()).round() as i32)
}

fn build_scene() -> Scene {
    let mut scene = Scene::new([0.024, 0.031, 0.043]);
    let b_silk = scene.add_layer(style([232, 178, 167], 0.9));
    let b_cu = scene.add_layer(style([77, 127, 196], 0.8));
    let inner: Vec<LayerId> = [[219, 98, 139], [79, 203, 203], [206, 125, 44], [127, 200, 127]]
        .into_iter()
        .map(|rgb| scene.add_layer(style(rgb, 0.7)))
        .collect();
    let f_cu = scene.add_layer(style([200, 52, 52], 0.8));
    let f_mask = scene.add_layer(style([216, 100, 255], 0.25));
    let f_silk = scene.add_layer(style([242, 237, 161], 0.95));
    let edge = scene.add_layer(style([208, 210, 205], 1.0));
    let copper: Vec<LayerId> = std::iter::once(b_cu).chain(inner.iter().copied()).chain(std::iter::once(f_cu)).collect();
    let mut rng = Rng(0x6B65_6C76_696E);
    let density: f64 = std::env::var("KELVIN_SPIKE_DENSITY").map_or(1.0, |d| d.parse().expect("KELVIN_SPIKE_DENSITY is a number"));
    let count = |n: usize| ((n as f64 * density) as usize).max(1);

    for (i, &layer) in [inner[0], inner[1], inner[2], inner[3], b_cu, f_cu].iter().enumerate().take(count(6)) {
        let center = V2::new(70 * MM + (i as i32 % 3) * 100 * MM, 70 * MM + (i as i32 / 3) * 100 * MM);
        let outline: Vec<V2> = (0..720)
            .map(|k| {
                let a = TAU * f64::from(k) / 720.0;
                polar(center, f64::from(42 * MM) * (1.0 + 0.12 * (5.0 * a + i as f64).sin() + 0.04 * (23.0 * a).cos()), a)
            })
            .collect();
        let holes: Vec<Vec<V2>> = (0..4)
            .map(|h| {
                let c = polar(center, f64::from(20 * MM), TAU * f64::from(h) / 4.0 + 0.4);
                (0..48).map(|k| polar(c, f64::from(6 * MM), -TAU * f64::from(k) / 48.0)).collect()
            })
            .collect();
        scene.insert(layer, &Shape::Polygon { outline, holes });
    }

    let directions: Vec<(f64, f64)> = (0..8).map(|k| (TAU * f64::from(k) / 8.0).sin_cos()).collect();
    for n in 0..count(SEGMENTS) {
        let layer = copper[n % copper.len()];
        let a = rng.point();
        let (sin, cos) = directions[(rng.next() % 8) as usize];
        let length = f64::from(rng.range(MM / 2, 8 * MM));
        let b = V2::new(a.x + (length * cos) as i32, a.y + (length * sin) as i32);
        scene.insert(layer, &Shape::Segment { a, b, width: rng.range(MM / 10, MM * 4 / 10) });
    }
    for n in 0..count(20_000) {
        let center = rng.point();
        let radius = rng.range(MM / 2, 5 * MM);
        let start_angle = rng.unit() * TAU;
        let sweep = 0.3 + rng.unit() * 4.5;
        scene.insert(
            copper[n % copper.len()],
            &Shape::Arc {
                center,
                radius,
                start: polar(center, f64::from(radius), start_angle),
                end: polar(center, f64::from(radius), start_angle + sweep),
                width: rng.range(MM / 10, MM * 3 / 10),
            },
        );
    }
    for _ in 0..count(40_000) {
        let center = rng.point();
        let radius = rng.range(MM / 5, MM / 2);
        for &layer in &[b_cu, f_cu] {
            scene.insert(layer, &Shape::Ring { center, radius, width: radius });
        }
    }
    for n in 0..count(60_000) {
        let center = rng.point();
        let size = V2::new(rng.range(MM / 2, 3 * MM), rng.range(MM / 2, 2 * MM));
        let rotation = if n % 3 == 0 { rng.unit() * TAU } else { f64::from(rng.range(0, 4)) * TAU / 4.0 };
        let layer = if n % 2 == 0 { f_cu } else { b_cu };
        let shape = match n % 5 {
            0 => Shape::Rect { center, size, rotation },
            1 => Shape::RoundRect { center, size, radius: size.x.min(size.y) / 4, rotation },
            2 => Shape::Oval { center, size, rotation },
            3 => Shape::ChamferRect { center, size, chamfer: size.x.min(size.y) / 4, corners: Corners::TOP_LEFT | Corners::BOTTOM_RIGHT, radius: 0, rotation },
            _ => Shape::Circle { center, radius: size.y / 2 },
        };
        let handle = scene.insert(layer, &shape);
        if layer == f_cu {
            scene.insert(f_mask, &Shape::Circle { center, radius: size.x.max(size.y) * 6 / 10 });
        }
        if n % 997 == 0 {
            scene.set_emphasis(handle, Emphasis::Highlight);
        }
    }
    for n in 0..count(20_000).max(2) {
        let start = rng.point();
        let points: Vec<V2> = (0..4).map(|k| V2::new(start.x + k * MM, start.y + if k % 2 == 0 { 0 } else { MM / 2 })).collect();
        scene.insert(if n % 2 == 0 { f_silk } else { b_silk }, &Shape::Polyline { points, width: MM * 15 / 100 });
    }
    let corner = 5 * MM;
    let (lo, hi) = (BOARD_MIN, BOARD_MAX);
    for (a, b) in [
        (V2::new(lo.x + corner, lo.y), V2::new(hi.x - corner, lo.y)),
        (V2::new(hi.x, lo.y + corner), V2::new(hi.x, hi.y - corner)),
        (V2::new(hi.x - corner, hi.y), V2::new(lo.x + corner, hi.y)),
        (V2::new(lo.x, hi.y - corner), V2::new(lo.x, lo.y + corner)),
    ] {
        scene.insert(edge, &Shape::Segment { a, b, width: MM / 10 });
    }
    for (center, start, end) in [
        (V2::new(hi.x - corner, lo.y + corner), V2::new(hi.x - corner, lo.y), V2::new(hi.x, lo.y + corner)),
        (V2::new(hi.x - corner, hi.y - corner), V2::new(hi.x, hi.y - corner), V2::new(hi.x - corner, hi.y)),
        (V2::new(lo.x + corner, hi.y - corner), V2::new(lo.x + corner, hi.y), V2::new(lo.x, hi.y - corner)),
        (V2::new(lo.x + corner, lo.y + corner), V2::new(lo.x, lo.y + corner), V2::new(lo.x + corner, lo.y)),
    ] {
        scene.insert(edge, &Shape::Arc { center, radius: corner, start, end, width: MM / 10 });
    }
    scene
}

fn fit(size: (u32, u32)) -> Camera {
    Camera::fit(BOARD_MIN, BOARD_MAX, size, 24.0)
}

fn init() -> Spike {
    let started = Instant::now();
    let scene = build_scene();
    eprintln!("canvas_spike: scene of {} primitives on {} layers built in {:.0} ms", scene.primitive_count(), scene.layer_count(), started.elapsed().as_secs_f64() * 1000.0);
    let camera = fit((WINDOW.0 as u32, WINDOW.1 as u32));
    Spike {
        primitives: scene.primitive_count(),
        layers: scene.layer_count(),
        canvas: Canvas::new(scene, camera.center, camera.pixels_per_nm),
        timing: LiveText::new("scene — ms · ui — ms"),
    }
}

fn view(s: &Spike, _: &mut Cx<Spike>) -> El {
    let t = tok::theme(true);
    let panel = col()
        .key("panel")
        .gap(6.0)
        .padding(14.0)
        .radius(12.0)
        .fill(t.card.alpha(0.82))
        .border(1.0, t.card_border)
        .shadow(8.0, 24.0, t.shadow)
        .child(text("Canvas spike").font(type_::TITLE).color(t.text))
        .child(text(format!("{} primitives on {} layers", group(s.primitives), s.layers)).font(type_::BODY).color(t.text_secondary))
        .child(text("scene 00.000 ms · ui 00.000 ms").live_text(&s.timing).font(type_::MONO_CAPTION).color(t.text_secondary))
        .absolute(16.0, 16.0);
    el().w_full().h_full().child(canvas::slot(0, canvases, pan)).child(panel)
}

fn canvases(s: &mut Spike) -> &mut [Canvas] {
    std::slice::from_mut(&mut s.canvas)
}

fn pan(s: &mut Spike, d: &Drag, tx: &mut Tx) {
    s.canvas.drag(d, tx.clock());
    tx.live_only();
}

fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

struct SpikeCompositor {
    inner: CanvasCompositor<Spike>,
    bench: Option<Bench>,
    readings: u64,
}

struct Bench {
    seconds: f64,
    start: Option<f64>,
    last: Option<Instant>,
    intervals_ms: Vec<f32>,
    fit_points_per_nm: f64,
}

impl Bench {
    fn steer(&mut self, canvas: &mut Canvas, clock: f64) -> bool {
        let start = *self.start.get_or_insert(clock);
        let t = clock - start;
        let center = [f64::from(BOARD_MIN.x + BOARD_MAX.x) / 2.0, f64::from(BOARD_MIN.y + BOARD_MAX.y) / 2.0];
        let radius = 30.0 * f64::from(MM);
        canvas.center = [center[0] + radius * (TAU * t / 4.0).cos(), center[1] + radius * (TAU * t / 4.0).sin()];
        canvas.points_per_nm = self.fit_points_per_nm * (1.5 * (1.0 - (TAU * t / 6.0).cos())).exp();
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            self.intervals_ms.push((now - last).as_secs_f32() * 1000.0);
        }
        t < self.seconds
    }
}

impl Compositor<Spike> for SpikeCompositor {
    fn features(&self) -> wgpu::Features {
        self.inner.features()
    }

    fn animating(&self) -> bool {
        self.bench.is_some() || self.inner.animating()
    }

    fn summary(&mut self, device: &wgpu::Device) -> Option<String> {
        self.inner.summary(device)
    }

    fn render(&mut self, f: &mut Frame<'_, Spike>) {
        let clock = f.rt.t;
        let running = self.bench.as_mut().map(|b| b.steer(&mut f.rt.state.canvas, clock));
        self.inner.render(f);
        let timing = f.rt.state.canvas.timing;
        if timing.readings != self.readings {
            self.readings = timing.readings;
            f.rt.state.timing.set(format!("scene {:6.3} ms · ui {:6.3} ms", timing.scene_gpu_ms, timing.ui_gpu_ms));
        }
        if running == Some(false) {
            let bench = self.bench.as_ref().expect("bench is running");
            let mut sorted = bench.intervals_ms.clone();
            sorted.sort_by(f32::total_cmp);
            let at = |q: f32| sorted.get(((sorted.len().max(1) - 1) as f32 * q).round() as usize).copied().unwrap_or(0.0);
            println!("canvas_spike bench: {} frames in {:.1} s, frame interval p50={:.2} p95={:.2} max={:.2} ms", sorted.len(), bench.seconds, at(0.5), at(0.95), at(1.0));
            println!("{}", self.inner.summary(f.device).unwrap_or_default());
            std::process::exit(0);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--png") {
        let path = args.get(i + 1).expect("--png takes an output path");
        let size = args.get(i + 2).and_then(|s| s.split_once('x')).map_or((WINDOW.0 as u32, WINDOW.1 as u32), |(w, h)| {
            (w.parse().expect("width"), h.parse().expect("height"))
        });
        let spike = init();
        let camera = Camera { center: spike.canvas.center, pixels_per_nm: spike.canvas.points_per_nm * f64::from(size.0) / f64::from(WINDOW.0) };
        let started = Instant::now();
        let png = kelvin_render::render_png(&spike.canvas.scene, &camera, size);
        eprintln!("canvas_spike: render_png {}x{} in {:.0} ms", size.0, size.1, started.elapsed().as_secs_f64() * 1000.0);
        std::fs::write(path, png).expect("write the PNG");
        return;
    }
    let bench = std::env::var("KELVIN_BENCH_SECONDS").ok().map(|s| Bench {
        seconds: s.parse().expect("KELVIN_BENCH_SECONDS is a number"),
        start: None,
        last: None,
        intervals_ms: Vec::new(),
        fit_points_per_nm: fit((WINDOW.0 as u32, WINDOW.1 as u32)).pixels_per_nm,
    });
    let compositor = SpikeCompositor { inner: CanvasCompositor::new(canvases, |_| Vec::new()), bench, readings: 0 };
    rune::App::new(AppSpec::new("Kelvin canvas spike", WINDOW, init, view)).compositor(compositor).run();
}
