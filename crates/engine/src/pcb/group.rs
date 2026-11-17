// Port of KiCad 10.0.8 pcbnew/pcb_group.cpp and common/eda_group.cpp, with parseGROUP and resolveGroups from pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp and format( const PCB_GROUP* ) of pcb_io_kicad_sexpr.cpp.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::kiid::Kiid;

use super::footprint::LibId;
use super::generator::Generator;
use super::layer::Lset;
use super::lexer::{Result, Tok};
use super::out::{quote, Out};
use super::parser::Parser;
use super::sort::stable_sort_by_less;

/// A group. Before `resolve_groups`, `members` holds the uuids the file lists; after it, the items that joined.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub uuid: Kiid,
    pub locked: bool,
    pub lib_id: Option<String>,
    pub members: Vec<Kiid>,
}

impl Group {
    /// `PCB_GROUP::GetLayerSet`: the union of the members' layer sets.
    pub fn layer_set(&self, items: &HashMap<Kiid, Lset>, groups: &HashMap<Kiid, &Group>, depth: usize) -> Lset {
        let mut layers = Lset::EMPTY;
        for member in &self.members {
            if let Some(group) = groups.get(member).filter(|_| depth < groups.len()) {
                layers = layers.or(group.layer_set(items, groups, depth + 1));
            } else if let Some(set) = items.get(member) {
                layers = layers.or(*set);
            }
        }
        layers
    }
}

impl super::board::Board {
    /// The items for which the parent-group part of `BOARD_ITEM::IsLocked` holds: every member, at any depth, of a
    /// locked group or tuning pattern of the board or of a footprint. KiCad's writer prints `IsLocked()`, so it
    /// saves these items locked.
    pub fn group_locked_items(&self) -> HashSet<Kiid> {
        let owners = self.groups.iter().map(|group| (group.uuid, group.locked, &group.members));
        let owners = owners.chain(self.generators.iter().map(|generator| (generator.uuid, generator.locked, &generator.members)));
        let footprint_groups = self.footprints.iter().flat_map(|footprint| &footprint.groups);
        let owners: Vec<(Kiid, bool, &Vec<Kiid>)> =
            owners.chain(footprint_groups.map(|group| (group.uuid, group.locked, &group.members))).collect();
        let mut locked = HashSet::new();
        loop {
            let before = locked.len();
            for (uuid, own, members) in &owners {
                if *own || locked.contains(uuid) {
                    locked.extend(members.iter().copied());
                }
            }
            if locked.len() == before {
                return locked;
            }
        }
    }
}

/// `resolveGroups` for the groups and generators of one owner, groups first. `scope` holds the uuids of the owner's
/// other items. An item joins one group: a later group takes it from an earlier one, as `EDA_GROUP::AddItem` does.
pub fn resolve_groups(groups: &mut [Group], generators: &mut [Generator], scope: &HashSet<Kiid>) {
    let mut entries: Vec<(Kiid, &mut Vec<Kiid>)> = groups
        .iter_mut()
        .map(|group| (group.uuid, &mut group.members))
        .chain(generators.iter_mut().map(|generator| (generator.uuid, &mut generator.members)))
        .collect();
    let mut group_index: HashMap<Kiid, usize> = HashMap::new();
    for (index, (uuid, _)) in entries.iter().enumerate() {
        group_index.entry(*uuid).or_insert(index);
    }
    let listed: Vec<Vec<Kiid>> = entries.iter_mut().map(|(_, members)| std::mem::take(*members)).collect();
    let mut joined: Vec<BTreeSet<Kiid>> = vec![BTreeSet::new(); entries.len()];
    let mut owner: HashMap<Kiid, usize> = HashMap::new();
    for (index, members) in listed.iter().enumerate() {
        let target = group_index[&entries[index].0];
        let target_uuid = entries[target].0;
        for member in members {
            let member_group = group_index.get(member).copied();
            if member_group.is_none() && !scope.contains(member) {
                continue;
            }
            if *member == target_uuid || member_group.is_some_and(|g| joined[g].contains(&target_uuid)) {
                continue;
            }
            if let Some(previous) = owner.insert(*member, target) {
                joined[previous].remove(member);
            }
            joined[target].insert(*member);
        }
    }
    for ((_, slot), members) in entries.iter_mut().zip(joined) {
        **slot = members.into_iter().collect();
    }
}

