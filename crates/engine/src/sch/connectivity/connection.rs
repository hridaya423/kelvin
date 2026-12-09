// Port of KiCad 10.0.8 eeschema/sch_connection.cpp, with NET_SETTINGS::ParseBusVector and ParseBusGroup from
// common/project/net_settings.cpp and EscapeString( CTX_NETNAME ) from common/string_utils.cpp.

use std::collections::HashMap;
use std::sync::Arc;

use crate::sch::common::unescape_string;

pub type ConnId = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionType {
    #[default]
    None,
    Net,
    Bus,
    BusGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriverKind {
    #[default]
    Other,
    GlobalLabel,
    Pin { local_power: bool },
}

#[derive(Debug, Clone, Default)]
pub struct Connection {
    pub parent: Option<usize>,
    pub driver: Option<usize>,
    pub driver_kind: DriverKind,
    pub sheet: usize,
    pub local_sheet: usize,
    pub kind: ConnectionType,
    pub name: Arc<str>,
    pub cached_name: Arc<str>,
    pub cached_name_with_path: Arc<str>,
    pub local_name: Arc<str>,
    pub prefix: Arc<str>,
    pub local_prefix: Arc<str>,
    pub bus_prefix: Arc<str>,
    pub suffix: Arc<str>,
    pub net_code: i32,
    pub bus_code: i32,
    pub subgraph_code: i64,
    pub vector_index: i64,
    pub vector_start: i64,
    pub vector_end: i64,
    pub vector_prefix: Arc<str>,
    pub members: Vec<ConnId>,
}

#[derive(Debug, Default)]
pub struct Connections {
    pub list: Vec<Connection>,
    pub sheet_paths: Vec<String>,
    pub aliases: HashMap<String, Vec<String>>,
    pub scratch: String,
    pub no_net: Arc<str>,
}

pub const NO_NET: &str = "<NO NET>";

fn share(slot: &mut Arc<str>, from: &Arc<str>) {
    if !Arc::ptr_eq(slot, from) {
        *slot = from.clone();
    }
}

fn keep(slot: &mut Arc<str>, value: &str) {
    if **slot != *value {
        *slot = value.into();
    }
}

impl Connections {
    pub fn get(&self, id: ConnId) -> &Connection {
        &self.list[id]
    }

    pub fn create(&mut self, parent: Option<usize>, sheet: usize) -> ConnId {
        self.list.push(Connection { parent, sheet, local_sheet: sheet, ..Connection::default() });
        self.list.len() - 1
    }

    pub fn copy(&mut self, other: ConnId) -> ConnId {
        let id = self.create(None, 0);
        self.clone_from(id, other);
        id
    }

    pub fn name(&self, id: ConnId, ignore_sheet: bool) -> &str {
        let c = &self.list[id];
        if ignore_sheet { &c.cached_name } else { &c.cached_name_with_path }
    }

    pub fn full_local_name(&self, id: ConnId) -> String {
        let c = &self.list[id];
        format!("{}{}{}", c.local_prefix, c.local_name, c.suffix)
    }

    pub fn is_bus(&self, id: ConnId) -> bool {
        matches!(self.list[id].kind, ConnectionType::Bus | ConnectionType::BusGroup)
    }

    pub fn is_net(&self, id: ConnId) -> bool {
        self.list[id].kind == ConnectionType::Net
    }

    pub fn kind(&self, id: ConnId) -> ConnectionType {
        self.list[id].kind
    }

    pub fn members(&self, id: ConnId) -> Vec<ConnId> {
        self.list[id].members.clone()
    }

    pub fn reset(&mut self, id: ConnId) {
        let c = &mut self.list[id];
        let (parent, sheet, local_sheet) = (c.parent, c.sheet, c.local_sheet);
        *c = Connection { parent, sheet, local_sheet, ..Connection::default() };
    }

    pub fn set_name(&mut self, id: ConnId, name: &str) {
        keep(&mut self.list[id].name, name);
        self.recache_name(id);
    }

    pub fn set_type(&mut self, id: ConnId, kind: ConnectionType) {
        self.list[id].kind = kind;
        self.recache_name(id);
    }

    pub fn set_suffix(&mut self, id: ConnId, suffix: &str) {
        keep(&mut self.list[id].suffix, suffix);
        self.recache_name(id);
    }

    pub fn set_prefix(&mut self, id: ConnId, prefix: &str) {
        keep(&mut self.list[id].prefix, prefix);
        self.recache_name(id);
        for member in self.members(id) {
            self.set_prefix(member, prefix);
        }
    }

    pub fn set_driver(&mut self, id: ConnId, driver: Option<usize>, kind: DriverKind) {
        self.list[id].driver = driver;
        self.list[id].driver_kind = kind;
        self.recache_name(id);
        for member in self.members(id) {
            self.set_driver(member, driver, kind);
        }
    }

    pub fn set_sheet(&mut self, id: ConnId, sheet: usize) {
        self.list[id].sheet = sheet;
        self.list[id].local_sheet = sheet;
        self.recache_name(id);
        for member in self.members(id) {
            self.set_sheet(member, sheet);
        }
    }

    pub fn configure_from_label(&mut self, id: ConnId, label: &str) {
        self.configure_expanding(id, label, &mut Vec::new());
    }

    fn configure_expanding(&mut self, id: ConnId, label: &str, expanding: &mut Vec<String>) {
        let c = &mut self.list[id];
        c.members.clear();
        keep(&mut c.name, label);
        c.local_name = c.name.clone();
        c.local_prefix = c.prefix.clone();
        let (parent, sheet, prefix_of_this) = (c.parent, c.sheet, c.prefix.clone());
        let unescaped = unescape_string(label);
        if let Some((prefix, members)) = parse_bus_vector(&unescaped) {
            self.list[id].kind = ConnectionType::Bus;
            self.list[id].vector_prefix = prefix.into();
            for (i, vector_member) in members.iter().enumerate() {
                let member = self.create(parent, sheet);
                let m = &mut self.list[member];
                m.kind = ConnectionType::Net;
                m.prefix = prefix_of_this.clone();
                m.local_name = vector_member.as_str().into();
                m.name = m.local_name.clone();
                m.local_prefix = prefix_of_this.clone();
                m.vector_index = i as i64;
                self.recache_name(member);
                self.list[id].members.push(member);
            }
        } else if let Some((prefix, members)) = parse_bus_group(&unescaped) {
            self.list[id].kind = ConnectionType::BusGroup;
            keep(&mut self.list[id].bus_prefix, &prefix);
            let prefix = if prefix.is_empty() { prefix } else { format!("{prefix}.") };
            for group_member in &members {
                match self.aliases.get(group_member).cloned() {
                    Some(_) if expanding.contains(group_member) => {}
                    Some(alias_members) => {
                        expanding.push(group_member.clone());
                        for alias_member in alias_members {
                            let member = self.create(parent, sheet);
                            self.set_prefix(member, &prefix);
                            self.configure_expanding(member, &escape_net_name(&alias_member), expanding);
                            self.list[id].members.push(member);
                        }
                        expanding.pop();
                    }
                    None => {
                        let member = self.create(parent, sheet);
                        self.set_prefix(member, &prefix);
                        self.configure_expanding(member, group_member, expanding);
                        self.list[id].members.push(member);
                    }
                }
            }
        } else {
            self.list[id].kind = ConnectionType::Net;
        }
        self.recache_name(id);
    }

    pub fn clone_from(&mut self, id: ConnId, other: ConnId) {
        let take_local = self.list[id].local_name.is_empty();
        let orig_type = self.list[id].kind;
        match self.list.get_disjoint_mut([id, other]) {
            Ok([c, o]) => {
                c.driver = o.driver;
                c.driver_kind = o.driver_kind;
                c.sheet = o.sheet;
                share(&mut c.name, &o.name);
                c.kind = o.kind;
                if take_local {
                    share(&mut c.local_name, &o.local_name);
                    share(&mut c.local_prefix, &o.prefix);
                }
                share(&mut c.prefix, &o.prefix);
                share(&mut c.suffix, &o.suffix);
                c.net_code = o.net_code;
                c.bus_code = o.bus_code;
                c.vector_start = o.vector_start;
                c.vector_end = o.vector_end;
                share(&mut c.vector_prefix, &o.vector_prefix);
                share(&mut c.cached_name, &o.cached_name);
                share(&mut c.cached_name_with_path, &o.cached_name_with_path);
            }
            Err(_) => {
                if take_local {
                    let c = &mut self.list[id];
                    c.local_prefix = c.prefix.clone();
                }
            }
        }
        let c = &self.list[id];
        let (parent, sheet) = (c.parent, c.sheet);
        let clone_member = |this: &mut Connections, src: ConnId| {
            let copy = this.create(parent, sheet);
            this.clone_from(copy, src);
            this.list[copy].vector_index = this.list[src].vector_index;
            copy
        };
        let own_members = self.list[id].members.clone();
        let (their_kind, their_members) = (self.list[other].kind, self.list[other].members.clone());
        let both = |kind: ConnectionType| orig_type == kind && their_kind == kind;
        if both(ConnectionType::Bus) {
            if own_members.is_empty() {
                let copies = their_members.iter().map(|&src| clone_member(self, src)).collect();
                self.list[id].members = copies;
            } else {
                for (&mine, &theirs) in own_members.iter().zip(their_members.iter()) {
                    self.clone_from(mine, theirs);
                }
            }
        } else if both(ConnectionType::BusGroup) {
            if own_members.is_empty() {
                let copies = their_members.iter().map(|&src| clone_member(self, src)).collect();
                self.list[id].members = copies;
            } else {
                for mine in own_members {
                    let local = self.list[mine].local_name.clone();
                    if let Some(&theirs) = their_members.iter().find(|&&test| self.list[test].local_name == local) {
                        self.clone_from(mine, theirs);
                    }
                }
            }
        } else if matches!(their_kind, ConnectionType::Bus | ConnectionType::BusGroup) {
            let copies = their_members.iter().map(|&src| clone_member(self, src)).collect();
            self.list[id].members = copies;
        }
        self.list[id].kind = their_kind;
        self.recache_name(id);
    }

    fn recache_name(&mut self, id: ConnId) {
        let Connections { list, sheet_paths, scratch, no_net, .. } = self;
        let c = &mut list[id];
        let mut prepend_path = c.parent.is_some() && c.kind != ConnectionType::None;
        if c.driver.is_some() {
            match c.driver_kind {
                DriverKind::GlobalLabel => prepend_path = false,
                DriverKind::Pin { local_power } => prepend_path = local_power,
                DriverKind::Other => {}
            }
        }
        let path = if prepend_path { sheet_paths[c.sheet].as_str() } else { "" };
        if c.name.is_empty() && path.is_empty() {
            if !Arc::ptr_eq(&c.cached_name_with_path, no_net) {
                c.cached_name_with_path = no_net.clone();
                c.cached_name = no_net.clone();
            }
            return;
        }
        scratch.clear();
        scratch.push_str(path);
        if c.name.is_empty() {
            scratch.push_str(NO_NET);
        } else {
            scratch.push_str(&c.prefix);
            scratch.push_str(&c.name);
            scratch.push_str(&c.suffix);
        }
        keep(&mut c.cached_name_with_path, scratch);
        let cached = &scratch[path.len()..];
        if *c.cached_name != *cached {
            c.cached_name = if path.is_empty() { c.cached_name_with_path.clone() } else { cached.into() };
        }
    }

    pub fn is_subset_of(&self, id: ConnId, other: ConnId) -> bool {
        if !self.is_bus(other) {
            return false;
        }
        let other_names: Vec<String> = self.list[other].members.iter().map(|&m| self.full_local_name(m)).collect();
        if !self.is_bus(id) {
            return other_names.contains(&self.full_local_name(id));
        }
        self.list[id].members.iter().all(|&m| other_names.contains(&self.full_local_name(m)))
    }
}

pub fn escape_net_name(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for c in source.chars() {
        match c {
            '/' => out.push_str("{slash}"),
            '\n' | '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

pub fn is_bus_label(label: &str) -> bool {
    let unescaped = unescape_string(label);
    parse_bus_vector(&unescaped).is_some() || parse_bus_group(&unescaped).is_some()
}

pub(crate) fn is_super_sub_overbar(c: char) -> bool {
    matches!(c, '_' | '^' | '~')
}

fn is_escaped(s: &[char], pos: usize) -> bool {
    s[..pos].iter().rev().take_while(|&&c| c == '\\').count() % 2 == 1
}

fn to_long(digits: &str) -> i64 {
    digits.parse::<i32>().map(i64::from).unwrap_or(0)
}

pub fn parse_bus_vector(bus: &str) -> Option<(String, Vec<String>)> {
    if !bus.contains('[') {
        return None;
    }
    let s: Vec<char> = bus.chars().collect();
    let len = s.len();
    let mut i = 0;
    let mut prefix: Vec<char> = Vec::new();
    let mut suffix = String::new();
    let mut tmp = String::new();
    let (mut begin, mut end) = (0i64, 0i64);
    let mut brace_nesting = 0;
    let mut fmt_wraps_name = false;
    let mut in_quotes = false;
    while i < len {
        if s[i] == '"' && !is_escaped(&s, i) {
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }
        if in_quotes {
            if s[i] == '\\' && i + 1 < len {
                i += 1;
            }
            prefix.push(s[i]);
            i += 1;
            continue;
        }
        if s[i] == '{' {
            if i > 0 && is_super_sub_overbar(s[i - 1]) {
                brace_nesting += 1;
                prefix.push('{');
                i += 1;
                continue;
            }
            return None;
        } else if s[i] == '}' {
            brace_nesting -= 1;
            prefix.push('}');
            i += 1;
            continue;
        }
        if s[i] == '\\' && i + 1 < len && s[i + 1] == ' ' {
            i += 1;
            prefix.push(s[i]);
            i += 1;
            continue;
        }
        if s[i] == ' ' || s[i] == ']' {
            return None;
        }
        if s[i] == '[' {
            if brace_nesting > 0
                && let Some(fmt_start) = prefix.iter().rposition(|&c| c == '{')
                && fmt_start > 0
                && is_super_sub_overbar(prefix[fmt_start - 1])
            {
                if fmt_start == prefix.len() - 1 {
                    prefix.truncate(fmt_start - 1);
                } else {
                    fmt_wraps_name = true;
                }
            }
            break;
        }
        prefix.push(s[i]);
        i += 1;
    }
    i += 1;
    if i >= len {
        return None;
    }
    while i < len {
        if s[i] == '.' && i + 1 < len && s[i + 1] == '.' {
            begin = to_long(&tmp);
            i += 2;
            break;
        }
        if !s[i].is_ascii_digit() {
            return None;
        }
        tmp.push(s[i]);
        i += 1;
    }
    tmp.clear();
    if i >= len {
        return None;
    }
    while i < len {
        if s[i] == ']' {
            end = to_long(&tmp);
            i += 1;
            break;
        }
        if !s[i].is_ascii_digit() {
            return None;
        }
        tmp.push(s[i]);
        i += 1;
    }
    while i < len {
        match s[i] {
            '}' => {
                brace_nesting -= 1;
                if fmt_wraps_name {
                    suffix.push('}');
                }
            }
            '+' | '-' | 'P' | 'N' => suffix.push(s[i]),
            _ => return None,
        }
        i += 1;
    }
    if brace_nesting != 0 || begin == end {
        return None;
    }
    if begin > end {
        std::mem::swap(&mut begin, &mut end);
    }
    let prefix: String = prefix.into_iter().collect();
    let members = (begin..=end).map(|idx| format!("{prefix}{idx}{suffix}")).collect();
    Some((prefix, members))
}

pub fn parse_bus_group(group: &str) -> Option<(String, Vec<String>)> {
    if !group.contains('{') {
        return None;
    }
    let s: Vec<char> = group.chars().collect();
    let len = s.len();
    let mut i = 0;
    let mut prefix = String::new();
    let mut tmp = String::new();
    let mut brace_nesting = 0;
    let mut in_quotes = false;
    let escape_spaces = |member: &str| member.replace(' ', "\\ ");
    while i < len {
        if s[i] == '"' && !is_escaped(&s, i) {
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }
        if in_quotes {
            if s[i] == '\\' && i + 1 < len {
                i += 1;
            }
            prefix.push(s[i]);
            i += 1;
            continue;
        }
        if s[i] == '{' {
            if i > 0 && is_super_sub_overbar(s[i - 1]) {
                brace_nesting += 1;
                prefix.push('{');
                i += 1;
                continue;
            }
            break;
        } else if s[i] == '}' {
            brace_nesting -= 1;
            prefix.push('}');
            i += 1;
            continue;
        }
        if s[i] == '\\' && i + 1 < len && s[i + 1] == ' ' {
            i += 1;
            prefix.push(s[i]);
            i += 1;
            continue;
        }
        if matches!(s[i], ' ' | '[' | ']') {
            return None;
        }
        prefix.push(s[i]);
        i += 1;
    }
    if brace_nesting != 0 {
        return None;
    }
    i += 1;
    if i >= len {
        return None;
    }
    in_quotes = false;
    let mut members = Vec::new();
    while i < len {
        if s[i] == '"' && !is_escaped(&s, i) {
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }
        if in_quotes {
            if s[i] == '\\' && i + 1 < len {
                i += 1;
            }
            tmp.push(s[i]);
            i += 1;
            continue;
        }
        if s[i] == '{' {
            if i > 0 && is_super_sub_overbar(s[i - 1]) {
                brace_nesting += 1;
                tmp.push('{');
                i += 1;
                continue;
            }
            return None;
        } else if s[i] == '}' {
            if brace_nesting > 0 {
                brace_nesting -= 1;
                tmp.push('}');
                i += 1;
                continue;
            }
            if !tmp.is_empty() {
                members.push(escape_net_name(&escape_spaces(&tmp)));
            }
            return Some((prefix, members));
        }
        if s[i] == '\\' && i + 1 < len && s[i + 1] == ' ' {
            i += 1;
            tmp.push(s[i]);
            i += 1;
            continue;
        }
        if s[i] == ' ' || s[i] == ',' {
            if !tmp.is_empty() {
                members.push(escape_net_name(&escape_spaces(&tmp)));
            }
            tmp.clear();
            i += 1;
            continue;
        }
        tmp.push(s[i]);
        i += 1;
    }
    None
}
