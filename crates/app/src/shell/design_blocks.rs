// Port of KiCad 10.0.8 common/widgets/panel_design_block_chooser.cpp over the engine's design block queries: the
// library tree with its search and the actions of the design block panel.

use kelvin_engine::kiid::Kiid;
use kelvin_app::canvas::CANVAS_MARK;
use rune::{Color, Cursor, El, ScrollSpec, TextEdit, col, edit_access, el, row, spacer, text, text_input};
use serde_json::{Value, json};

use super::chrome::{face, group_label, icon_button, surface};
use super::keymap::Action;
use super::palette;
use super::{PREVIEW, State, View, icons, tools};
use crate::theme::{motion, radius, space, text as ty};

pub const WIDTH: f32 = super::hierarchy::WIDTH;
const VISIBLE_ROWS: f32 = 9.0;
const PREVIEW_H: f32 = 160.0;
const WIDE_W: f32 = WIDTH - 2.0 * 8.0;
const BUTTON_W: f32 = (WIDE_W - 4.0) / 2.0;

pub struct Panel {
    pub filter: TextEdit,
    pub libraries: Vec<String>,
    pub blocks: Vec<Block>,
    pub selected: Option<String>,
    pub drawn: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub library: String,
    pub name: String,
    pub description: String,
    pub keywords: String,
    pub has_schematic: bool,
    pub has_board: bool,
}

impl Panel {
    fn shown(&self) -> impl Iterator<Item = &Block> {
        let wanted = self.filter.text.trim().to_lowercase();
        self.blocks.iter().filter(move |block| [&block.name, &block.library, &block.description, &block.keywords].iter().any(|field| field.to_lowercase().contains(&wanted)))
    }

    fn recent<'a>(&'a self, history: &'a [String]) -> Vec<&'a Block> {
        let shown: Vec<&Block> = self.shown().collect();
        history.iter().filter_map(|id| shown.iter().copied().find(|block| &block.id == id)).collect()
    }

    pub fn block(&self) -> Option<&Block> {
        self.selected.as_ref().and_then(|id| self.blocks.iter().find(|block| &block.id == id))
    }
}

const HISTORY: usize = 7;
const RECENT: &str = "Recently Used";

pub fn toggle(s: &mut State) {
    if let Some(panel) = s.design_blocks.take() {
        s.tools.design_block_search = panel.filter.text.clone();
        return;
    }
    if s.engine.is_none() {
        return;
    }
    s.design_blocks = Some(Box::new(Panel { filter: TextEdit::new(&s.tools.design_block_search), libraries: Vec::new(), blocks: Vec::new(), selected: None, drawn: false }));
    reload(s);
}

pub fn reload(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else { return };
    let libraries = engine.query("design_block.libraries", &json!({})).ok();
    let list = engine.query("design_block.list", &json!({})).ok();
    let Some(panel) = s.design_blocks.as_mut() else { return };
    let text = |entry: &Value, key: &str| entry[key].as_str().unwrap_or_default().to_owned();
    panel.libraries = libraries.iter().flat_map(|reply| reply["libraries"].as_array().into_iter().flatten()).map(|entry| text(entry, "nickname")).collect();
    panel.blocks = list
        .iter()
        .flat_map(|reply| reply["blocks"].as_array().into_iter().flatten())
        .map(|entry| Block {
            id: text(entry, "id"),
            library: text(entry, "library"),
            name: text(entry, "name"),
            description: text(entry, "description"),
            keywords: text(entry, "keywords"),
            has_schematic: entry["has_schematic"] == true,
            has_board: entry["has_board"] == true,
        })
        .collect();
    if panel.block().is_none() {
        panel.selected = None;
    }
    let selected = panel.selected.clone();
    draw_preview(s, selected);
}

