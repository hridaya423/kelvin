// Port of KiCad 10.0.8 eeschema/sch_group.cpp (getClosestGroup, getNestedGroup, TopLevelGroup, WithinScope),
// eeschema/tools/sch_selection_tool.cpp (EnterGroup, ExitGroup and the group part of FilterCollectorForHierarchy) and
// common/tool/group_tool.cpp (EnterGroup, LeaveGroup), over the items of one sheet.

use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::group::Group;
use kelvin_engine::sch::screen::{SchItem, Screen};

use super::tools::board;
use super::{State, View};

#[derive(Clone, Default)]
pub struct Groups {
    parent: HashMap<Kiid, Kiid>,
    members: HashMap<Kiid, Vec<Kiid>>,
    pub boxes: HashMap<Kiid, (V2, V2)>,
}

impl Groups {
    pub fn of(screen: &Screen) -> Groups {
        let mut groups = Groups::default();
        for item in &screen.items {
            let SchItem::Group(group) = item else { continue };
            for member in &group.members {
                groups.parent.insert(*member, group.uuid);
            }
            groups.members.insert(group.uuid, group.members.clone());
        }
        groups
    }

    pub fn of_board(board: &Board) -> Groups {
        let mut groups = Groups::default();
        for group in board.groups.iter().chain(board.footprints.iter().flat_map(|footprint| footprint.groups.iter())) {
            for member in &group.members {
                groups.parent.insert(*member, group.uuid);
            }
            groups.members.insert(group.uuid, group.members.clone());
        }
        groups
    }

    pub fn is_group(&self, id: Kiid) -> bool {
        self.members.contains_key(&id)
    }

    pub fn parent(&self, id: Kiid) -> Option<Kiid> {
        self.parent.get(&id).copied()
    }

    pub fn members(&self, group: Kiid) -> &[Kiid] {
        self.members.get(&group).map_or(&[], Vec::as_slice)
    }

    pub fn descendants(&self, group: Kiid) -> Vec<Kiid> {
        let mut out = Vec::new();
        let mut seen = HashSet::from([group]);
        let mut pending = vec![group];
        while let Some(next) = pending.pop() {
            for &member in self.members(next) {
                if !seen.insert(member) {
                    continue;
                }
                if self.is_group(member) {
                    pending.push(member);
                } else {
                    out.push(member);
                }
            }
        }
        out
    }

    pub fn top_level(&self, id: Kiid, scope: Option<Kiid>) -> Option<Kiid> {
        let mut group = self.parent(id)?;
        if Some(group) == scope {
            return None;
        }
        for _ in 0..self.members.len() {
            match self.parent(group) {
                Some(up) if Some(up) != scope => group = up,
                _ => break,
            }
        }
        Some(group)
    }

    pub fn within_scope(&self, id: Kiid, scope: Kiid) -> bool {
        self.parent(id) == Some(scope) || self.top_level(id, Some(scope)).is_some_and(|nested| self.parent(nested) == Some(scope))
    }

    pub fn promote(&self, id: Kiid, entered: Option<Kiid>) -> Option<Kiid> {
        if entered.is_some_and(|scope| !self.within_scope(id, scope)) {
            return None;
        }
        Some(self.top_level(id, entered).unwrap_or(id))
    }
}

pub fn board_group_item(board: &Board, id: Kiid) -> Option<ItemId> {
    if let Some(at) = board.groups.iter().position(|group| group.uuid == id) {
        return Some(ItemId::Group(at as u32));
    }
    board.footprints.iter().enumerate().find_map(|(footprint, fp)| fp.groups.iter().position(|group| group.uuid == id).map(|group| ItemId::FpGroup { footprint: footprint as u32, group: group as u32 }))
}

fn board_group(board: &Board, id: Kiid) -> Option<&Group> {
    board.groups.iter().chain(board.footprints.iter().flat_map(|footprint| footprint.groups.iter())).find(|group| group.uuid == id)
}

impl State {
    fn board_editing(&self) -> bool {
        matches!(self.ui.view, View::Board | View::Footprint)
    }

    pub fn selected_group(&self) -> Option<Kiid> {
        if self.board_editing() {
            let host = board::host(self)?;
            let groups = Groups::of_board(host.board);
            return match self.shown_selection().as_slice() {
                [id] if groups.is_group(*id) => Some(*id),
                _ => None,
            };
        }
        let sheets = self.sheets.as_ref()?;
        match self.shown_selection().as_slice() {
            [id] if sheets.groups.is_group(*id) => Some(*id),
            _ => None,
        }
    }

