// Port of KiCad 10.0.8 common/dialogs/panel_image_editor.cpp (the scale, the resolution and the conversion to greyscale of the image of a schematic or of a board).

use kelvin_engine::core::{ArgDef, ArgKind};
use kelvin_engine::drawing_sheet::PngHeader;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::sch::items::base64_decode;
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 3] = [
    Control::new(ArgDef::new("scale", ArgKind::Number, "").required(), "Scale", ""),
    Control::new(ArgDef::new("greyscale", ArgKind::Bool, "").default("false"), "Convert to greyscale", "").help("Set by the Convert to Greyscale button; the pixels turn grey when you press OK."),
    Control::new(ArgDef::new("confirm_large", ArgKind::Bool, "").default("false"), "Accept a very large image", "")
        .help("Needed when the scale makes the longer side more than 6000 pixels (20 inches)."),
];

pub static IMAGE_PROPERTIES: Dialog = Dialog {
    report: "Picture",
    idle: "",
    title: "Image Properties",
    command: "image.edit",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "OK",
    buttons: &[Button { label: "Convert to Greyscale", press: convert_to_greyscale }],
    default: None,
    modeless: false,
    selection: true,
    load,
    closed: no_close,
};

fn shown(_: &Values, _: &str) -> bool {
    true
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = values.clone();
    if let Some(id) = form.ids.first() {
        args.insert("ids".into(), json!([id]));
    }
    args
}

fn convert_to_greyscale(s: &mut State) {
    if let Some(form) = s.palette.form.as_mut() {
        form.toggle("greyscale", true);
    }
}

fn load(s: &State, form: &mut Form) {
    form.toggle("greyscale", false);
    form.toggle("confirm_large", false);
    let Some(id) = form.ids.first().and_then(|id| Kiid::parse(id)) else { return };
    let Some(engine) = s.engine.as_ref() else { return };
    let design = engine.design();
    let found = design
        .schematic()
        .screens
        .iter()
        .flat_map(|loaded| loaded.screen.items.iter())
        .find_map(|item| match item {
            SchItem::Bitmap(bitmap) if bitmap.uuid == id => Some((bitmap.scale, bitmap.ppi)),
            _ => None,
        })
        .or_else(|| {
            design.pcb().drawings.iter().find_map(|drawing| match drawing {
                Drawing::ReferenceImage(image) if image.uuid == id => {
                    Some((image.scale, base64_decode(&image.data).and_then(|data| PngHeader::read(&data)).map_or(300, |header| header.ppi as i32)))
                }
                _ => None,
            })
        });
    let Some((scale, ppi)) = found else { return };
    form.fill_number("scale", scale);
    form.messages.clear();
    form.messages.push(("info".into(), format!("Pixels per inch of the picture: {ppi}")));
}
