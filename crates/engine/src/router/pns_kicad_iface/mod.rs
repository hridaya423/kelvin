// Port of KiCad 10.0.8 pcbnew/router/pns_kicad_iface.cpp (PNS_KICAD_IFACE_BASE).

mod drc_engine;
mod eda_shape;
mod length;
mod net_settings;
mod pad_shapes;
mod rule_resolver;
mod sizes;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::geom::seg::Seg;
use crate::geom::shape::{ErrorLoc, Shape};
use crate::geom::shape_arc::ShapeArc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_simple::ShapeSimple;
use crate::geom::trigo::rotate_point;
use crate::geom::util::ki_round;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{PcbLayerId, B_CU, EDGE_CUTS, F_CU, MARGIN, UNDEFINED_LAYER};
use crate::pcb::pad::{Pad, PadAttrib, PadProp};
use crate::pcb::padstack::{PadShape, PadstackMode, UnconnectedLayerMode as PcbUnconnectedLayerMode};
use crate::pcb::shape::Shape as PcbShape;
use crate::pcb::track::{BoardTrack, Track, Via as PcbVia, ViaType as PcbViaType};
use crate::pcb::length_delay::length_delay_calculation::LengthDelayCalculation;
use crate::pcb::length_delay::tuning_profiles::read_tuning_profiles;
use crate::project::project_file::{NetClass as ProjectNetClass, ProjectFile};

use super::pns_arc::Arc;
use super::pns_debug_decorator::DebugDecorator;
use super::pns_hole::Hole;
use super::pns_item::{BoardItemKind, BoardItemRef, ItemRef, NetHandle, MK_LOCKED};
use super::pns_itemset::ItemSet;
use super::pns_layerset::PnsLayerRange;
use super::pns_node::{NodeId, RuleResolver, World};
use super::pns_router::RouterIface;
use super::pns_segment::Segment;
use super::pns_sizes_settings::SizesSettings;
use super::pns_solid::Solid;
use super::pns_topology_dp::TuningBoardItems;
use super::pns_via::{UnconnectedLayerMode, Via, ViaType};

pub use drc_engine::{DesignSettings, DrcEngine, EvalItem, ItemType, NetClass};
pub use length::{length_board, length_calculation_item, tuning_board_items};
pub use net_settings::get_effective_net_class;
pub use rule_resolver::{net_code, net_handle, ParentItem, PcbnewRuleResolver};

const DRC_EPSILON: i32 = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KicadIfaceError {
    Unsupported { feature: &'static str, uuid: Kiid },
    CompositeNetclass { net: String },
    NoDefaultNetclass,
}

impl fmt::Display for KicadIfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KicadIfaceError::Unsupported { feature, uuid } => write!(f, "the router adapter does not support {feature} (item {uuid})"),
            KicadIfaceError::CompositeNetclass { net } => write!(f, "net '{net}' needs a composite netclass, which the router adapter does not support"),
            KicadIfaceError::NoDefaultNetclass => write!(f, "the project has no 'Default' netclass"),
        }
    }
}

impl std::error::Error for KicadIfaceError {}

fn unsupported(feature: &'static str, uuid: Kiid) -> KicadIfaceError {
    KicadIfaceError::Unsupported { feature, uuid }
}

fn settings_mm(value: Option<f64>, default_mm: f64) -> i32 {
    ki_round(value.unwrap_or(default_mm) * (1.0 / (1.0 / 1e6)))
}

fn netclass_mm(value: Option<f64>) -> Option<i32> {
    value.map(|mm| if mm < 0.0 { (mm * 1e6 - 0.5) as i32 } else { (mm * 1e6 + 0.5) as i32 })
}