fn draw_preview(s: &mut State, id: Option<String>) {
    let on_board = s.ui.view == View::Board;
    let wanted = id.filter(|id| s.design_blocks.as_ref().is_some_and(|panel| panel.blocks.iter().any(|block| &block.id == id && if on_board { block.has_board } else { block.has_schematic })));
    let drawn = super::chooser::draw_block_preview(s, wanted);
    if let Some(panel) = s.design_blocks.as_mut() {
        panel.drawn = drawn;
    }
}

fn select(s: &mut State, id: &str) {
    if let Some(panel) = s.design_blocks.as_mut() {
        panel.selected = Some(id.to_owned());
    }
    draw_preview(s, Some(id.to_owned()));
}

fn open_command(s: &mut State, command: &str, presets: &[(&str, String)]) {
    palette::open_form(s, command);
    let Some(form) = s.palette.form.as_mut() else { return };
    for (name, value) in presets {
        form.fill(name, value);
    }
    s.ui.palette_open = true;
    palette::form::check(s);
}

fn current_sheet(s: &State) -> Option<String> {
    s.sheets.as_ref().and_then(|sheets| sheets.entries.get(sheets.current)).map(|entry| entry.path.clone())
}

fn library_for_save(s: &State) -> Option<String> {
    let panel = s.design_blocks.as_ref()?;
    panel.block().map(|block| block.library.clone()).or_else(|| panel.libraries.first().cloned())
}

fn place(s: &mut State, sheet: bool) {
    let Some(id) = s.design_blocks.as_ref().and_then(|panel| panel.block()).map(|block| block.id.clone()) else { return };
    tools::selection_tool(s);
    if s.ui.view == View::Board {
        tools::start_board_block(s, id, false);
    } else {
        tools::start_block(s, id, sheet);
    }
}

fn linked_group(s: &State) -> Option<Kiid> {
    if s.ui.view == View::Schematic {
        return linked_sheet_group(s);
    }
    let (_, board) = s.engine.as_ref()?.design().board.as_ref()?;
    let [only] = s.shown_selection()[..] else { return None };
    board.groups.iter().find(|group| group.uuid == only && group.lib_id.is_some()).map(|group| group.uuid)
}

pub(super) fn has_linked_group(s: &State) -> bool {
    linked_group(s).is_some()
}

fn linked_sheet_group(s: &State) -> Option<Kiid> {
    use kelvin_engine::sch::screen::SchItem;
    let group = s.selected_group()?;
    let design = s.engine.as_ref()?.design();
    let (doc, _) = design.find_one(group).ok()?;
    design.screen(doc).items.iter().find_map(|item| match item {
        SchItem::Group(found) if found.uuid == group && found.design_block.is_some() => Some(group),
        _ => None,
    })
}

pub(super) fn place_linked(s: &mut State) {
    let Some(group) = linked_group(s) else { return };
    tools::selection_tool(s);
    if s.ui.view == View::Schematic {
        tools::start_linked_sheet_block(s, group.to_string());
    } else {
        tools::start_board_block(s, group.to_string(), true);
    }
}

fn save_to_linked(s: &mut State) {
    let Some(group) = linked_group(s) else { return };
    open_command(s, "design_block.save_to_linked", &[("group", group.to_string())]);
}

fn save(s: &mut State, command: &str) {
    let Some(library) = library_for_save(s) else {
        s.toast("No design block library", "Create a design block library first.", false);
        return;
    };
    let mut presets = vec![("library", library)];
    if command == "design_block.save_sheet" {
        presets.extend(current_sheet(s).map(|sheet| ("sheet", sheet)));
    }
    open_command(s, command, &presets);
}

fn update(s: &mut State, command: &str) {
    let Some(id) = s.design_blocks.as_ref().and_then(|panel| panel.block()).map(|block| block.id.clone()) else { return };
    let mut presets = vec![("block", id)];
    if command == "design_block.update_from_sheet" {
        presets.extend(current_sheet(s).map(|sheet| ("sheet", sheet)));
    }
    open_command(s, command, &presets);
}

pub(crate) fn selected_block(s: &State) -> Option<String> {
    s.design_blocks.as_ref().and_then(|panel| panel.block()).map(|block| block.id.clone())
}

