// Port of KiCad 10.0.8 pcbnew/router/pns_router.h (ROUTER_MODE, DRAG_MODE and ROUTER_IFACE).

use std::collections::BTreeSet;

use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::vector2d::V2D;

use super::pns_debug_decorator::DebugDecorator;
use super::pns_item::{ItemId, ItemRef, NetHandle};
use super::pns_itemset::ItemSet;
use super::pns_layerset::PnsLayerRange;
use super::pns_node::{NodeId, RuleResolver, World};
use super::pns_sizes_settings::SizesSettings;
use super::pns_solid::Solid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouterMode {
    RouteSingle = 1,
    RouteDiffPair,
    TuneSingle,
    TuneDiffPair,
    TuneDiffPairSkew,
}

pub const DM_CORNER: i32 = 0x1;
pub const DM_SEGMENT: i32 = 0x2;
pub const DM_VIA: i32 = 0x4;
pub const DM_FREE_ANGLE: i32 = 0x8;
pub const DM_ARC: i32 = 0x10;
pub const DM_ANY: i32 = 0x17;
pub const DM_COMPONENT: i32 = 0x20;

pub trait RouterIface {
    fn sync_world(&self, world: &mut World<'_>, node: NodeId);

    fn add_item(&self, item: ItemRef<'_>);

    fn update_item(&self, item: ItemRef<'_>);

    fn remove_item(&self, item: ItemRef<'_>);

    fn is_any_layer_visible(&self, layer: &PnsLayerRange) -> bool;

    fn is_item_visible(&self, item: ItemRef<'_>) -> bool;

    fn is_flashed_on_layer(&self, item: ItemRef<'_>, layer: i32) -> bool;

    fn is_flashed_on_layer_range(&self, item: ItemRef<'_>, layer: &PnsLayerRange) -> bool;

    fn is_pns_copper_layer(&self, pns_layer: i32) -> bool;

    fn display_item(&self, item: ItemRef<'_>, clearance: i32, edit: bool, flags: i32);

    fn display_path_line(&self, line: &ShapeLineChain, importance: i32);

    fn display_ratline(&self, ratline: &ShapeLineChain, net: NetHandle);

    fn hide_item(&self, item: ItemRef<'_>);

    fn commit(&self);

    fn import_sizes(&self, sizes: &mut SizesSettings, start_item: Option<ItemRef<'_>>, net: NetHandle, start_position: V2D) -> bool;

    fn stackup_height(&self, first_layer: i32, second_layer: i32) -> i32;

    fn erase_view(&self);

    fn get_net_code(&self, net: NetHandle) -> i32;

    fn get_net_name(&self, net: NetHandle) -> String;

    fn update_net(&self, net: NetHandle);

    fn get_orphaned_net_handle(&self) -> NetHandle;

    fn get_rule_resolver(&self) -> Option<&dyn RuleResolver>;

    fn get_debug_decorator(&self) -> Option<&dyn DebugDecorator>;

    fn calculate_routed_path_length(
        &self,
        world: &World<'_>,
        line: &ItemSet,
        start_pad: Option<&Solid>,
        end_pad: Option<&Solid>,
        net_class: Option<&str>,
    ) -> i64;

    fn calculate_routed_path_delay(
        &self,
        world: &World<'_>,
        line: &ItemSet,
        start_pad: Option<&Solid>,
        end_pad: Option<&Solid>,
        net_class: Option<&str>,
    ) -> i64;

    fn calculate_length_for_delay(
        &self,
        desired_delay: i64,
        width: i32,
        is_diff_pair_coupled: bool,
        diff_pair_coupling_gap: i32,
        pns_layer: i32,
        net_class: Option<&str>,
    ) -> i64;

    fn calculate_delay_for_shape_line_chain(
        &self,
        shape: &ShapeLineChain,
        width: i32,
        is_diff_pair_coupled: bool,
        diff_pair_coupling_gap: i32,
        pns_layer: i32,
        net_class: Option<&str>,
    ) -> i64;

    fn get_board_layer_from_pns_layer(&self, layer: i32) -> i32;

    fn get_pns_layer_from_board_layer(&self, layer: i32) -> i32;

    fn remove_board_connected(&self, _joined: &[ItemRef<'_>], _items: &mut BTreeSet<ItemId>) {}
}

pub fn commit_routing(world: &mut World<'_>, node: NodeId) {
    let (removed, mut added) = world.get_updated_items(node);
    let mut changed = Vec::new();
    let iface = world.iface().expect("router needs an interface");

    for item in removed {
        let mut is_changed = false;
        let parent = world.item(item).parent();

        if parent.is_some() {
            if let Some(pos) = added.iter().position(|a| world.item(*a).parent().is_some() && world.item(*a).parent() == parent) {
                changed.push(added.remove(pos));
                is_changed = true;
            }
        }

        if !is_changed && !world.item(item).is_virtual() {
            iface.remove_item(world.item(item));
        }
    }

    for item in &added {
        if !world.item(*item).is_virtual() {
            iface.add_item(world.item(*item));
        }
    }

    for item in &changed {
        if !world.item(*item).is_virtual() {
            iface.update_item(world.item(*item));
        }
    }

    iface.commit();
    world.commit(World::ROOT, node);
}