fn design_settings(project: &ProjectFile) -> DesignSettings {
    let rules = project.board_design_settings().rules;
    DesignSettings {
        min_clearance: settings_mm(rules.min_clearance, 0.0),
        track_min_width: settings_mm(rules.min_track_width, 0.2),
        vias_min_size: settings_mm(rules.min_via_diameter, 0.5),
        min_through_drill: settings_mm(rules.min_through_hole_diameter, 0.3),
        micro_vias_min_size: settings_mm(rules.min_microvia_diameter, 0.2),
        micro_vias_min_drill: settings_mm(rules.min_microvia_drill, 0.1),
        hole_to_hole_min: settings_mm(rules.min_hole_to_hole, 0.25),
        hole_clearance: settings_mm(rules.min_hole_clearance, 0.25),
        copper_edge_clearance: settings_mm(rules.min_copper_edge_clearance, 0.5),
        max_error: settings_mm(rules.max_error, 0.005),
        use_connected_track_width: true,
    }
}

fn net_classes(project: &ProjectFile) -> Result<Vec<NetClass>, KicadIfaceError> {
    let settings = project.net_settings();
    let mut classes: Vec<NetClass> = Vec::new();

    for nc in &settings.classes {
        classes.push(NetClass {
            name: nc.name.clone(),
            clearance: netclass_mm(nc.clearance),
            track_width: netclass_mm(nc.track_width),
            via_diameter: netclass_mm(nc.via_diameter),
            via_drill: netclass_mm(nc.via_drill),
            uvia_diameter: netclass_mm(nc.microvia_diameter),
            uvia_drill: netclass_mm(nc.microvia_drill),
            diff_pair_width: netclass_mm(nc.diff_pair_width),
            diff_pair_gap: netclass_mm(nc.diff_pair_gap),
            diff_pair_via_gap: netclass_mm(nc.diff_pair_via_gap),
        });
    }

    let default = classes.iter().position(|nc| nc.name == "Default").ok_or(KicadIfaceError::NoDefaultNetclass)?;
    let default = classes.remove(default);
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    classes.insert(0, default);
    Ok(classes)
}

fn is_free_pad(board: &Board, pad: &Pad) -> bool {
    let name = usize::try_from(pad.net).ok().and_then(|n| board.nets.get(n)).map_or("", String::as_str);
    let short_name = name.rsplit('/').next().unwrap_or("");
    short_name.starts_with("unconnected-(") && pad.pin_type == "free"
}

fn check_pad(pad: &Pad) -> Result<(), KicadIfaceError> {
    let padstack = &pad.padstack;
    if pad.attribute == PadAttrib::Npth {
        return Err(unsupported("non-plated pads", pad.uuid));
    }
    if padstack.mode != PadstackMode::Normal {
        return Err(unsupported("pads with a front/inner/back or custom padstack", pad.uuid));
    }
    if matches!(pad.shape(F_CU), PadShape::ChamferedRect | PadShape::Custom) {
        return Err(unsupported("chamfered or custom pad shapes", pad.uuid));
    }
    if pad.property == PadProp::Castellated {
        return Err(unsupported("castellated pads", pad.uuid));
    }
    if pad.attribute == PadAttrib::Pth && padstack.unconnected_layer_mode != PcbUnconnectedLayerMode::KeepAll {
        return Err(unsupported("pads that remove unconnected layers", pad.uuid));
    }
    if padstack.front_post_machining.mode.is_some()
        || padstack.back_post_machining.mode.is_some()
        || padstack.secondary_drill.size.x > 0
        || padstack.tertiary_drill.size.x > 0
    {
        return Err(unsupported("back-drilled or post-machined pads", pad.uuid));
    }
    Ok(())
}

