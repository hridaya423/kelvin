use std::collections::BTreeSet;

use crate::geom::seg::Seg;
use crate::geom::shape::ShapeRef;
use crate::geom::V2;
use crate::libeval::drc_rule::{DrcConstraintType, DrcRuleCondition};
use crate::pcb::layer::{PcbLayerId, B_CU, F_CU};
use crate::router::pns_item::{ItemKey, ItemRef, NetHandle};
use crate::router::pns_kicad_iface::net_code;
use crate::router::pns_layerset::PnsLayerRange;
use crate::router::pns_node::{CollisionSearchOptions, World};
use crate::router::pns_router::RouterIface;
use crate::router::pns_segment::Segment;
use crate::router::pns_via::{Via, ViaType};

use super::RouterTool;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldProbe {
    Track { layer: PcbLayerId, width: i32 },
    Via { diameter: i32, drill: i32 },
}

impl RouterTool {
    pub fn pair_sizes(&mut self) -> (i32, i32, i32) {
        self.with(|_, router, _| {
            let sizes = router.sizes();
            (sizes.diff_pair_width, sizes.diff_pair_gap, sizes.diff_pair_via_gap())
        })
    }

    pub fn clearances_read_only_item_classes(&self) -> bool {
        let engine = self.iface().rules().engine();
        [DrcConstraintType::Clearance, DrcConstraintType::HoleClearance, DrcConstraintType::HoleToHole, DrcConstraintType::EdgeClearance, DrcConstraintType::PhysicalClearance, DrcConstraintType::PhysicalHoleClearance]
            .into_iter()
            .flat_map(|kind| engine.constraints(kind))
            .all(|constraint| engine.condition(constraint).is_none_or(DrcRuleCondition::reads_only_item_classes))
    }

    pub fn visit_obstacles(&mut self, net: NetHandle, partner: Option<NetHandle>, probe: FieldProbe, centre: V2, radius: i32, visit: &mut dyn FnMut(ShapeRef<'_>, i32, i32)) {
        self.with(|iface, router, _| {
            let world = router.get_world();
            let foreign = |item: ItemRef<'_>| partner != Some(item.net());
            let options = CollisionSearchOptions { filter: Some(&foreign), ..CollisionSearchOptions::default() };
            let mut found = BTreeSet::new();
            match probe {
                FieldProbe::Track { layer, width } => {
                    let pns_layer = iface.get_pns_layer_from_board_layer(layer.0);
                    let mut segment = Segment::new(Seg::new(centre, centre), net);
                    segment.set_width(2 * radius);
                    segment.base.set_layer(pns_layer);
                    let head = ItemRef::from(&segment);
                    world.query_colliding(World::ROOT, head, &mut found, &options);
                    for obstacle in &found {
                        let item = world.resolve(obstacle.item, head);
                        if let Some(shape) = item.shape(pns_layer) {
                            visit(shape, obstacle.clearance + width / 2, net_code(item.net()));
                        }
                    }
                }
                FieldProbe::Via { diameter, drill } => {
                    let layers = PnsLayerRange::new(iface.get_pns_layer_from_board_layer(F_CU.0), iface.get_pns_layer_from_board_layer(B_CU.0));
                    let via = Via::new(centre, layers, 2 * radius, 2 * radius, net, ViaType::Through);
                    let head = ItemRef::from(&via);
                    world.query_colliding(World::ROOT, head, &mut found, &options);
                    for obstacle in &found {
                        let item = world.resolve(obstacle.item, head);
                        let part = if obstacle.head == ItemKey::HeadHole { drill } else { diameter };
                        if let Some(shape) = item.shape(item.layers().start()) {
                            visit(shape, obstacle.clearance + part / 2, net_code(item.net()));
                        }
                    }
                }
            }
        });
    }
}
