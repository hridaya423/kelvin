// Port of KiCad 10.0.8 common/dialogs/panel_embedded_files.cpp (the list of embedded files, the Embed fonts check box and the buttons; Kelvin opens the file actions of the Embedded Files dialog).

use kelvin_engine::core::Engine;
use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit};
use serde_json::{Value, json};

use super::{Body, Kind, body_mut};
use crate::embedded_files::{Target, files_of};
use crate::shell::State;
use crate::theme::{radius, text as ty};

const LIST_W: f32 = 420.0;
const ROW_H: f32 = 28.0;
const TYPE_W: f32 = 110.0;

pub struct Draft {
    embed_fonts: bool,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Embedded(d) => d,
        _ => unreachable!("the current page is Embedded Files"),
    }
}

fn target(kind: Kind) -> Target {
    match kind {
        Kind::Board => Target::Board,
        Kind::Schematic => Target::Schematic,
    }
}

pub fn value(engine: &Engine, kind: Kind) -> Value {
    let embed = match kind {
        Kind::Board => engine.design().board.as_ref().is_some_and(|_| engine.design().pcb().embedded_fonts),
        Kind::Schematic => engine.design().schematic.as_ref().is_some_and(|schematic| schematic.embedded_fonts),
    };
    json!({ "embed": embed })
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        Draft { embed_fonts: value["embed"].as_bool().unwrap_or(false) }
    }

    pub fn args(&self) -> Value {
        json!({ "embed": self.embed_fonts })
    }

    pub fn view(&self, s: &State, k: &Kit, kind: Kind) -> El {
        let c = &s.theme.c;
        let files = s.engine.as_ref().map(|engine| files_of(engine, &target(kind))).unwrap_or_default();
        let none = files.is_empty();
        let rows = files.into_iter().map(|(name, label)| row().h(ROW_H).px(12.0).items_center().gap(8.0).child(text(name).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0)).child(text(label).font(ty::LABEL).color(c.ink_muted).w(TYPE_W)));
        let empty = none.then(|| text("No files are embedded.").font(ty::LABEL).color(c.ink_muted).px(12.0).py(6.0));
        let list = col().key("setup-embedded-files").w(LIST_W).radius(radius::ROW).fill(c.well).border(0.5, c.edge).children(rows).children(empty);
        let fonts = Checkbox::new(self.embed_fonts).label("Embed fonts").on_toggle(|s: &mut State| draft(s).embed_fonts = !draft(s).embed_fonts).build(k).key("setup-embed-fonts");
        let manage = Button::new("Add, Remove or Extract Files...").variant(ButtonVariant::Outline).on_press(move |s: &mut State| s.open_embedded_files_of(target(kind))).build(k).key("setup-embedded-manage");
        col().gap(12.0).child(list).child(row().child(manage)).child(fonts)
    }
}
