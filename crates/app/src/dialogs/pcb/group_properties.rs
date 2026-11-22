// Port of KiCad 10.0.8 common/dialogs/dialog_group_properties.cpp (the name, the library link, the lock and the member list of a group).

use kelvin_engine::core::{ArgDef, ArgKind, DocId};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::drc::describe::{item_description, item_map};
use serde_json::json;

use crate::dialogs::{Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::model::Units;
use crate::shell::palette::form::Form;
use crate::shell::palette::form_report::Details;

static CONTROLS: [Control; 3] = [
    Control::new(ArgDef::new("name", ArgKind::Text, ""), "Name", ""),
    Control::new(ArgDef::new("library_link", ArgKind::Text, ""), "Library link", "").help("The design block of the group, as Library:Name. Empty for none."),
    Control::new(ArgDef::new("locked", ArgKind::Bool, "").default("false"), "Locked", ""),
];

pub static GROUP_PROPERTIES: Dialog = Dialog {
    report: "Group members",
    idle: "The group has no members.",
    title: "Group Properties",
    command: "board_group.set",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load,
    closed: no_close,
};

pub fn open(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else { return };
    let selected = s.shown_selection();
    let mut groups: Vec<Kiid> = selected.iter().filter_map(|id| engine.design().parent_group(DocId::Board, *id)).collect();
    groups.dedup();
    let [group] = groups.as_slice() else {
        s.toast(GROUP_PROPERTIES.title, "Select the items of one group first.", false);
        return;
    };
    let Some(mut form) = Form::of_dialog(s, &GROUP_PROPERTIES) else { return };
    form.ids = vec![group.to_string()];
    crate::dialogs::show(s, &GROUP_PROPERTIES, form);
}

fn load(s: &State, form: &mut Form) {
    let Some(engine) = s.engine.as_ref() else { return };
    let board = engine.design().pcb();
    let id = form.ids.first().and_then(|id| Kiid::parse(id));
    let Some(group) = board.groups.iter().find(|group| Some(group.uuid) == id) else { return };
    form.fill("name", &group.name);
    form.fill("library_link", group.lib_id.as_deref().unwrap_or_default());
    form.toggle("locked", group.locked);
    let units = match s.doc.cursor.units {
        Units::Mm => EdaUnits::Mm,
        Units::Mil => EdaUnits::Mils,
        Units::Inch => EdaUnits::Inch,
    };
    let items = item_map(board);
    let members: Vec<String> = group.members.iter().filter_map(|member| items.get(member)).map(|item| item_description(board, *item, units)).collect();
    let count = members.len();
    form.details = Some(Details::list("Group members", format!("{count} {}", if count == 1 { "member" } else { "members" }), members));
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    if let Some(id) = form.ids.first() {
        args.insert("id".to_owned(), json!(id));
    }
    for name in ["name", "library_link"] {
        args.insert(name.to_owned(), values.get(name).cloned().unwrap_or_else(|| json!("")));
    }
    if let Some(locked) = values.get("locked") {
        args.insert("locked".to_owned(), locked.clone());
    }
    args
}
