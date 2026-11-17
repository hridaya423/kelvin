// Port of KiCad 10.0.8 pcbnew/router/pns_kicad_iface.cpp (PNS_KICAD_IFACE_BASE).

mod drc_engine;
mod eda_shape;
mod net_settings;
mod pad_shapes;
mod rule_resolver;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;

use crate::geom::seg::Seg;
use crate::geom::shape::Shape;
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
use crate::project::project_file::ProjectFile;

use super::pns_arc::Arc;
use super::pns_debug_decorator::DebugDecorator;
use super::pns_hole::Hole;
use super::pns_item::{BoardItemKind, BoardItemRef, Item, ItemId, ItemRef, NetHandle, ARC_T, MK_LOCKED, SEGMENT_T, SOLID_T, VIA_T};
use super::pns_itemset::ItemSet;
use super::pns_layerset::PnsLayerRange;
use super::pns_node::{Constraint, ConstraintType, NodeId, RuleResolver, World};
use super::pns_router::RouterIface;
use super::pns_segment::Segment;
use super::pns_sizes_settings::SizesSettings;
use super::pns_solid::Solid;
use super::pns_via::{UnconnectedLayerMode, Via, ViaType};

pub use drc_engine::{DesignSettings, DrcEngine, EvalItem, ItemType, NetClass};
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
        if nc.tuning_profile.as_deref().is_some_and(|p| !p.is_empty()) {
            return Err(unsupported("netclass tuning profiles", Kiid::default()));
        }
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
}

