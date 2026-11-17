// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/dialog_drc_rule_editor.cpp and common/dialogs/rule_editor_dialog_base.cpp: the DRC rule editor dialog, its tree buttons, Save, Close, and the rule file written through the engine.

mod draft;
pub mod scenes;
mod view;

use std::collections::BTreeMap;

use kelvin_engine::core::{Author, Call, Transaction};
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::drc::rule_editor::constraint_data::ConstraintData;
use kelvin_engine::pcb::drc::rule_editor::enums::{ConstraintName, Mode};
use kelvin_engine::pcb::drc::rule_editor::rule_loader::DrcRuleLoader;
use kelvin_engine::pcb::drc::rule_editor::rule_tree::{RuleTree, Target, TreeRow, is_read_only};
use rune::TextEdit;
use rune_kit::{Kit, PaletteFocus, PaletteSeed};
use serde_json::json;

pub use draft::{Draft, Fields, RowDraft, switch_time_domain};
pub use view::view;

use crate::shell::State;
use crate::shell::model::Units;
use crate::theme::{Colors, motion, radius, text as ty};

pub const TITLE: &str = "Design Rule Editor";
const LABEL: &str = "Edit design rules";

/// What the dialog asks before it acts: KiCad's delete confirmation and its unsaved-changes question.
pub enum Prompt {
    Delete(usize),
    Unsaved(Vec<String>),
}

pub struct RuleEditor {
    pub tree: RuleTree,
    pub rows: Vec<TreeRow>,
    pub selected: Option<Target>,
    pub drafts: BTreeMap<usize, Draft>,
    pub filter: TextEdit,
    pub fault: Option<String>,
    pub prompt: Option<Prompt>,
    pub menu: Option<String>,
    pub merged: Vec<String>,
    pub file: String,
    pub units: EdaUnits,
    pub kit: Kit,
}

fn kit(c: &Colors) -> Kit {
    let mut kit = Kit::from_palette_focus(PaletteSeed { bg: c.raised, fg: c.ink, accent: c.accent }, PaletteFocus::Accent);
    kit.c.submit_fg = c.accent_ink;
    kit.c.submit_icon = c.accent_ink;
    kit.c.text_muted = c.ink_muted;
    kit.c.icon_muted = c.ink_muted;
    kit.radius = rune_kit::Radius { xs: radius::KEYCAP, sm: radius::TIP, md: radius::ROW, lg: radius::PANEL, xl: radius::SHEET };
    kit.motion = rune_kit::Motion { control: motion::FAST, overlay: motion::MODERATE, disclosure: motion::MODERATE };
    kit.ty.ui = ty::BODY;
    kit.ty.ui_medium = ty::BODY_STRONG;
    kit.ty.ui_compact = ty::BODY;
    kit.ty.small = ty::MICRO;
    kit.ty.small_medium = ty::MICRO;
    kit.ty.text_small = ty::LABEL;
    kit.ty.text_small_medium = ty::LABEL_STRONG;
    kit.ty.mono = ty::MONO;
    kit
}

pub fn editor(s: &mut State) -> &mut RuleEditor {
    s.rule_editor.as_mut().expect("the rule editor is open")
}

pub fn draft_mut(s: &mut State) -> &mut Draft {
    let e = editor(s);
    let Some(Target::Rule(id)) = e.selected else { panic!("a rule is selected") };
    e.drafts.get_mut(&id).expect("the selected rule has a draft")
}

/// `SetModified` for the selected rule.
pub fn edited(s: &mut State) {
    let e = editor(s);
    e.fault = None;
    if let Some(Target::Rule(id)) = e.selected
        && let Some(draft) = e.drafts.get_mut(&id)
    {
        draft.edited = true;
    }
}

fn board(s: &State) -> Option<&Board> {
    s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).map(|(_, board)| board)
}

impl RuleEditor {
    pub fn refresh_rows(&mut self) {
        self.rows = self.tree.rows(&self.filter.text);
        self.merged = self.tree.merged_names();
    }

    pub fn draft(&self) -> Option<&Draft> {
        match self.selected {
            Some(Target::Rule(id)) => self.drafts.get(&id),
            _ => None,
        }
    }

    /// Whether anything waits for Save: an edited panel or a new rule.
    pub fn modified(&self) -> bool {
        self.drafts.values().any(|draft| draft.edited) || self.tree.rules.iter().any(|(_, rule)| rule.data.base.is_new)
    }