fn check_via(via: &PcbVia) -> Result<(), KicadIfaceError> {
    let padstack = &via.padstack;
    if padstack.mode != PadstackMode::Normal {
        return Err(unsupported("vias with a front/inner/back or custom padstack", via.uuid));
    }
    if padstack.unconnected_layer_mode != PcbUnconnectedLayerMode::KeepAll {
        return Err(unsupported("vias that remove unconnected layers", via.uuid));
    }
    if padstack.front_post_machining.mode.is_some()
        || padstack.back_post_machining.mode.is_some()
        || padstack.secondary_drill.size.x > 0
        || padstack.tertiary_drill.size.x > 0
    {
        return Err(unsupported("back-drilled or post-machined vias", via.uuid));
    }
    if padstack.drill.size.x <= 0 {
        return Err(unsupported("vias without an explicit drill", via.uuid));
    }
    Ok(())
}

fn check_drawing(drawing: &Drawing) -> Result<(), KicadIfaceError> {
    let layer = drawing.layer();
    let synced = layer == EDGE_CUTS || layer == MARGIN || layer.is_copper();
    match drawing {
        Drawing::Shape(shape) if synced && !eda_shape::is_supported(&shape.base) => {
            Err(unsupported("board graphics other than segments and unfilled rectangles", shape.uuid))
        }
        Drawing::Shape(_) => Ok(()),
        _ if layer.is_copper() || (synced && matches!(drawing, Drawing::TextBox(_))) => {
            Err(unsupported("text, tables, barcodes or dimensions on copper or edge layers", drawing.uuid()))
        }
        _ => Ok(()),
    }
}

fn check_footprint(footprint: &Footprint) -> Result<(), KicadIfaceError> {
    if !footprint.net_tie_pad_groups.is_empty() {
        return Err(unsupported("net-tie footprints", footprint.uuid));
    }
    if footprint.fields.iter().any(|f| f.text.base.visible && f.text.layer.is_copper()) {
        return Err(unsupported("visible footprint fields on copper layers", footprint.uuid));
    }
    for drawing in &footprint.drawings {
        check_drawing(drawing)?;
    }
    for zone in &footprint.zones {
        if zone.is_rule_area {
            return Err(unsupported("rule areas in footprints", zone.uuid));
        }
    }
    for pad in &footprint.pads {
        check_pad(pad)?;
    }
    Ok(())
}

fn pad_parent(pad: &Pad, footprint: &Footprint) -> ParentItem {
    let drill = pad.padstack.drill.size;
    let local_clearance = pad.padstack.copper_layer(F_CU).clearance;
    ParentItem {
        eval: EvalItem {
            ty: ItemType::Pad,
            net: pad.net,
            on_copper: pad.padstack.layer_set.copper_only().any(),
            has_drilled_hole: drill.x > 0 && drill.y > 0 && drill.x == drill.y,
            local_clearance,
            clearance_overrides: local_clearance.or(footprint.clearance),
        },
        edge: false,
        non_plated_slot: pad.attribute == PadAttrib::Npth && drill.x != drill.y,
    }
}

fn shape_parent(shape: &PcbShape) -> ParentItem {
    ParentItem {
        eval: EvalItem {
            ty: ItemType::Shape,
            net: shape.net,
            on_copper: shape.layer.is_copper(),
            has_drilled_hole: false,
            local_clearance: None,
            clearance_overrides: None,
        },
        edge: shape.layer == EDGE_CUTS || shape.layer == MARGIN,
        non_plated_slot: false,
    }
}

fn track_parent(track: &BoardTrack) -> ParentItem {
    let (ty, net, has_drilled_hole) = match track {
        BoardTrack::Track(t) if t.mid.is_some() => (ItemType::Arc, t.net, false),
        BoardTrack::Track(t) => (ItemType::Track, t.net, false),
        BoardTrack::Via(v) => (ItemType::Via(v.via_type), v.net, v.via_type != PcbViaType::Micro),
    };
    ParentItem {
        eval: EvalItem { ty, net, on_copper: true, has_drilled_hole, local_clearance: None, clearance_overrides: None },
        edge: false,
        non_plated_slot: false,
    }
}

