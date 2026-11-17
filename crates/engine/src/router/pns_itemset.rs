// Port of KiCad 10.0.8 pcbnew/router/pns_itemset.h and pns_itemset.cpp.

use crate::geom::V2;

use super::pns_item::{Item, ItemId, ItemRef, NetHandle, ANY_T};
use super::pns_layerset::PnsLayerRange;
use super::pns_line::Line;
use super::pns_node::World;

#[derive(Clone, Debug)]
pub enum SetEntry {
    Stored(ItemId),
    Owned(Box<Item>),
}

impl SetEntry {
    pub fn get<'a>(&'a self, world: &'a World<'_>) -> ItemRef<'a> {
        match self {
            SetEntry::Stored(id) => world.item(*id),
            SetEntry::Owned(item) => Item::as_ref(item),
        }
    }

    pub fn stored(&self) -> Option<ItemId> {
        if let SetEntry::Stored(id) = self { Some(*id) } else { None }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ItemSet {
    pub items: Vec<SetEntry>,
}

impl ItemSet {
    pub fn new() -> ItemSet {
        ItemSet::default()
    }

    pub fn from_stored(id: ItemId) -> ItemSet {
        ItemSet { items: vec![SetEntry::Stored(id)] }
    }

    pub fn count(&self, world: &World<'_>, kind_mask: i32) -> i32 {
        if kind_mask == -1 || kind_mask == ANY_T {
            return self.items.len() as i32;
        }
        self.items.iter().filter(|e| e.get(world).kind() & kind_mask != 0).count() as i32
    }

    pub fn empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn size(&self) -> i32 {
        self.items.len() as i32
    }

    pub fn get<'a>(&'a self, world: &'a World<'_>, index: usize) -> ItemRef<'a> {
        self.items[index].get(world)
    }

    pub fn filter_layers(&mut self, world: &World<'_>, start: i32, end: i32, invert: bool) -> &mut ItemSet {
        let l = if end < 0 { PnsLayerRange::new(start, start) } else { PnsLayerRange::new(start, end) };
        self.items.retain(|e| e.get(world).layers().overlaps(&l) ^ invert);
        self
    }

    pub fn filter_kinds(&mut self, world: &World<'_>, kind_mask: i32, invert: bool) -> &mut ItemSet {
        self.items.retain(|e| e.get(world).of_kind(kind_mask) ^ invert);
        self
    }

    pub fn filter_marker(&mut self, world: &World<'_>, marker: i32, _invert: bool) -> &mut ItemSet {
        self.items.retain(|e| entry_marker(world, e) & marker != 0);
        self
    }

    pub fn filter_net(&mut self, world: &World<'_>, net: NetHandle, invert: bool) -> &mut ItemSet {
        self.items.retain(|e| (e.get(world).net() == net) ^ invert);
        self
    }

    pub fn exclude_layers(&mut self, world: &World<'_>, start: i32, end: i32) -> &mut ItemSet {
        self.filter_layers(world, start, end, true)
    }

    pub fn exclude_kinds(&mut self, world: &World<'_>, kind_mask: i32) -> &mut ItemSet {
        self.filter_kinds(world, kind_mask, true)
    }

    pub fn exclude_net(&mut self, world: &World<'_>, net: NetHandle) -> &mut ItemSet {
        self.filter_net(world, net, true)
    }

    pub fn exclude_item(&mut self, item: ItemId) -> &mut ItemSet {
        self.items.retain(|e| e.stored() != Some(item));
        self
    }

    pub fn add_line(&mut self, line: &Line) {
        self.items.push(SetEntry::Owned(Box::new(Item::Line(line.clone()))));
    }

    pub fn prepend_line(&mut self, line: &Line) {
        self.items.insert(0, SetEntry::Owned(Box::new(Item::Line(line.clone()))));
    }

    pub fn add(&mut self, item: ItemId) {
        self.items.push(SetEntry::Stored(item));
    }

    pub fn add_owned(&mut self, item: Item) {
        self.items.push(SetEntry::Owned(Box::new(item)));
    }

    pub fn prepend(&mut self, item: ItemId) {
        self.items.insert(0, SetEntry::Stored(item));
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn contains(&self, item: ItemId) -> bool {
        self.items.iter().any(|e| e.stored() == Some(item))
    }

    pub fn erase(&mut self, item: ItemId) {
        if let Some(i) = self.items.iter().position(|e| e.stored() == Some(item)) {
            self.items.remove(i);
        }
    }

    pub fn find_by_kind<'a>(&'a self, world: &'a World<'_>, kind: i32, index: i32) -> Option<ItemRef<'a>> {
        let mut n = 0;
        for e in &self.items {
            let item = e.get(world);
            if item.of_kind(kind) {
                if index == n {
                    return Some(item);
                }
                n += 1;
            }
        }
        None
    }

    pub fn find_vertex<'a>(&'a self, world: &'a World<'_>, v: V2) -> Option<ItemRef<'a>> {
        for e in &self.items {
            let item = e.get(world);
            if let Some(seg) = item.as_segment() {
                if seg.seg().a == v || seg.seg().b == v {
                    return Some(item);
                }
            }
        }
        None
    }
}

fn entry_marker(world: &World<'_>, e: &SetEntry) -> i32 {
    match e {
        SetEntry::Owned(item) => match &**item {
            Item::Line(l) => l.marker(world),
            other => other.base().marker,
        },
        SetEntry::Stored(id) => world.item(*id).base().marker,
    }
}
