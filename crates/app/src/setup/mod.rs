// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_board_setup.cpp, eeschema/dialogs/dialog_schematic_setup.cpp,
// common/widgets/paged_dialog.cpp and pcbnew/dialogs/dialog_import_settings.cpp.

mod bom_presets;
mod buses;
mod component_classes;
mod constraints;
mod defaults;
mod embedded;
mod field_names;
mod fields;
mod finish;
mod formatting;
mod hatch;
mod import;
mod layers;
mod mask_paste;
mod zone_defaults;
mod net_classes;
mod pin_map;
mod profiles;
pub mod rule_editor;
mod rules;
mod rules_complete;
mod sch_annotation;
mod sch_formatting;
mod severities;
mod sizes;
mod stackup;
mod teardrops;
#[cfg(test)]
mod tests;
mod text_variables;
mod tuning;

use kelvin_engine::core::setup::read_page;
use kelvin_engine::core::{Author, Call, Transaction};
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::project::project_file::ProjectFile;
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Kit, PaletteFocus, PaletteSeed};
use serde_json::{Value, json};

pub use import::Import;

use crate::shell::chrome::{caps, glide, hovered};
use crate::shell::confirm;
use crate::shell::model::Units;
use crate::shell::{List, State};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1040.0;
const HEIGHT: f32 = 620.0;
const TREE_W: f32 = 220.0;
const HEADER_H: f32 = 52.0;
const FOOTER_H: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Board,
    Schematic,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Board => "Board Setup",
            Kind::Schematic => "Schematic Setup",
        }
    }
}

pub enum Body {
    TextVariables(text_variables::Draft),
    NetClasses(net_classes::Draft),
    Severities(severities::Draft),
    Constraints(constraints::Draft),
    Sizes(sizes::Draft),
    Teardrops(teardrops::Draft),
    Tuning(tuning::Draft),
    MaskPaste(mask_paste::Draft),
    Formatting(formatting::Draft),
    ComponentClasses(component_classes::Draft),
    Layers(layers::Draft),
    Rules(rules::Draft),
    Defaults(defaults::Draft),
    Stackup(stackup::Draft),
    Finish(finish::Draft),
    Hatch(hatch::Draft),
    Profiles(profiles::Draft),
    SchFormatting(sch_formatting::Draft),
    SchAnnotation(sch_annotation::Draft),
    FieldNames(field_names::Draft),
    PinMap(pin_map::Draft),
    Buses(buses::Draft),
    BomPresets(bom_presets::Draft),
    Embedded(embedded::Draft),
}

pub struct Page {
    pub group: &'static str,
    pub title: &'static str,
    query: &'static str,
    import: &'static str,
    command: &'static str,
    pub body: Body,
    loaded: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub page: usize,
    pub field: String,
    pub message: String,
}

pub struct Dialog {
    pub kind: Kind,
    pub pages: Vec<Page>,
    pub current: usize,
    pub fault: Option<Fault>,
    pub import: Option<Import>,
    pub menu: Option<String>,
    pub units: EdaUnits,
    pub kit: Kit,
    delete_removed: bool,
}

pub fn units_of(units: Units) -> EdaUnits {
    match units {
        Units::Mm => EdaUnits::Mm,
        Units::Mil => EdaUnits::Mils,
        Units::Inch => EdaUnits::Inch,
    }
}

fn kit(c: &Colors) -> Kit {
    let mut kit = Kit::from_palette_focus(PaletteSeed { bg: c.raised, fg: c.ink, accent: c.accent }, PaletteFocus::Accent);
    kit.c.submit_fg = c.accent_ink;
    kit.c.submit_icon = c.accent_ink;
    kit.c.text_muted = c.ink_muted;
    kit.c.icon_muted = c.ink_muted;
    kit.radius = rune_kit::Radius { xs: radius::KEYCAP, sm: radius::TIP, md: radius::ROW, lg: radius::PANEL, xl: radius::SHEET };
    kit.motion = rune_kit::Motion { control: motion::FAST, overlay: motion::MODERATE, disclosure: motion::MODERATE };
    kit
}