    /// The rules with changes that Save has not taken: KiCad's `collectModifiedRules` for this dialog.
    fn unsaved(&self) -> Vec<String> {
        self.tree
            .rules
            .iter()
            .filter(|(id, rule)| rule.data.base.is_new || self.drafts.get(id).is_some_and(|draft| draft.edited))
            .map(|(id, rule)| self.drafts.get(id).map_or_else(|| rule.data.base.rule_name.clone(), |draft| draft.name.text.clone()))
            .collect()
    }
}

/// The constraint node title of a panel, as the rule panel's header and the group table show it.
pub fn node_title(tree: &RuleTree, panel: ConstraintName) -> &'static str {
    tree.node_of(panel).map_or("", |node| node.name)
}

impl State {
    /// `PCB_ACTIONS::drcRuleEditor`: the dialog on the rules file of the open board.
    pub fn open_rule_editor(&mut self) {
        let Some(engine) = &self.engine else {
            self.toast(TITLE, "Open a project first.", false);
            return;
        };
        let rules = match engine.query("drc_rules", &json!({})) {
            Ok(rules) => rules,
            Err(error) => {
                self.toast(TITLE, error.to_string(), false);
                return;
            }
        };
        let text = rules["text"].as_str().unwrap_or_default();
        let tree = RuleTree::load(DrcRuleLoader::new().load_with(text, Mode::Kelvin), Mode::Kelvin);
        let units = match self.doc.cursor.units {
            Units::Mm => EdaUnits::Mm,
            Units::Mil => EdaUnits::Mils,
        };
        let mut editor = RuleEditor {
            tree,
            rows: Vec::new(),
            selected: None,
            drafts: BTreeMap::new(),
            filter: TextEdit::new(""),
            fault: None,
            prompt: None,
            menu: None,
            merged: Vec::new(),
            file: rules["file"].as_str().unwrap_or_default().to_string(),
            units,
            kit: kit(&self.theme.c),
        };
        editor.refresh_rows();
        self.ui.palette_open = false;
        self.rule_editor = Some(editor);
    }

    /// `RuleTreeItemSelectionChanged`: a rule opens its panel; a category or a constraint shows its rules.
    pub fn select_rule_target(&mut self, target: Option<Target>) {
        let Some(board) = board(self).cloned() else { return };
        let e = editor(self);
        e.selected = target;
        e.fault = None;
        e.menu = None;
        if let Some(Target::Rule(id)) = target
            && !e.drafts.contains_key(&id)
            && let Some(rule) = e.tree.rule(id)
        {
            let title = node_title(&e.tree, rule.panel_type);
            let draft = Draft::load(id, rule.panel_type, title, &rule.data, &board, e.units, is_read_only(rule.panel_type));
            e.drafts.insert(id, draft);
        }
    }

    /// `AddNewRule`: a new rule under the selected constraint, or beside the selected rule.
    pub fn add_rule(&mut self) {
        let e = editor(self);
        let panel = match e.selected {
            Some(Target::Node(node)) => node.panel,
            Some(Target::Rule(id)) => e.tree.rule(id).map(|rule| rule.panel_type),
            None => None,
        };
        let Some(panel) = panel.filter(|&panel| !is_read_only(panel)) else { return };
        let id = e.tree.add_rule(panel, None);
        e.refresh_rows();
        self.select_rule_target(Some(Target::Rule(id)));
    }

    /// `DuplicateRule`.
    pub fn duplicate_rule(&mut self) {
        let e = editor(self);
        let Some(Target::Rule(id)) = e.selected else { return };
        if e.tree.rule(id).is_some_and(|rule| is_read_only(rule.panel_type)) {
            return;
        }
        let Some(new_id) = e.tree.duplicate(id) else { return };
        e.refresh_rows();
        self.select_rule_target(Some(Target::Rule(new_id)));
    }

    /// `RemoveRule`: a rule that was saved asks first.
    pub fn remove_rule(&mut self) {
        let e = editor(self);
        let Some(Target::Rule(id)) = e.selected else { return };
        if e.tree.rule(id).is_some_and(|rule| !rule.data.base.is_new) {
            e.prompt = Some(Prompt::Delete(id));
        } else {
            self.delete_rule(id);
        }
    }