    pub fn enter_group(&mut self) {
        let Some(group) = self.selected_group() else { return };
        if self.board_editing() {
            let members: HashSet<Kiid> = board::host(self).and_then(|host| board_group(host.board, group).map(|found| found.members.iter().copied().collect())).unwrap_or_default();
            self.tools.select.entered = Some(group);
            self.set_selection(members);
            return;
        }
        let Some(sheets) = self.sheets.as_mut() else { return };
        sheets.entered = Some(group);
        let members: HashSet<Kiid> = sheets.groups.members(group).iter().copied().collect();
        self.set_selection(members);
    }

    pub fn leave_group(&mut self, select_group: bool) {
        let entered = if self.board_editing() { self.tools.select.entered.take() } else { self.sheets.as_mut().and_then(|sheets| sheets.entered.take()) };
        let Some(group) = entered else { return };
        self.set_selection(if select_group { HashSet::from([group]) } else { HashSet::new() });
    }

    pub fn entered_group(&self) -> Option<Kiid> {
        if self.board_editing() {
            let entered = self.tools.select.entered?;
            return board::host(self).filter(|host| Groups::of_board(host.board).is_group(entered)).map(|_| entered);
        }
        self.sheets.as_ref()?.entered
    }

    pub fn entered_group_name(&self) -> Option<String> {
        let group = self.entered_group()?;
        if self.board_editing() {
            return board::host(self).and_then(|host| board_group(host.board, group).map(|found| found.name.clone()));
        }
        let schematic = self.engine.as_ref()?.design().schematic.as_ref()?;
        let screen = self.sheets.as_ref()?.screen(schematic);
        screen.items.iter().find_map(|item| match item {
            SchItem::Group(found) if found.uuid == group => Some(found.name.clone()),
            _ => None,
        })
    }
}

pub(super) fn scene(s: &mut State, inner: bool, entered: bool) {
    s.set_view(View::Schematic);
    let Some(sheets) = s.sheets.as_ref() else { return };
    let mut groups: Vec<Kiid> = sheets.groups.members.keys().copied().filter(|&id| sheets.groups.parent(id).is_some() == inner).collect();
    groups.sort_by_key(|id| id.to_string());
    let Some(&group) = groups.first() else { return };
    s.set_selection(HashSet::from([group]));
    if entered {
        s.enter_group();
    }
    s.zoom_to_selection(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> Kiid {
        Kiid::from_name(&n.to_string())
    }

    fn nested() -> Groups {
        let mut groups = Groups::default();
        for (group, members) in [(10, vec![id(11), id(1)]), (11, vec![id(2), id(3)])] {
            for member in &members {
                groups.parent.insert(*member, id(group));
            }
            groups.members.insert(id(group), members);
        }
        groups
    }

    #[test]
    fn group_promote_cases() {
        let cases: &[(&str, fn())] = &[
            ("a_click_takes_the_outermost_group_that_is_not_entered", || {
        let groups = nested();
        assert_eq!(groups.promote(id(2), None), Some(id(10)));
        assert_eq!(groups.promote(id(1), None), Some(id(10)));
        assert_eq!(groups.promote(id(11), None), Some(id(10)));
        assert_eq!(groups.promote(id(4), None), Some(id(4)));
        assert_eq!(groups.promote(id(2), Some(id(10))), Some(id(11)));
        assert_eq!(groups.promote(id(1), Some(id(10))), Some(id(1)));
        assert_eq!(groups.promote(id(2), Some(id(11))), Some(id(2)));
    }),
            ("an_entered_group_keeps_out_what_lies_outside_it", || {
        let groups = nested();
        assert_eq!(groups.promote(id(4), Some(id(10))), None);
        assert_eq!(groups.promote(id(1), Some(id(11))), None);
        assert_eq!(groups.promote(id(10), Some(id(10))), None);
    }),
        ];
        for (label, case) in cases {
            if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(*case)) {
                let message = if let Some(text) = payload.downcast_ref::<String>() {
                    text.clone()
                } else if let Some(text) = payload.downcast_ref::<&str>() {
                    (*text).to_owned()
                } else {
                    String::new()
                };
                panic!("{label}: {message}");
            }
        }
    }

    #[test]
    fn a_group_lists_the_members_of_its_member_groups() {
        let mut found = nested().descendants(id(10));
        found.sort_by_key(|id| id.to_string());
        assert_eq!(found, vec![id(1), id(2), id(3)]);
    }
}
