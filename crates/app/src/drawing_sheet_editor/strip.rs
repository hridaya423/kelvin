// Port of KiCad 10.0.8 pagelayout_editor, the tool strip of the drawing sheet editor: KiCad's right toolbar (selection, Draw Lines, Draw Rectangles, Draw Text,
// Place Bitmaps) above the page, with the hint of the running tool and the file of Place Bitmaps.

use rune::{El, Icon, col, edit_access, row, text, text_input};

use super::tools::{self, Kind};
use super::{Action, SHEET, State};
use crate::shell::chrome::{icon_button, pill, surface};
use crate::shell::icons;
use crate::theme::{motion, radius, space, text as ty};

const BUTTON: f32 = 28.0;
const FIELD_W: f32 = 352.0;
const FIELD_MIN_W: f32 = 200.0;

fn glyph(kind: Kind) -> &'static Icon {
    match kind {
        Kind::Line => &icons::LINE,
        Kind::Rectangle => &icons::RECTANGLE,
        Kind::Text => &icons::TEXT,
        Kind::Bitmap => &icons::IMAGE,
    }
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let running = tools::active(s);
    let moving = s.ds.as_ref().is_some_and(|ed| ed.tools.tool.is_some()) && running.is_none();
    let select = icon_button(c, "ds-tool-select".into(), &icons::POINTER, BUTTON, running.is_none() && !moving)
        .label("Select")
        .help("Select")
        .help_keys(s.keymap.caps(Action::ClearSelection))
        .on_press(|s: &mut State| tools::stop(s));
    let buttons = Kind::ALL.map(|kind| {
        let action = kind.action();
        icon_button(c, format!("ds-tool-{}", s.keymap.binding(action).name), glyph(kind), BUTTON, running == Some(kind))
            .label(s.keymap.binding(action).name.clone())
            .help(s.keymap.binding(action).name.clone())
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    });
    let tools_pill = pill(c).key("ds-tools").px(4.0).gap(2.0).child(select).children(buttons);
    let hint = tools::hint(s).map(|hint| text(hint).font(ty::LABEL).color(c.ink_muted));
    let mut strip = col().key("ds-strip").gap(6.0).items_center().child(tools_pill).children(hint);
    if tools::wants_image(s) {
        strip = strip.child(image_field(s));
    }
    strip
}

/// The width of the file field: it stays between the panels at the sides of the canvas.
fn field_width(s: &State) -> f32 {
    let [left, _, right, _] = super::insets(s);
    let free = s.canvases[SHEET].viewport()[0] - 2.0 * (left.max(right) + f64::from(space::EDGE));
    (free as f32).clamp(FIELD_MIN_W, FIELD_W)
}

/// The PNG file that Place Bitmaps places: KiCad asks for it in a file dialog on the first click.
fn image_field(s: &State) -> El {
    let c = &s.theme.c;
    let ed = s.ds.as_ref().expect("the editor is open");
    let inner = field_width(s) - 2.0 * space::ROW_PAD;
    let input = text_input(&ed.tools.image_path, ty::FIGURE)
        .key("ds-image-path")
        .label("PNG file to place")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(c.ink)
        .placeholder("Path of a PNG file", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.ds.as_mut().expect("the editor is open").tools.image_path))
        .on_submit(|s: &mut State, tx| {
            tx.instant();
            tools::load_image(s);
        });
    let error = ed.tools.image_error.clone().map(|e| text(e).font(ty::LABEL).color(c.error).max_w(inner).wrap());
    surface(c)
        .key("ds-image")
        .radius(radius::PANEL)
        .motion(motion::MODERATE)
        .px(space::ROW_PAD)
        .py(space::ROW_PAD)
        .gap(6.0)
        .child(row().w(inner).h(space::ROW_H).px(8.0).items_center().radius(radius::INSET).fill(c.well).border(0.5, c.edge).child(input))
        .children(error)
}