impl Parser<'_> {
    /// `parseGROUP`: the current token is `group`.
    pub fn parse_group(&mut self) -> Result<Group> {
        let mut group = Group { name: String::new(), uuid: Kiid::random(), locked: false, lib_id: None, members: Vec::new() };
        let mut tok = self.next()?;
        while tok != Tok::Left {
            if tok == Tok::String {
                group.name = self.text();
            } else if self.is("locked") {
                group.locked = true;
            } else {
                return Err(self.lx.expecting("group name or locked"));
            }
            tok = self.next()?;
        }
        while tok != Tok::Right {
            if tok != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            let key = self.text();
            match key.as_str() {
                "id" | "uuid" => group.uuid = self.parse_uuid()?,
                "lib_id" => {
                    let tok = self.next()?;
                    if !super::lexer::Lexer::is_symbol(tok) && tok != Tok::Number {
                        return Err(self.lx.expecting("symbol|number"));
                    }
                    let name = self.text().replace("{slash}", "/");
                    let lib_id = LibId::parse(&name);
                    if lib_id.format() != name {
                        return Err(self.lx.error(format!("Group library link {name} contains an invalid character")));
                    }
                    if !lib_id.library.is_empty() && !lib_id.item.is_empty() {
                        group.lib_id = Some(name);
                    }
                    self.need_right()?;
                }
                "locked" => {
                    group.locked = self.parse_bool()?;
                    self.need_right()?;
                }
                "members" => {
                    while self.next()? != Tok::Right {
                        group.members.push(self.cur_str_to_kiid());
                    }
                }
                _ => return Err(self.lx.expecting("uuid, locked, lib_id, or members")),
            }
            tok = self.next()?;
        }
        Ok(group)
    }
}

/// `BOARD_ITEM::ptr_cmp` for groups. Equal keys keep file order, where KiCad compares pointers.
fn ptr_cmp_groups(a: &(&Group, Lset), b: &(&Group, Lset)) -> bool {
    if a.1 != b.1 {
        return a.1.seq() < b.1.seq();
    }
    a.0.uuid < b.0.uuid
}

impl Out<'_> {
    /// Writes an owner's groups in `ptr_cmp` order. `items` gives the layer sets of the owner's other items.
    pub fn format_groups(&mut self, groups: &[Group], items: &HashMap<Kiid, Lset>) {
        let by_uuid: HashMap<Kiid, &Group> = groups.iter().map(|group| (group.uuid, group)).collect();
        let mut sorted: Vec<(&Group, Lset)> = groups.iter().map(|group| (group, group.layer_set(items, &by_uuid, 0))).collect();
        stable_sort_by_less(&mut sorted, &ptr_cmp_groups);
        for (group, _) in sorted {
            self.format_group(group);
        }
    }

    /// `format( const PCB_GROUP* )`. A group with no members is not written.
    fn format_group(&mut self, group: &Group) {
        if group.members.is_empty() {
            return;
        }
        self.print(&format!("(group {}", quote(&group.name)));
        self.format_uuid(&group.uuid);
        if group.locked || self.group_locked.contains(&group.uuid) {
            self.format_bool("locked", true);
        }
        if let Some(lib_id) = &group.lib_id {
            self.print(&format!("(lib_id \"{lib_id}\")"));
        }
        let mut ids: Vec<String> = group.members.iter().map(Kiid::to_string).collect();
        ids.sort();
        self.print("(members");
        for id in &ids {
            self.print(&format!(" {}", quote(id)));
        }
        self.print("))");
    }
}
