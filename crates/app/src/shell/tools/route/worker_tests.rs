use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::*;

fn routing(name: &str) -> Option<(State, V2, V2)> {
    let demo = Path::new(&std::env::var("KELVIN_REF").ok()?).join("kicad/demos/pic_programmer");
    let dir = std::env::temp_dir().join(format!("kelvin-route-worker-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&demo).ok()? {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
        }
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    unrouted_pad(&mut s);
    let edge = s.engine.as_ref().unwrap().design().connectivity().unwrap().unconnected_edges().into_iter().next().unwrap();
    start(&mut s, false);
    let point = super::screen(&s, edge.source_pos);
    prime(&mut s, point, Mods::default());
    assert!(route(&mut s).is_some_and(|r| r.routing), "a route starts on the pad");
    Some((s, edge.source_pos, edge.target_pos))
}

fn settled(s: &mut State) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while s.engine.as_ref().unwrap().route_lent() || route(s).is_some_and(|r| r.pending.is_some()) {
        if !take_moved(s) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(Instant::now() < deadline, "the router thread answers");
    }
}

fn segments(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().tracks.len()
}

#[test]
fn pointer_moves_on_the_router_thread_coalesce_to_the_latest_and_show_what_the_ui_thread_shows() {
    let (Some((mut lent, from, to)), Some((mut direct, ..))) = (routing("lent"), routing("direct")) else { return };
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = woken.clone();
    lent.waker = Some(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    let along = |k: i32| V2::new(from.x + (to.x - from.x) * k / 3, from.y + (to.y - from.y) * k / 3);
    let points: Vec<[f32; 2]> = (1..=3).map(|k| super::screen(&lent, along(k))).collect();

    for &p in &points {
        moved(&mut lent, p, Mods::default());
    }
    assert!(lent.engine.as_ref().unwrap().route_lent(), "the first move runs on the router thread");
    assert!(route(&mut lent).unwrap().pending.is_some(), "the later moves wait as one, the latest");
    settled(&mut lent);
    assert!(woken.load(Ordering::SeqCst) >= 2, "each answer wakes the window");
    moved(&mut direct, points[0], Mods::default());
    moved(&mut direct, points[2], Mods::default());
    assert!(!route(&mut direct).unwrap().preview.items.is_empty());
    assert_eq!(route(&mut lent).unwrap().preview, route(&mut direct).unwrap().preview, "the shown head is the one of the first and the latest move");

    moved(&mut lent, points[1], Mods::default());
    moved(&mut lent, points[0], Mods::default());
    assert!(route(&mut lent).unwrap().pending.is_some());
    cancel(&mut lent);
    moved(&mut direct, points[1], Mods::default());
    cancel(&mut direct);
    assert!(!lent.engine.as_ref().unwrap().route_lent(), "escape waits for the running move");
    assert!(route(&mut lent).is_none_or(|r| !r.routing && r.pending.is_none()), "and drops the waiting one");
    assert!(!take_moved(&mut lent), "no late answer shows after escape");
    assert_eq!(segments(&lent), segments(&direct));
}