    /// The confirmed delete: the rule leaves the tree and the file.
    pub fn delete_rule(&mut self, id: usize) {
        let e = editor(self);
        e.prompt = None;
        e.tree.remove(id);
        e.drafts.remove(&id);
        if e.selected == Some(Target::Rule(id)) {
            e.selected = None;
        }
        e.refresh_rows();
        self.write_rules();
    }

    /// The Save button: `onSaveButtonClicked`, then `saveRule`.
    pub fn save_rule(&mut self) {
        let Some(board) = board(self).cloned() else { return };
        let e = editor(self);
        let Some(Target::Rule(id)) = e.selected else { return };
        let (Some(draft), Some(rule)) = (e.drafts.get(&id), e.tree.rule(id)) else { return };
        if draft.read_only {
            return;
        }
        let unique = e.tree.validate_rule_name(id, &draft.name.text);
        if let Some(message) = draft.validate(unique, &rule.data, &board, e.units) {
            e.fault = Some(message);
            return;
        }
        let draft = e.drafts.remove(&id).expect("the draft is there");
        let units = e.units;
        let rule = e.tree.rule_mut(id).expect("the rule is there");
        apply_draft(&draft, &mut rule.data, &board, units);
        let title = draft.title.clone();
        let fresh = Draft::load(id, rule.panel_type, &title, &rule.data, &board, units, false);
        e.drafts.insert(id, fresh);
        e.refresh_rows();
        self.write_rules();
    }

    /// `SaveRulesToFile`: the saver's text as one engine transaction. The engine writes the file on save.
    fn write_rules(&mut self) {
        let text = {
            let Some(board) = board(self) else { return };
            self.rule_editor.as_ref().expect("the rule editor is open").tree.text(Some(board))
        };
        let Some(engine) = self.engine.as_mut() else { return };
        let call = Call { command: "drc_rules.set".into(), args: json!({ "text": text }) };
        match engine.apply(Transaction { label: LABEL.into(), author: Author::Human, calls: vec![call] }) {
            Ok(applied) if applied.diff.is_empty() => {}
            Ok(_) => {
                self.refresh(false);
                let file = editor(self).file.clone();
                self.toast(LABEL, format!("{file} changes when you save."), true);
            }
            Err(error) => editor(self).fault = Some(error.error.to_string()),
        }
    }

    /// Close: `OnCancel`. A new rule's panel cancels the rule; unsaved changes ask first.
    pub fn close_rule_editor(&mut self) {
        let e = editor(self);
        if let Some(Target::Rule(id)) = e.selected
            && e.tree.rule(id).is_some_and(|rule| rule.data.base.is_new)
        {
            e.tree.remove(id);
            e.drafts.remove(&id);
            e.selected = None;
            e.refresh_rows();
            return;
        }
        let unsaved = e.unsaved();
        if unsaved.is_empty() {
            self.rule_editor = None;
        } else {
            e.prompt = Some(Prompt::Unsaved(unsaved));
        }
    }

    /// The answer to "Save Changes?": Yes checks every changed rule and saves them, No closes without them.
    pub fn answer_unsaved(&mut self, save: bool) {
        if !save {
            self.rule_editor = None;
            return;
        }
        let Some(board) = board(self).cloned() else { return };
        let e = editor(self);
        e.prompt = None;
        let mut tree = e.tree.clone();
        for (id, draft) in e.drafts.iter().filter(|(_, draft)| draft.edited && !draft.read_only) {
            if let Some(rule) = tree.rule_mut(*id) {
                apply_draft(draft, &mut rule.data, &board, e.units);
            }
        }
        let errors = tree.validate_all_rules();
        let failed = tree.rules.iter().find(|(_, rule)| errors.contains_key(&rule.data.base.rule_name)).map(|(id, rule)| (*id, rule.data.base.rule_name.clone()));
        if let Some((id, name)) = failed {
            let message = format!("Cannot save due to validation errors in rule '{name}':\n\n{}", errors[&name]);
            self.select_rule_target(Some(Target::Rule(id)));
            editor(self).fault = Some(message);
            return;
        }
        e.tree = tree;
        self.write_rules();
        self.rule_editor = None;
    }
}

/// `UpdateRuleTypeTreeItemData`: the panel's values into the rule, which is then neither new nor as loaded.
fn apply_draft(draft: &Draft, data: &mut ConstraintData, board: &Board, units: EdaUnits) {
    draft.apply(data, board, units);
    data.base.is_new = false;
    data.base.was_edited = true;
}
