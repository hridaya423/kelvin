use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use kelvin_engine::action::ACTIONS;

use super::host::{self, Navlib, poll};
use super::loader::Library;
use super::session::{CommandItem, Profile};
use super::spnav::{Event, Spnav};
use crate::shell::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

type Drive = unsafe extern "C" fn(*const std::ffi::c_char);
type LogOf = unsafe extern "C" fn(*mut u8, usize) -> usize;
type Done = extern "C" fn() -> i32;

struct StandIn {
    _one_at_a_time: MutexGuard<'static, ()>,
    library: Arc<Library>,
    drive: Drive,
    log_of: LogOf,
    done: Done,
}

fn stand_in_path() -> &'static PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/navlib_stand_in/lib.rs");
        let directory = std::env::temp_dir().join(format!("kelvin-navlib-stand-in-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let name = if cfg!(windows) { "kelvin_navlib_stand_in.dll" } else { "libkelvin_navlib_stand_in.so" };
        let library = directory.join(name);
        let output = Command::new("rustc").args(["--edition", "2021", "--crate-type", "cdylib", "-C", "opt-level=0", "--crate-name", "navlib_stand_in", "-o"]).arg(&library).arg(&source).output().expect("rustc starts");
        assert!(output.status.success(), "the stand-in did not compile: {}", String::from_utf8_lossy(&output.stderr));
        library
    })
}

fn stand_in() -> StandIn {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let library = Library::open(stand_in_path().to_str().unwrap()).expect("the stand-in loads");
    unsafe {
        library.symbol::<extern "C" fn()>("StandInReset").unwrap()();
        StandIn {
            _one_at_a_time: guard,
            drive: library.symbol::<Drive>("StandInDrive").unwrap(),
            log_of: library.symbol::<LogOf>("StandInLog").unwrap(),
            done: library.symbol::<Done>("StandInDone").unwrap(),
            library: Arc::new(library),
        }
    }
}

impl StandIn {
    fn log(&self) -> Vec<String> {
        let mut buffer = vec![0u8; 1 << 20];
        let length = unsafe { (self.log_of)(buffer.as_mut_ptr(), buffer.len()) };
        String::from_utf8_lossy(&buffer[..length]).lines().map(str::to_owned).collect()
    }

    fn play(&self, s: &mut State, script: &str) {
        let script = std::ffi::CString::new(script).unwrap();
        unsafe { (self.drive)(script.as_ptr()) };
        let started = Instant::now();
        while (self.done)() == 0 {
            assert!(started.elapsed() < Duration::from_secs(20), "the script did not end");
            poll(s);
            std::thread::sleep(Duration::from_millis(2));
        }
        poll(s);
    }
}

fn opened_3d() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.navlib = Navlib::without_library();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.run(crate::shell::keymap::Action::View3d);
    assert_eq!(s.ui.view, View::Board3d);
    Some(s)
}

fn find<'a>(log: &'a [String], start: &str) -> &'a str {
    log.iter().rev().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("no log line `{start}` in {log:#?}"))
}

fn matrix_of(line: &str) -> Vec<f64> {
    line.split_whitespace().skip(2).map(|word| word.parse().unwrap()).collect()
}

