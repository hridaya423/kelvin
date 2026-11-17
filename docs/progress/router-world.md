# router-world stream

Branch `t3/router-world-model`. Owns `crates/engine/src/router/`, `crates/engine/src/geom/shape_index*.rs`, the R-tree remove in `crates/engine/src/geom/rtree.rs`, the `pub mod router;` line in `crates/engine/src/lib.rs`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-world cargo test -p kelvin-engine -j 4`.

## Ownership design

KiCad's PNS model is a graph of raw pointers: items point to their owner node, lines point to their segments, joints point to items, and branch nodes point to items that the root owns. The port replaces every pointer with an id into one arena.

### The world

- `World<'r>` (in `pns_node`) owns everything: the item arena, the node arena, the root's garbage set, the rule resolver, the router interface, and the uid counter.
- Every KiCad `NODE` method is a `World` method that takes the node as a `NodeId`. `NodeId(0)` is the root. Node ids are never reused.
- `World` holds `rule_resolver: Option<&'r dyn RuleResolver>` and `iface: Option<&'r dyn RouterIface>`. KiCad keeps the resolver per node and copies it on `Branch`; every node in one world shares it here. The iface replaces the `ROUTER::GetInstance()->GetInterface()` singleton.

### Items

- The arena is `Vec<Option<Slot>>`. A slot holds the owner (`Option<NodeId>`) and either an `Item` or a hole marker that names its parent.
- `ItemId(u32)` indexes the arena. Ids increase monotonically and are never reused, so id order equals creation order.
- A via or a solid with a hole takes two consecutive ids: the item, then its hole. The hole data lives inside the parent struct (`Via::hole`, `Solid::hole`); the hole slot exists so that the R-tree and the obstacle sets can name the hole. A virtual via (`Via::vvia`) has no hole and no hole slot.
- The owner of a hole is the owner of its parent. KiCad flips the hole owner between the node and the parent item; every flip lands on the same answer as this rule.
- Removing an item from a node does not free its slot. The slot is freed when KiCad would `delete` the item: when the branch that owns it is released, or when the root releases its garbage.
- Items are plain structs: `Solid`, `Segment`, `Arc`, `Via`, `Line`, `Hole`, joined in `enum Item`. Shared fields live in `ItemBase`.
- `ItemRef<'a>` is a borrowed view of any item, stored or not: `id: Option<ItemId>` plus `ItemView`. Code that KiCad writes against `const ITEM*` takes an `ItemRef`.
- Linked items get a uid from `World` when they enter the arena with uid 0. KiCad draws a uid in every constructor; the values differ, the identity relation does not. `Arc::clone_item` resets the uid to 0, as `ARC::Clone` draws a fresh one.

### Lines and sets

- `Line` owns its `ShapeLineChain` and holds `links: Vec<ItemId>` (through `LinkHolder`).
- `Line::via: Option<Box<Via>>` plus `via_id: Option<ItemId>`. An owned via (`AppendVia`) has `via_id == None`. A linked via (`LinkVia`) keeps a copy of the stored via plus its id, and the id is in `links`. A copy of a line clones an owned via with `VIA::Clone` and copies a linked one, as the C++ copy constructor does.
- Methods that read or write linked items take the world: `line.marker(&world)`, `line.mark(&mut world, m)`, `line.rank(&world)`, `line.set_rank(&mut world, r)`.
- `Line::blocking_obstacle` is an `ItemKey`.
- `ItemSet` entries are `Stored(ItemId)` or `Owned(Box<Item>)`. `ITEM_SET::Add(const LINE&)` clones the line into an owned entry.
- `Joint` holds `links: Vec<ItemId>`.

### Nodes

- `NodeData`: joints, parent, children, overrides, max clearance, index, depth, edge exclusions.
- Joints: `BTreeMap<HashTag, Vec<Joint>>`. KiCad uses an `unordered_multimap`; within one tag the port keeps insertion order (the MSVC behaviour), across tags it orders by (x, y, net).
- Overrides: `BTreeSet<ItemId>`. Children: `BTreeSet<NodeId>`.
- The index (`pns_index`): one `ShapeIndex<ItemId>` per layer, a net map `BTreeMap<NetHandle, Vec<ItemId>>`, and `all_items: BTreeSet<ItemId>`.

### Collisions

