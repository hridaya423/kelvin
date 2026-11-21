#[cfg(not(windows))]
fn main() {
    eprintln!("web_spike: the web view proof runs on Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    spike::run();
}

#[cfg(windows)]
mod spike {
    use std::cell::RefCell;
    use std::fs::File;
    use std::io::BufWriter;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use rune::tok::{self, type_};
    use rune::{App, AppSpec, Cx, El, Runtime, Tx, WindowHandle, col, el, row, text};
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsChild};
    use wry::dpi::{PhysicalPosition, PhysicalSize};
    use wry::raw_window_handle::RawWindowHandle;
    use wry::{Rect, Theme, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

    static DARK: AtomicBool = AtomicBool::new(true);
    static SIDEBAR: AtomicBool = AtomicBool::new(true);

    const WINDOW: (f32, f32) = (900.0, 600.0);
    const RESIZED: (f32, f32) = (1100.0, 700.0);
    const SIDEBAR_WIDTH: f32 = 220.0;
    const SETTLE: Duration = Duration::from_millis(900);
    const BETWEEN: Duration = Duration::from_millis(300);
    const DEADLINE: Duration = Duration::from_secs(90);
    const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Kelvin web view proof</title>
<style>
:root{color-scheme:light dark;--bg:#ffffff;--fg:#1d1e22;--dim:#6b6e76;--edge:#d6d7db}
@media (prefers-color-scheme:dark){:root{--bg:#25262a;--fg:#f1f2f4;--dim:#a1a4ac;--edge:#3a3b40}}
html,body{margin:0;height:100%;background:var(--bg);color:var(--fg);font:14px/1.5 "Segoe UI",system-ui,sans-serif}
main{padding:18px 22px}
h1{font-size:16px;margin:0 0 10px}
dl{display:grid;grid-template-columns:max-content 1fr;gap:4px 16px;margin:0}
dt{color:var(--dim)}dd{margin:0;font-variant-numeric:tabular-nums}
input{margin-top:14px;padding:6px 8px;width:260px;border:1px solid var(--edge);border-radius:6px;background:transparent;color:inherit;font:inherit}
</style>
<main><h1>Provider page stand-in</h1><dl>
<dt>prefers-color-scheme</dt><dd id="scheme"></dd>
<dt>viewport</dt><dd id="viewport"></dd>
<dt>document focus</dt><dd id="has-focus"></dd>
<dt>host messages</dt><dd id="host">none</dd></dl>
<input placeholder="Type here to take the keyboard focus"></main>
<script>
const dark=matchMedia('(prefers-color-scheme: dark)');
function report(){
  const s={kind:'state',dark:dark.matches,w:innerWidth,h:innerHeight,focus:document.hasFocus()};
  document.getElementById('scheme').textContent=s.dark?'dark':'light';
  document.getElementById('viewport').textContent=s.w+' x '+s.h;
  document.getElementById('has-focus').textContent=s.focus?'yes':'no';
  ipc.postMessage(JSON.stringify(s));
}
addEventListener('focus',report);addEventListener('blur',report);addEventListener('resize',report);
dark.addEventListener('change',report);
window.kelvinReceive=m=>{document.getElementById('host').textContent=JSON.stringify(m);ipc.postMessage(JSON.stringify({kind:'pong',id:m.id}));};
report();
</script>"#;

    struct Spike {
        dark: bool,
        sidebar: bool,
    }

    fn init() -> Spike {
        Spike { dark: true, sidebar: true }
    }

    fn poll(s: &mut Spike, _: f64, _: &mut Tx) -> bool {
        s.dark = DARK.load(Ordering::Relaxed);
        s.sidebar = SIDEBAR.load(Ordering::Relaxed);
        true
    }

    fn view(s: &Spike, _: &mut Cx<Spike>) -> El {
        let t = tok::theme(s.dark);
        let sidebar = col()
            .key("sidebar")
            .w(SIDEBAR_WIDTH)
            .h_full()
            .padding(14.0)
            .gap(6.0)
            .fill(t.card)
            .child(text("Remote symbols").font(type_::TITLE).color(t.text))
            .child(text("Web view proof").font(type_::BODY).color(t.text_secondary));
        let panel = col().grow(1.0).h_full().padding(12.0).child(el().key("web-panel").w_full().h_full().radius(8.0).border(1.0, t.card_border));
        let mut layout = row().w_full().h_full().fill(t.bg);
        if s.sidebar {
            layout = layout.child(sidebar);
        }
        layout.child(panel)
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Step {
        Start,
        CaptureDark,
        Resize,
        HideSidebar,
        Focus,
        FocusParent,
        Ping,
        Light,
        CaptureLight,
        Move,
    }

    const STEPS: [Step; 10] = [
        Step::Start,
        Step::CaptureDark,
        Step::Resize,
        Step::HideSidebar,
        Step::Focus,
        Step::FocusParent,
        Step::Ping,
        Step::Light,
        Step::CaptureLight,
        Step::Move,
    ];

    #[derive(Default)]
    struct Page {
        reports: u32,
        dark: Option<bool>,
        focus: Option<bool>,
        pong: bool,
    }

    struct Check {
        name: &'static str,
        ok: bool,
        detail: String,
    }

    struct Driver {
        profile: PathBuf,
        out: PathBuf,
        started: Instant,
        handle: Option<WindowHandle>,
        top: Option<HWND>,
        context: Option<WebContext>,
        view: Option<WebView>,
        page: Rc<RefCell<Page>>,
        viewport: Arc<Mutex<Option<[f64; 3]>>>,
        sampled: bool,
        want: [i32; 4],
        scale: f32,
        previous: [i32; 4],
        top_before: [i32; 2],
        next_at: Instant,
        index: usize,
        measuring: bool,
        checks: Vec<Check>,
    }

    fn physical(rect: [f32; 4], scale: f32) -> [i32; 4] {
        let at = |v: f32| (v * scale).round() as i32;
        let (x, y) = (at(rect[0]), at(rect[1]));
        [x, y, at(rect[0] + rect[2]) - x, at(rect[1] + rect[3]) - y]
    }

    fn rect_of(window: HWND) -> [i32; 4] {
        let mut r = RECT::default();
        unsafe { GetWindowRect(window, &mut r).expect("GetWindowRect") };
        [r.left, r.top, r.right - r.left, r.bottom - r.top]
    }

    fn inside(top: HWND, child: HWND) -> [i32; 4] {
        let c = rect_of(child);
        let mut origin = POINT::default();
        unsafe { ClientToScreen(top, &mut origin).ok().expect("ClientToScreen") };
        [c[0] - origin.x, c[1] - origin.y, c[2], c[3]]
    }

    fn capture(top: HWND, path: &Path) -> Result<(u32, u32, usize), String> {
        let [_, _, w, h] = rect_of(top);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(memory, bitmap.into());
            let printed = PrintWindow(top, memory, PRINT_WINDOW_FLAGS(2)).as_bool();
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let lines = GetDIBits(memory, bitmap, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            SelectObject(memory, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            if !printed || lines == 0 {
                return Err(format!("PrintWindow {printed}, GetDIBits lines {lines}"));
            }
        }
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        let colours = pixels.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], 0])).collect::<std::collections::HashSet<_>>().len();
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).map_err(|e| e.to_string())?), w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().and_then(|mut writer| writer.write_image_data(&pixels)).map_err(|e| e.to_string())?;
        Ok((w as u32, h as u32, colours))
    }

    impl Driver {
        fn new(profile: PathBuf, out: PathBuf) -> Self {
            Self {
                profile,
                out,
                started: Instant::now(),
                handle: None,
                top: None,
                context: None,
                view: None,
                page: Rc::default(),
                viewport: Arc::default(),
                sampled: false,
                want: [0; 4],
                scale: 1.0,
                previous: [0; 4],
                top_before: [0; 2],
                next_at: Instant::now(),
                index: 0,
                measuring: false,
                checks: Vec::new(),
            }
        }

        fn window(&mut self, handle: &WindowHandle) {
            self.top = handle
                .with_raw_handle(|raw| match raw.as_raw() {
                    RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
                    _ => None,
                })
                .expect("the window has a native handle");
            self.handle = Some(handle.clone());
        }

        fn frame(&mut self, rt: &Runtime<Spike>) {
            let Some(handle) = self.handle.clone() else { return };
            let Some(panel) = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("web-panel") && !e.exiting) else { return };
            self.scale = rt.window_scale() * rt.zoom();
            self.want = physical(panel.rect, self.scale);
            let bounds = self.bounds();
            match &self.view {
                None => self.build(&handle, bounds),
                Some(view) => {
                    view.set_bounds(bounds).expect("set_bounds");
                }
            }
            if self.view.is_some() && Instant::now() >= self.next_at {
                self.advance(&handle);
            }
            if self.started.elapsed() > DEADLINE {
                self.check("finished in time", false, format!("{} s elapsed at step {}", DEADLINE.as_secs(), self.index));
                self.finish(&handle);
            }
        }

        fn bounds(&self) -> Rect {
            let [x, y, w, h] = self.want;
            Rect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(w.max(1) as u32, h.max(1) as u32).into() }
        }

        fn build(&mut self, handle: &WindowHandle, bounds: Rect) {
            let page = self.page.clone();
            let mut context = WebContext::new(Some(self.profile.clone()));
            let view = handle
                .with_raw_handle(|raw| {
                    WebViewBuilder::new_with_web_context(&mut context)
                        .with_theme(Theme::Dark)
                        .with_bounds(bounds)
                        .with_html(PAGE)
                        .with_ipc_handler(move |request| {
                            let Ok(message) = serde_json::from_str::<serde_json::Value>(request.body()) else { return };
                            let mut page = page.borrow_mut();
                            match message["kind"].as_str() {
                                Some("state") => {
                                    page.reports += 1;
                                    page.dark = message["dark"].as_bool();
                                    page.focus = message["focus"].as_bool();
                                }
                                Some("pong") => page.pong = true,
                                _ => {}
                            }
                        })
                        .build_as_child(&raw)
                })
                .expect("the window has a native handle")
                .expect("the web view builds");
            self.context = Some(context);
            self.view = Some(view);
            self.next_at = Instant::now() + SETTLE + SETTLE;
            println!("web_spike: web view built at {:?}, scale {}, element rect {:?}", self.started.elapsed(), self.scale, self.want);
        }

        fn advance(&mut self, handle: &WindowHandle) {
            let step = STEPS[self.index];
            let now = Instant::now();
            if self.measuring && !self.sampled {
                self.sample();
                self.sampled = true;
                self.next_at = now + SETTLE / 3;
            } else if self.measuring {
                self.measure(step);
                self.index += 1;
                self.measuring = false;
                self.sampled = false;
                self.next_at = now + BETWEEN;
                if self.index == STEPS.len() {
                    self.finish(handle);
                }
            } else {
                self.act(step, handle);
                self.measuring = true;
                self.next_at = now + SETTLE * 2 / 3;
            }
        }

        fn sample(&self) {
            let viewport = self.viewport.clone();
            *viewport.lock().unwrap() = None;
            self.view
                .as_ref()
                .expect("the view exists")
                .evaluate_script_with_callback("innerWidth + ',' + innerHeight + ',' + devicePixelRatio", move |json| {
                    let numbers: Vec<f64> = json.trim_matches('"').split(',').filter_map(|part| part.parse().ok()).collect();
                    if let [w, h, ratio] = numbers[..] {
                        *viewport.lock().unwrap() = Some([w, h, ratio]);
                    }
                })
                .expect("evaluate_script_with_callback");
        }

        fn act(&mut self, step: Step, handle: &WindowHandle) {
            let view = self.view.as_ref().expect("the view exists");
            self.previous = self.want;
            let top = self.top.expect("window");
            self.top_before = [rect_of(top)[0], rect_of(top)[1]];
            match step {
                Step::Start | Step::CaptureDark | Step::CaptureLight => {}
                Step::Resize => handle.resize_instant(RESIZED),
                Step::HideSidebar => SIDEBAR.store(false, Ordering::Relaxed),
                Step::Focus => view.focus().expect("focus"),
                Step::FocusParent => view.focus_parent().expect("focus_parent"),
                Step::Ping => view.evaluate_script("window.kelvinReceive({id: 1, method: 'ping'})").expect("evaluate_script"),
                Step::Light => {
                    DARK.store(false, Ordering::Relaxed);
                    view.set_theme(Theme::Light).expect("set_theme");
                }
                Step::Move => handle.set_position((self.top_before[0] + 90, self.top_before[1] + 40)),
            }
        }

        fn check(&mut self, name: &'static str, ok: bool, detail: String) {
            self.checks.push(Check { name, ok, detail });
        }

        fn measure(&mut self, step: Step) {
            let (view, top) = (self.view.as_ref().expect("view"), self.top.expect("window"));
            let child = view.hwnd();
            let native = inside(top, child);
            let focus = unsafe { GetFocus() };
            let in_child = focus == child || unsafe { IsChild(child, focus).as_bool() };
            let (want, previous, scale) = (self.want, self.previous, self.scale);
            let page = self.page.borrow();
            let (dark, page_focus, pong, reports) = (page.dark, page.focus, page.pong, page.reports);
            drop(page);
            let viewport = *self.viewport.lock().unwrap();
            let follows = native == want;
            let follow_detail = format!("element {want:?}, native child window {native:?}");
            let viewport_ok = viewport.is_some_and(|[w, h, ratio]| (w * ratio - f64::from(want[2])).abs() <= ratio + 0.5 && (h * ratio - f64::from(want[3])).abs() <= ratio + 0.5);
            let dpi = unsafe { GetDpiForWindow(top) };
            let viewport_detail = format!("page viewport {viewport:?} (css width, height, device pixel ratio), element {} x {} px at Rune scale {scale}, window dpi {dpi}", want[2], want[3]);
            match step {
                Step::Start => {
                    self.check("position and size: the child window sits on the element", follows, follow_detail);
                    self.check("page loads and reports over the message channel", reports > 0, format!("{reports} state messages"));
                    self.check("page viewport equals the element", viewport_ok, viewport_detail);
                    self.check("theme: page follows the dark frame", dark == Some(true), format!("page prefers dark: {dark:?}"));
                }
                Step::CaptureDark | Step::CaptureLight => {
                    let name = if step == Step::CaptureDark { "dark" } else { "light" };
                    let path = self.out.join(format!("web-spike-{name}.png"));
                    let result = capture(top, &path);
                    let ok = matches!(&result, Ok((_, _, colours)) if *colours > 16);
                    self.check(if step == Step::CaptureDark { "capture of the dark window" } else { "capture of the light window" }, ok, format!("{} -> {result:?}", path.display()));
                }
                Step::Resize => {
                    self.check("resize: the element grew with the window", want[2] > previous[2] && want[3] > previous[3], format!("{previous:?} -> {want:?}"));
                    self.check("resize: the child window follows", follows, follow_detail);
                    self.check("resize: the page viewport follows", viewport_ok, viewport_detail);
                }
                Step::HideSidebar => {
                    self.check("layout: the element moved left and widened when the sidebar left", want[0] < previous[0] && want[2] > previous[2], format!("{previous:?} -> {want:?}"));
                    self.check("layout: the child window follows", follows, follow_detail);
                }
                Step::Focus => {
                    self.check("focus: the page has focus after the host gave it", page_focus == Some(true), format!("document.hasFocus() {page_focus:?}"));
                    self.check("focus: the keyboard focus is inside the child window", in_child, format!("GetFocus {focus:?}, child {child:?}"));
                }
                Step::FocusParent => {
                    self.check("focus: the page lost focus when the host took it back", page_focus == Some(false), format!("document.hasFocus() {page_focus:?}"));
                    self.check("focus: the keyboard focus left the child window", !in_child, format!("GetFocus {focus:?}, child {child:?}"));
                }
                Step::Ping => self.check("message channel: host call, page reply", pong, format!("pong {pong}")),
                Step::Light => {
                    self.check("theme: page follows the light frame", dark == Some(false), format!("page prefers dark: {dark:?}"));
                    self.check("theme: the Rune frame switched", !DARK.load(Ordering::Relaxed), "Rune theme light".to_owned());
                }
                Step::Move => {
                    let now = rect_of(top);
                    self.check("window move: the top window moved by the request", now[0] - self.top_before[0] == 90 && now[1] - self.top_before[1] == 40, format!("{:?} -> [{}, {}]", self.top_before, now[0], now[1]));
                    self.check("window move: the child window moved with it", follows, follow_detail);
                }
            }
        }

        fn finish(&mut self, handle: &WindowHandle) {
            let passed = self.checks.iter().filter(|c| c.ok).count();
            for check in &self.checks {
                println!("web_spike {}: {} ({})", if check.ok { "PASS" } else { "FAIL" }, check.name, check.detail);
            }
            println!("web_spike result: {passed} of {} checks pass", self.checks.len());
            self.view = None;
            self.context = None;
            handle.close();
            let _ = std::fs::remove_dir_all(&self.profile);
            std::process::exit(if passed == self.checks.len() { 0 } else { 1 });
        }
    }

    pub fn run() {
        let on_screen = std::env::args().any(|a| a == "--on-screen");
        let temp = std::env::temp_dir();
        let out = std::env::var_os("KELVIN_WEB_SPIKE_OUT").map_or_else(|| temp.clone(), PathBuf::from);
        let profile = temp.join(format!("kelvin-web-spike-profile-{}", std::process::id()));
        let app = App::new(AppSpec { poll: Some(poll), ..AppSpec::new("Kelvin web view proof", WINDOW, init, view) });
        let app_handle = app.handle();
        app_handle.set_position(if on_screen { (80, 80) } else { (-3200, 40) });
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(150));
            app_handle.wake();
        });
        let driver = Rc::new(RefCell::new(Driver::new(profile, out)));
        let for_window = driver.clone();
        app.on_window(move |handle| for_window.borrow_mut().window(handle)).on_frame_drawn(move |rt| driver.borrow_mut().frame(rt)).run();
    }
}
