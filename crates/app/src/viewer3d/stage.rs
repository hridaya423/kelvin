// Port of KiCad 10.0.8 3d-viewer/3d_canvas/eda_3d_canvas.cpp (OnMouseWheel, OnMagnify, OnMouseMove, the button
// handlers) and common/gal/hidpi_gl_3D_canvas.cpp (OnMouseMoveCamera, OnMouseWheelCamera): the element of the 3D view.

use rune::{Cursor, Drag, El, MagnifyEvent, Phase, PointerButton, PointerEvent, Tx, WheelEvent, col, el, row, text};

use super::{MARK, WHEEL_ZOOM, Viewer3d};
use crate::shell::chrome::caps;
use crate::shell::keymap::Action;
use crate::shell::stage::notice;
use crate::shell::{State, View};
use crate::theme::{motion, radius, space, text as ty};

impl Viewer3d {
    fn native(&self, x: f32, y: f32) -> [i32; 2] {
        [(x * self.scale).round() as i32, (y * self.scale).round() as i32]
    }

    fn sized(&self) -> bool {
        self.built.is_some() && self.camera.window_size[0] > 0 && self.camera.window_size[1] > 0
    }

    fn drag(&mut self, drag: &Drag, button: PointerButton) -> bool {
        if !self.sized() {
            return false;
        }
        let native = self.native(drag.x, drag.y);
        let mut clicked = false;
        match drag.phase {
            Phase::Down => self.mouse_is_moving = false,
            Phase::Move => {
                match button {
                    PointerButton::Primary => self.camera.drag(native),
                    _ => self.camera.pan_mouse(native),
                }
                self.mouse_is_moving = true;
            }
            Phase::Up => {
                let rotating = self.mouse_is_moving;
                if button == PointerButton::Middle && !rotating && !drag.cancelled() {
                    self.move_pivot();
                }
                if button == PointerButton::Primary && !drag.cancelled() {
                    let gizmo_clicked = self.click_navigator(native);
                    clicked = !rotating && !gizmo_clicked;
                }
                self.mouse_is_moving = false;
            }
        }
        self.camera.set_cur_mouse_position(native);
        clicked
    }

    fn wheel(&mut self, e: &WheelEvent) -> bool {
        if !self.sized() {
            return false;
        }
        let native = self.native(e.x, e.y);
        self.camera.set_cur_mouse_position(native);
        if e.precise && !e.mods.cmd {
            let moved = [native[0] + (e.dx * self.scale).round() as i32, native[1] + (e.dy * self.scale).round() as i32];
            self.camera.pan_mouse(moved);
            self.camera.set_cur_mouse_position(native);
            return true;
        }
        let rotation = if e.dy != 0.0 { e.dy } else { e.dx };
        let delta_move = if rotation < 0.0 { -self.delta_move() } else { self.delta_move() };
        if e.mods.shift {
            self.camera.pan([0.0, -delta_move, 0.0]);
            true
        } else if e.mods.ctrl {
            self.camera.pan([delta_move, 0.0, 0.0]);
            true
        } else {
            self.zoom_about([native[0] as f32, native[1] as f32], if rotation > 0.0 { WHEEL_ZOOM } else { 1.0 / WHEEL_ZOOM })
        }
    }
}

fn canvas() -> El {
    let slot = rune::effect(MARK)
        .key("viewer3d")
        .h_full()
        .pointer_buttons([PointerButton::Middle])
        .on_drag(|s: &mut State, d: &mut Drag, tx: &mut Tx| {
            if s.viewer3d.drag(d, tx.button()) {
                s.pick_3d();
            }
            tx.live_only();
        })
        .on_wheel(|s: &mut State, e: WheelEvent, tx: &mut Tx| {
            let moved = s.viewer3d.wheel(&e);
            tx.live_only();
            moved
        })
        .on_pointer_move_local(|s: &mut State, e: PointerEvent, tx: &mut Tx| {
            let native = s.viewer3d.native(e.x, e.y);
            s.viewer3d.camera.set_cur_mouse_position(native);
            s.hover_3d();
            tx.live_only();
        })
        .transition(motion::at_once());
    if !cfg!(target_os = "macos") {
        return slot;
    }
    slot.on_magnify(|s: &mut State, e: MagnifyEvent, tx: &mut Tx| {
        let viewer = &mut s.viewer3d;
        if viewer.sized() {
            let native = viewer.native(e.x, e.y);
            viewer.zoom_about([native[0] as f32, native[1] as f32], 1.0 + e.delta);
        }
        tx.live_only();
        true
    })
}

fn cancel_button(s: &State) -> El {
    let c = &s.theme.c;
    row().key("viewer3d-cancel")
        .h(space::ROW_H)
        .pl(12.0)
        .pr(5.0)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(c.ink.alpha(0.06))
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .help("Return to the board")
        .on_press(|s: &mut State| s.run(Action::ClearSelection))
        .child(text("Cancel").font(ty::LABEL_STRONG).color(c.ink))
        .child(caps(c, &s.keymap.caps(Action::ClearSelection)))
}

fn beside_panel(s: &State, canvas: El) -> El {
    if !s.viewer3d.panel_shown() {
        return canvas.w_full();
    }
    let inset = space::EDGE + super::appearance::WIDTH + space::EDGE;
    row().w_full().h_full().child(el().w(inset).h_full()).child(canvas.grow(1.0).min_w(0.0))
}

