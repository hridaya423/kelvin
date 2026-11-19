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
fn trace_issue18045_skew_paths() {
    let reference = std::env::var("KELVIN_REF").unwrap();
    let dir: PathBuf = [reference.as_str(), "kicad/qa/data/pcbnew/issue18045"].iter().collect();
    let board = crate::pcb::parse_board(&std::fs::read_to_string(dir.join("test_proj.kicad_pcb")).unwrap()).unwrap();
    let project = ProjectFile::parse(&std::fs::read_to_string(dir.join("test_proj.kicad_pro")).unwrap()).unwrap();
    let rules = BoardRules::new(&board, Some(&project), None);
    let iface = KicadIface::new(&board, &rules, Some(&project), true).unwrap();
    let mut router = Router::new(&iface);
    router.load_settings(RoutingSettings::default());
    router.sync_world();
    let world = router.get_world();

    for uuid in ["d0898958-87cf-40cb-8fbd-66754664d042", "d95a6f0a-c6e5-40c8-83e6-16ec79d984cc"] {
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
                    eprintln!("line layer {:?} width {} length {} points {} arcs {}", line.base.layers, line.width, line.line.length(), line.line.point_count(), line.line.arc_count());
                    for i in 0..line.line.point_count() {
                        eprintln!("pt {:?}", line.line.cpoint(i));
                    }
                }
                None => eprintln!("item kind {} at {:?}", item.kind(), item.anchor(0)),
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
