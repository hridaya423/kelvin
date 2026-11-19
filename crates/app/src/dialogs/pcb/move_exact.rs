// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_move_exact.cpp.

use kelvin_engine::core::{ArgDef, ArgKind};
use kelvin_engine::geom::eda_angle::EdaAngle;
use kelvin_engine::geom::vector2d::V2D;
use serde_json::{Value, json};

use super::{ANGLE, LENGTH};
use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load};
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 7] = [
    Control::new(ArgDef::new("x", ArgKind::Integer, LENGTH).default("0"), "Move X", ""),
    Control::new(ArgDef::new("y", ArgKind::Integer, LENGTH).default("0"), "Move Y", ""),
    Control::new(ArgDef::new("distance", ArgKind::Integer, LENGTH).default("0"), "Distance", ""),
    Control::new(ArgDef::new("theta", ArgKind::Number, ANGLE).default("0"), "Angle", ""),
    Control::new(ArgDef::new("rotate", ArgKind::Number, ANGLE).default("0"), "Rotate", ""),
    Control::new(ArgDef::new("anchor", ArgKind::Text, "").values(&["item", "selection_center", "aux_origin"]), "Rotate around", "")
        .choices(&["Item anchor", "Selection center", "Drill/place origin"]),
    Control::new(ArgDef::new("polar", ArgKind::Bool, "").default("false"), "Use polar coordinates", ""),
];

pub static MOVE_EXACT: Dialog = Dialog {
    report: "",
    title: "Move Item",
    command: "board_item.move_exact",
    controls: &CONTROLS,
    args,
    renamed: &[("dx", "x"), ("dy", "y"), ("angle", "rotate")],
    shown,
    changed,
    key,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load: no_load,
    closed: no_close,
};

fn number(values: &Values, name: &str) -> f64 {
    values.get(name).and_then(Value::as_f64).unwrap_or(0.0)
}

fn polar(values: &Values) -> bool {
    values.get("polar") == Some(&Value::Bool(true))
}

/// `GetTranslationInIU`: a distance and an angle give the offset `r cos q, r sin q`.
fn offset(values: &Values) -> (i64, i64) {
    if polar(values) {
        let (r, q) = (number(values, "distance"), EdaAngle::degrees(number(values, "theta")));
        ((r * q.cos()).round() as i64, (r * q.sin()).round() as i64)
    } else {
        (number(values, "x").round() as i64, number(values, "y").round() as i64)
    }
}

fn args(values: &Values, form: &Form) -> Values {
    let (dx, dy) = offset(values);
    let mut args = Values::new();
    args.insert("ids".into(), json!(form.ids));
    args.insert("dx".into(), json!(dx));
    args.insert("dy".into(), json!(dy));
    args.insert("angle".into(), json!(number(values, "rotate")));
    if let Some(anchor) = values.get("anchor") {
        args.insert("anchor".into(), anchor.clone());
    }
    args
}

fn shown(values: &Values, name: &str) -> bool {
    match name {
        "x" | "y" => !polar(values),
        "distance" | "theta" => polar(values),
        _ => true,
    }
}

/// The first anchor is the item's own for one item and the selection's centre for several, as `EDIT_TOOL::MoveExact`
/// gives it. `OnPolarChanged` turns the offset into the other coordinates.
fn changed(form: &mut Form, name: &str) {
    match name {
        "" => form.choose("anchor", if form.ids.len() > 1 { "selection_center" } else { "item" }),
        "polar" => {
            let values = form.values();
            if polar(&values) {
                let (x, y) = (number(&values, "x"), number(&values, "y"));
                let r = x.hypot(y);
                let q = if r != 0.0 { EdaAngle::from_vector_d(V2D::new(x, y)).as_degrees() } else { 0.0 };
                form.fill_length("distance", r.round() as i64);
                form.fill_number("theta", q);
            } else {
                let (x, y) = offset(&values);
                form.fill_length("x", x);
                form.fill_length("y", y);
            }
        }
        _ => {}
    }
}

/// KiCad's `m_hash_key`: one state for a single item and another for a selection, both in the board editor.
fn key(form: &Form) -> String {
    let with_selection = if form.ids.len() > 1 { "|with_selection" } else { "" };
    format!("{}{with_selection}|pcb_editor", MOVE_EXACT.title)
}