impl Dialog {
    pub fn page_index(&self, title: &str) -> usize {
        self.pages.iter().position(|page| page.title == title).unwrap_or_else(|| panic!("{} has a page {title}", self.kind.title()))
    }
}

pub fn dialog(s: &mut State) -> &mut Dialog {
    s.setup.as_mut().expect("the setup dialog is open")
}

pub fn body(s: &State) -> &Body {
    let d = s.setup.as_ref().expect("the setup dialog is open");
    &d.pages[d.current].body
}

pub fn toggle_menu(s: &mut State, key: &str) {
    let d = dialog(s);
    d.menu = if d.menu.as_deref() == Some(key) { None } else { Some(key.to_owned()) };
}

pub fn body_mut(s: &mut State) -> &mut Body {
    let d = dialog(s);
    &mut d.pages[d.current].body
}

type Layout = (&'static str, &'static str, &'static str, &'static str, &'static str);

fn layout(kind: Kind) -> Vec<Layout> {
    match kind {
        Kind::Board => vec![
            ("Board Stackup", "Board Editor Layers", "board_layers", "Board layers and physical stackup", "board_layers.set"),
            ("Board Stackup", "Physical Stackup", "board_stackup", "Board layers and physical stackup", "board_stackup.set"),
            ("Board Stackup", "Board Finish", "board_finish", "Board layers and physical stackup", "board_finish.set"),
            ("Board Stackup", "Solder Mask/Paste", "mask_paste", "Solder mask/paste defaults", "mask_paste.set"),
            ("Board Stackup", "Zone Hatch Offsets", "zone_hatch_offsets", "Zone hatched fill offsets", "zone_hatch_offsets.set"),
            ("Text & Graphics", "Defaults", "board_defaults", "Text & graphics default properties", "board_defaults.set"),
            ("Text & Graphics", "Formatting", "board_formatting", "Text & graphics formatting", "board_formatting.set"),
            ("Text & Graphics", "Text Variables", "text_variables", "", "text_variables.set"),
            ("Design Rules", "Constraints", "constraints", "Design rule constraints", "constraints.set"),
            ("Design Rules", "Pre-defined Sizes", "predefined_sizes", "Predefined track & via dimensions", "predefined_sizes.set"),
            ("Design Rules", "Teardrops", "teardrops", "Teardrop defaults", "teardrops.set"),
            ("Design Rules", "Length-tuning Patterns", "tuning_patterns", "Length-tuning pattern defaults", "tuning_patterns.set"),
            ("Design Rules", "Tuning Profiles", "tuning_profiles", "Tuning Profiles", "tuning_profiles.set"),
            ("Design Rules", "Net Classes", "net_classes", "Net classes", "net_classes.set"),
            ("Design Rules", "Component Classes", "component_classes", "Component classes", "component_classes.set"),
            ("Design Rules", "Custom Rules", "custom_rules", "Custom rules", "custom_rules.set"),
            ("Design Rules", "Violation Severity", "board_severities", "Violation severities", "drc_severities.set"),
            ("Board Data", "Embedded Files", "embedded_files", "", "board.set_embedded_fonts"),
        ],
        Kind::Schematic => vec![
            ("General", "Formatting", "schematic_formatting", "Formatting preferences", "schematic_formatting.set"),
            ("General", "Annotation", "schematic_annotation", "Annotation preferences", "schematic_annotation.set"),
            ("General", "Field Name Templates", "field_name_templates", "Field name templates", "field_name_templates.set"),
            ("General", "BOM Presets", "bom_presets", "BOM presets", "bom_presets.set"),
            ("Electrical Rules", "Violation Severity", "schematic_severities", "Violation severities", "erc_severities.set"),
            ("Electrical Rules", "Pin Conflicts Map", "pin_map", "Pin conflict map", "pin_map.set"),
            ("Project", "Net Classes", "net_classes", "Net classes", "net_classes.set"),
            ("Project", "Bus Alias Definitions", "bus_aliases", "Bus alias definitions", "bus_aliases.set"),
            ("Project", "Text Variables", "text_variables", "Text variables", "text_variables.set"),
            ("Schematic Data", "Embedded Files", "embedded_files", "", "sch.set_embedded_fonts"),
        ],
    }
}

fn page_value(engine: &kelvin_engine::core::Engine, kind: Kind, query: &str) -> Value {
    match query {
        "embedded_files" => embedded::value(engine, kind),
        _ => engine.query("setup", &json!({ "page": query })).expect("the setup query reads every page"),
    }
}

fn fill(kind: Kind, query: &str, value: &Value, units: EdaUnits) -> Body {
    match query {
        "text_variables" => Body::TextVariables(text_variables::Draft::load(value)),
        "net_classes" => Body::NetClasses(net_classes::Draft::load(value, units, kind == Kind::Schematic)),
        "board_severities" | "schematic_severities" => Body::Severities(severities::Draft::load(value)),
        "constraints" => Body::Constraints(constraints::Draft::load(value, units)),
        "predefined_sizes" => Body::Sizes(sizes::Draft::load(value, units)),
        "teardrops" => Body::Teardrops(teardrops::Draft::load(value, units)),
        "tuning_patterns" => Body::Tuning(tuning::Draft::load(value, units)),
        "mask_paste" => Body::MaskPaste(mask_paste::Draft::load(value, units)),
        "board_formatting" => Body::Formatting(formatting::Draft::load(value)),
        "component_classes" => Body::ComponentClasses(component_classes::Draft::load(value)),
        "board_layers" => Body::Layers(layers::Draft::load(value)),
        "custom_rules" => Body::Rules(rules::Draft::load(value)),
        "board_defaults" => Body::Defaults(defaults::Draft::load(value, units)),
        "board_stackup" => Body::Stackup(stackup::Draft::load(value, units)),
        "board_finish" => Body::Finish(finish::Draft::load(value)),
        "zone_hatch_offsets" => Body::Hatch(hatch::Draft::load(value, units)),
        "tuning_profiles" => Body::Profiles(profiles::Draft::load(value, units)),
        "schematic_formatting" => Body::SchFormatting(sch_formatting::Draft::load(value)),
        "schematic_annotation" => Body::SchAnnotation(sch_annotation::Draft::load(value)),
        "field_name_templates" => Body::FieldNames(field_names::Draft::load(value)),
        "pin_map" => Body::PinMap(pin_map::Draft::load(value)),
        "bus_aliases" => Body::Buses(buses::Draft::load(value)),
        "bom_presets" => Body::BomPresets(bom_presets::Draft::load(value)),
        "embedded_files" => Body::Embedded(embedded::Draft::load(value)),
        _ => unreachable!("a page of the layout"),
    }
}

impl Body {
    fn args(&self, units: EdaUnits) -> Result<Value, (String, String)> {
        match self {
            Body::TextVariables(d) => d.args(),
            Body::NetClasses(d) => d.args(units),
            Body::Severities(d) => Ok(d.args()),
            Body::Constraints(d) => d.args(units),
            Body::Sizes(d) => d.args(units),
            Body::Teardrops(d) => d.args(units),
            Body::Tuning(d) => d.args(units),
            Body::MaskPaste(d) => d.args(units),
            Body::Formatting(d) => Ok(d.args()),
            Body::ComponentClasses(d) => Ok(d.args()),
            Body::Layers(d) => Ok(d.args()),
            Body::Rules(d) => Ok(d.args()),
            Body::Defaults(d) => d.args(units),
            Body::Stackup(d) => d.args(units),
            Body::Finish(d) => Ok(d.args()),
            Body::Hatch(d) => Ok(d.args(units)),
            Body::Profiles(d) => Ok(d.args(units)),
            Body::SchFormatting(d) => Ok(d.args()),
            Body::SchAnnotation(d) => Ok(d.args()),
            Body::FieldNames(d) => Ok(d.args()),
            Body::PinMap(d) => Ok(d.args()),
            Body::Buses(d) => d.args(),
            Body::BomPresets(d) => Ok(d.args()),
            Body::Embedded(d) => Ok(d.args()),
        }
    }
}

impl Page {
    fn new(kind: Kind, (group, title, query, import, command): Layout, value: &Value, units: EdaUnits) -> Page {
        let body = fill(kind, query, value, units);
        let loaded = body.args(units).ok();
        Page { group, title, query, import, command, body, loaded }
    }

    fn call(&self, units: EdaUnits) -> Result<Option<Call>, (String, String)> {
        let mut args = self.body.args(units)?;
        if self.loaded.as_ref() == Some(&args) {
            return Ok(None);
        }
        if let (Body::Constraints(_) | Body::MaskPaste(_) | Body::Formatting(_) | Body::Defaults(_) | Body::SchFormatting(_) | Body::SchAnnotation(_), Some(Value::Object(loaded)), Value::Object(fields)) = (&self.body, &self.loaded, &mut args) {
            fields.retain(|key, value| loaded.get(key) != Some(value));
        }
        Ok(Some(Call { command: self.command.to_owned(), args }))
    }
}

impl State {
    pub fn open_setup(&mut self, kind: Kind) {
        let Some(engine) = &self.engine else {
            self.toast(kind.title(), "Open a project first.", false);
            return;
        };
        if engine.project.is_none() {
            self.toast(kind.title(), "The design has no project file (.kicad_pro), so it has no project settings.", false);
            return;
        }
        let units = units_of(self.doc.cursor.units);
        let pages = layout(kind)
            .into_iter()
            .map(|page| {
                let value = page_value(engine, kind, page.2);
                let mut page = Page::new(kind, page, &value, units);
                if let Body::Rules(draft) = &mut page.body
                    && value["exists"] == true
                {
                    draft.compile(engine);
                }
                page
            })
            .collect();
        self.ui.palette_open = false;
        self.setup = Some(Box::new(Dialog { kind, pages, current: 0, fault: None, import: None, menu: None, units, kit: kit(&self.theme.c), delete_removed: false }));
    }

    pub fn apply_setup(&mut self) {
        let Some(d) = self.setup.as_mut() else { return };
        let mut calls = Vec::new();
        let mut pages = Vec::new();
        let mut failed = None;
        let mut asked = None;
        for (index, page) in d.pages.iter_mut().enumerate() {
            if let Body::FieldNames(draft) = &mut page.body
                && draft.ask()
            {
                asked = Some(index);
                break;
            }
            if let Body::Embedded(draft) = &page.body {
                for call in draft.op_calls(d.kind) {
                    calls.push(call);
                    pages.push(index);
                }
            }
            match page.call(d.units) {
                Ok(Some(call)) => {
                    calls.push(call);
                    pages.push(index);
                }
                Ok(None) => {}
                Err(error) => {
                    failed = Some((index, error));
                    break;
                }
            }
        }
        if let Some(index) = asked {
            d.current = index;
            d.menu = None;
            return;
        }
        if let Some((index, (field, message))) = failed {
            if let Body::Defaults(draft) = &mut d.pages[index].body {
                draft.truncate_thickness(d.units);
            }
            d.current = index;
            d.fault = Some(Fault { page: index, field, message });
            return;
        }
        let label = d.kind.title().to_owned();
        if calls.is_empty() {
            self.setup = None;
            return;
        }
        let removed = calls
            .iter()
            .find(|call| call.command == "board_layers.set")
            .zip(self.engine.as_ref())
            .map(|(call, engine)| kelvin_engine::core::setup::items_on_removed_layers(engine.design().pcb(), &call.args["layers"], d.units))
            .unwrap_or_default();
        if !removed.is_empty() {
            if !std::mem::take(&mut d.delete_removed) {
                let (ids, descriptions): (Vec<_>, Vec<_>) = removed.into_iter().map(|item| (item.id, item.description)).unzip();
                let warning = confirm::Dialog::items_list(
                    "Warning",
                    "Items have been found on removed layers. This operation will delete all items from removed layers and cannot be undone.",
                    "Show Details",
                    descriptions,
                    move |s, index| {
                        if let Some(&id) = ids.get(index) {
                            s.selected.clear();
                            s.selected.insert(id);
                        }
                    },
                    |s, answer| {
                        if answer.reply == confirm::Reply::Ok {
                            dialog(s).delete_removed = true;
                            s.apply_setup();
                        }
                    },
                );
                confirm::show(self, warning);
                return;
            }
            for call in calls.iter_mut().filter(|call| call.command == "board_layers.set") {
                call.args["delete_items"] = json!(true);
            }
        }
        let Some(engine) = self.engine.as_mut() else { return };
        match engine.apply(Transaction { label: label.clone(), author: Author::Human, calls }) {
            Ok(applied) => {
                self.setup = None;
                let sections = applied.diff.modified.len();
                let noun = if sections == 1 { "section" } else { "sections" };
                self.toast(label, format!("{sections} settings {noun} changed."), true);
                self.refresh(crate::shell::BoardChange::None);
                self.refresh_net_colors();
            }
            Err(error) => {
                let d = dialog(self);
                let page = pages[error.index];
                d.current = page;
                d.fault = Some(Fault { page, field: String::new(), message: error.error.to_string() });
            }
        }
    }
}

pub fn scene_error(s: &mut State) {
    s.open_setup(Kind::Board);
    let Some(d) = s.setup.as_mut() else { return };
    d.current = d.page_index("Constraints");
    if let Body::Constraints(draft) = &mut d.pages[d.current].body
        && let Some(constraints::Field::Length(drill)) = draft.fields.iter_mut().nth(constraints::index_of("rules.min_through_hole_diameter"))
    {
        drill.edit = rune::TextEdit::new("0.01");
    }
    s.apply_setup();
}

pub fn scene_removed_layer_items(s: &mut State) {
    for (index, text) in ["Fixture note", "Rework area", "Keep clear"].into_iter().enumerate() {
        let y = 10_000_000 + index as i64 * 3_000_000;
        let _ = s.engine_apply(Call { command: "board.add_text".into(), args: json!({ "layer": "Dwgs.User", "at": [20_000_000, y], "text": text }) });
    }
    let _ = s.engine_apply(Call { command: "board.add_line".into(), args: json!({ "layer": "Dwgs.User", "start": [10_000_000, 10_000_000], "end": [60_000_000, 10_000_000] }) });
    s.open_setup(Kind::Board);
    let Some(d) = s.setup.as_mut() else { return };
    d.current = d.page_index("Board Editor Layers");
    if let Body::Layers(draft) = &mut d.pages[d.current].body {
        draft.set_enabled("Dwgs.User", false);
    }
    s.apply_setup();
    confirm::toggle_details(s);
    confirm::select_list(s, 0);
}

pub fn scene_component_classes(s: &mut State) {
    s.open_setup(Kind::Board);
    let Some(d) = s.setup.as_mut() else { return };
    d.current = d.page_index("Component Classes");
    let value = json!({
        "sheet_component_classes": true,
        "assignments": [
            { "component_class": "Power", "match_all": false, "conditions": [
                { "type": "REFERENCE", "primary": "U1,U2", "secondary": "" },
                { "type": "SIDE", "primary": "Front", "secondary": "" },
            ] },
            { "component_class": "Analog", "match_all": true, "conditions": [
                { "type": "FOOTPRINT_FIELD", "primary": "Domain", "secondary": "analog" },
                { "type": "ROTATION", "primary": "90", "secondary": "" },
            ] },
        ],
    });
    d.pages[d.current].body = Body::ComponentClasses(component_classes::Draft::load(&value));
}

pub fn scene_rules_complete(s: &mut State) {
    s.open_setup(Kind::Board);
    let Some(d) = s.setup.as_mut() else { return };
    d.current = d.page_index("Custom Rules");
    let mut draft = rules::Draft::load(&json!({ "text": "(rule \"pads_on_gnd\"\n\t(condition \"A.Type == 'Pad'\")\n\t(constraint hole" }));
    draft.complete_at_end(&rules_complete::Names::default());
    d.pages[d.current].body = Body::Rules(draft);
}

pub fn scene_field_names(s: &mut State) {
    field_names::scene(s);
}

pub fn scene_bom_presets(s: &mut State) {
    bom_presets::scene(s);
}

pub fn scene_buses(s: &mut State) {
    buses::scene(s);
}

pub fn scene_field_names_space(s: &mut State) {
    field_names::scene_space(s);
    s.apply_setup();
}

pub fn scene_tuning_profiles(s: &mut State) {
    s.open_setup(Kind::Board);
    let Some(d) = s.setup.as_mut() else { return };
    d.current = d.page_index("Tuning Profiles");
    profiles::scene(s);
}

pub fn scene_import(s: &mut State) {
    s.open_setup(Kind::Board);
    import::open(s);
    let path = std::env::var("KELVIN_KICAD_REF").unwrap_or_else(|_| "D:/kelvin/ref/kicad".into()) + "/demos/video/video.kicad_pcb";
    if let Some(import) = dialog(s).import.as_mut() {
        import.path = rune::TextEdit::new(&path);
        import.chosen[0] = true;
        import.chosen[2] = true;
    }
}

pub fn scene_import_sheet(s: &mut State) {
    import::open(s);
}

fn tree(s: &State, d: &Dialog, c: &Colors) -> El {
    let mut rows = Vec::new();
    let mut group = "";
    let mut pages_at = Vec::new();
    for (index, page) in d.pages.iter().enumerate() {
        if page.group != group {
            group = page.group;
            rows.push(row().h(space::ROW_H).px(space::ROW_PAD).items_end().pb(4.0).child(text(group).font(ty::MICRO).color(c.ink_muted)));
            pages_at.push(None);
        }
        let current = index == d.current;
        let faulted = d.fault.as_ref().is_some_and(|f| f.page == index);
        rows.push(
            row()
                .key(format!("setup-page-{index}"))
                .h(space::ROW_H)
                .pl(space::ROW_PAD + 8.0)
                .pr(space::ROW_PAD)
                .gap(8.0)
                .items_center()
                .radius(radius::ROW)
                .fill(if current { c.active } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(page.title)
                .on_press(move |s: &mut State| {
                    let d = dialog(s);
                    d.current = index;
                    d.menu = None;
                })
                .child(text(page.title).font(if current { ty::LABEL_STRONG } else { ty::LABEL }).color(if current { c.ink } else { c.ink_muted }))
                .children(faulted.then(spacer))
                .children(faulted.then(|| el().size(6.0, 6.0).radius(3.0).fill(c.error))),
        );
        pages_at.push(Some(index));
    }
    let hover = hovered(s, List::Setup).filter(|&i| pages_at.get(i).copied().flatten().is_some_and(|page| page != d.current));
    let count = rows.len();
    col()
        .key("setup-tree")
        .w(TREE_W)
        .grow(1.0)
        .min_h(0.0)
        .px(radius::SHEET_INSET)
        .pb(8.0)
        .child(glide(List::Setup, hover, space::ROW_H, count, rows, c))
        .scroll(ScrollSpec { stick_bottom: false })
}

const RESETTABLE: [&str; 2] = ["schematic_annotation", "pin_map"];

fn reset_page(s: &mut State) {
    let d = dialog(s);
    let page = &mut d.pages[d.current];
    let defaults = ProjectFile::parse("{}").expect("an empty object is a project file");
    let value = read_page(page.query, &defaults, None).expect("a resettable page reads from the project file");
    page.body = fill(d.kind, page.query, &value, d.units);
}

fn reset_button(d: &Dialog) -> Option<El> {
    if d.kind != Kind::Schematic {
        return None;
    }
    let page = &d.pages[d.current];
    let resettable = RESETTABLE.contains(&page.query);
    let label = if resettable { format!("Reset {} to Defaults", page.title) } else { "Reset to Defaults".to_owned() };
    let button = Button::new(label).variant(ButtonVariant::Ghost).disabled(!resettable).on_press(reset_page);
    Some(if resettable { button.help("Reset all settings on this page to their default") } else { button }.build(&d.kit))
}

fn footer(d: &Dialog, c: &Colors) -> El {
    let k = &d.kit;
    let message = d.fault.as_ref().map(|f| {
        row().key("setup-fault")
            .gap(8.0)
            .items_center()
            .min_w(0.0)
            .shrink()
            .child(el().size(6.0, 6.0).radius(3.0).fill(c.error))
            .child(text(f.message.clone()).font(ty::LABEL).color(c.ink).max_lines(2).wrap())
    });
    row()
        .key("setup-footer")
        .h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(Button::new(import::label(d.kind)).variant(ButtonVariant::Ghost).on_press(import::open).build(k))
        .children(reset_button(d))
        .child(spacer())
        .children(message)
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(|s: &mut State| s.setup = None).build(k))
        .child(
            Button::new("OK")
                .variant(ButtonVariant::Submit)
                .on_press_tx(|s: &mut State, tx| {
                    s.apply_setup();
                    if let Some(fault) = s.setup.as_ref().and_then(|d| d.fault.as_ref()).filter(|f| !f.field.is_empty()) {
                        tx.scroll_into_view(fault.field.clone());
                        tx.focus_when_shown(fault.field.clone(), true);
                    }
                })
                .build(k)
                .default_button(),
        )
}

fn page_view(s: &State, d: &Dialog, room: f32, layer: &mut Vec<El>) -> El {
    let page = &d.pages[d.current];
    let fault = d.fault.as_ref().filter(|f| f.page == d.current);
    let k = &d.kit;
    let content = match &page.body {
        Body::TextVariables(draft) => draft.view(s, k, fault),
        Body::NetClasses(draft) => draft.view(s, k, fault, d.units, layer),
        Body::Severities(draft) => draft.view(),
        Body::Constraints(draft) => draft.view(s, k, fault, d.units),
        Body::Sizes(draft) => draft.view(s, k, fault, d.units),
        Body::Teardrops(draft) => draft.view(s, k, d.units),
        Body::Tuning(draft) => draft.view(s, k, d.units),
        Body::MaskPaste(draft) => draft.view(s, k, d.units),
        Body::Formatting(draft) => draft.view(s, k),
        Body::ComponentClasses(draft) => draft.view(s, k, fault, layer),
        Body::Layers(draft) => draft.view(s, k, fault, layer),
        Body::Rules(draft) => draft.view(s, k),
        Body::Defaults(draft) => draft.view(s, k, fault, d.units, layer),
        Body::Stackup(draft) => draft.view(s, k, fault, d.units, layer),
        Body::Finish(draft) => draft.view(s, k, layer),
        Body::Hatch(draft) => draft.view(s, k, d.units),
        Body::Profiles(draft) => draft.view(s, k, d.units, layer),
        Body::SchFormatting(draft) => draft.view(s, k, layer),
        Body::SchAnnotation(draft) => draft.view(s, k, layer),
        Body::FieldNames(draft) => draft.view(s, k),
        Body::PinMap(draft) => draft.view(s),
        Body::Buses(draft) => draft.view(s, k, fault),
        Body::BomPresets(draft) => draft.view(s, k),
        Body::Embedded(draft) => draft.view(s, k, d.kind),
    };
    col()
        .key(format!("setup-body-{}", d.current))
        .grow(1.0)
        .min_w(0.0)
        .h(room)
        .child(row().h(HEADER_H).px(24.0).items_center().child(text(page.title).font(ty::BODY_STRONG).color(s.theme.c.ink)))
        .child(col().key(format!("setup-scroll-{}", d.current)).grow(1.0).min_h(0.0).px(24.0).pb(24.0).scroll(ScrollSpec { stick_bottom: false }).child(content))
}

pub fn view(s: &State, d: &Dialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H;
    let mut layer = Vec::new();
    let body = page_view(s, d, room, &mut layer);
    let side = col()
        .h(room)
        .border_sides([0.0, 0.5, 0.0, 0.0], c.rule)
        .child(row().h(HEADER_H).px(16.0).gap(8.0).items_center().child(text(d.kind.title()).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()])))
        .child(tree(s, d, c));
    let sheet = col()
        .key("setup")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(d.kind.title())
        .child(row().h(room).child(side).child(body))
        .child(footer(d, c));
    el().key("setup-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.setup = None;
        })
        .center()
        .child(sheet)
        .children(layer)
        .children(field_names::prompt(s, d))
        .children(d.import.as_ref().map(|import| import::view(s, d, import)))
}
