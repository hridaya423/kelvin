use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::*;

fn opened(name: &str) -> (State, V2, V2) {
    let project = crate::test_ref::demo_for(&format!("route-worker-{name}"), "pic_programmer/pic_programmer.kicad_pro");
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    unrouted_pad(&mut s);
    let edge = s.engine.as_ref().unwrap().design().connectivity().unwrap().unconnected_edges().into_iter().next().unwrap();
    start(&mut s, false);
    (s, edge.source_pos, edge.target_pos)
}

fn routing(name: &str) -> (State, V2, V2) {
    let (mut s, from, to) = opened(name);
    let point = super::screen(&s, from);
    prime(&mut s, point, Mods::default());
    assert!(route(&mut s).is_some_and(|r| r.routing), "a route starts on the pad");
    (s, from, to)
}

fn woken(s: &mut State) -> Arc<AtomicUsize> {
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = woken.clone();
    s.waker = Some(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    woken
}

fn move_to(s: &mut State, at: V2) {
    let point = super::screen(s, at);
    moved(s, point, Mods::default());
}

fn press_at(s: &mut State, at: V2) {
    let point = super::screen(s, at);
    prime(s, point, Mods::default());
}

fn release(s: &mut State, at: V2) {
    let [x, y] = super::screen(s, at);
    primary(s, &Drag::at_point(Phase::Up, x, y, 0.0, 0.0, 1), Mods::default());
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

fn geometry(s: &State) -> Vec<String> {
    let mut shapes: Vec<String> = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .pcb()
        .tracks
        .iter()
        .map(|track| match track {
            BoardTrack::Track(t) => format!("track {:?} {:?} {:?} {} {:?} {}", t.start, t.mid, t.end, t.width, t.layer, t.net),
            BoardTrack::Via(v) => format!("via {:?} {}", v.pos, v.net),
        })
        .collect();
    shapes.sort();
    shapes
}

fn segments(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().tracks.len()
}

#[test]
fn pointer_moves_on_the_router_thread_coalesce_to_the_latest_and_show_what_the_ui_thread_shows() {
    let ((mut lent, from, to), (mut direct, ..)) = (routing("lent"), routing("direct"));
    let woken = woken(&mut lent);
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
    let asked = Instant::now();
    cancel(&mut lent);
    assert!(asked.elapsed() < Duration::from_millis(5) && lent.engine.as_ref().unwrap().route_lent(), "escape does not wait for the running move");
    assert!(route(&mut lent).unwrap().pending.is_none(), "it drops the waiting move");
    settled(&mut lent);
    moved(&mut direct, points[1], Mods::default());
    cancel(&mut direct);
    assert!(route(&mut lent).is_none_or(|r| !r.routing && r.pending.is_none() && r.waiting.is_empty()), "the route ends once the move is back");
    assert!(!take_moved(&mut lent), "no late answer shows after escape");
    assert_eq!(segments(&lent), segments(&direct));
}

#[test]
fn a_click_during_a_route_start_waits_in_order_and_fixes_what_the_direct_route_fixes() {
    let ((mut lent, from, to), (mut direct, ..)) = (opened("click"), routing("click-direct"));
    woken(&mut lent);
    let middle = V2::new((from.x + to.x) / 2, (from.y + to.y) / 2);
    press_at(&mut lent, from);
    assert!(route(&mut lent).unwrap().starting.is_some(), "the start runs on the router thread");
    let asked = Instant::now();
    move_to(&mut lent, middle);
    release(&mut lent, middle);
    assert!(asked.elapsed() < Duration::from_millis(5), "the click does not wait for the start");
    assert_eq!(route(&mut lent).unwrap().waiting.len(), 2, "the move and the click wait in order");
    settled(&mut lent);
    move_to(&mut direct, middle);
    release(&mut direct, middle);
    assert!(route(&mut lent).unwrap().routing && route(&mut direct).unwrap().routing);
    assert_eq!(segments(&lent), segments(&direct), "the click fixed the same segments");
    assert!(segments(&lent) > 0);
    assert_eq!(route(&mut lent).unwrap().preview, route(&mut direct).unwrap().preview);
}

#[test]
fn a_click_while_routing_fixes_and_finishes_on_the_router_thread_as_the_direct_route_does() {
    let ((mut lent, from, to), (mut direct, ..)) = (routing("fix"), routing("fix-direct"));
    woken(&mut lent);
    settled(&mut lent);
    let middle = V2::new((from.x + to.x) / 2, (from.y + to.y) / 2);
    for s in [&mut lent, &mut direct] {
        move_to(s, middle);
        settled(s);
    }
    let asked = Instant::now();
    release(&mut lent, middle);
    assert!(asked.elapsed() < Duration::from_millis(5) && lent.engine.as_ref().unwrap().route_lent(), "the click's move and fix run on the router thread");
    settled(&mut lent);
    release(&mut direct, middle);
    assert!(segments(&lent) > 0 && route(&mut lent).unwrap().routing);
    assert_eq!(segments(&lent), segments(&direct), "the click fixed the same segments");
    assert_eq!(route(&mut lent).unwrap().preview, route(&mut direct).unwrap().preview);
    let [x, y] = super::screen(&lent, to);
    let double = Drag::at_point(Phase::Up, x, y, 0.0, 0.0, 2);
    primary(&mut lent, &double, Mods::default());
    assert!(lent.engine.as_ref().unwrap().route_lent(), "the finish runs on the router thread");
    settled(&mut lent);
    primary(&mut direct, &double, Mods::default());
    assert!(!route(&mut lent).unwrap().routing && !route(&mut direct).unwrap().routing, "the double click ends both routes");
    assert_eq!(geometry(&lent), geometry(&direct), "the finish committed the same tracks");
}

#[test]
fn escape_during_a_route_start_drops_the_start_without_waiting() {
    let (mut s, from, _) = opened("escape");
    woken(&mut s);
    let before = segments(&s);
    press_at(&mut s, from);
    let asked = Instant::now();
    cancel(&mut s);
    assert!(asked.elapsed() < Duration::from_millis(5) && s.engine.as_ref().unwrap().route_lent(), "escape does not wait for the start");
    settled(&mut s);
    let r = route(&mut s).expect("the tool stays");
    assert!(!r.routing && r.starting.is_none() && r.preview.items.is_empty(), "the started route is dropped");
    assert!(s.engine.as_ref().unwrap().route_preview().is_none_or(|p| p.items.is_empty()), "the router does not route");
    assert_eq!(segments(&s), before);
    press_at(&mut s, from);
    assert!(route(&mut s).unwrap().starting.is_some(), "a start after escape runs on the router thread too");
    settled(&mut s);
    assert!(route(&mut s).unwrap().routing);
}

#[test]
fn a_second_x_right_after_escape_during_a_route_start_starts_a_route() {
    let (mut s, from, _) = opened("escape-x");
    woken(&mut s);
    press_at(&mut s, from);
    cancel(&mut s);
    press_at(&mut s, from);
    assert!(s.engine.as_ref().unwrap().route_lent(), "the dropped start is still away");
    settled(&mut s);
    assert!(route(&mut s).unwrap().routing, "the x waits for the dropped start and then starts");
}

#[test]
fn a_panic_on_the_router_thread_ends_the_route_with_a_message_and_routing_goes_on() {
    let (mut s, from, to) = routing("panic");
    woken(&mut s);
    let waker = s.waker.clone().unwrap();
    s.tools.router = Some(Worker::spawn_with(waker, |loan, name, args| {
        assert!(name != "route.move", "an injected router fault");
        loan.run(name, args);
    }));
    let middle = V2::new((from.x + to.x) / 2, (from.y + to.y) / 2);
    move_to(&mut s, middle);
    settled(&mut s);
    assert!(s.ui.toasts.iter().any(|t| t.title == "Not routed" && t.detail.contains("injected router fault")), "the user sees why the route ended");
    let r = route(&mut s).expect("the tool stays");
    assert!(!r.routing && r.preview.items.is_empty() && r.pending.is_none(), "the route ended");

    s.tools.router = None;
    press_at(&mut s, from);
    settled(&mut s);
    move_to(&mut s, middle);
    settled(&mut s);
    let r = route(&mut s).unwrap();
    assert!(r.routing && !r.preview.items.is_empty(), "the next route works without reopening the board");
}

#[test]
fn undo_during_a_route_ends_the_route_and_the_next_move_neither_routes_nor_sends_an_old_point() {
    let (mut s, from, to) = routing("undo");
    woken(&mut s);
    let along = |k: i32| super::screen(&s, V2::new(from.x + (to.x - from.x) * k / 3, from.y + (to.y - from.y) * k / 3));
    let (one, two) = (along(1), along(2));
    moved(&mut s, one, Mods::default());
    moved(&mut s, two, Mods::default());
    assert!(route(&mut s).unwrap().pending.is_some());
    s.engine.as_mut().unwrap().undo();
    assert!(!s.engine.as_ref().unwrap().route_lent(), "undo took the tool back");
    take_moved(&mut s);
    let r = route(&mut s).unwrap();
    assert!(!r.routing && r.pending.is_none() && r.waiting.is_empty() && r.preview.items.is_empty(), "the route ended");
    moved(&mut s, one, Mods::default());
    assert!(s.engine.as_ref().unwrap().route_preview().is_none_or(|p| p.items.is_empty()), "a move after undo does not route again");
}
