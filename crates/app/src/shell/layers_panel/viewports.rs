// Port of KiCad 10.0.8 pcbnew/widgets/appearance_controls.cpp (rebuildViewportsWidget, onViewportChanged, doApplyViewport, SetUserViewports, GetUserViewports) and of KIGFX::VIEW::GetViewport and SetViewport: the Viewports choice of the board editor's appearance manager.

use kelvin_engine::core::Call;
use kelvin_engine::project::viewports::{Viewport, viewports};
use rune::{Cursor, El, Key, col, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;
use serde_json::json;

use super::disclosure;
use crate::shell::chrome::icon_button;
use crate::shell::{BOARD, State};
use crate::theme::{motion, radius, space, text as ty};

const SAVE_H: f32 = 28.0;
const SAME_VIEW: f64 = 1e-3;

fn stored(s: &State) -> Vec<Viewport> {
    s.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| viewports(&project.file)).unwrap_or_default()
}

pub fn count(s: &State) -> usize {
    stored(s).len()
}

pub fn height(s: &State) -> f32 {
    if !s.appearance.viewports_open {
        return space::ROW_H;
    }
    (count(s) + 1) as f32 * space::ROW_H + 2.0 * SAVE_H + 12.0
}

fn current_rect(s: &State) -> [f64; 4] {
    let canvas = &s.canvases[BOARD];
    let size = canvas.viewport();
    let (a, b) = (canvas.world_at([0.0, 0.0]), canvas.world_at(size));
    [a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs()]
}

fn same_view(stored: &Viewport, rect: [f64; 4]) -> bool {
    let close = |a: f64, b: f64| (a - b).abs() <= SAME_VIEW * (1.0 + a.abs().max(b.abs()));
    close(stored.x, rect[0]) && close(stored.y, rect[1]) && close(stored.w, rect[2]) && close(stored.h, rect[3])
}

impl State {
    fn write_viewports(&mut self, list: &[Viewport]) -> bool {
        let call = Call { command: "viewports.set".into(), args: json!({ "viewports": list.iter().map(Viewport::to_json).collect::<Vec<_>>() }) };
        match self.engine_apply(call) {
            Ok(_) => true,
            Err(message) => {
                self.toast("Viewports", &message, false);
                false
            }
        }
    }

    pub fn save_viewport(&mut self) {
        let name = self.viewport_name.text.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let [x, y, w, h] = current_rect(self);
        let mut list = stored(self);
        match list.iter_mut().find(|viewport| viewport.name == name) {
            Some(viewport) => (viewport.x, viewport.y, viewport.w, viewport.h) = (x, y, w, h),
            None => list.push(Viewport { name, x, y, w, h }),
        }
        if self.write_viewports(&list) {
            self.viewport_name = rune::TextEdit::new("");
        }
    }

    pub fn apply_viewport(&mut self, name: &str) {
        let Some(viewport) = stored(self).into_iter().find(|viewport| viewport.name == name) else { return };
        let canvas = &mut self.canvases[BOARD];
        let size = canvas.viewport();
        if viewport.w <= 0.0 || viewport.h <= 0.0 || size[0] <= 0.0 || size[1] <= 0.0 {
            return;
        }
        let points_per_nm = (size[0] / viewport.w).min(size[1] / viewport.h);
        let centre = [viewport.x + viewport.w / 2.0, viewport.y + viewport.h / 2.0];
        canvas.fly_to((centre, points_per_nm), motion::SLOW);
    }

    pub fn delete_viewport(&mut self, name: &str) {
        let mut list = stored(self);
        list.retain(|viewport| viewport.name != name);
        self.write_viewports(&list);
    }
}