#[test]
fn the_3d_viewer_connects_with_its_profile_enables_navigation_sends_the_command_tree_and_takes_the_focus() {
    let driver = stand_in();
    let Some(mut s) = opened_3d() else { return crate::test_skip::skipped() };
    s.navlib = Navlib::with_library(driver.library.clone());
    poll(&mut s);
    assert!(s.navlib.is_connected(Profile::Viewer3d));
    assert_eq!(s.navlib.focused(), Some(Profile::Viewer3d));
    let log = driver.log();
    assert_eq!(find(&log, "create"), "create KiCAD 3D accessors=29 multi_threaded=1 options=0");
    assert_eq!(find(&log, "write active"), "write active true");
    assert_eq!(find(&log, "write frame.timingSource"), "write frame.timingSource 0");
    assert_eq!(find(&log, "write commands.activeSet"), "write commands.activeSet EDA_3D_CANVAS");
    let tree = find(&log, "write commands.tree");
    assert!(tree.contains("0:EDA_3D_CANVAS:3D Viewer") && tree.contains("2:3DViewer.Control.toggleOrtho:"), "{tree}");
    assert!(!tree.contains("pcbnew."), "the commands of the board editor are not exported to the 3D viewer");
    assert_eq!(find(&log, "write focus"), "write focus true");
    s.ui.view = View::Schematic;
    poll(&mut s);
    let log = driver.log();
    let order: Vec<&str> = log.iter().map(String::as_str).filter(|line| line.starts_with("write focus") || line.starts_with("create")).collect();
    assert_eq!(order, ["create KiCAD 3D accessors=29 multi_threaded=1 options=0", "write focus true", "write focus false", "create KiCAD Eeschema accessors=29 multi_threaded=1 options=0", "write focus true"], "the 3D canvas lost the focus and the schematic took it");
}