impl<'b> KicadIface<'b> {
    pub fn new(board: &'b Board, project: &ProjectFile) -> Result<KicadIface<'b>, KicadIfaceError> {
        if !board.generators.is_empty() {
            return Err(unsupported("generators (tuning patterns)", Kiid::default()));
        }

        let classes = net_classes(project)?;
        let settings = project.net_settings();
        let mut net_class_indices = Vec::with_capacity(board.nets.len());
        for name in &board.nets {
            let class = net_settings::get_effective_net_class(&settings, name)?;
            net_class_indices.push(classes.iter().position(|nc| nc.name == class).unwrap_or(0));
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

        Ok(KicadIface {
            board,
            resolver: PcbnewRuleResolver::new(drc, parents, DRC_EPSILON),
            max_clearance_value,
            start_layer: Cell::new(-1),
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
            let poly = pad_shapes::effective_polygon(pad, layer, self.design_settings().max_error);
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
        segment
    }

    fn sync_arc(&self, track: &Track, mid: V2) -> Arc {
        let mut arc = Arc::new(ShapeArc::new(track.start, mid, track.end, track.width), net_handle(track.net));
        arc.base.layers = PnsLayerRange::new(self.pns_layer(track.layer), self.pns_layer(track.layer));
        arc.base.set_parent(Some(self.board_item(track.uuid, BoardItemKind::Other, track.layer, track.net)));
        if track.locked {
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

    pub fn inherit_track_width(&self, world: &World<'_>, item: ItemRef<'_>, start_position: V2) -> Option<i32> {
        let try_get_track_width = |i: ItemRef<'_>| match i.kind() {
            SEGMENT_T | ARC_T => i.width(),
            _ => -1,
        };

        let item_track_width = try_get_track_width(item);
        if item_track_width > 0 {
            return Some(item_track_width);
        }

        let p = match item.kind() {
            VIA_T | SOLID_T => item.anchor(0),
            _ => return None,
        };

        let node = item.owning_node(world).expect("an item that inherits a width belongs to a node");
        let jt = world.find_joint_for(node, p, &item).expect("a pad or via has a joint at its position");
        let linked: Vec<ItemId> = jt
            .link_list()
            .iter()
            .copied()
            .filter(|id| Some(*id) != item.id)
            .filter(|id| world.item(*id).of_kind(SEGMENT_T | ARC_T))
            .collect();

        if linked.is_empty() {
            return None;
        }

        let start_layer = self.start_layer.get();

        if start_position != V2::ZERO {
            let mut closest = None;
            let mut min_dist = i64::MAX;

            for id in &linked {
                let li = world.item(*id);
                if li.layer() != start_layer {
                    continue;
                }
                let anchor0 = li.anchor(0);
                let anchor1 = li.anchor(1);
                let other_end = if (anchor0 - p).squared_euclidean_norm() > (anchor1 - p).squared_euclidean_norm() { anchor0 } else { anchor1 };
                let dist = (other_end - start_position).squared_euclidean_norm();
                if dist < min_dist {
                    min_dist = dist;
                    closest = Some(li);
                }
            }

            if let Some(closest) = closest {
                let w = try_get_track_width(closest);
                if w > 0 {
                    return Some(w);
                }
            }
        }

        let mut min_current_layer = i32::MAX;
        let mut min_all_layers = i32::MAX;

        for id in &linked {
            let li = world.item(*id);
            let w = try_get_track_width(li);
            if w > 0 {
                min_all_layers = min_all_layers.min(w);
                if li.layer() == start_layer {
                    min_current_layer = min_current_layer.min(w);
                }
            }
        }

        if min_all_layers == i32::MAX {
            return None;
        }

        Some(if min_current_layer < i32::MAX { min_current_layer } else { min_all_layers })
    }

    fn query_dummy(&self, ty: ConstraintType, a: &Item, b: Option<&Item>, layer: i32, constraint: &mut Constraint) -> bool {
        self.resolver.query_constraint(ty, Some(a.as_ref()), b.map(Item::as_ref), layer, constraint)
    }

    pub fn import_sizes(
        &self,
        world: &World<'_>,
        sizes: &mut SizesSettings,
        start_item: Option<ItemRef<'_>>,
        start_position: V2D,
    ) -> bool {
        let bds = self.design_settings().clone();
        let mut constraint = Constraint::default();

        if let Some(item) = start_item {
            if self.start_layer.get() < 0 {
                self.start_layer.set(item.layer());
            }
        }
        let start_layer = self.start_layer.get();

        sizes.clearance = bds.min_clearance;
        sizes.min_clearance = bds.min_clearance;
        sizes.clearance_source = "board minimum clearance".to_string();

        let mut start_anchor = 0;
        let start_pos_int = V2::new(start_position.x as i32, start_position.y as i32);

        if let Some(item) = start_item.filter(|i| i.kind() == SEGMENT_T) {
            let anchor0_distance = start_pos_int.distance(item.anchor(0));
            let anchor1_distance = start_pos_int.distance(item.anchor(1));
            if anchor1_distance < anchor0_distance {
                start_anchor = 1;
            }
        }

        let dummy_track = |net: NetHandle, anchor: V2| {
            let mut segment = Segment::new(Seg::new(anchor, anchor), net);
            segment.base.layers = PnsLayerRange::new(start_layer, start_layer);
            Item::Segment(segment)
        };

        if let Some(item) = start_item {
            let dummy = dummy_track(item.net(), item.anchor(start_anchor));
            if self.query_dummy(ConstraintType::Clearance, &dummy, None, start_layer, &mut constraint)
                && constraint.value.min() >= bds.min_clearance
            {
                sizes.clearance = constraint.value.min();
                sizes.clearance_source = constraint.rule_name.clone();
            }
        }

        let mut track_width = bds.track_min_width;
        let mut found = false;
        sizes.width_source = "board minimum track width".to_string();

        if bds.use_connected_track_width {
            if let Some(item) = start_item {
                if let Some(w) = self.inherit_track_width(world, item, start_pos_int) {
                    track_width = w;
                    found = true;
                    sizes.width_source = "existing track".to_string();
                }
            }
        }

        if !found {
            if let Some(item) = start_item {
                let dummy = dummy_track(item.net(), item.anchor(start_anchor));
                if self.query_dummy(ConstraintType::Width, &dummy, None, start_layer, &mut constraint) {
                    track_width = track_width.max(constraint.value.opt());
                    found = true;
                    if track_width == constraint.value.opt() {
                        sizes.width_source = constraint.rule_name.clone();
                    }
                }
            }
        }

        if !found {
            let current = self.resolver.drc.classes[0].track_width.unwrap_or(0);
            track_width = track_width.max(current);
            sizes.width_source = "netclass 'Default'".to_string();
        }

        sizes.track_width = track_width;
        sizes.board_min_track_width = bds.track_min_width;
        sizes.track_width_is_explicit = !bds.use_connected_track_width;

        let mut via_diameter = bds.vias_min_size;
        let mut via_drill = bds.min_through_drill;
        let item_net = start_item.map_or(NetHandle::NULL, |i| i.net());
        let dummy_via = Item::Via(Via::new(V2::ZERO, PnsLayerRange::default(), 0, 0, item_net, ViaType::Through));
        let coupled_net = start_item.map_or(NetHandle::NULL, |i| self.resolver.dp_coupled_net(i.net()));
        let coupled_via = Item::Via(Via::new(V2::ZERO, PnsLayerRange::default(), 0, 0, coupled_net, ViaType::Through));

        if start_item.is_some() {
            if self.query_dummy(ConstraintType::ViaDiameter, &dummy_via, None, start_layer, &mut constraint) {
                via_diameter = via_diameter.max(constraint.value.opt());
            }
            if self.query_dummy(ConstraintType::ViaHole, &dummy_via, None, start_layer, &mut constraint) {
                via_drill = via_drill.max(constraint.value.opt());
            }
        } else {
            let default = &self.resolver.drc.classes[0];
            via_diameter = default.via_diameter.unwrap_or(0);
            via_drill = default.via_drill.unwrap_or(0);
        }

        sizes.via_diameter = via_diameter;
        sizes.via_drill = via_drill;

        let mut diff_pair_width = bds.track_min_width;
        let mut diff_pair_gap = bds.min_clearance;
        let mut diff_pair_via_gap = bds.min_clearance;
        sizes.diff_pair_width_source = "board minimum track width".to_string();
        sizes.diff_pair_gap_source = "board minimum clearance".to_string();
        found = false;

        if bds.use_connected_track_width {
            if let Some(item) = start_item {
                if let Some(w) = self.inherit_track_width(world, item, start_pos_int) {
                    diff_pair_width = w;
                    found = true;
                }
            }
        }

        if let Some(item) = start_item {
            let dummy = dummy_track(item.net(), item.anchor(0));
            let coupled = dummy_track(coupled_net, item.anchor(0));

            if !found && self.query_dummy(ConstraintType::Width, &dummy, Some(&coupled), start_layer, &mut constraint) {
                diff_pair_width = diff_pair_width.max(constraint.value.opt());
                if diff_pair_width == constraint.value.opt() {
                    sizes.diff_pair_width_source = constraint.rule_name.clone();
                }
            }

            if self.query_dummy(ConstraintType::DiffPairGap, &dummy, Some(&coupled), start_layer, &mut constraint) {
                diff_pair_gap = diff_pair_gap.max(constraint.value.opt());
                diff_pair_via_gap = diff_pair_via_gap.max(constraint.value.opt());
                if diff_pair_gap == constraint.value.opt() {
                    sizes.diff_pair_gap_source = constraint.rule_name.clone();
                }
            }
        } else {
            let default = &self.resolver.drc.classes[0];
            diff_pair_width = default.diff_pair_width.unwrap_or(0);
            diff_pair_gap = default.diff_pair_gap.unwrap_or(0);
            diff_pair_via_gap = default.diff_pair_via_gap.unwrap_or(diff_pair_gap);
            sizes.diff_pair_width_source = "user choice".to_string();
            sizes.diff_pair_gap_source = "user choice".to_string();
        }

        sizes.diff_pair_width = diff_pair_width;
        sizes.diff_pair_gap = diff_pair_gap;
        sizes.diff_pair_via_gap = diff_pair_via_gap;
        sizes.diff_pair_via_gap_same_as_trace_gap = false;

        let mut hole_to_hole_min = bds.hole_to_hole_min;
        if self.query_dummy(ConstraintType::HoleToHole, &dummy_via, Some(&dummy_via), -1, &mut constraint) {
            hole_to_hole_min = constraint.value.min();
        }
        sizes.hole_to_hole = hole_to_hole_min;

        if self.query_dummy(ConstraintType::HoleToHole, &dummy_via, Some(&coupled_via), -1, &mut constraint) {
            hole_to_hole_min = constraint.value.min();
        }
        sizes.diff_pair_hole_to_hole = hole_to_hole_min.max(sizes.hole_to_hole);

        let mut copper_to_hole = bds.hole_clearance;
        for ty in [ConstraintType::HoleClearance, ConstraintType::PhysicalHoleClearance] {
            if self.query_dummy(ty, &dummy_via, Some(&coupled_via), -1, &mut constraint) {
                copper_to_hole = copper_to_hole.max(constraint.value.min());
            }
            if self.query_dummy(ty, &coupled_via, Some(&dummy_via), -1, &mut constraint) {
                copper_to_hole = copper_to_hole.max(constraint.value.min());
            }
        }
        sizes.diff_pair_copper_to_hole = copper_to_hole;

        true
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

    fn stackup_height(&self, _first_layer: i32, _second_layer: i32) -> i32 {
        0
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
        _world: &World<'_>,
        _line: &ItemSet,
        _start_pad: Option<&Solid>,
        _end_pad: Option<&Solid>,
        _net_class: Option<&str>,
    ) -> i64 {
        0
    }

    fn calculate_routed_path_delay(
        &self,
        _world: &World<'_>,
        _line: &ItemSet,
        _start_pad: Option<&Solid>,
        _end_pad: Option<&Solid>,
        _net_class: Option<&str>,
    ) -> i64 {
        0
    }

    fn calculate_length_for_delay(
        &self,
        _desired_delay: i64,
        _width: i32,
        _is_diff_pair_coupled: bool,
        _diff_pair_coupling_gap: i32,
        _pns_layer: i32,
        _net_class: Option<&str>,
    ) -> i64 {
        0
    }

    fn calculate_delay_for_shape_line_chain(
        &self,
        _shape: &ShapeLineChain,
        _width: i32,
        _is_diff_pair_coupled: bool,
        _diff_pair_coupling_gap: i32,
        _pns_layer: i32,
        _net_class: Option<&str>,
    ) -> i64 {
        0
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