fn viewport_row(s: &State, viewport: &Viewport, current: bool) -> El {
    let c = &s.theme.c;
    let name = viewport.name.clone();
    let applied = name.clone();
    let removed = name.clone();
    row().key(format!("viewport-{name}"))
        .h(space::ROW_H)
        .pl(8.0)
        .pr(2.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .on_press(move |s: &mut State| s.apply_viewport(&applied))
        .child(el().size(16.0, 16.0).child(icon(&glyphs::CHECK_SMALL, 16.0).color(c.ink).opacity(if current { 1.0 } else { 0.0 }).opacity_motion(motion::flip(current))))
        .child(text(name.clone()).font(ty::LABEL).color(c.ink).truncate())
        .child(spacer())
        .child(
            icon_button(c, format!("viewport-delete-{name}"), &glyphs::CLOSE, 24.0, false)
                .help(format!("Delete viewport {name}"))
                .on_press(move |s: &mut State| s.delete_viewport(&removed)),
        )
}

fn save_row(s: &State, list: &[Viewport]) -> El {
    let c = &s.theme.c;
    let name = s.viewport_name.text.trim().to_owned();
    let exists = list.iter().any(|viewport| viewport.name == name);
    let label = match (name.is_empty(), exists) {
        (true, _) => "Save viewport".to_owned(),
        (false, true) => format!("Overwrite {name}"),
        (false, false) => format!("Save {name}"),
    };
    let input = text_input(&s.viewport_name, ty::LABEL)
        .key("viewport-name")
        .label("Viewport name")
        .placeholder("Viewport name", c.ink_muted.alpha(0.7))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .py(4.0)
        .radius(radius::KEYCAP)
        .fill(c.well)
        .border(0.5, c.edge)
        .caret(c.accent, c.accent_wash)
        .on_edit(|s: &mut State| &mut s.viewport_name)
        .on_input_key(|s: &mut State, ev, _| match ev.key {
            Key::Enter => {
                s.save_viewport();
                true
            }
            _ => false,
        });
    col().gap(4.0)
        .px(8.0)
        .pb(4.0)
        .child(row().h(SAVE_H).child(input))
        .child(
            el().key("viewport-save")
                .h(SAVE_H)
                .px(12.0)
                .center()
                .radius(radius::TIP)
                .fill(c.well)
                .border(0.5, c.edge)
                .hover(c.hover)
                .press(c.active)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .on_press(|s: &mut State| s.save_viewport())
                .child(text(label).font(ty::LABEL_STRONG).color(if name.is_empty() { c.ink_muted } else { c.ink })),
        )
}

pub fn section(s: &State) -> El {
    let list = stored(s);
    let rect = current_rect(s);
    let current = list.iter().find(|viewport| same_view(viewport, rect)).map(|viewport| viewport.name.clone());
    let open = s.appearance.viewports_open;
    let header = disclosure(s, "viewports", "Viewports", Some(list.len()), open, |s| s.appearance.viewports_open = !s.appearance.viewports_open);
    col().child(header).children(open.then(|| {
        col().key("viewports-body")
            .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
            .children(list.iter().map(|viewport| viewport_row(s, viewport, current.as_deref() == Some(viewport.name.as_str()))))
            .child(save_row(s, &list))
    }))
}

pub fn scene(s: &mut State) {
    s.set_view(crate::shell::View::Board);
    s.ui.layers_open = true;
    s.appearance.viewports_open = true;
    if s.canvases[BOARD].viewport()[0] <= 0.0 {
        s.canvases[BOARD].set_viewport([1440.0, 900.0]);
    }
    s.fit(crate::shell::View::Board, false);
    s.viewport_name = rune::TextEdit::new("Whole board");
    s.save_viewport();
    let [x, y, w, h] = current_rect(s);
    let centre = [x + w * 0.62, y + h * 0.4];
    let canvas = &mut s.canvases[BOARD];
    let points_per_nm = canvas.destination().1 * 2.6;
    canvas.jump_to((centre, points_per_nm));
    s.viewport_name = rune::TextEdit::new("PIC sockets");
    s.save_viewport();
    s.viewport_name = rune::TextEdit::new("Power");
}
