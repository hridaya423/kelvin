// Port of KiCad 10.0.8 eeschema/dialogs/panel_setup_buses.cpp.

use kelvin_engine::core::setup::check_bus_aliases;
use rune::{Color, El, Icon, TextEdit, col, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};
use serde_json::{Value, json};

use super::fields::input;
use super::{Body, Fault, body_mut};
use crate::shell::{State, icons};
use crate::theme::{Colors, radius, text as ty};

const NAME_W: f32 = 260.0;
const BAND: f32 = 6.0;
const ROW_W: f32 = NAME_W + 2.0 * BAND;

struct Alias {
    name: TextEdit,
    members: Vec<TextEdit>,
}

pub struct Draft {
    aliases: Vec<Alias>,
    selected: Option<usize>,
    member: Option<usize>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Buses(d) => d,
        _ => unreachable!("the current page is Bus Alias Definitions"),
    }
}

fn head(c: &Colors, label: &'static str) -> El {
    row().px(BAND).child(text(label).font(ty::MICRO).color(c.ink_muted).pl(10.0))
}

fn line(key: String, selected: bool, c: &Colors, field: El, press: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .w(ROW_W)
        .px(BAND)
        .py(3.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.active } else { Color::TRANSPARENT })
        .on_press(press)
        .child(field)
}

fn button(k: &Kit, glyph: &'static Icon, label: &'static str, enabled: bool, press: fn(&mut Draft)) -> El {
    IconButton::new(glyph).variant(IconButtonVariant::Ghost).label(label).disabled(!enabled).on_press(move |s: &mut State| press(draft(s))).build(k)
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let aliases: Vec<Alias> = value["aliases"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|alias| Alias {
                name: TextEdit::new(alias["name"].as_str().unwrap_or_default()),
                members: alias["members"].as_array().into_iter().flatten().map(|m| TextEdit::new(m.as_str().unwrap_or_default())).collect(),
            })
            .collect();
        let selected = (!aliases.is_empty()).then_some(0);
        let member = aliases.first().filter(|a| !a.members.is_empty()).map(|_| 0);
        Draft { aliases, selected, member }
    }

    pub fn args(&self) -> Result<Value, (String, String)> {
        let names: Vec<&str> = self.aliases.iter().map(|a| a.name.text.as_str()).collect();
        check_bus_aliases(&names).map_err(|(row, message)| (format!("aliases[{row}].name"), message))?;
        let aliases: Vec<Value> =
            self.aliases.iter().map(|a| json!({ "name": a.name.text, "members": a.members.iter().map(|m| m.text.as_str()).collect::<Vec<_>>() })).collect();
        Ok(json!({ "aliases": aliases }))
    }

    fn current(&self) -> Option<usize> {
        self.selected.filter(|&i| i < self.aliases.len())
    }

    pub fn view(&self, s: &State, k: &Kit, fault: Option<&Fault>) -> El {
        let c = &s.theme.c;
        let invalid = |key: &str| fault.is_some_and(|f| f.field == key);
        let names = self.aliases.iter().enumerate().map(|(i, alias)| {
            let key = format!("aliases[{i}].name");
            let field = input(k, &alias.name, key.clone(), invalid(&key), NAME_W, move |s: &mut State| {
                let d = draft(s);
                select(d, i);
                &mut d.aliases[i].name
            });
            line(format!("bus-alias-{i}"), self.selected == Some(i), c, field, move |s: &mut State| select(draft(s), i))
        });
        let at = self.current();
        let left = col()
            .gap(8.0)
            .child(text("Bus Definitions").font(ty::LABEL_STRONG).color(c.ink))
            .children((!self.aliases.is_empty()).then(|| head(c, "Alias")))
            .children(names)
            .children(self.aliases.is_empty().then(|| text("The project has no bus aliases.").font(ty::BODY).color(c.ink_muted)))
            .child(row().pt(4.0).gap(4.0).child(button(k, &icons::ADD, "Add Alias", true, add_alias)).child(button(k, &icons::REMOVE, "Delete Alias", at.is_some(), delete_alias)));
        let right = at.map(|a| {
            let alias = &self.aliases[a];
            let members = alias.members.iter().enumerate().map(|(i, member)| {
                let key = format!("aliases[{a}].members[{i}]");
                let field = input(k, member, key, false, NAME_W, move |s: &mut State| {
                    let d = draft(s);
                    d.member = Some(i);
                    &mut d.aliases[a].members[i]
                });
                line(format!("bus-member-{a}-{i}"), self.member == Some(i), c, field, move |s: &mut State| draft(s).member = Some(i))
            });
            let chosen = self.member.is_some_and(|i| i < alias.members.len());
            col()
                .gap(8.0)
                .child(text(format!("Members of '{}'", alias.name.text)).font(ty::LABEL_STRONG).color(c.ink).max_lines(1).truncate())
                .children((!alias.members.is_empty()).then(|| head(c, "Net or Nested Bus Name")))
                .children(members)
                .child(row().pt(4.0).gap(4.0).child(button(k, &icons::ADD, "Add Member", true, add_member)).child(button(k, &icons::REMOVE, "Remove Member", chosen, remove_member)))
        });
        row().gap(32.0).items_start().child(left.w(ROW_W)).children(right.map(|r| r.w(ROW_W)))
    }
}

/// `OnUpdateUI`: the members grid follows the alias row that has the cursor.
fn select(d: &mut Draft, i: usize) {
    if d.selected != Some(i) {
        d.selected = Some(i);
        d.member = (!d.aliases[i].members.is_empty()).then_some(0);
    }
}

/// `OnAddAlias`: a new alias without a name at the end.
fn add_alias(d: &mut Draft) {
    d.aliases.push(Alias { name: TextEdit::new(""), members: Vec::new() });
    select(d, d.aliases.len() - 1);
}

/// `OnDeleteAlias`: the cursor stays at the row's index, or moves to the row above at the end.
fn delete_alias(d: &mut Draft) {
    if let Some(i) = d.current() {
        d.aliases.remove(i);
        d.selected = None;
        if !d.aliases.is_empty() {
            select(d, i.min(d.aliases.len() - 1));
        }
    }
}

fn add_member(d: &mut Draft) {
    if let Some(a) = d.current() {
        d.aliases[a].members.push(TextEdit::new(""));
        d.member = Some(d.aliases[a].members.len() - 1);
    }
}

fn remove_member(d: &mut Draft) {
    if let (Some(a), Some(i)) = (d.current(), d.member) {
        let members = &mut d.aliases[a].members;
        if i < members.len() {
            members.remove(i);
            d.member = if members.is_empty() { None } else { Some(i.min(members.len() - 1)) };
        }
    }
}

pub(super) fn scene(s: &mut State) {
    let d = draft(s);
    for (name, members) in [("ADDR", ["A0", "A1", "A2"]), ("DATA", ["D0", "D1", "D2"])] {
        d.aliases.push(Alias { name: TextEdit::new(name), members: members.iter().map(|m| TextEdit::new(*m)).collect() });
    }
    select(d, 1);
    d.member = Some(2);
}