- An obstacle names its two items with `ItemKey`: `Stored(ItemId)` for an item in the arena, or a role of the query head (`Head`, `HeadHole`, `HeadVia`, `HeadViaHole`). `World::resolve(key, head)` turns a key back into an `ItemRef`.
- `BTreeSet<Obstacle>` orders by (head key, item key), as KiCad's `std::set<OBSTACLE>` orders by the two pointers. Stored keys sort first, in creation order.
- `NearestObstacle` and `CheckColliding(LINE)` build one temporary segment per line segment on the stack. All of them share the `Head` key, as all of KiCad's temporaries share one stack address, so the set de-duplicates the same way. The line's own via is `HeadVia` (or its stored id when linked).

### Interfaces

- `RuleResolver` and `RouterIface` are traits with `&self` methods. An implementation that caches uses interior mutability. The test mocks are the first implementations; the board adapter comes later.
- The router singleton's corner mode is a parameter of `World::nearest_obstacle` and of the optimizer.
- `DebugDecorator` is a trait with no-op defaults. `NullDebugDecorator` and `RecordingDebugDecorator` implement it. Log calls are dropped.

## Status

In progress. See "Done" and "Remaining".

## Done

- geom: `shape_index.rs`, `shape_index_list.rs`, R-tree `remove` and `remove_all` (test `test_shape_index` passes).
- router: `pns_layerset`, `pns_item`, `pns_hole`, `pns_solid`, `pns_segment`, `pns_arc`, `pns_via`, `pns_linked_item`, `pns_link_holder`, `pns_utils`, `pns_debug_decorator`, `pns_line` (core, walkaround, drag).

## Remaining

- `pns_joint`, `pns_itemset`, `pns_index`, `pns_node`, `pns_router`, `pns_topology`, `pns_optimizer`, `pns_sizes_settings`, `pns_routing_settings`, `pns_logger`, `router/mod.rs`, the `lib.rs` line.
- Tests: `test_pns_basics` with its mocks, then the hand-derived tests.

## Creation order instead of pointer order

KiCad iterates these containers in pointer or hash order. The port uses the order named.

| KiCad | Port |
| --- | --- |
| `std::set<OBSTACLE>` ordered by `m_head`, `m_item` pointers | `ItemKey` order: stored ids (creation order), then head roles |
| `NODE::m_override` (`unordered_set<ITEM*>`) in `Commit`, `GetUpdatedItems` | `ItemId` order |
| `INDEX::m_allItems` (`unordered_set<ITEM*>`) in `Commit`, `Branch`, `GetUpdatedItems`, `ClearRanks`, `RemoveByMarker`, `FindItemsByParent`, the node destructor | `ItemId` order |
| `NODE::AllItemsInNet` output (`std::set<ITEM*>`) | `ItemId` order |
| `NODE::m_children` (`std::set<NODE*>`) | `NodeId` order |
| `NODE::m_garbageItems` (`unordered_set<ITEM*>`) | `ItemId` order |
| `JOINT_MAP` iteration in `QueryJoints`, `FixupVirtualVias` | (x, y, net) order |
| `INDEX::m_netMap` (`std::map<NET_HANDLE, ...>`, pointer keys) | `NetHandle` value order |

## Kept KiCad bugs and quirks

- `SOLID` copy constructor sets `m_offset` to zero.
- `ARC::Clone` draws a new uid and copies only some flags.
- `VIA::Clone` does not copy `m_isFreePad`.
- `collideSimple` returns false (not the collisions found so far) when the layers do not overlap or a shape is missing, after the via and hole recursions have run.
- `LINE::ClipVertexRange` rotates only `[0, lastLink)` before it truncates, so with `firstLink > 0` the last kept link is the line's first link, not `lastLink`.
- `LINE::Walkaround` appends an outside vertex twice; the second append is a no-op because `Append` drops duplicates.
- `LINE::DragSegment` with free angle does nothing (KiCad asserts).
- `ITEM_SET::FilterMarker` ignores its invert flag.
- `JOINT::Merge` appends links without a duplicate check.

## Decisions

- The ADVANCED_CFG values that `LINE::DragArc` reads are constants at their KiCad defaults: `MaxTangentAngleDeviation` 1.0 degree, `MaxTrackLengthToKeep` 0.0005 mm.
- `LINE( VIA* )` keeps the via id when the caller passes one. Without an id, a copy of that line clones the via with `VIA::Clone`; KiCad shares the pointer.
- A linked via inside a `Line` is a copy. Marker and rank changes on the stored via do not reach the copy. Collision code reads only the via geometry, net and layers, which never change on a stored item.
- `LINE` ownership (`SetOwner` on lines) is not tracked; nothing in these files reads it.