fn properties(s: &mut State) {
    let Some(id) = s.design_blocks.as_ref().and_then(|panel| panel.block()).map(|block| block.id.clone()) else { return };
    crate::dialogs::pcb::design_block_properties::open(s, &id);
}

fn act_on_block(s: &mut State, command: &str) {
    let Some(id) = s.design_blocks.as_ref().and_then(|panel| panel.block()).map(|block| block.id.clone()) else { return };
    open_command(s, command, &[("block", id)]);
}

fn block_row(s: &State, block: &Block, group: &str) -> El {
    let c = &s.theme.c;
    let lit = s.design_blocks.as_ref().is_some_and(|panel| panel.selected.as_deref() == Some(block.id.as_str()));
    let (id, placed) = (block.id.clone(), block.id.clone());
    row().key(format!("design-block{group}-{}", block.id))
        .h(space::ROW_H)
        .pl(16.0)
        .pr(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if lit { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(format!("Design block {}", block.name))
        .on_press(move |s: &mut State| select(s, &id))
        .on_double_press(move |s: &mut State| double_press(s, &placed))
        .child(text(block.name.clone()).font(if lit { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate().min_w(0.0).grow(1.0))
}

fn double_press(s: &mut State, id: &str) {
    select(s, id);
    let placeable = s.design_blocks.as_ref().and_then(|panel| panel.block()).is_some_and(|block| if s.ui.view == View::Board { block.has_board } else { block.has_schematic });
    if placeable {
        place(s, false);
        s.tools.design_block_history.retain(|known| known != id);
        s.tools.design_block_history.insert(0, id.to_owned());
        s.tools.design_block_history.truncate(HISTORY);
    }
}

fn tree(s: &State, panel: &Panel) -> El {
    let c = &s.theme.c;
    let shown: Vec<&Block> = panel.shown().collect();
    let filtering = !panel.filter.text.trim().is_empty();
    let mut list = col().key("design-blocks-list").px(4.0).pb(4.0);
    let recent = panel.recent(&s.tools.design_block_history);
    if !recent.is_empty() {
        list = list.child(group_label(c, RECENT)).children(recent.into_iter().map(|block| block_row(s, block, "-recent")));
    }
    for library in &panel.libraries {
        let mine: Vec<&&Block> = shown.iter().filter(|block| &block.library == library).collect();
        if filtering && mine.is_empty() {
            continue;
        }
        list = list.child(group_label(c, &format!("{library} \u{b7} {}", mine.len()))).children(mine.into_iter().map(|block| block_row(s, block, "")));
    }
    let note = match (panel.libraries.is_empty(), shown.is_empty(), filtering) {
        (true, _, _) => Some("No design block library is set up. New library creates one.".to_owned()),
        (false, true, true) => Some(format!("No design block matches \u{201c}{}\u{201d}.", panel.filter.text.trim())),
        (false, true, false) => Some("The libraries hold no design block. Save a sheet or a selection as one.".to_owned()),
        _ => None,
    };
    list = list.children(note.map(|note| col().px(12.0).py(8.0).child(text(note).font(ty::LABEL).color(c.ink_muted).wrap())));
    list.max_h(space::ROW_H * VISIBLE_ROWS + 40.0).scroll(ScrollSpec { stick_bottom: false })
}

fn detail(s: &State, panel: &Panel) -> Option<El> {
    let c = &s.theme.c;
    let block = panel.block()?;
    let kinds = match (block.has_schematic, block.has_board) {
        (true, true) => "Schematic and layout",
        (true, false) => "Schematic",
        (false, true) => "Layout",
        (false, false) => "Empty",
    };
    let line = |value: &str| text(value.to_owned()).font(ty::LABEL).color(c.ink_muted).wrap();
    Some(
        col()
            .key("design-block-detail")
            .px(12.0)
            .py(8.0)
            .gap(2.0)
            .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
            .children((if s.ui.view == View::Board { block.has_board } else { block.has_schematic }).then(|| {
                el().key("design-block-preview")
                    .w_full()
                    .h(PREVIEW_H)
                    .mb(6.0)
                    .radius(radius::ROW)
                    .fill(c.well)
                    .clip_rounded(radius::ROW)
                    .children(panel.drawn.then(|| rune::effect(CANVAS_MARK + PREVIEW as u32).w_full().h_full()))
            }))
            .child(text(block.id.clone()).font(ty::LABEL_STRONG).color(c.ink).wrap())
            .children((!block.description.is_empty()).then(|| line(&block.description)))
            .children((!block.keywords.is_empty()).then(|| line(&format!("Keywords: {}", block.keywords))))
            .child(line(kinds)),
    )
}

fn button(s: &State, key: &str, label: &str, enabled: bool, press: impl Fn(&mut State) + 'static) -> El {
    sized_button(s, key, label, enabled, BUTTON_W, press)
}

fn sized_button(s: &State, key: &str, label: &str, enabled: bool, width: f32, press: impl Fn(&mut State) + 'static) -> El {
    let button = super::chrome::button_if(&s.theme.kit, format!("design-blocks-{key}"), label, super::chrome::Weight::Secondary, enabled).w(width);
    if enabled { button.on_press(move |s: &mut State| press(s)) } else { button.help(why_not(key)) }
}

fn why_not(key: &str) -> &'static str {
    match key {
        "place" | "place-sheet" => "Choose a design block that has a layout for this view.",
        "place-linked" | "save-linked" => "Select a group that is linked to a design block.",
        "save-selection" => "Select items on the canvas first.",
        "update-selection" => "Choose a design block and select items first.",
        _ => "Choose a design block first.",
    }
}

fn actions(s: &State, panel: &Panel) -> El {
    let chosen = panel.block().is_some();
    let on_board = s.ui.view == View::Board;
    let placeable = panel.block().is_some_and(|block| if on_board { block.has_board } else { block.has_schematic });
    let linked = linked_group(s).is_some();
    let selected = !s.shown_selection().is_empty();
    let pair = |left: El, right: El| row().gap(4.0).child(left).child(right);
    col()
        .key("design-block-actions")
        .padding(8.0)
        .gap(4.0)
        .border_sides([0.5, 0.0, 0.0, 0.0], s.theme.c.rule)
        .children(if on_board {
            vec![
                pair(button(s, "place", "Place", placeable, |s| place(s, false)), button(s, "place-linked", "Place linked", linked, place_linked)),
                pair(button(s, "save-board", "Save board", true, |s| save(s, "design_block.save_board")), button(s, "save-selection", "Save selection", selected, |s| save(s, "design_block.save_selection"))),
                sized_button(s, "update-board", "Update from board", chosen, WIDE_W, |s| update(s, "design_block.update_from_board")),
                sized_button(s, "update-selection", "Update from selection", chosen && selected, WIDE_W, |s| update(s, "design_block.update_from_selection")),
                sized_button(s, "save-linked", "Save group to its linked block", linked, WIDE_W, save_to_linked),
            ]
        } else {
            vec![
                pair(button(s, "place", "Place", placeable, |s| place(s, false)), button(s, "place-sheet", "Place as sheet", placeable, |s| place(s, true))),
                sized_button(s, "place-linked", "Place linked", linked, WIDE_W, place_linked),
                pair(button(s, "save-sheet", "Save sheet", true, |s| save(s, "design_block.save_sheet")), button(s, "save-selection", "Save selection", selected, |s| save(s, "design_block.save_selection"))),
                sized_button(s, "update-sheet", "Update from current sheet", chosen, WIDE_W, |s| update(s, "design_block.update_from_sheet")),
                sized_button(s, "update-selection", "Update from selection", chosen && selected, WIDE_W, |s| update(s, "design_block.update_from_selection")),
            ]
        })
        .child(pair(
            button(s, "properties", "Properties", chosen, properties),
            button(s, "delete", "Delete", chosen, |s| act_on_block(s, "design_block.delete")),
        ))
        .child(sized_button(s, "new-library", "New library", true, WIDE_W, |s| open_command(s, "design_block.create_library", &[])))
}

pub fn view(s: &State) -> Option<El> {
    let panel = s.design_blocks.as_ref()?;
    let c = &s.theme.c;
    let header = row()
        .h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .gap(2.0)
        .items_center()
        .child(text("Design Blocks").font(ty::LABEL_STRONG).color(c.ink))
        .child(text(panel.blocks.len().to_string()).font(ty::FIGURE).color(c.ink_muted).ml(6.0))
        .child(spacer())
        .child(
            icon_button(c, "design-blocks-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .label("Hide Design Blocks")
                .help("Hide Design Blocks")
                .on_press(|s: &mut State| s.run(Action::ToggleDesignBlocks)),
        );
    let filter = text_input(&panel.filter, ty::LABEL).color(c.ink)
        .key("design-blocks-filter")
        .label("Filter design blocks")
        .single_line()
        .min_w(0.0)
        .placeholder("Search design blocks", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.design_blocks.as_mut().expect("the panel is open while its input shows").filter));
    Some(
        surface(c)
            .key("design-blocks")
            .w(WIDTH)
            .clip_rounded(radius::PANEL)
            .child(face(col(), "design-blocks-face").child(header).child(col().px(8.0).pb(4.0).child(row().h(space::CONTROL - 8.0).px(8.0).items_center().radius(radius::ROW).fill(c.well).child(filter.grow(1.0)))).child(tree(s, panel)).children(detail(s, panel)).child(actions(s, panel))),
    )
}

pub fn scene(s: &mut State) {
    super::chooser::make_blocks(s);
    toggle(s);
    let first = s.design_blocks.as_ref().and_then(|panel| panel.blocks.first()).map(|block| block.id.clone());
    if let Some(id) = first {
        select(s, &id);
    }
}

pub fn properties_scene(s: &mut State) {
    scene(s);
    properties(s);
    for (name, value) in [("Manufacturer", "Acme"), ("Voltage", "5 V"), ("Package", "DIP")] {
        (crate::dialogs::pcb::DESIGN_BLOCK_PROPERTIES.buttons[0].press)(s);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("edit_name", name);
            form.fill("edit_value", value);
        }
        crate::shell::palette::form::changed(s, "edit_name");
    }
}

pub fn board_scene(s: &mut State) {
    super::chooser::make_blocks(s);
    s.set_view(View::Board);
    for (command, args) in [
        ("design_block.save_board", json!({ "library": "Blocks", "name": "Programmer", "description": "The whole programmer board", "keywords": "pic programmer", "overwrite": true })),
        ("design_block.save_board", json!({ "library": "Blocks", "name": "Sockets", "description": "The sockets of the programmer", "keywords": "socket connector", "overwrite": true })),
    ] {
        s.engine_call(kelvin_engine::core::Call { command: command.into(), args });
    }
    toggle(s);
    select(s, "Blocks:Programmer");
}

pub fn board_ghost_scene(s: &mut State) {
    board_scene(s);
    place(s, false);
    super::tools::move_board_block(s, [640.0, 420.0]);
}

#[cfg(test)]
mod tests {
    use kelvin_engine::core::Call;
    use serde_json::json;

    use super::{Panel, place, select};
    use crate::shell::keymap::Action;
    use crate::shell::palette::form;
    use crate::shell::{State, View, tools};

    fn project(name: &str) -> (std::path::PathBuf, State) {
        let dir = std::env::temp_dir().join(format!("kelvin-design-blocks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.kicad_pro"), "{}\n").unwrap();
        std::fs::write(
            dir.join("p.kicad_sch"),
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n",
        )
        .unwrap();
        std::fs::write(dir.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        (dir, s)
    }

    fn call(s: &mut State, command: &str, args: serde_json::Value) {
        s.engine_call(Call { command: command.into(), args });
    }

    fn names(panel: &Panel) -> Vec<String> {
        panel.shown().map(|block| block.name.clone()).collect()
    }

    #[test]
    fn the_panel_lists_the_blocks_searches_places_and_deletes() {
        let (dir, mut s) = project("the_panel_lists");
        call(&mut s, "design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "test" }));
        let root = s.engine.as_ref().unwrap().design().schematic().hierarchy[0].path.as_string();
        call(&mut s, "design_block.save_sheet", json!({ "sheet": root, "library": "Blocks", "name": "Amp", "description": "An amplifier", "keywords": "gain" }));
        call(&mut s, "design_block.save_sheet", json!({ "sheet": root, "library": "Blocks", "name": "Filter", "description": "A filter", "keywords": "lowpass" }));
        s.run(Action::ToggleDesignBlocks);
        let panel = s.design_blocks.as_ref().expect("the panel opens");
        assert_eq!(panel.libraries, ["Blocks"]);
        assert_eq!(names(panel), ["Amp", "Filter"]);
        s.design_blocks.as_mut().unwrap().filter = rune::TextEdit::new("lowpass");
        assert_eq!(names(s.design_blocks.as_ref().unwrap()), ["Filter"]);
        s.design_blocks.as_mut().unwrap().filter = rune::TextEdit::new("");
        select(&mut s, "Blocks:Amp");
        place(&mut s, false);
        assert!(s.tools.active.is_some(), "Place starts the block tool");
        tools::selection_tool(&mut s);
        super::act_on_block(&mut s, "design_block.delete");
        assert_eq!(s.palette.form.as_ref().map(|form| form.name), Some("design_block.delete"));
        form::apply(&mut s);
        assert_eq!(names(s.design_blocks.as_ref().unwrap()), ["Filter"]);
        assert!(s.design_blocks.as_ref().unwrap().selected.is_none());
        s.run(Action::ToggleDesignBlocks);
        assert!(s.design_blocks.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_properties_dialog_loads_the_block_edits_its_default_fields_and_refuses_a_duplicate_name() {
        let (dir, mut s) = project("the_properties");
        call(&mut s, "design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "test" }));
        let root = s.engine.as_ref().unwrap().design().schematic().hierarchy[0].path.as_string();
        call(&mut s, "design_block.save_sheet", json!({ "sheet": root, "library": "Blocks", "name": "Amp", "description": "An amplifier", "keywords": "gain", "fields": [["Gain", "10"]] }));
        s.run(Action::ToggleDesignBlocks);
        select(&mut s, "Blocks:Amp");
        super::properties(&mut s);
        let form = s.palette.form.as_ref().expect("the dialog opens");
        assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Design Block Properties"));
        let values = form.values();
        assert_eq!((values["name"].as_str(), values["keywords"].as_str(), values["rows"].as_str(), values["field_name_0"].as_str(), values["field_value_0"].as_str()), (Some("Amp"), Some("gain"), Some("1"), Some("Gain"), Some("10")));
        assert_eq!((values["edit_name"].as_str(), values["edit_value"].as_str()), (Some("Gain"), Some("10")), "the first field is chosen and its cells are edited");
        s.palette.form = None;
        crate::shell::palette::open_form(&mut s, "design_block.set_properties");
        let from_palette = s.palette.form.as_ref().expect("the palette opens the same dialog");
        assert_eq!((from_palette.dialog.map(|dialog| dialog.title), from_palette.values()["name"].as_str()), (Some("Design Block Properties"), Some("Amp")), "the palette command takes the chosen block of the panel");
        super::properties(&mut s);
        let press = |s: &mut State, label: &str| {
            let press = s.palette.form.as_ref().and_then(|form| form.dialog).and_then(|dialog| dialog.buttons.iter().find(|button| button.label == label)).expect("the button exists").press;
            press(s);
        };
        let edit = |s: &mut State, name: &'static str, value: &str| {
            s.palette.form.as_mut().unwrap().fill(name, value);
            form::changed(s, name);
        };
        press(&mut s, "Add Field");
        let form = s.palette.form.as_ref().unwrap();
        assert_eq!((form.values()["field_name_1"].as_str(), form.values()["edit_name"].as_str(), form.details.as_ref().and_then(|details| details.selected)), (Some("Untitled Field"), Some("Untitled Field"), Some(1)), "a new field is chosen");
        edit(&mut s, "edit_name", "Gain");
        assert!(matches!(s.palette.form.as_ref().unwrap().outcome, form::Outcome::Invalid), "a duplicate name is refused");
        edit(&mut s, "edit_name", "Supply");
        edit(&mut s, "edit_value", "5 V");
        press(&mut s, "Move Up");
        let values = s.palette.form.as_ref().unwrap().values();
        assert_eq!((values["field_name_0"].as_str(), values["field_name_1"].as_str(), values["edit_name"].as_str()), (Some("Supply"), Some("Gain"), Some("Supply")), "Move Up swaps the chosen row with the one above and keeps it chosen");
        press(&mut s, "Move Up");
        assert_eq!(s.palette.form.as_ref().unwrap().values()["field_name_0"].as_str(), Some("Supply"), "the first row stays first");
        press(&mut s, "Move Down");
        let values = s.palette.form.as_ref().unwrap().values();
        assert_eq!((values["field_name_0"].as_str(), values["field_name_1"].as_str()), (Some("Gain"), Some("Supply")));
        for _ in 0..20 {
            press(&mut s, "Add Field");
        }
        assert_eq!(s.palette.form.as_ref().unwrap().values()["rows"].as_str(), Some("22"), "more than 12 fields fit");
        s.palette.form.as_mut().unwrap().details.as_mut().unwrap().selected = Some(2);
        form::changed(&mut s, "details");
        for _ in 0..20 {
            press(&mut s, "Delete Field");
        }
        let form = s.palette.form.as_mut().unwrap();
        assert_eq!(form.values()["rows"].as_str(), Some("2"), "Delete Field removes the chosen row each time: {:?}", form.values()["rows"]);
        form.fill("keywords", "gain amplifier");
        form::check(&mut s);
        form::apply(&mut s);
        let info = s.engine.as_ref().unwrap().query("design_block.info", &json!({ "block": "Blocks:Amp" })).expect("the block is read");
        assert_eq!((info["keywords"].as_str(), info["fields"].clone()), (Some("gain amplifier"), json!([["Gain", "10"], ["Supply", "5 V"]])));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_panel_previews_the_selected_block_and_a_double_click_places_it() {
        let (dir, mut s) = project("the_panel_preview");
        let document = crate::shell::palette::form::sheet_of(&s).0.unwrap();
        call(&mut s, "symbol.place", json!({ "document": document, "lib_id": "Device:R", "at": [12_700_000, 12_700_000], "annotate": true }));
        call(&mut s, "design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "test" }));
        let root = s.engine.as_ref().unwrap().design().schematic().hierarchy[0].path.as_string();
        call(&mut s, "design_block.save_sheet", json!({ "sheet": root, "library": "Blocks", "name": "Amp", "description": "An amplifier", "keywords": "gain" }));
        s.run(Action::ToggleDesignBlocks);
        assert!(!s.design_blocks.as_ref().unwrap().drawn, "nothing is chosen, nothing is drawn");
        select(&mut s, "Blocks:Amp");
        assert!(s.design_blocks.as_ref().unwrap().drawn, "the chosen block has a preview in the panel");
        assert!(super::view(&s).is_some());
        assert!(s.tools.active.is_none());
        super::double_press(&mut s, "Blocks:Amp");
        assert!(s.tools.active.is_some(), "a double click starts the block tool");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_placed_block_enters_the_recently_used_group_without_a_duplicate_and_the_search_survives_the_panel() {
        let (dir, mut s) = project("the_recent");
        call(&mut s, "design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "test" }));
        let root = s.engine.as_ref().unwrap().design().schematic().hierarchy[0].path.as_string();
        for name in ["Amp", "Filter"] {
            call(&mut s, "design_block.save_sheet", json!({ "sheet": root, "library": "Blocks", "name": name, "description": "", "keywords": "" }));
        }
        s.run(Action::ToggleDesignBlocks);
        let recent = |s: &State| s.design_blocks.as_ref().unwrap().recent(&s.tools.design_block_history).iter().map(|block| block.id.clone()).collect::<Vec<_>>();
        assert!(recent(&s).is_empty(), "nothing is chosen yet, the group is not listed");
        for id in ["Blocks:Amp", "Blocks:Filter", "Blocks:Amp"] {
            super::double_press(&mut s, id);
            tools::selection_tool(&mut s);
        }
        assert_eq!(recent(&s), ["Blocks:Amp", "Blocks:Filter"], "the latest choice moves to the front");
        s.design_blocks.as_mut().unwrap().filter = rune::TextEdit::new("filt");
        assert_eq!(recent(&s), ["Blocks:Filter"], "the search applies to the group too");
        s.run(Action::ToggleDesignBlocks);
        s.run(Action::ToggleDesignBlocks);
        assert_eq!(s.design_blocks.as_ref().unwrap().filter.text, "filt", "the search string of the last panel comes back");
        s.tools.design_block_history = (0..12).map(|i| format!("Blocks:B{i}")).collect();
        super::double_press(&mut s, "Blocks:Amp");
        assert_eq!(s.tools.design_block_history.len(), 7, "the history keeps seven entries");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_board_panel_saves_the_board_places_a_copy_with_one_click_and_links_the_group() {
        let (dir, mut s) = project("the_board_panel");
        s.set_view(View::Board);
        call(&mut s, "design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "test" }));
        call(&mut s, "board.add_text", json!({ "layer": "F.SilkS", "at": [10_000_000, 10_000_000], "text": "BLOCK" }));
        call(&mut s, "design_block.save_board", json!({ "library": "Blocks", "name": "Corner" }));
        s.run(Action::ToggleDesignBlocks);
        let panel = s.design_blocks.as_ref().expect("the panel opens on the board");
        assert_eq!(names(panel), ["Corner"]);
        assert!(panel.blocks[0].has_board);
        select(&mut s, "Blocks:Corner");
        assert!(s.design_blocks.as_ref().unwrap().drawn, "the panel previews the layout of the block");
        place(&mut s, false);
        assert!(s.tools.active.is_some(), "Place starts the board tool");
        let texts = |s: &State| s.engine.as_ref().unwrap().design().pcb().drawings.len();
        let before = texts(&s);
        assert!(tools::overlay(&s).is_empty(), "the ghost waits for the pointer");
        tools::move_board_block(&mut s, [300.0, 300.0]);
        assert_eq!(tools::overlay(&s).len(), 1, "the boxes of the block follow the pointer");
        tools::place_board_block(&mut s, kelvin_engine::geom::V2::new(50_000_000, 40_000_000));
        assert!(s.tools.active.is_none(), "one click ends the tool");
        assert_eq!(texts(&s), before + 1, "the copy has the block's text");
        assert_eq!(s.selected.len(), 1, "the placed items are selected");
        assert!(!super::has_linked_group(&s), "the copy is not a linked group");
        s.run(Action::PlaceLinkedDesignBlock);
        assert!(s.tools.active.is_none(), "the keymap action does nothing without a linked group");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub fn recent_scene(s: &mut State) {
    super::chooser::make_blocks(s);
    toggle(s);
    let ids: Vec<String> = s.design_blocks.as_ref().map(|panel| panel.blocks.iter().map(|block| block.id.clone()).collect()).unwrap_or_default();
    s.tools.design_block_history = ids.iter().rev().take(2).cloned().collect();
    if let Some(id) = ids.first() {
        select(s, id);
    }
}
