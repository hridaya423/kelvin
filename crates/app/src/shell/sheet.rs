use rune::{El, col, el, row, text};

use super::model::Document;
use crate::theme::{Colors, text as ty};

const PAGE: [f32; 2] = [880.0, 622.0];

fn sheet_box(name: &str, file: &str, c: &Colors) -> El {
    col().gap(6.0)
        .child(text(name.to_owned()).font(ty::LABEL_STRONG).color(c.ink))
        .child(el().size(220.0, 132.0).radius(2.0).border(1.0, c.ink.alpha(0.45)).fill(c.ink.alpha(0.03)))
        .child(text(file.to_owned()).font(ty::MONO).color(c.ink_muted))
}

fn title_block(doc: &Document, c: &Colors) -> El {
    let cell = |label: &str, value: String| col().px(10.0).py(6.0).gap(2.0).child(text(label.to_owned()).font(ty::MICRO).color(c.ink_muted)).child(text(value).font(ty::LABEL).color(c.ink));
    col().w(300.0)
        .border(1.0, c.ink.alpha(0.3))
        .child(cell("Title", doc.project.clone()))
        .child(row().border_sides([1.0, 0.0, 0.0, 0.0], c.ink.alpha(0.3)).child(cell("Sheet", "/".into()).grow(1.0)).child(cell("Page", "1 of 5".into()).grow(1.0)))
}

pub fn view(doc: &Document, c: &Colors) -> El {
    let boxes = doc.sheets.chunks(2).map(|pair| row().gap(64.0).children(pair.iter().map(|s| sheet_box(&s.name, &s.file, c))));
    el().key("sheet")
        .size(PAGE[0], PAGE[1])
        .fill(c.substrate)
        .border(1.0, c.ink.alpha(0.2))
        .padding(10.0)
        .child(
            col().w_full()
                .h_full()
                .border(0.5, c.ink.alpha(0.2))
                .padding(48.0)
                .gap(40.0)
                .children(boxes)
                .child(el().grow(1.0))
                .child(row().justify_end().child(title_block(doc, c))),
        )
}
