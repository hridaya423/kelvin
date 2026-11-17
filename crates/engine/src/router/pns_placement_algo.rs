// Port of KiCad 10.0.8 pcbnew/router/pns_placement_algo.h.

use crate::geom::V2;

use super::pns_algo_base::AlgoCtx;
use super::pns_item::{ItemId, NetHandle};
use super::pns_itemset::ItemSet;
use super::pns_line_placer::LinePlacer;
use super::pns_node::{NodeId, World};
use super::pns_sizes_settings::SizesSettings;

pub enum Placer {
    Line(LinePlacer),
}

impl Placer {
    pub fn start(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2, start_item: Option<ItemId>) -> bool {
        match self {
            Placer::Line(placer) => placer.start(ctx, p, start_item),
        }
    }

    pub fn move_to(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2, end_item: Option<ItemId>) -> bool {
        match self {
            Placer::Line(placer) => placer.move_to(ctx, p, end_item),
        }
    }

    pub fn fix_route(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2, end_item: Option<ItemId>, force_finish: bool) -> bool {
        match self {
            Placer::Line(placer) => placer.fix_route(ctx, p, end_item, force_finish),
        }
    }

    pub fn unfix_route(&mut self, ctx: &mut AlgoCtx<'_, '_>) -> Option<V2> {
        match self {
            Placer::Line(placer) => placer.unfix_route(ctx),
        }
    }

    pub fn commit_placement(&mut self, ctx: &mut AlgoCtx<'_, '_>) -> bool {
        match self {
            Placer::Line(placer) => placer.commit_placement(ctx),
        }
    }

    pub fn abort_placement(&mut self, ctx: &mut AlgoCtx<'_, '_>) -> bool {
        match self {
            Placer::Line(placer) => placer.abort_placement(ctx),
        }
    }

    pub fn has_placed_anything(&self) -> bool {
        match self {
            Placer::Line(placer) => placer.has_placed_anything(),
        }
    }

    pub fn toggle_via(&mut self, enabled: bool) -> bool {
        match self {
            Placer::Line(placer) => placer.toggle_via(enabled),
        }
    }

    pub fn is_placing_via(&self) -> bool {
        match self {
            Placer::Line(placer) => placer.is_placing_via(),
        }
    }

    pub fn set_layer(&mut self, ctx: &mut AlgoCtx<'_, '_>, layer: i32) -> bool {
        match self {
            Placer::Line(placer) => placer.set_layer(ctx, layer),
        }
    }

    pub fn traces(&mut self) -> ItemSet {
        match self {
            Placer::Line(placer) => placer.traces(),
        }
    }

    pub fn current_start(&self) -> V2 {
        match self {
            Placer::Line(placer) => placer.current_start(),
        }
    }

    pub fn current_end(&self) -> V2 {
        match self {
            Placer::Line(placer) => placer.current_end(),
        }
    }

    pub fn current_nets(&self) -> Vec<NetHandle> {
        match self {
            Placer::Line(placer) => placer.current_nets(),
        }
    }

    pub fn current_layer(&self) -> i32 {
        match self {
            Placer::Line(placer) => placer.current_layer(),
        }
    }

    pub fn current_node(&self, loops_removed: bool) -> Option<NodeId> {
        match self {
            Placer::Line(placer) => placer.current_node(loops_removed),
        }
    }

    pub fn flip_posture(&mut self) {
        match self {
            Placer::Line(placer) => placer.flip_posture(),
        }
    }

    pub fn update_sizes(&mut self, world: &World<'_>, sizes: &SizesSettings) {
        match self {
            Placer::Line(placer) => placer.update_sizes(world, sizes),
        }
    }

    pub fn set_ortho_mode(&mut self, ortho_mode: bool) {
        match self {
            Placer::Line(placer) => placer.set_ortho_mode(ortho_mode),
        }
    }

    pub fn get_modified_nets(&self, nets: &mut Vec<NetHandle>) {
        match self {
            Placer::Line(placer) => placer.get_modified_nets(nets),
        }
    }
}