pub fn stage(s: &State) -> El {
    let viewer = &s.viewer3d;
    let has_board = s.engine.as_ref().is_some_and(|engine| engine.design().board.is_some());
    let content = match (&viewer.built, &viewer.failed) {
        _ if !has_board => notice(s, "viewer3d-notice", "This project has no board".into(), "Open its schematic with the switch at the top left.".into(), false),
        (Some(_), _) => beside_panel(s, canvas().on_secondary_press(|s: &mut State, at, _| crate::shell::palette::menu::open(s, [at.x, at.y]))),
        (None, Some(message)) => failed(s, message),
        (None, None) => col()
            .key("viewer3d-building")
            .gap(16.0)
            .items_center()
            .child(notice(s, "viewer3d-notice", "Building the 3D view".into(), building_detail(&viewer.stage()), true))
            .child(cancel_button(s)),
    };
    let area = el().key("viewer3d-stage").w_full().h_full().fill(ground(s));
    if viewer.built.is_some() && has_board { area.child(content).children(missing_models(s)).child(super::look_bar::look_bar(s)).children(super::studio::progress(s)) } else { area.center().child(content) }
}

fn failed(s: &State, message: &str) -> El {
    let detail = if message.ends_with('.') { message.to_owned() } else { format!("{message}.") };
    notice(s, "viewer3d-notice", "The 3D view was not built".into(), detail, false)
}

fn ground(s: &State) -> rune::Color {
    let viewer = &s.viewer3d;
    if viewer.studio_shown() && viewer.built.is_some() { super::look_bar::backdrop(viewer.look.preset) } else { s.theme.c.ground }
}

pub fn pane(s: &State) -> El {
    let viewer = &s.viewer3d;
    let area = el().key("viewer3d-pane").w_full().h_full().fill(ground(s));
    match (&viewer.built, &viewer.failed) {
        (Some(_), _) => area.child(canvas().w_full()).children((viewer.stale || viewer.running.is_some()).then(|| behind(s))),
        (None, Some(message)) => area.center().child(failed(s, message)),
        (None, None) => area.center().child(notice(s, "viewer3d-notice", "Building the 3D view".into(), building_detail(&viewer.stage()), true)),
    }
}

fn behind(s: &State) -> El {
    let c = &s.theme.c;
    let busy = s.viewer3d.running.is_some();
    let words = text(if busy { "Updating the 3D view" } else { "The board changed" }).font(ty::LABEL).color(c.ink);
    let words = if busy { words.looping(motion::breathe(1.0, 0.55)) } else { words };
    let reload = (!busy).then(|| crate::shell::chrome::button(&s.theme.kit, "viewer3d-pane-reload", "Reload", crate::shell::chrome::Weight::Secondary).on_press(|s: &mut State| s.start_3d_build(true)));
    let pill = crate::shell::chrome::pill(c).key("viewer3d-pane-behind").px(space::EDGE).gap(space::ROW_PAD).items_center().role("status").child(words).children(reload);
    row().key("viewer3d-pane-status").pin(Some(0.0), Some(crate::shell::board_strip::BOTTOM + space::ROW_PAD), Some(0.0), None).justify_center().child(pill)
}

fn building_detail(stage: &str) -> String {
    match stage {
        "" => "Large boards take a while.".to_owned(),
        _ if stage.ends_with(['.', '…']) => format!("{stage} Large boards take a while."),
        _ => format!("{stage}. Large boards take a while."),
    }
}

const MISSING_LISTED: usize = 12;

fn missing_models(s: &State) -> Option<El> {
    let built = s.viewer3d.built.as_ref()?;
    let board = &built.adapter.board;
    let shown: Vec<_> = built.stand_ins.iter().filter(|part| built.adapter.is_footprint_shown(&board.footprints[part.footprint])).collect();
    let (title, mut lines) = super::stand_ins::summary(&shown, &built.missing)?;
    if lines.len() > MISSING_LISTED {
        let more = lines.len() - MISSING_LISTED;
        lines.truncate(MISSING_LISTED);
        lines.push(format!("and {more} more"));
    }
    let c = &s.theme.c;
    let marked = s.viewer3d.mark_synthesized;
    let mut pill = crate::shell::chrome::pill(c)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .role("status")
        .label(title.clone())
        .child(el().size(8.0, 8.0).radius(crate::theme::radius::FULL).fill(c.warning))
        .child(text(title).font(ty::LABEL).color(c.ink));
    if !shown.is_empty() {
        let action = if marked { "Press to stop highlighting the synthesized parts." } else { "Press to highlight the synthesized parts." };
        lines.push(action.to_owned());
        pill = pill
            .role("button")
            .cursor(Cursor::Pointer)
            .hover(c.hover)
            .press(c.pressed)
            .focusable(true)
            .on_press(|s: &mut State| s.toggle_synthesized_marks());
        if marked {
            pill = pill.fill(c.active);
        }
    }
    Some(
        row()
            .key("viewer3d-missing")
            .pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None)
            .justify_center()
            .gap(space::BUTTON_GAP)
            .child(pill.help(lines.join("\n")))
            .children(super::stock_models::control(s)),
    )
}

pub fn status(s: &State) -> Option<El> {
    let viewer = &s.viewer3d;
    if viewer.building() && viewer.built.is_some() {
        return Some(text("Updating the 3D view").font(ty::LABEL).color(s.theme.c.ink_muted).looping(motion::breathe(1.0, 0.55)));
    }
    (s.ui.view == View::Board3d).then_some(()).and(viewer.built.as_ref()).map(|_| text("Pad 00  Net 0000000000  Net class 0000000000").live_text(&viewer.hover).font(ty::LABEL).color(s.theme.c.ink))
}

#[cfg(test)]
mod tests {
    use super::building_detail;

    #[test]
    fn the_building_line_never_stacks_dots() {
        assert_eq!(building_detail("Building the board…"), "Building the board… Large boards take a while.");
        assert_eq!(building_detail("Reading the models"), "Reading the models. Large boards take a while.");
        assert!(!building_detail("Building the board…").contains("…."));
        assert_eq!(building_detail(""), "Large boards take a while.");
    }
}
