use crate::geom::V2;
use crate::router::pns_item::{NetHandle, SEGMENT_T};
use crate::router::pns_node::World;
use crate::settings::layer_ids::{B_CU, F_CU};

use super::fixtures::{points, segment, through_via, world, NET};
use super::mocks::MockRuleResolver;

const W: i32 = 100000;

#[test]
fn node_assemble_line_follows_corners_and_reversed_segments() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let s0 = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();
    let s1 = world.add_segment(World::ROOT, segment((1000000, 0), (2000000, 1000000), F_CU, NET, W), false).unwrap();
    let s2 = world.add_segment(World::ROOT, segment((3000000, 1000000), (2000000, 1000000), F_CU, NET, W), false).unwrap();

    let mut origin = -1;
    let line = world.assemble_line_ex(World::ROOT, s1, Some(&mut origin), false, false, true);

    assert_eq!(points(&line.line), vec![(0, 0), (1000000, 0), (2000000, 1000000), (3000000, 1000000)]);
    assert_eq!(line.links, vec![s0, s1, s2]);
    assert_eq!(origin, 1);
    assert_eq!(line.width(), W);
    assert_eq!(line.base.net, NET);
}

#[test]
fn node_assemble_line_stops_at_branch_joint() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let s0 = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();
    let s1 = world.add_segment(World::ROOT, segment((1000000, 0), (2000000, 1000000), F_CU, NET, W), false).unwrap();
    world.add_segment(World::ROOT, segment((3000000, 1000000), (2000000, 1000000), F_CU, NET, W), false).unwrap();
    world.add_segment(World::ROOT, segment((2000000, 1000000), (2000000, 3000000), F_CU, NET, W), false).unwrap();

    let line = world.assemble_line(World::ROOT, s1);

    assert_eq!(points(&line.line), vec![(0, 0), (1000000, 0), (2000000, 1000000)]);
    assert_eq!(line.links, vec![s0, s1]);
}

#[test]
fn node_follow_line_stops_at_width_change_only_without_mismatch() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let s0 = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();
    let s1 = world.add_segment(World::ROOT, segment((1000000, 0), (2000000, 1000000), F_CU, NET, 2 * W), false).unwrap();

    assert_eq!(world.assemble_line(World::ROOT, s0).links, vec![s0, s1]);
    assert_eq!(world.assemble_line_ex(World::ROOT, s0, None, false, false, false).links, vec![s0]);
    let joint = world.find_joint(World::ROOT, V2::new(1000000, 0), F_CU, NET).unwrap();
    assert!(!joint.is_line_corner(&world, false));
    assert_eq!(joint.link_list(), &[s0, s1]);
}

#[test]
fn node_touch_joint_merges_layers_through_a_via() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let s0 = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();
    let via = world.add_via(World::ROOT, through_via((1000000, 0), NET));
    let s1 = world.add_segment(World::ROOT, segment((1000000, 0), (2000000, 0), B_CU, NET, W), false).unwrap();

    assert_eq!(world.joint_count(World::ROOT), 3);

    let jt = world.find_joint(World::ROOT, V2::new(1000000, 0), B_CU, NET).unwrap();
    assert_eq!(jt.link_list(), &[s0, via, s1]);
    assert_eq!((jt.layers.start(), jt.layers.end()), (F_CU, B_CU));
    assert_eq!(jt.link_count(&world, -1), 3);
    assert_eq!(jt.link_count(&world, SEGMENT_T), 2);
    assert!(!jt.is_line_corner(&world, false));
    assert!(jt.is_non_fanout_via(&world));
    assert_eq!(jt.via(&world), Some(via));

    assert!(world.find_joint(World::ROOT, V2::new(0, 0), B_CU, NET).is_none());
    assert!(world.find_joint(World::ROOT, V2::new(1000000, 0), F_CU, NetHandle(2)).is_none());

    world.remove(World::ROOT, via);
    let jt = world.find_joint(World::ROOT, V2::new(1000000, 0), F_CU, NET).unwrap();
    assert_eq!(jt.link_list(), &[s0, s1]);
    assert!(jt.is_line_corner(&world, false));
}

