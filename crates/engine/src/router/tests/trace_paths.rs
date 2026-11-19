use std::path::PathBuf;

use crate::kiid::Kiid;
use crate::project::project_file::ProjectFile;
use crate::router::pns_item::{BoardItemKind, BoardItemRef, ItemId};
use crate::router::pns_kicad_iface::{BoardRules, KicadIface};
use crate::router::pns_node::World;
use crate::router::pns_router::{Router, RouterIface};
use crate::router::pns_routing_settings::RoutingSettings;
use crate::router::pns_topology::Topology;

#[test]
#[ignore]
fn trace_tuning_paths() {
    let reference = std::env::var("KELVIN_REF").unwrap();
    let board_path: PathBuf = [reference.as_str(), std::env::var("KELVIN_TRACE_BOARD").unwrap().as_str()].iter().collect();
    let board = crate::pcb::parse_board(&std::fs::read_to_string(&board_path).unwrap()).unwrap();
    let project = ProjectFile::parse(&std::fs::read_to_string(board_path.with_extension("kicad_pro")).unwrap()).unwrap();
    let rules = BoardRules::new(&board, Some(&project), None);
    let iface = KicadIface::new(&board, &rules, Some(&project), true).unwrap();
    let mut router = Router::new(&iface);
    router.load_settings(RoutingSettings::default());
    router.sync_world();
    let world = router.get_world();
    let points = std::env::var("KELVIN_TRACE_POINTS").is_ok();

    for uuid in std::env::var("KELVIN_TRACE_UUIDS").unwrap().split(',') {
        let parent = BoardItemRef {
            uuid: Kiid::parse(uuid).unwrap(),
            kind: BoardItemKind::Other,
            layer: 0,
            net: None,
            has_solder_mask: false,
            local_solder_mask_margin: None,
        };
        let start: ItemId = *world.find_items_by_parent(World::ROOT, Some(&parent)).first().unwrap();
        let topo = Topology::new(World::ROOT, Some(&iface));
        let mut start_pad = None;
        let mut end_pad = None;
        let path = topo.assemble_tuning_path(world, &iface, iface.tuning_board_items(), start, Some(&mut start_pad), Some(&mut end_pad));
        eprintln!("path from {uuid}");
        for entry in &path.items {
            let item = entry.get(world);
            match item.as_line() {
                Some(line) => {
                    eprintln!(
                        "line layer {:?} width {} length {} from {:?} to {:?} points {} arcs {}",
                        line.base.layers,
                        line.width,
                        line.line.length(),
                        line.line.cpoint(0),
                        line.line.clast_point(),
                        line.line.point_count(),
                        line.line.arc_count()
                    );
                    if points {
                        for i in 0..line.line.point_count() {
                            eprintln!("pt {:?}", line.line.cpoint(i));
                        }
                        for arc in line.line.carcs() {
                            eprintln!("arc {:?} {:?} {:?} centre {:?} radius {} length {}", arc.p0(), arc.arc_mid(), arc.p1(), arc.center(), arc.radius(), arc.length());
                        }
                    }
                }
                None => eprintln!("item kind {} at {:?} layers {:?}", item.kind(), item.anchor(0), item.layers()),
            }
        }
        let pad_at = |id: Option<ItemId>| id.map(|id| world.item(id).anchor(0));
        eprintln!("start pad {:?} end pad {:?}", pad_at(start_pad), pad_at(end_pad));
        let solid = |id: Option<ItemId>| id.and_then(|id| world.item(id).as_solid());
        let routed = iface.calculate_routed_path_length(world, &path, solid(start_pad), solid(end_pad), None);
        eprintln!("routed length {routed}");
    }
    panic!("trace");
}