#[test]
fn the_cap_of_the_device_pans_the_3d_camera_through_the_accessors_from_the_thread_of_the_driver() {
    let driver = stand_in();
    let Some(mut s) = opened_3d() else { return crate::test_skip::skipped() };
    s.navlib = Navlib::with_library(driver.library.clone());
    poll(&mut s);
    let before = s.viewer3d.camera.view_matrix;
    driver.play(&mut s, "set motion bool 1; set transaction long 1; get coordinateSystem; get views.front; get view.extents; get view.perspective; get selection.empty; get view.target; get view.frustum; pan view.affine 2.5 0 0; set transaction long 0; set motion bool 0");
    let log = driver.log();
    assert_eq!(matrix_of(find(&log, "got coordinateSystem")), [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(matrix_of(find(&log, "got views.front")), [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(find(&log, "got selection.empty"), "got selection.empty true");
    assert_eq!(find(&log, "got view.target"), "got view.target code=0x80040078", "a free camera has no target: no_data_available");
    assert_eq!(find(&log, "pan view.affine"), "pan view.affine code=0x0");
    assert_ne!(s.viewer3d.camera.view_matrix, before, "the camera moved");
    let after = s.viewer3d.camera.view_matrix;
    let moved: f32 = (0..3).map(|i| (after[3][i] - before[3][i]).abs()).sum();
    assert!(moved > 1.0, "the translation of the view changed by the pan of the cap: {moved}");
}

#[test]
fn a_command_of_the_device_runs_the_action_of_that_name_and_is_refused_while_a_dialog_is_open() {
    let driver = stand_in();
    let Some(mut s) = opened_3d() else { return crate::test_skip::skipped() };
    s.navlib = Navlib::with_library(driver.library.clone());
    poll(&mut s);
    let before = s.viewer3d.camera.projection_type;
    driver.play(&mut s, "set commands.activeCommand string 3DViewer.Control.toggleOrtho");
    assert_eq!(find(&driver.log(), "set commands.activeCommand"), "set commands.activeCommand code=0x0");
    assert_ne!(s.viewer3d.camera.projection_type, before, "the action ran");
    s.open_preferences();
    let again = s.viewer3d.camera.projection_type;
    driver.play(&mut s, "set commands.activeCommand string 3DViewer.Control.toggleOrtho");
    assert_eq!(find(&driver.log(), "set commands.activeCommand"), "set commands.activeCommand code=0x80040001", "invalid_operation while a modal dialog is open");
    assert_eq!(s.viewer3d.camera.projection_type, again);
}

#[test]
fn the_board_editor_connects_as_the_pcb_profile_and_the_cap_pans_and_zooms_its_canvas() {
    let driver = stand_in();
    let Some(mut s) = opened_3d() else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([800.0, 600.0]);
    s.navlib = Navlib::with_library(driver.library.clone());
    poll(&mut s);
    let log = driver.log();
    assert_eq!(find(&log, "create"), "create KiCAD PCB accessors=29 multi_threaded=1 options=0");
    assert_eq!(find(&log, "write commands.activeSet"), "write commands.activeSet PCB_DRAW_PANEL_GAL");
    assert!(!find(&log, "write commands.tree").contains("3DViewer."), "the commands of the 3D viewer are not exported to the board editor");
    let center = s.canvases[BOARD].center;
    let scale = s.canvases[BOARD].points_per_nm;
    driver.play(&mut s, "get view.rotatable; get view.fov; pan view.affine 5000 -3000 0");
    let log = driver.log();
    assert_eq!(find(&log, "got view.rotatable"), "got view.rotatable false");
    assert_eq!(find(&log, "got view.fov"), "got view.fov code=0x80040001");
    assert_eq!(s.canvases[BOARD].center, [center[0] + 5000.0, center[1] - 3000.0]);
    driver.play(&mut s, "zoom view.extents 0.5");
    assert!((s.canvases[BOARD].points_per_nm - scale * 2.0).abs() < scale * 1e-9, "the half width doubles the scale");
}

#[test]
fn the_command_set_has_one_category_for_each_tool_name_nested_by_the_dots_of_the_path_and_skips_empty_labels() {
    let set = host::command_set(Profile::Pcbnew, ACTIONS.iter());
    assert_eq!((set.id.as_str(), set.label.as_str()), ("PCB_DRAW_PANEL_GAL", "PCB Viewer"));
    fn count(items: &[CommandItem]) -> (usize, usize) {
        items.iter().fold((0, 0), |(categories, commands), item| match item {
            CommandItem::Category { items, .. } => {
                let (inner_categories, inner_commands) = count(items);
                (categories + 1 + inner_categories, commands + inner_commands)
            }
            CommandItem::Command(command) => {
                assert!(!command.label.is_empty() && !command.id.starts_with("3DViewer."));
                (categories, commands + 1)
            }
        })
    }
    let (categories, commands) = count(&set.items);
    assert!(categories > 10 && commands > 300, "{categories} categories, {commands} commands");
    let first = set.items.iter().find_map(|item| match item {
        CommandItem::Category { id, items, .. } if id == "pcbnew" => Some(items),
        _ => None,
    });
    assert!(first.is_some_and(|items| items.iter().any(|item| matches!(item, CommandItem::Category { id, .. } if id.starts_with("pcbnew.")))), "a tool name `pcbnew.Control` sits below the category `pcbnew`");
}

#[test]
fn a_system_without_the_3dconnexion_library_runs_without_a_session_and_the_setting_turns_the_plugin_off() {
    let mut s = State::blank();
    s.navlib = Navlib::without_library();
    s.ui.view = View::Board;
    s.ui.advanced.use_3d_connexion_driver = false;
    poll(&mut s);
    assert!(!s.navlib.is_connected(Profile::Pcbnew), "the advanced setting 3DConnexionDriver is off");
    s.ui.advanced.use_3d_connexion_driver = true;
    poll(&mut s);
    assert_eq!(s.navlib.focused(), None, "no library on this machine or none that starts: no session, and the program goes on");
}

fn queue_motion(driver: &StandIn, values: [i32; 6]) {
    let queue = driver.library.symbol::<extern "C" fn(i32, i32, i32, i32, i32, i32)>("StandInQueueMotion").unwrap();
    queue(values[0], values[1], values[2], values[3], values[4], values[5]);
}

fn wait_for(spnav: &Spnav, count: usize) -> Vec<Event> {
    let started = Instant::now();
    let mut events = Vec::new();
    while events.len() < count {
        assert!(started.elapsed() < Duration::from_secs(10), "the driver thread gave no event");
        events.extend(spnav.take());
        std::thread::sleep(Duration::from_millis(5));
    }
    events
}

#[test]
fn libspnav_gives_a_pan_and_a_rotation_for_each_motion_and_a_press_for_each_button_from_the_thread_of_the_driver() {
    let driver = stand_in();
    let spnav = Spnav::connect(stand_in_path().to_str().unwrap(), Arc::new(|| {})).expect("the stand-in answers as libspnav");
    queue_motion(&driver, [10, 20, 30, 1, 2, 3]);
    driver.library.symbol::<extern "C" fn(i32, i32)>("StandInQueueButton").unwrap()(4, 1);
    let events = wait_for(&spnav, 3);
    assert_eq!(events, [Event::Pan { x: 10.0, y: 20.0, z: 30.0 }, Event::Rotate { rx: 1.0, ry: 2.0, rz: 3.0 }, Event::Button { button: 4, pressed: true }]);
    drop(spnav);
    assert!(driver.log().iter().any(|line| line == "spnav_close"), "dropping the driver closes the connection");
}

#[test]
fn a_libspnav_that_cannot_be_found_is_an_error_and_the_events_move_the_focused_3d_camera_and_the_2d_canvas() {
    assert!(Spnav::connect("C:/kelvin-build/no-such-folder/libspnav.so.0", Arc::new(|| {})).is_err());
    let driver = stand_in();
    let Some(mut s) = opened_3d() else { return crate::test_skip::skipped() };
    s.navlib = Navlib::with_spnav(Spnav::connect(stand_in_path().to_str().unwrap(), Arc::new(|| {})).unwrap());
    let before = s.viewer3d.camera.camera_pos;
    queue_motion(&driver, [100, 0, 0, 0, 0, 40]);
    let started = Instant::now();
    while s.viewer3d.camera.camera_pos == before {
        assert!(started.elapsed() < Duration::from_secs(10), "the 3D camera did not move");
        poll(&mut s);
        std::thread::sleep(Duration::from_millis(5));
    }
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([800.0, 600.0]);
    let center = s.canvases[BOARD].center;
    queue_motion(&driver, [400, 0, 0, 0, 0, 0]);
    let started = Instant::now();
    while s.canvases[BOARD].center == center {
        assert!(started.elapsed() < Duration::from_secs(10), "the board canvas did not move");
        poll(&mut s);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.canvases[BOARD].center[0] > center[0], "a positive x of the cap pans the view to the right");
    assert_eq!(s.canvases[BOARD].center[1], center[1]);
}

#[test]
fn the_footprint_properties_profile_has_the_3d_commands_without_the_pivot_material_attribute_and_show_commands() {
    fn ids(items: &[CommandItem], out: &mut Vec<String>) {
        for item in items {
            match item {
                CommandItem::Category { items, .. } => ids(items, out),
                CommandItem::Command(command) => out.push(command.id.clone()),
            }
        }
    }
    let mut all = Vec::new();
    ids(&host::command_set(Profile::Viewer3d, ACTIONS.iter()).items, &mut all);
    let mut preview = Vec::new();
    let set = host::command_set(Profile::FootprintProperties, ACTIONS.iter());
    ids(&set.items, &mut preview);
    assert_eq!((set.id.as_str(), Profile::FootprintProperties.hint()), ("EDA_3D_CANVAS", "KiCAD Footprint Properties"));
    assert!(all.iter().any(|id| id.starts_with("3DViewer.Control.pivotCenter") || id.starts_with("3DViewer.Control.show")), "the 3D viewer has such commands");
    assert!(preview.len() < all.len() && !preview.iter().any(|id| ["3DViewer.Control.pivotCenter", "3DViewer.Control.material", "3DViewer.Control.attribute", "3DViewer.Control.show"].iter().any(|prefix| id.starts_with(prefix)) || id.starts_with("pcbnew.")));
    assert!(preview.iter().any(|id| id == "3DViewer.Control.toggleOrtho"));
}