fn via_type(via_type: PcbViaType) -> ViaType {
    match via_type {
        PcbViaType::Through => ViaType::Through,
        PcbViaType::Blind => ViaType::Blind,
        PcbViaType::Buried => ViaType::Buried,
        PcbViaType::Micro => ViaType::Microvia,
    }
}

pub struct KicadIface<'b> {
    board: &'b Board,
    resolver: PcbnewRuleResolver,
    max_clearance_value: i32,
    start_layer: Cell<i32>,
    length: LengthDelayCalculation,
    tuning_items: TuningBoardItems,
    project_net_classes: Vec<ProjectNetClass>,
    net_class_names: Vec<String>,
    generator_members: BTreeSet<Kiid>,
}

impl<'b> KicadIface<'b> {
    pub fn new(board: &'b Board, project: &ProjectFile) -> Result<KicadIface<'b>, KicadIfaceError> {
        let classes = net_classes(project)?;
        let settings = project.net_settings();
        let mut net_class_indices = Vec::with_capacity(board.nets.len());
        let mut net_class_names = Vec::with_capacity(board.nets.len());
        for name in &board.nets {
            let class = net_settings::get_effective_net_class(&settings, name)?;
            net_class_indices.push(classes.iter().position(|nc| nc.name == class).unwrap_or(0));
            net_class_names.push(class);
        }

        let drc = DrcEngine::new(design_settings(project), classes, board.nets.clone(), net_class_indices);
        let mut parents = BTreeMap::new();
        let mut max_clearance_value = drc.get_biggest_clearance_value();

        for drawing in &board.drawings {
            check_drawing(drawing)?;
            if let Drawing::Shape(shape) = drawing {
                parents.insert(shape.uuid, shape_parent(shape));
            }
        }

        for zone in &board.zones {
            let keepout = zone.do_not_allow_tracks
                || zone.do_not_allow_vias
                || zone.do_not_allow_pads
                || zone.do_not_allow_zone_fills
                || zone.do_not_allow_footprints;
            if zone.is_rule_area && keepout {
                return Err(unsupported("keepout rule areas", zone.uuid));
            }
            max_clearance_value = max_clearance_value.max(if zone.is_rule_area { 0 } else { zone.clearance });
        }

        for footprint in &board.footprints {
            check_footprint(footprint)?;
            for pad in &footprint.pads {
                let parent = pad_parent(pad, footprint);
                if let Some(o) = parent.eval.clearance_overrides {
                    max_clearance_value = max_clearance_value.max(o);
                }
                parents.insert(pad.uuid, parent);
            }
            for drawing in &footprint.drawings {
                if let Drawing::Shape(shape) = drawing {
                    parents.insert(shape.uuid, shape_parent(shape));
                }
            }
            for zone in &footprint.zones {
                max_clearance_value = max_clearance_value.max(zone.clearance);
            }
        }

        for track in &board.tracks {
            let uuid = match track {
                BoardTrack::Track(t) => t.uuid,
                BoardTrack::Via(v) => {
                    check_via(v)?;
                    v.uuid
                }
            };
            parents.insert(uuid, track_parent(track));
        }

        let max_error = drc.settings.max_error;
        let mut length = LengthDelayCalculation::new(length::length_board(board, project));
        length.synchronize_tuning_profile_properties(&read_tuning_profiles(project));
        Ok(KicadIface {
            board,
            resolver: PcbnewRuleResolver::new(drc, parents, DRC_EPSILON),
            max_clearance_value,
            start_layer: Cell::new(-1),
            length,
            tuning_items: length::tuning_board_items(board, None, max_error),
            project_net_classes: settings.classes.clone(),
            net_class_names,
            generator_members: board.generators.iter().flat_map(|g| g.members.iter().copied()).collect(),
        })
    }

    pub fn set_start_layer_from_pns(&self, layer: i32) {
        self.start_layer.set(layer);
    }

    pub fn design_settings(&self) -> &DesignSettings {
        &self.resolver.drc.settings
    }

    fn copper_layer_count(&self) -> i32 {
        self.board.copper_layer_count
    }

    fn pns_layer(&self, layer: PcbLayerId) -> i32 {
        self.get_pns_layer_from_board_layer(layer.0)
    }

    fn set_layers_from_pcbnew(&self, start: PcbLayerId, end: PcbLayerId) -> PnsLayerRange {
        PnsLayerRange::new(self.pns_layer(start), self.pns_layer(end))
    }

    fn board_item(&self, uuid: Kiid, kind: BoardItemKind, layer: PcbLayerId, net: i32) -> BoardItemRef {
        BoardItemRef { uuid, kind, layer: layer.0, net: Some(net_handle(net)), has_solder_mask: false, local_solder_mask_margin: None }
    }

    fn sync_pad(&self, pad: &Pad) -> Vec<Solid> {
        let count = self.copper_layer_count();
        let mut layers = PnsLayerRange::new(0, count - 1);
        let lmsk = pad.padstack.layer_set.cu_stack();

        if lmsk.is_empty() && pad.padstack.drill.size.x == 0 {
            return Vec::new();
        }

        match pad.attribute {
            PadAttrib::Pth | PadAttrib::Npth => {}
            PadAttrib::Conn | PadAttrib::Smd => {
                if lmsk.is_empty() {
                    return Vec::new();
                }
                layers = self.set_layers_from_pcbnew(lmsk[0], lmsk[0]);
            }
        }

        let layer = F_CU;
        let mut solid = Solid::default();
        solid.base.layers = layers;
        solid.base.net = net_handle(pad.net);
        solid.base.set_parent(Some(self.board_item(pad.uuid, BoardItemKind::Pad { npth: false }, layer, pad.net)));
        solid.pad_to_die = pad.pad_to_die_length;
        solid.pad_to_die_delay = pad.pad_to_die_delay;
        solid.orientation = pad_shapes::orientation(pad);
        if is_free_pad(self.board, pad) {
            solid.base.is_free_pad = true;
        }

        let wx_c = pad_shapes::shape_pos(pad, layer);
        let mut offset = pad_shapes::offset(pad, layer);
        rotate_point(&mut offset, pad_shapes::orientation(pad));
        solid.set_pos(wx_c - offset);
        solid.offset = offset;

        if pad.padstack.drill.size.x > 0 {
            solid.set_hole(Hole::new(Shape::Segment(pad_shapes::effective_hole_shape(pad))));
            if let Some(hole) = solid.hole.as_mut() {
                hole.base.layers = PnsLayerRange::new(0, count - 1);
            }
        }

        let mut shapes = pad_shapes::effective_shapes(pad, layer);
        if shapes.len() == 1 {
            solid.set_shape(shapes.remove(0));
        } else {
            let poly = pad_shapes::effective_polygon(pad, layer, self.design_settings().max_error, ErrorLoc::Outside);
            if poly.outline_count() > 0 {
                solid.set_shape(Shape::Simple(ShapeSimple::from_line_chain(poly.coutline(0))));
            }
        }

        if solid.shape.is_none() {
            return Vec::new();
        }

        vec![solid]
    }

    fn sync_track(&self, track: &Track) -> Segment {
        let mut segment = Segment::new(Seg::new(track.start, track.end), net_handle(track.net));
        segment.set_width(track.width);
        segment.base.layers = PnsLayerRange::new(self.pns_layer(track.layer), self.pns_layer(track.layer));
        let mut parent = self.board_item(track.uuid, BoardItemKind::Other, track.layer, track.net);
        parent.has_solder_mask = track.has_solder_mask;
        parent.local_solder_mask_margin = track.local_solder_mask_margin;
        segment.base.set_parent(Some(parent));
        if track.locked {
            segment.base.mark(MK_LOCKED);
        }
        if self.generator_members.contains(&track.uuid) {
            segment.base.mark(MK_LOCKED);
        }
        segment
    }

    fn sync_arc(&self, track: &Track, mid: V2) -> Arc {
        let mut arc = Arc::new(ShapeArc::new(track.start, mid, track.end, track.width), net_handle(track.net));
        arc.base.layers = PnsLayerRange::new(self.pns_layer(track.layer), self.pns_layer(track.layer));
        arc.base.set_parent(Some(self.board_item(track.uuid, BoardItemKind::Other, track.layer, track.net)));
        if track.locked {
            arc.base.mark(MK_LOCKED);
        }
        if self.generator_members.contains(&track.uuid) {
            arc.base.mark(MK_LOCKED);
        }
        arc
    }

    fn sync_via(&self, pcb_via: &PcbVia) -> Via {
        let top = pcb_via.padstack.drill.start;
        let bottom = pcb_via.padstack.drill.end;
        let layers = self.set_layers_from_pcbnew(top, bottom);
        let drill = pcb_via.padstack.drill.size.x;
        let mut via = Via::new(pcb_via.pos, layers, 0, drill, net_handle(pcb_via.net), via_type(pcb_via.via_type));
        via.unconnected_layer_mode = UnconnectedLayerMode::KeepAll;
        via.set_diameter(0, pcb_via.padstack.copper_layer(F_CU).shape.size.x);
        via.base.set_parent(Some(self.board_item(pcb_via.uuid, BoardItemKind::Other, top, pcb_via.net)));
        if pcb_via.locked {
            via.base.mark(MK_LOCKED);
        }
        if self.generator_members.contains(&pcb_via.uuid) {
            via.base.mark(MK_LOCKED);
        }
        via.is_free = pcb_via.is_free;
        via.set_hole(Hole::make_circular_hole(pcb_via.pos, drill / 2, layers));
        via.set_hole_layers(layers);
        via
    }

    fn sync_graphical_item(&self, world: &mut World<'_>, node: NodeId, item: &PcbShape) {
        let layer = item.layer;
        let is_edge = layer == EDGE_CUTS || layer == MARGIN;

        if !is_edge && !layer.is_copper() {
            return;
        }

        let shapes = eda_shape::make_effective_shapes(&item.base);
        let compound = shapes.len() > 1;

        for mut shape in shapes {
            let mut solid = Solid::default();

            if is_edge {
                solid.base.layers = PnsLayerRange::new(0, self.copper_layer_count() - 1);
                solid.base.routable = false;
            } else {
                solid.base.layers = PnsLayerRange::new(self.pns_layer(layer), self.pns_layer(layer));
                solid.base.routable = true;
            }

            if layer == EDGE_CUTS {
                if let Shape::Segment(segment) = &mut shape {
                    segment.set_width(0);
                }
            }

            solid.anchor_points = eda_shape::get_connection_points(&item.base);
            solid.base.net = net_handle(item.net);
            solid.base.set_parent(Some(self.board_item(item.uuid, BoardItemKind::Other, layer, item.net)));
            solid.set_shape(shape);
            if compound {
                solid.base.is_compound_shape_primitive = true;
            }

            world.add_solid(node, solid);
        }
    }

    fn find_pad(&self, uuid: Kiid) -> Option<&'b Pad> {
        self.board.footprints.iter().flat_map(|f| f.pads.iter()).find(|p| p.uuid == uuid)
    }