#[test]
fn node_lock_joint() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let s0 = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();
    world.add_segment(World::ROOT, segment((1000000, 0), (2000000, 0), F_CU, NET, W), false).unwrap();

    let probe = world.item(s0).to_item().unwrap();
    world.lock_joint(World::ROOT, V2::new(1000000, 0), &probe.as_ref(), true);

    assert!(world.find_joint(World::ROOT, V2::new(1000000, 0), F_CU, NET).unwrap().is_locked());
    assert!(!world.find_joint(World::ROOT, V2::new(0, 0), F_CU, NET).unwrap().is_locked());
    assert_eq!(world.assemble_line_ex(World::ROOT, s0, None, true, false, true).links, vec![s0]);
    assert_eq!(world.assemble_line(World::ROOT, s0).links.len(), 2);
}

#[test]
fn node_branch_overrides_and_commit() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let a = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();
    let b = world.add_segment(World::ROOT, segment((1000000, 0), (2000000, 0), F_CU, NET, W), false).unwrap();

    let br = world.branch(World::ROOT);
    assert_eq!(world.depth(br), 1);
    assert_eq!(world.get_parent(br), Some(World::ROOT));
    assert_eq!(world.root(br), World::ROOT);
    assert!(world.has_children(World::ROOT));

    world.remove(br, b);
    let c = world.add_segment(br, segment((1000000, 0), (1000000, 1000000), F_CU, NET, W), false).unwrap();

    assert!(world.overrides(br, b));
    assert_eq!(world.index_size(World::ROOT), 2);
    assert_eq!(world.index_size(br), 1);
    assert_eq!(world.get_updated_items(br), (vec![b], vec![c]));
    assert_eq!(world.all_items_in_net(br, NET, -1).into_iter().collect::<Vec<_>>(), vec![a, c]);
    assert_eq!(world.all_items_in_net(World::ROOT, NET, -1).into_iter().collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(world.find_joint(br, V2::new(1000000, 0), F_CU, NET).unwrap().link_list(), &[a, c]);
    assert_eq!(world.find_joint(World::ROOT, V2::new(1000000, 0), F_CU, NET).unwrap().link_list(), &[a, b]);
    assert_eq!(points(&world.assemble_line(br, a).line), vec![(0, 0), (1000000, 0), (1000000, 1000000)]);

    let nested = world.branch(br);
    assert_eq!(world.depth(nested), 2);
    assert_eq!(world.root(nested), World::ROOT);
    assert!(world.overrides(nested, b));
    assert_eq!(world.index_size(nested), 1);

    world.commit(World::ROOT, br);

    assert!(!world.node_exists(br));
    assert!(!world.node_exists(nested));
    assert!(!world.has_children(World::ROOT));
    assert!(world.try_item(b).is_none());
    assert!(world.belongs_to(c, World::ROOT));
    assert_eq!(world.all_items_in_net(World::ROOT, NET, -1).into_iter().collect::<Vec<_>>(), vec![a, c]);
    assert_eq!(points(&world.assemble_line(World::ROOT, a).line), vec![(0, 0), (1000000, 0), (1000000, 1000000)]);
}

#[test]
fn node_kill_children_discards_branch_items() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    let a = world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();

    let br = world.branch(World::ROOT);
    let d = world.add_segment(br, segment((1000000, 0), (2000000, 0), F_CU, NET, W), false).unwrap();
    world.remove(br, a);

    world.kill_children(World::ROOT);

    assert!(!world.node_exists(br));
    assert!(world.try_item(d).is_none());
    assert!(world.try_item(a).is_some());
    assert_eq!(world.index_size(World::ROOT), 1);
    assert_eq!(world.find_joint(World::ROOT, V2::new(1000000, 0), F_CU, NET).unwrap().link_list(), &[a]);
}

#[test]
fn node_add_segment_rejects_redundant_copy() {
    let resolver = MockRuleResolver::default();
    let mut world = world(&resolver);
    world.add_segment(World::ROOT, segment((0, 0), (1000000, 0), F_CU, NET, W), false).unwrap();

    assert!(world.add_segment(World::ROOT, segment((1000000, 0), (0, 0), F_CU, NET, W), false).is_none());
    assert!(world.add_segment(World::ROOT, segment((1000000, 0), (0, 0), F_CU, NET, W), true).is_some());
    assert!(world.add_segment(World::ROOT, segment((0, 0), (0, 0), F_CU, NET, W), true).is_none());
}
