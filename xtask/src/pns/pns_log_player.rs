// Port of KiCad 10.0.8 qa/tools/pns/pns_log_player.cpp.

use kelvin_engine::geom::vector2d::V2D;
use kelvin_engine::router::pns_itemset::ItemSet;
use kelvin_engine::router::pns_kicad_iface::KicadIface;
use kelvin_engine::router::pns_logger::EventType;
use kelvin_engine::router::pns_node::World;
use kelvin_engine::router::pns_router::Router;
use kelvin_engine::router::pns_routing_settings::{PnsMode, RoutingSettings};

use super::pns_log_file::{CommitState, PnsLogFile};

fn create_router<'r>(iface: &'r KicadIface<'_>) -> Router<'r> {
    let mut router = Router::new(iface);
    router.clear_world();
    router.sync_world();

    router.load_settings(RoutingSettings::default());
    router.settings_mut().set_mode(PnsMode::Walkaround);
    let mut sizes = router.sizes().clone();
    sizes.track_width = 250000;
    router.update_sizes(&sizes);
    router
}

pub fn get_router_updated_items<'a>(router: &'a mut Router<'_>) -> CommitState<'a> {
    let (removed, added, _heads) = router.get_updated_items();
    let world = router.get_world();

    CommitState {
        removed_ids: removed.iter().filter_map(|id| world.item(*id).parent()).map(|p| p.uuid).collect(),
        added_items: added.iter().map(|id| world.item(*id)).collect(),
    }
}

pub fn replay_log<'r>(log: &PnsLogFile, iface: &'r KicadIface<'_>) -> Router<'r> {
    let mut router = create_router(iface);
    router.load_settings(log.routing_settings.clone());

    let total_events = log.event_count();
    router.set_mode(log.mode);
    if let Some(view) = log.view_area {
        router.set_visible_view_area(view);
    }

    for (i, evt) in log.events().enumerate() {
        let event_idx = i + 1;
        let items = log.items_by_id(&evt);
        let world = router.get_world();

        let ritem = items.first().copied().flatten().and_then(|p| world.find_item_by_parent(World::ROOT, &p));
        let routing_layer = ritem.map_or(evt.layer, |id| world.item(id).layers().start());

        let mut ritems = ItemSet::new();
        for item in items.iter().flatten() {
            if let Some(router_item) = world.find_item_by_parent(World::ROOT, item) {
                ritems.add(router_item);
            }
        }

        let p = evt.p;
        let start_position = V2D { x: f64::from(p.x), y: f64::from(p.y) };
        let import_sizes = |router: &mut Router<'r>| {
            let mut sizes = router.sizes().clone();
            iface.set_start_layer_from_pns(routing_layer);
            let world = router.get_world();
            iface.import_sizes(world, &mut sizes, ritem.map(|id| world.item(id)), start_position);
            router.update_sizes(&sizes);
        };

        match evt.event_type {
            EventType::StartRoute => {
                import_sizes(&mut router);
                let status = router.start_routing(p, ritem, routing_layer);
                println!(
                    "  event [{event_idx}/{total_events}]: route-start ({}, {}), layer {routing_layer}, startitem {} status {}",
                    p.x,
                    p.y,
                    if ritem.is_some() { "found" } else { "none" },
                    i32::from(status)
                );
            }
            EventType::StartMultidrag | EventType::StartDrag => {
                import_sizes(&mut router);
                let status = router.start_dragging_set(p, ritems, 0);
                println!("  event [{event_idx}/{total_events}]: drag-start ({}, {}) status {}", p.x, p.y, i32::from(status));
            }
            EventType::Fix => {
                let status = router.fix_route(p, ritem, false, false);
                println!("  event [{event_idx}/{total_events}]: fix ({}, {}) ret {}", p.x, p.y, i32::from(status));
            }
            EventType::Unfix => {
                println!("  event [{event_idx}/{total_events}]: unfix");
                router.undo_last_segment();
            }
            EventType::Move => {
                router.move_to(p, ritem);
            }
            EventType::ToggleVia => {
                println!("  event [{event_idx}/{total_events}]: toggle-via");
                router.toggle_via_placement();
            }
            EventType::Abort => {}
        }
    }

    router
}

pub struct Comparison {
    pub kicad: Result<(), String>,
    pub strict: Result<(), String>,
}

pub fn compare_results(router: &mut Router<'_>, log: &PnsLogFile) -> Comparison {
    let cstate = get_router_updated_items(router);
    println!("  Comparing {} added/{} removed items", cstate.added_items.len(), cstate.removed_ids.len());
    let expected = log.expected_result();
    let strict = cstate.strict_compare(&expected);
    match &strict {
        Ok(()) => println!("  strict check: the commit equals the log"),
        Err(difference) => {
            println!("  strict check: FAIL: {difference}");
            if std::env::var_os("KELVIN_PNS_VERBOSE").is_some() {
                for item in &cstate.added_items {
                    println!("    router added {}", crate::pns::pns_log_file::format_item(*item));
                }
                for item in &expected.added_items {
                    println!("    log added    {}", crate::pns::pns_log_file::format_item(*item));
                }
            }
        }
    }
    Comparison { kicad: cstate.compare(&expected), strict }
}