    fn find_via(&self, uuid: Kiid) -> Option<&'b PcbVia> {
        self.board.tracks.iter().find_map(|t| match t {
            BoardTrack::Via(v) if v.uuid == uuid => Some(v),
            _ => None,
        })
    }

    fn via_flash_layer(&self, via: &PcbVia, layer: i32) -> bool {
        if layer == UNDEFINED_LAYER.0 {
            return true;
        }
        let layer = PcbLayerId(layer);
        if !layer.is_copper() {
            return false;
        }
        let pns = self.pns_layer(layer);
        let range = self.set_layers_from_pcbnew(via.padstack.drill.start, via.padstack.drill.end);
        range.start() <= pns && pns <= range.end()
    }

    fn parent_flash_layer(&self, item: ItemRef<'_>, layer: i32) -> Option<bool> {
        let parent = item.parent()?;
        if let Some(via) = self.find_via(parent.uuid) {
            return Some(self.via_flash_layer(via, layer));
        }
        if let Some(pad) = self.find_pad(parent.uuid) {
            return Some(pad_shapes::flash_layer(pad, PcbLayerId(layer)));
        }
        None
    }
}

impl RouterIface for KicadIface<'_> {
    fn sync_world(&self, world: &mut World<'_>, node: NodeId) {
        let mut worst_clearance = self.max_clearance_value;

        for drawing in &self.board.drawings {
            if let Drawing::Shape(shape) = drawing {
                self.sync_graphical_item(world, node, shape);
            }
        }

        for footprint in &self.board.footprints {
            for pad in &footprint.pads {
                for solid in self.sync_pad(pad) {
                    world.add_solid(node, solid);
                }
                if let Some(o) = self.resolver.parents[&pad.uuid].eval.clearance_overrides {
                    worst_clearance = worst_clearance.max(o);
                }
            }

            for drawing in &footprint.drawings {
                if let Drawing::Shape(shape) = drawing {
                    self.sync_graphical_item(world, node, shape);
                }
            }
        }

        for track in &self.board.tracks {
            match track {
                BoardTrack::Track(t) => match t.mid {
                    None => {
                        world.add_segment(node, self.sync_track(t), true);
                    }
                    Some(mid) => {
                        world.add_arc(node, self.sync_arc(t, mid), true);
                    }
                },
                BoardTrack::Via(v) => {
                    world.add_via(node, self.sync_via(v));
                }
            }
        }

        world.set_max_clearance(node, worst_clearance + self.resolver.clearance_epsilon());
    }

    fn add_item(&self, _item: ItemRef<'_>) {}

    fn update_item(&self, _item: ItemRef<'_>) {}

    fn remove_item(&self, _item: ItemRef<'_>) {}

    fn is_any_layer_visible(&self, _layer: &PnsLayerRange) -> bool {
        false
    }

    fn is_item_visible(&self, _item: ItemRef<'_>) -> bool {
        true
    }

    fn is_flashed_on_layer(&self, item: ItemRef<'_>, layer: i32) -> bool {
        if layer < 0 {
            return true;
        }
        if let Some(flashed) = self.parent_flash_layer(item, self.get_board_layer_from_pns_layer(layer)) {
            return flashed;
        }
        if let Some(via) = item.as_via() {
            return via.connects_layer(layer);
        }
        item.layers().overlaps_layer(layer)
    }

    fn is_flashed_on_layer_range(&self, item: ItemRef<'_>, layer: &PnsLayerRange) -> bool {
        let test = item.layers().intersection(layer);

        if item.parent().is_some_and(|p| self.find_via(p.uuid).is_some() || self.find_pad(p.uuid).is_some()) {
            return (test.start()..=test.end())
                .any(|l| self.parent_flash_layer(item, self.get_board_layer_from_pns_layer(l)) == Some(true));
        }

        if let Some(via) = item.as_via() {
            return (test.start()..=test.end()).any(|l| via.connects_layer(l));
        }

        test.start() <= test.end()
    }

    fn is_pns_copper_layer(&self, pns_layer: i32) -> bool {
        PcbLayerId(self.get_board_layer_from_pns_layer(pns_layer)).is_copper()
    }

    fn display_item(&self, _item: ItemRef<'_>, _clearance: i32, _edit: bool, _flags: i32) {}

    fn display_path_line(&self, _line: &ShapeLineChain, _importance: i32) {}

    fn display_ratline(&self, _ratline: &ShapeLineChain, _net: NetHandle) {}

    fn hide_item(&self, _item: ItemRef<'_>) {}

    fn commit(&self) {}

    fn import_sizes(
        &self,
        world: &World<'_>,
        sizes: &mut SizesSettings,
        start_item: Option<ItemRef<'_>>,
        _net: NetHandle,
        start_position: V2D,
    ) -> bool {
        KicadIface::import_sizes(self, world, sizes, start_item, start_position)
    }

    fn stackup_height(&self, first_layer: i32, second_layer: i32) -> i32 {
        self.pns_stackup_height(first_layer, second_layer)
    }

    fn erase_view(&self) {}

    fn get_net_code(&self, net: NetHandle) -> i32 {
        net_code(net)
    }

    fn get_net_name(&self, net: NetHandle) -> String {
        self.resolver.net_name(net)
    }

    fn update_net(&self, _net: NetHandle) {}

    fn get_orphaned_net_handle(&self) -> NetHandle {
        NetHandle(1)
    }

    fn get_rule_resolver(&self) -> Option<&dyn RuleResolver> {
        Some(&self.resolver)
    }

    fn get_debug_decorator(&self) -> Option<&dyn DebugDecorator> {
        None
    }

    fn calculate_routed_path_length(
        &self,
        world: &World<'_>,
        line: &ItemSet,
        start_pad: Option<&Solid>,
        end_pad: Option<&Solid>,
        net_class: Option<&str>,
    ) -> i64 {
        self.routed_path_length(world, line, start_pad, end_pad, net_class)
    }

    fn calculate_routed_path_delay(
        &self,
        world: &World<'_>,
        line: &ItemSet,
        start_pad: Option<&Solid>,
        end_pad: Option<&Solid>,
        net_class: Option<&str>,
    ) -> i64 {
        self.routed_path_delay(world, line, start_pad, end_pad, net_class)
    }

    fn calculate_length_for_delay(
        &self,
        desired_delay: i64,
        width: i32,
        is_diff_pair_coupled: bool,
        diff_pair_coupling_gap: i32,
        pns_layer: i32,
        net_class: Option<&str>,
    ) -> i64 {
        self.length_for_delay(desired_delay, width, is_diff_pair_coupled, diff_pair_coupling_gap, pns_layer, net_class)
    }

    fn calculate_delay_for_shape_line_chain(
        &self,
        shape: &ShapeLineChain,
        width: i32,
        is_diff_pair_coupled: bool,
        diff_pair_coupling_gap: i32,
        pns_layer: i32,
        net_class: Option<&str>,
    ) -> i64 {
        self.delay_for_shape_line_chain(shape, width, is_diff_pair_coupled, diff_pair_coupling_gap, pns_layer, net_class)
    }

    fn get_effective_net_class(&self, item: &BoardItemRef) -> Option<String> {
        self.effective_net_class_name(item)
    }

    fn tuning_board_items(&self) -> &TuningBoardItems {
        &self.tuning_items
    }

    fn get_board_layer_from_pns_layer(&self, layer: i32) -> i32 {
        let count = self.copper_layer_count();
        if layer < 0 || layer >= count {
            return UNDEFINED_LAYER.0;
        }
        if layer == 0 {
            return F_CU.0;
        }
        if layer == count - 1 {
            return B_CU.0;
        }
        (layer + 1) * 2
    }

    fn get_pns_layer_from_board_layer(&self, layer: i32) -> i32 {
        if layer < 0 {
            return -1;
        }
        if layer == F_CU.0 {
            return 0;
        }
        if layer == B_CU.0 {
            return self.copper_layer_count() - 1;
        }
        (layer / 2) - 1
    }

    fn get_zone_name(&self, zone: &BoardItemRef) -> String {
        self.board.zones.iter().find(|z| z.uuid == zone.uuid).map_or_else(String::new, |z| z.name.clone())
    }
}
