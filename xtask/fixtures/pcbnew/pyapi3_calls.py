import gc
import re

gc.disable()
KEPT = []


def keep(value):
    KEPT.append(value)
    return value


BOARD_TEXT = open(BOARD_PATH, encoding="utf-8").read()
LEGACY_UUIDS = "(uuid" not in BOARD_TEXT
FILE_UUIDS = set(re.findall(r"\((?:uuid|tstamp) \"?([0-9a-fA-F-]{36})", BOARD_TEXT))


def tn(value):
    return type(value).__name__


def guarded(function):
    try:
        function()
    except IndexError:
        call("skipped." + function.__name__, lambda: "the board has no item of a kind that the section needs")


def fresh_board():
    return pcbnew.LoadBoard(BOARD_PATH)


def first_or_none(items):
    items = list(items)
    return items[0] if items else None


b3 = fresh_board()
b3_footprints = list(b3.GetFootprints())
b3_fp = b3_footprints[0] if b3_footprints else pcbnew.FOOTPRINT(b3)
b3_tracks = list(b3.GetTracks())
b3_track = first_or_none(b3_tracks) or b3_fp
b3_zones = list(b3.Zones())
b3_zone = b3_zones[0] if b3_zones else b3_fp

call("b3.variants.names.type", lambda: tn(b3.GetVariantNames()))
call("b3.variants.current.default", lambda: b3.GetCurrentVariant())
call("b3.variants.add", lambda: (b3.AddVariant("A"), tn(b3.GetVariantNames()))[1])
call("b3.variants.copy", lambda: b3.CopyVariant("A", "B", "described"))
call("b3.variants.rename", lambda: b3.RenameVariant("B", "C"))
call("b3.variants.describe", lambda: b3.SetVariantDescription("C", "text"))
call("b3.variants.set_current", lambda: (b3.SetCurrentVariant("C"), b3.GetCurrentVariant())[1])
call("b3.variants.set_current.unknown", lambda: (b3.SetCurrentVariant("nope"), b3.GetCurrentVariant())[1])
call("b3.variants.set_current.empty", lambda: (b3.SetCurrentVariant(""), b3.GetCurrentVariant())[1])
call("b3.variants.delete", lambda: b3.DeleteVariant("A"))
call("b3.variants.set_names", lambda: b3.SetVariantNames(["X", "Y"]))
call("b3.variants.set_names.int", lambda: b3.SetVariantNames(5))
call("b3.variants.add.int", lambda: b3.AddVariant(5))
call("b3.variants.current.after", lambda: b3.GetCurrentVariant())

call("b3.timestamp", lambda: b3.GetTimeStamp())
call("b3.timestamp.increment", lambda: (b3.IncrementTimeStamp(), b3.GetTimeStamp())[1])
call("b3.visible_elements.type", lambda: tn(b3.GetVisibleElements()))
call("b3.visible_elements.tracks", lambda: b3.GetVisibleElements().Contains(pcbnew.LAYER_TRACKS))
call("b3.visible_elements.set", lambda: (lambda saved: (b3.SetVisibleElements(pcbnew.GAL_SET()), b3.GetVisibleElements().Contains(pcbnew.LAYER_TRACKS), b3.SetVisibleElements(saved))[1])(b3.GetVisibleElements()))
call("b3.visible_elements.set.bad", lambda: b3.SetVisibleElements(5))
call("b3.page_settings.type", lambda: tn(b3.GetPageSettings()))
call("b3.page_settings.set", lambda: b3.SetPageSettings(b3.GetPageSettings()))
call("b3.title_block.set", lambda: (b3.SetTitleBlock(b3.GetTitleBlock()), b3.GetTitleBlock().GetTitle())[1])
call("b3.title_block.set.bad", lambda: b3.SetTitleBlock(5))
call("b3.project.type", lambda: tn(b3.GetProject()))
call("b3.project_element_type", lambda: tn(b3.ProjectElementType()))
call("b3.max_clearance", lambda: b3.GetMaxClearanceValue())
call("b3.clearance_cache.init", lambda: b3.InitializeClearanceCache())
call("b3.clearance_cache.invalidate", lambda: b3.InvalidateClearanceCache(pcbnew.KIID()))
call("b3.clearance_cache.invalidate.bad", lambda: b3.InvalidateClearanceCache(5))
call("b3.net_classes.type", lambda: tn(b3.GetNetClasses()))
call("b3.net_classes.keys", lambda: sorted(str(key) for key in b3.GetNetClasses().keys()))
call("b3.item_set.type", lambda: tn(b3.GetItemSet()))
call("b3.item_by_id_cache.type", lambda: tn(b3.GetItemByIdCache()))
call("b3.stackup.type", lambda: tn(b3.GetStackupOrDefault()))
call("b3.length_calculation.type", lambda: tn(b3.GetLengthCalculation()))
call("b3.track_length.type", lambda: tn(b3.GetTrackLength(b3_track)))
call("b3.track_length.bad", lambda: b3.GetTrackLength(5))
call("b3.sorted_pads", lambda: (lambda pads: (b3.GetSortedPadListByXthenYCoord(pads), len(pads), [pad.m_Uuid.AsString() for pad in pads][:5]))(pcbnew.PADS_VEC()))
call("b3.sorted_pads.net", lambda: (lambda pads: (b3.GetSortedPadListByXthenYCoord(pads, 1), len(pads), [pad.m_Uuid.AsString() for pad in pads][:5]))(pcbnew.PADS_VEC()))
call("b3.sorted_pads.bad", lambda: b3.GetSortedPadListByXthenYCoord(5))
call("b3.all_connected_items", lambda: [tn(b3.AllConnectedItems()), len(b3.AllConnectedItems()), [] if LEGACY_UUIDS else sorted(item.m_Uuid.AsString() for item in b3.AllConnectedItems() if item.m_Uuid.AsString() in FILE_UUIDS)[:10]])
call("b3.fonts.type", lambda: tn(b3.GetFonts()))
call("b3.embedded_files.type", lambda: tn(b3.GetEmbeddedFiles()))
call("b3.embed_fonts", lambda: b3.EmbedFonts())
call("b3.fixup_embedded_data", lambda: b3.FixupEmbeddedData())
call("b3.component_class_manager.type", lambda: tn(b3.GetComponentClassManager()))
call("b3.resolve_text_var.title", lambda: b3.ResolveTextVar("TITLE", 0))
call("b3.resolve_text_var.unknown", lambda: b3.ResolveTextVar("NO_SUCH_VARIABLE", 0))
call("b3.resolve_text_var.depth", lambda: b3.ResolveTextVar("TITLE", 100))
call("b3.resolve_text_var.bad", lambda: b3.ResolveTextVar(5, 0))
call("b3.cross_references.to_kiids", lambda: b3.ConvertCrossReferencesToKIIDs("abc def"))
call("b3.cross_references.to_kiids.ref", lambda: b3.ConvertCrossReferencesToKIIDs("${" + b3_fp.GetReference() + ":" + "VALUE}"))
call("b3.cross_references.to_refs", lambda: b3.ConvertKIIDsToCrossReferences("abc"))
if b3.GetFootprints(): call("b3.cross_references.to_refs.id", lambda: re.sub("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", "U", b3.ConvertKIIDsToCrossReferences("${" + b3_fp.m_Uuid.AsString() + ":VALUE}")))
call("b3.cross_references.bad", lambda: b3.ConvertKIIDsToCrossReferences(5))
call("b3.legacy_teardrops", lambda: b3.LegacyTeardrops())
call("b3.legacy_teardrops.set", lambda: (b3.SetLegacyTeardrops(True), b3.LegacyTeardrops())[1])
call("b3.legacy_teardrops.set.bad", lambda: b3.SetLegacyTeardrops("x"))
call("b3.generator.set", lambda: (b3.SetGenerator("generator"), b3.GetGenerator())[1])
call("b3.generator.set.bad", lambda: b3.SetGenerator(5))
call("b3.format_version.set", lambda: (b3.SetFileFormatVersionAtLoad(5), b3.GetFileFormatVersionAtLoad())[1])
call("b3.format_version.set.bad", lambda: b3.SetFileFormatVersionAtLoad("x"))
call("b3.properties.set", lambda: b3.SetProperties(pcbnew.MAP_STRING_STRING()))
call("b3.properties.type", lambda: tn(b3.GetProperties()))
call("b3.repair_uuids", lambda: b3.RepairDuplicateItemUuids())
call("b3.groups_sanity", lambda: [b3.GroupsSanityCheck(), b3.GroupsSanityCheck(True), b3.GroupsSanityCheckInternal(False), b3.GroupsSanityCheckInternal(True)])
call("b3.sanitize_netcodes", lambda: b3.SanitizeNetcodes())
call("b3.build_list_of_nets", lambda: (b3.BuildListOfNets(), b3.GetNetCount())[1])
call("b3.areas_net_codes", lambda: b3.SetAreasNetCodesFromNetNames())
call("b3.zone_intersection.self", lambda: b3.TestZoneIntersection(b3_zone, b3_zone))
call("b3.zone_intersection.pairs", lambda: [b3.TestZoneIntersection(first, second) for first in b3_zones[:4] for second in b3_zones[:4]])
call("b3.zone_intersection.bad", lambda: b3.TestZoneIntersection(5, 6))
call("b3.update_board_outline", lambda: b3.UpdateBoardOutline())
call("b3.board_outline.type", lambda: tn(b3.BoardOutline()))
call("b3.flip_layer", lambda: [b3.FlipLayer(layer) for layer in (0, 1, 2, 4, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59)])
call("b3.flip_layer.bad", lambda: b3.FlipLayer("x"))
call("b3.points.type", lambda: [tn(b3.Points()), len(b3.Points())])
call("b3.generators.type", lambda: [tn(b3.Generators()), len(b3.Generators())])
call("b3.net_class_candidates", lambda: [tn(b3.GetNetClassAssignmentCandidates()), sorted(str(name) for name in b3.GetNetClassAssignmentCandidates())[:20]])
call("b3.design_settings.set", lambda: b3.SetDesignSettings(b3.GetDesignSettings()))
call("b3.design_settings.set.bad", lambda: b3.SetDesignSettings(5))
call("b3.clear_project", lambda: b3.ClearProject())
call("b3.drc_exclusions", lambda: [b3.RecordDRCExclusions(), b3.UpdateRatsnestExclusions(), len(b3.ResolveDRCExclusions(False)), len(b3.ResolveDRCExclusions(True))])
call("b3.delete_markers", lambda: [b3.DeleteMARKERs(), b3.DeleteMARKERs(True, True), b3.DeleteMARKERs(False, True)])
call("b3.synchronize", lambda: [b3.SynchronizeProperties(), b3.SynchronizeTuningProfileProperties(), b3.SynchronizeNetsAndNetClasses(False), b3.SynchronizeNetsAndNetClasses(True)])
call("b3.notifications", lambda: [b3.OnRatsnestChanged(), b3.OnItemChanged(b3_fp), b3.OnItemChanged(b3_track)])
call("b3.notifications.items.bad", lambda: b3.OnItemsChanged([b3_fp]))
call("b3.rebind_uuid", lambda: (lambda target: (b3.RebindItemUuid(target, pcbnew.KIID()), target.m_Uuid.AsString() != ""))(b3_tracks[1]))
call("b3.legacy_flags", lambda: [tn(b3.m_LegacyVisibleLayers), b3.m_LegacyDesignSettingsLoaded, b3.m_LegacyNetclassesLoaded, b3.m_LegacyCopperEdgeClearanceLoaded, tn(b3.m_LegacyVisibleItems), b3.m_maxClearanceValue])
call("b3.legacy_flags.set", lambda: (setattr(b3, "m_LegacyDesignSettingsLoaded", True), b3.m_LegacyDesignSettingsLoaded)[1])
call("b3.legacy_flags.set.bad", lambda: setattr(b3, "m_LegacyNetclassesLoaded", "x"))
call("b3.caches.types", lambda: [tn(b3.m_ZoneBBoxCache), tn(b3.m_ZonesByNameCache), tn(b3.m_ZoneIsolatedIslandsMap), tn(b3.m_DeflatedZoneOutlineCache)])
call("b3.solder_mask_bridges.type", lambda: tn(b3.m_SolderMaskBridges))


DETACHED = set()


def detached(item):
    DETACHED.add(item.m_Uuid.AsString())
    return item


def identity(item):
    if item is None:
        return None
    uuid = item.m_Uuid.AsString()
    return [item.GetClass(), "random" if LEGACY_UUIDS or uuid in DETACHED or uuid not in FILE_UUIDS or item.GetClass() == "DELETED_BOARD_ITEM" else uuid]


bc = fresh_board()
bc_fp = bc.GetFootprints()[0] if bc.GetFootprints() else detached(pcbnew.FOOTPRINT(bc))
bc_pad = bc_fp.Pads()[0] if bc_fp.Pads() else detached(pcbnew.PAD(bc_fp))
bc_track = bc.GetTracks()[0] if bc.GetTracks() else detached(pcbnew.PCB_TRACK(bc))
bc_drawing = bc.GetDrawings()[0] if bc.GetDrawings() else detached(pcbnew.PCB_SHAPE(bc))
bc_zone = list(bc.Zones())[0] if bc.Zones() else detached(pcbnew.ZONE(bc))
call("b3.cache.footprint", lambda: identity(bc.GetCachedItemById(bc_fp.m_Uuid)))
call("b3.cache.pad", lambda: identity(bc.GetCachedItemById(bc_pad.m_Uuid)))
call("b3.cache.track", lambda: identity(bc.GetCachedItemById(bc_track.m_Uuid)))
call("b3.cache.drawing", lambda: identity(bc.GetCachedItemById(bc_drawing.m_Uuid)))
call("b3.cache.zone", lambda: identity(bc.GetCachedItemById(bc_zone.m_Uuid)))
call("b3.cache.reference", lambda: identity(bc.GetCachedItemById(bc_fp.Reference().m_Uuid)))
call("b3.cache.unknown", lambda: identity(bc.GetCachedItemById(pcbnew.KIID())))
call("b3.cache.bad", lambda: bc.GetCachedItemById(5))
call("b3.cache.indexed", lambda: [bc.IsItemIndexedById(bc_fp), bc.IsItemIndexedById(bc_pad), bc.IsItemIndexedById(bc_track), bc.IsItemIndexedById(bc)])
call("b3.cache.indexed.bad", lambda: bc.IsItemIndexedById(5))
call("b3.cache.uncache", lambda: (bc.UncacheItemById(bc_track.m_Uuid), identity(bc.GetCachedItemById(bc_track.m_Uuid)), bc.IsItemIndexedById(bc_track))[1:])
call("b3.cache.resolve_recaches", lambda: (identity(bc.ResolveItem(bc_track.m_Uuid)), identity(bc.GetCachedItemById(bc_track.m_Uuid))))
call("b3.cache.uncache_ptr", lambda: (bc.UncacheItemByPtr(bc_track), identity(bc.GetCachedItemById(bc_track.m_Uuid)))[1])
call("b3.cache.cache", lambda: (bc.CacheItemById(bc_track), identity(bc.GetCachedItemById(bc_track.m_Uuid)))[1])
call("b3.cache.clear", lambda: (bc.ClearItemByIdCache(), identity(bc.GetCachedItemById(bc_fp.m_Uuid)), bc.IsItemIndexedById(bc_fp))[1:])
call("b3.cache.resolve.after_clear", lambda: (identity(bc.ResolveItem(bc_fp.m_Uuid)), identity(bc.GetCachedItemById(bc_fp.m_Uuid))))
call("b3.cache.resolve.pad", lambda: identity(bc.ResolveItem(bc_pad.m_Uuid)))
call("b3.cache.resolve.board", lambda: [bc.ResolveItem(bc.m_Uuid).GetClass(), bc.ResolveItem(bc.m_Uuid).m_Uuid.AsString() == bc.m_Uuid.AsString()])
call("b3.cache.resolve.unknown", lambda: bc.ResolveItem(pcbnew.KIID()).GetClass())
call("b3.cache.resolve.unknown.allow", lambda: identity(bc.ResolveItem(pcbnew.KIID(), True)))
call("b3.cache.resolve.unknown.type", lambda: tn(bc.ResolveItem(pcbnew.KIID())))
call("b3.cache.resolve.bad", lambda: bc.ResolveItem("x"))
call("b3.cache.return", lambda: identity(bc.CacheAndReturnItemById(bc_track.m_Uuid, bc_track)))
call("b3.cache.return.mismatch", lambda: identity(bc.CacheAndReturnItemById(bc_fp.m_Uuid, bc_track)))
call("b3.cache.children", lambda: (bc.UncacheChildrenById(bc_fp), identity(bc.GetCachedItemById(bc_pad.m_Uuid)), identity(bc.GetCachedItemById(bc_fp.m_Uuid)))[1:])
if bc.GetFootprints():
    call("b3.cache.children.cache", lambda: (bc.CacheChildrenById(bc_fp), identity(bc.GetCachedItemById(bc_pad.m_Uuid)))[1])
call("b3.cache.subtree.uncache", lambda: (bc.UncacheItemSubtreeById(bc_fp), identity(bc.GetCachedItemById(bc_pad.m_Uuid)), identity(bc.GetCachedItemById(bc_fp.m_Uuid)))[1:])
if bc.GetFootprints():
    call("b3.cache.subtree.cache", lambda: (bc.CacheItemSubtreeById(bc_fp), identity(bc.GetCachedItemById(bc_pad.m_Uuid)), identity(bc.GetCachedItemById(bc_fp.m_Uuid)))[1:])
call("b3.cache.children.bad", lambda: bc.CacheChildrenById(5))
call("b3.cache.fill_map.bad", lambda: bc.FillItemMap({}))

bl = fresh_board()
call("b3.layers.set_name", lambda: (bl.SetLayerName(pcbnew.F_Cu, "Top"), bl.GetLayerName(pcbnew.F_Cu), bl.GetLayerID("Top"))[0:2])
call("b3.layers.set_name.empty", lambda: (bl.SetLayerName(pcbnew.F_Cu, ""), bl.GetLayerName(pcbnew.F_Cu))[0:2])
call("b3.layers.set_name.quote", lambda: bl.SetLayerName(pcbnew.B_Cu, 'a"b'))
call("b3.layers.set_name.disabled", lambda: bl.SetLayerName(pcbnew.In3_Cu, "x"))
call("b3.layers.set_name.user", lambda: (bl.SetLayerName(pcbnew.User_1, "Mine"), bl.GetLayerName(pcbnew.User_1)))
call("b3.layers.set_type", lambda: (bl.SetLayerType(pcbnew.F_Cu, pcbnew.LT_POWER), bl.GetLayerType(pcbnew.F_Cu)))
call("b3.layers.set_type.disabled", lambda: (bl.SetLayerType(pcbnew.In3_Cu, pcbnew.LT_POWER), bl.GetLayerType(pcbnew.In3_Cu)))
call("b3.layers.set_type.bad", lambda: bl.SetLayerType(pcbnew.F_Cu, "x"))
call("b3.layers.set_descr", lambda: bl.SetLayerDescr(pcbnew.F_Cu, pcbnew.LAYER()))
call("b3.layers.set_descr.after", lambda: [bl.GetLayerName(pcbnew.F_Cu), bl.GetLayerType(pcbnew.F_Cu)])
call("b3.layers.set_descr.bad", lambda: bl.SetLayerDescr(pcbnew.F_Cu, 5))
call("b3.layers.set_descr.disabled", lambda: bl.SetLayerDescr(pcbnew.In3_Cu, pcbnew.LAYER()))
call("b3.layers.flip_after_user_names", lambda: [bl.FlipLayer(layer) for layer in (pcbnew.User_1, pcbnew.User_2, pcbnew.F_Cu, pcbnew.B_Cu)])

br = fresh_board()
call("b3.remove_layer.user_empty", lambda: br.RemoveAllItemsOnLayer(pcbnew.User_1))
call("b3.remove_layer.count_before", lambda: [len(br.GetDrawings()), len(br.GetTracks()), len(list(br.Zones()))])
call("b3.remove_layer.drawings", lambda: (br.RemoveAllItemsOnLayer(pcbnew.Dwgs_User), len(br.GetDrawings()), len(br.GetTracks()), len(list(br.Zones()))))
call("b3.remove_layer.silk", lambda: (br.RemoveAllItemsOnLayer(pcbnew.F_SilkS), len(br.GetDrawings())))
call("b3.remove_layer.copper", lambda: (br.RemoveAllItemsOnLayer(pcbnew.B_Cu), len(br.GetDrawings()), len(br.GetTracks()), len(list(br.Zones()))))
call("b3.remove_layer.bad", lambda: br.RemoveAllItemsOnLayer("x"))

bv = fresh_board()
call("b3.rebind.update_cache", lambda: (lambda item, old: (bv.RebindItemUuid(item, pcbnew.KIID()), identity(bv.GetCachedItemById(pcbnew.KIID(old))), item.m_Uuid.AsString() != old, identity(bv.GetCachedItemById(item.m_Uuid)) == identity(item)))(bv.GetTracks()[3], bv.GetTracks()[3].m_Uuid.AsString())[1:])
call("b3.rebind.bad", lambda: bv.RebindItemUuid(5, pcbnew.KIID()))
call("b3.visible.default_list", lambda: [element for element in range(pcbnew.GAL_LAYER_ID_START, pcbnew.GAL_LAYER_ID_END) if bv.IsElementVisible(element)])
call("b3.visible.set_element", lambda: (bv.SetElementVisibility(pcbnew.LAYER_VIAS, False), bv.IsElementVisible(pcbnew.LAYER_VIAS), bv.GetVisibleElements().Contains(pcbnew.LAYER_VIAS)))
call("b3.visible.set_all", lambda: (bv.SetVisibleAlls(), [element for element in range(pcbnew.GAL_LAYER_ID_START, pcbnew.GAL_LAYER_ID_END) if bv.IsElementVisible(element)])[1])
call("b3.visible.mask_roundtrip", lambda: (lambda mask: (mask.set(pcbnew.LAYER_VIAS), bv.SetVisibleElements(mask), bv.IsElementVisible(pcbnew.LAYER_VIAS), bv.IsElementVisible(pcbnew.LAYER_RATSNEST)))(pcbnew.GAL_SET())[2:])
bv.SetVisibleAlls()

def outline_summary(board, *arguments):
    outlines = pcbnew.SHAPE_POLY_SET()
    ok = board.GetBoardPolygonOutlines(outlines, *arguments)
    return (ok, outlines.OutlineCount(), [(outlines.Outline(i).PointCount(), outlines.HoleCount(i), [outlines.Hole(i, h).PointCount() for h in range(outlines.HoleCount(i))]) for i in range(outlines.OutlineCount())])


call("b3.polygon_outlines", lambda: outline_summary(b3, True))
call("b3.polygon_outlines.no_infer", lambda: outline_summary(b3, False))
call("b3.polygon_outlines.npth", lambda: outline_summary(b3, True, None, False, True))
call("b3.polygon_outlines.bad", lambda: b3.GetBoardPolygonOutlines(5, True))


def eda_item_calls_1():
    b = fresh_board()
    fp = b.GetFootprints()[0]
    tr = first_or_none(b.GetTracks()) or fp
    via = first_or_none([t for t in b.GetTracks() if t.GetClass() == "PCB_VIA"]) or fp
    pad = first_or_none(fp.Pads()) or fp
    zn = b.Zones()[0] if b.Zones() else None
    shapes = [d for d in b.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
    texts = [d for d in b.GetDrawings() if d.GetClass() == "PCB_TEXT"]
    call("ei1.classes", lambda: sorted(set(d.GetClass() for d in b.GetDrawings())))
    call("ei1.n", lambda: [len(shapes), len(texts), len(b.Zones()), len(b.Groups()), len(list(fp.GraphicalItems()))])
    UP = pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM)
    items = {"track": tr, "via": via, "pad": pad, "fp": fp, "shape": (shapes or [fp])[0], "text": (texts or [fp])[0]}
    if zn: items["zone"] = zn
    for k, it in items.items():
        call(f"ei1.{k}.flags0", lambda it=it: it.GetFlags())
        call(f"ei1.{k}.sel", lambda it=it: (it.SetSelected(), it.IsSelected(), it.GetFlags(), it.ClearSelected(), it.IsSelected(), it.GetFlags()))
        call(f"ei1.{k}.bright", lambda it=it: (it.SetBrightened(), it.IsBrightened(), it.GetFlags(), it.ClearBrightened(), it.IsBrightened(), it.GetFlags()))
        call(f"ei1.{k}.modified", lambda it=it: (it.SetModified(), it.IsModified(), it.GetFlags(), it.ClearFlags(), it.GetFlags()))
        call(f"ei1.{k}.xor", lambda it=it: (it.XorFlags(8), it.GetFlags(), it.XorFlags(8), it.GetFlags()))
        call(f"ei1.{k}.edit", lambda it=it: (it.SetFlags(0x7F), it.GetEditFlags(), it.GetTempFlags(), it.ClearEditFlags(), it.GetFlags(), it.ClearTempFlags(), it.GetFlags(), it.ClearFlags(), it.GetFlags()))
        call(f"ei1.{k}.tempflags", lambda it=it: (it.SetFlags(0xFFFFFFFF), it.GetEditFlags(), it.GetTempFlags(), it.GetFlags(), it.ClearFlags(), it.GetFlags()))
        call(f"ei1.{k}.forcevis", lambda it=it: (it.SetForceVisible(True), it.IsForceVisible(), it.SetForceVisible(False), it.IsForceVisible()))
        call(f"ei1.{k}.rollover", lambda it=it: (it.SetIsRollover(True, pcbnew.VECTOR2I(5, 6)), it.IsRollover(), it.GetRolloverPos(), it.SetIsRollover(False, pcbnew.VECTOR2I(1, 2)), it.IsRollover(), it.GetRolloverPos()))
        call(f"ei1.{k}.bitmap", lambda it=it: (it.SetIsShownAsBitmap(True), it.IsShownAsBitmap(), it.GetFlags(), it.SetIsShownAsBitmap(False), it.IsShownAsBitmap()))
        call(f"ei1.{k}.renderbitmap", lambda it=it: it.RenderAsBitmap(1.0))
        call(f"ei1.{k}.locked", lambda it=it: (it.IsLocked(), it.SetLocked(True), it.IsLocked(), it.SetLocked(False), it.IsLocked()))
        call(f"ei1.{k}.pos", lambda it=it: it.GetPosition())
        call(f"ei1.{k}.setpos", lambda it=it: (it.SetPosition(pcbnew.VECTOR2I(1000, 2000)), it.GetPosition()))
        call(f"ei1.{k}.bbox", lambda it=it: (it.GetBoundingBox(), it.ViewBBox()))
        call(f"ei1.{k}.layers", lambda it=it: it.ViewGetLayers())
        call(f"ei1.{k}.menuimage", lambda it=it: it.GetMenuImage())
        call(f"ei1.{k}.embfiles", lambda it=it: type(it.GetEmbeddedFiles()).__name__)
        call(f"ei1.{k}.embfonts", lambda it=it: type(it.GetEmbeddedFonts()).__name__)
        call(f"ei1.{k}.parentgroup", lambda it=it: type(it.GetParentGroup()).__name__)
        call(f"ei1.{k}.desc", lambda it=it: it.GetItemDescription(UP, True))
        call(f"ei1.{k}.desc2", lambda it=it: (it.GetItemDescription(UP, False), it.DisambiguateItemDescription(UP, True), it.DisambiguateItemDescription(UP, False)))
        call(f"ei1.{k}.hit", lambda it=it: (it.HitTest(it.GetPosition()), it.HitTest(it.GetPosition(), 100)))
        call(f"ei1.{k}.hit.box", lambda it=it: it.HitTest(it.GetBoundingBox(), True))
        call(f"ei1.{k}.hit.box2", lambda it=it: it.HitTest(it.GetBoundingBox(), False, 5))



guarded(eda_item_calls_1)

def eda_item_calls_2():
    b = fresh_board()
    fp = b.GetFootprints()[0]
    tr = first_or_none(b.GetTracks()) or fp
    via = first_or_none([t for t in b.GetTracks() if t.GetClass() == "PCB_VIA"]) or fp
    pad = first_or_none(fp.Pads()) or fp
    zn = (list(b.Zones()) or [fp])[0]
    shapes = [d for d in b.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
    texts = [d for d in b.GetDrawings() if d.GetClass() == "PCB_TEXT"]
    items = {"track": tr, "via": via, "pad": pad, "fp": fp, "shape": (shapes or [fp])[0], "text": (texts or [fp])[0], "zone": zn}
    fpitems = {"fptext": (list(fp.GraphicalItems()) or [fp])[0], "fpfield": fp.Reference()}
    items.update(fpitems)
    V = pcbnew.VECTOR2I
    def one(l):
        s = pcbnew.LSET(); s.AddLayer(l); return s
    for k, it in list(items.items()):
        if hasattr(it, "GetNetCode") and k not in ("fp", "shape", "text", "fptext", "fpfield"):
            call(f"ei2.{k}.net.ovr", lambda it=it: (it.GetClearanceOverrides(""), it.GetOwnClearance(pcbnew.F_Cu), it.GetOwnClearance(pcbnew.F_Cu, "x")))
            call(f"ei2.{k}.net.ratsnest", lambda it=it: (it.GetLocalRatsnestVisible(), it.SetLocalRatsnestVisible(False), it.GetLocalRatsnestVisible(), it.SetLocalRatsnestVisible(True)))
            call(f"ei2.{k}.net.teardrop", lambda it=it: type(it.GetTeardropParams()).__name__)
            call(f"ei2.{k}.net.td.set", lambda it=it: (it.SetTeardropsEnabled(True), it.SetTeardropCurved(True), it.SetTeardropAllowSpanTwoTracks(False), it.SetTeardropPreferZoneConnections(False), it.SetTeardropMaxLength(111), it.SetTeardropMaxWidth(222), it.SetTeardropBestLengthRatio(0.25), it.SetTeardropBestWidthRatio(0.75), it.SetTeardropMaxTrackWidth(0.5), (it.GetTeardropsEnabled(), it.GetTeardropCurved(), it.GetTeardropAllowSpanTwoTracks(), it.GetTeardropPreferZoneConnections(), it.GetTeardropMaxLength(), it.GetTeardropMaxWidth(), it.GetTeardropBestLengthRatio(), it.GetTeardropBestWidthRatio(), it.GetTeardropMaxTrackWidth())))
            call(f"ei2.{k}.net.td.params", lambda it=it: (lambda p: (0))(it.GetTeardropParams()))
    
    for k, it in items.items():
        call(f"ei2.{k}.cls", lambda it=it: it.GetClass())
        call(f"ei2.{k}.tented", lambda it=it: (it.IsTented(pcbnew.F_Mask), it.IsTented(pcbnew.B_Mask), it.IsTented(pcbnew.F_Cu)))
        call(f"ei2.{k}.layermask", lambda it=it: it.LayerMaskDescribe())
        call(f"ei2.{k}.fontmetrics", lambda it=it: type(it.GetFontMetrics()).__name__)
        call(f"ei2.{k}.effshape", lambda it=it: type(it.GetEffectiveShape()).__name__)
        call(f"ei2.{k}.effshape.layer", lambda it=it: type(it.GetEffectiveShape(pcbnew.F_Cu)).__name__)
        call(f"ei2.{k}.normalize", lambda it=it: (it.Normalize(), it.NormalizeForCompare()))
        call(f"ei2.{k}.similarity", lambda it=it: (it.Similarity(it)))
        call(f"ei2.{k}.similarity2", lambda it=it: (it.Similarity(tr), it.Similarity(fp)))
        call(f"ei2.{k}.knockout", lambda it=it: (it.IsKnockout(), it.SetIsKnockout(True), it.IsKnockout(), it.SetIsKnockout(False), it.IsKnockout()))
        call(f"ei2.{k}.setlayerset", lambda it=it: (it.SetLayerSet(one(pcbnew.B_SilkS if k not in ("track","via","zone","pad") else pcbnew.B_Cu)), it.GetLayer(), it.GetLayerSet().Seq()))
        if k not in ("shape", "fptext"): call(f"ei2.{k}.setfprel", lambda it=it: (it.SetFPRelativePosition(V(1000, 2000)), it.GetPosition(), it.GetFPRelativePosition()))
        if k not in ("pad", "fp", "fpfield", "shape", "fptext") and it.GetClass() != "FOOTPRINT": call(f"ei2.{k}.mirror", lambda it=it: (it.Mirror(V(0, 0), pcbnew.FLIP_DIRECTION_LEFT_RIGHT), it.GetPosition()))
        call(f"ei2.{k}.runchildren", lambda it=it: it.RunOnChildren(lambda c: None, pcbnew.RECURSE_MODE_NO_RECURSE))
        call(f"ei2.{k}.styleSettings", lambda it=it: it.StyleFromSettings(b.GetDesignSettings(), False))
        if k not in ("shape", "fptext"): call(f"ei2.{k}.polyset", lambda it=it: (lambda s: (it.TransformShapeToPolygon(s, pcbnew.F_Cu, 0, 5000, pcbnew.ERROR_INSIDE), s.OutlineCount(), sum(s.Outline(i).PointCount() for i in range(s.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()))
        if k not in ("shape", "fptext"): call(f"ei2.{k}.polyset2", lambda it=it: (lambda s: (it.TransformShapeToPolySet(s, pcbnew.F_Cu, 10000, 5000, pcbnew.ERROR_OUTSIDE), s.OutlineCount(), sum(s.Outline(i).PointCount() for i in range(s.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()))
        call(f"ei2.{k}.uuid.set", lambda it=it: (lambda old: (it.SetUuid(pcbnew.KIID("12345678-1234-1234-1234-123456789abc")), it.m_Uuid.AsString(), it.ResetUuid(), it.m_Uuid.AsString() != "12345678-1234-1234-1234-123456789abc", it.SetUuid(old), it.m_Uuid.AsString() == old.AsString()))(it.m_Uuid))
        call(f"ei2.{k}.uuid.direct", lambda it=it: (lambda old: (it.SetUuidDirect(pcbnew.KIID("12345678-1234-1234-1234-123456789abc")), it.m_Uuid.AsString(), it.ResetUuidDirect(), it.m_Uuid.AsString() != "12345678-1234-1234-1234-123456789abc", it.SetUuidDirect(old)))(it.m_Uuid))
        if k not in ("fp", "zone"): call(f"ei2.{k}.copyfrom", lambda it=it: it.CopyFrom(it.Duplicate()))
        call(f"ei2.{k}.cast", lambda it=it: type(it.Cast()).__name__)
        call(f"ei2.{k}.delstruct", lambda it=it: "skip")


guarded(eda_item_calls_2)



def copy_board():
    import shutil
    import tempfile

    folder = tempfile.mkdtemp(prefix="nc-", dir=os.environ.get("TMP"))
    stem = os.path.splitext(BOARD_PATH)[0]
    for extension in ("kicad_pcb", "kicad_pro", "kicad_prl"):
        if os.path.isfile(f"{stem}.{extension}"):
            shutil.copyfile(f"{stem}.{extension}", os.path.join(folder, os.path.basename(stem) + "." + extension))
    return pcbnew.LoadBoard(os.path.join(folder, os.path.basename(BOARD_PATH)))


def netclass_calls_0():
    b = copy_board()
    ns = b.GetDesignSettings().m_NetSettings
    call("nc.ns.type", lambda: type(ns).__name__)
    call("nc.ns.default", lambda: (type(ns.GetDefaultNetclass()).__name__, ns.GetDefaultNetclass().GetName()))
    nc = ns.GetDefaultNetclass()
    for n in ["GetDescription","GetPriority","GetPcbColor","GetSchematicColor","GetLineStyle","GetLineStyleOpt","HasLineStyle","HasPcbColor","GetuViaDiameter","GetuViaDrill","HasuViaDiameter","GetuViaDiameterOpt","GetClearanceParent","GetTrackWidthParent","GetViaDiameterParent","GetPcbColorParent","GetTuningProfileParent","GetHumanReadableName","GetClass","GetConstituentOwners","GetConstituentNetclasses","GetWireWidth","GetBusWidth","GetDiffPairViaGap","GetClearanceOpt", "GetBusWidthOpt"]:
        call("nc.nc."+n, lambda n=n: (lambda v: [type(v).__name__, v if isinstance(v,(int,str,bool,float,type(None))) else (v.GetName() if hasattr(v,"GetName") else type(v).__name__) ])(getattr(nc,n)()))
    call("nc.nc.Default", lambda: (type(pcbnew.NETCLASS.Default).__name__, str(pcbnew.NETCLASS.Default)))
    call("nc.nc.contains", lambda: (nc.ContainsNetclassWithName("Default"), nc.ContainsNetclassWithName("x")))
    call("nc.nc.new", lambda: (lambda c: (c.GetName(), c.GetClearance(), c.GetPriority(), c.GetuViaDrill(), c.GetLineStyle(), c.IsDefault()))(pcbnew.NETCLASS("abc")))
    call("nc.nc.new2", lambda: (lambda c: (c.GetName(), c.HasClearance(), c.GetClearance(), c.GetPriority()))(pcbnew.NETCLASS("abc", False)))
    call("nc.nc.new3", lambda: (lambda c: (c.GetName(), c.IsDefault(), c.GetPcbColor().r, c.GetPcbColor().a))(pcbnew.NETCLASS("Default", False)))
    call("nc.ns.new", lambda: (lambda s: (type(s).__name__, s.GetDefaultNetclass().GetName(), len(s.GetNetclasses())))(pcbnew.NET_SETTINGS(None)))
    call("nc.ns.patterns", lambda: (type(ns.GetNetclassPatternAssignments()).__name__, len(ns.GetNetclassPatternAssignments())))
    call("nc.ns.labels", lambda: (type(ns.GetNetclassLabelAssignments()).__name__, len(ns.GetNetclassLabelAssignments())))
    call("nc.ns.colors", lambda: (type(ns.GetNetColorAssignments()).__name__, len(ns.GetNetColorAssignments())))
    call("nc.ns.composite", lambda: (type(ns.GetCompositeNetclasses()).__name__, len(ns.GetCompositeNetclasses())))
    call("nc.ns.hasEff", lambda: (ns.HasEffectiveNetClass("VCC"), ns.GetCachedEffectiveNetClass("VCC").GetName() if ns.HasEffectiveNetClass("VCC") else None))
    call("nc.ns.hasEff2", lambda: (ns.HasEffectiveNetClass("nope"),))



guarded(netclass_calls_0)


def netclass_calls_1():
    b = copy_board()
    ns = b.GetDesignSettings().m_NetSettings
    S = pcbnew.STRINGSET if hasattr(pcbnew, "STRINGSET") else None
    def sw(v):
        return [type(v).__name__] + ([list(v)] if isinstance(v,(list,tuple)) else [])
    call("nc.ns.p.getclasses", lambda: sorted(ns.GetNetclasses().keys()))
    call("nc.ns.p.hasnc", lambda: (ns.HasNetclass("POWER"), ns.HasNetclass("Default"), ns.HasNetclass("x")))
    call("nc.ns.p.byname", lambda: (ns.GetNetClassByName("POWER").GetName(), ns.GetNetClassByName("zzz").GetName()))
    call("nc.ns.p.eff", lambda: (ns.GetEffectiveNetClass("VCC").GetName(), ns.GetEffectiveNetClass("nonet").GetName(), ns.GetEffectiveNetClass("").GetName()))
    call("nc.ns.p.hascache", lambda: (ns.HasEffectiveNetClass("VCC"), ns.HasEffectiveNetClass("nonet"), ns.HasEffectiveNetClass(""), ns.HasEffectiveNetClass("GND")))
    call("nc.ns.p.clearcache", lambda: (ns.ClearCacheForNet("VCC"), ns.HasEffectiveNetClass("VCC"), ns.ClearAllCaches(), ns.HasEffectiveNetClass("GND")))
    call("nc.ns.p.hasLabel", lambda: (ns.HasNetclassLabelAssignment("VCC"),))
    call("nc.ns.p.setLabel.badarg", lambda: ns.SetNetclassLabelAssignment("VCC", ["POWER"]))
    call("nc.ns.p.setLabel", lambda: (lambda s: (s.insert("POWER"), ns.SetNetclassLabelAssignment("VCC", s), ns.HasNetclassLabelAssignment("VCC"))[-1])(pcbnew.STRINGSET()))
    call("nc.ns.p.labels.after", lambda: (ns.ClearNetclassLabelAssignment("VCC"), ns.HasNetclassLabelAssignment("VCC"))[-1])
    call("nc.ns.p.setPattern", lambda: (ns.SetNetclassPatternAssignment("Net-*", "POWER"), ns.SetNetclassPatternAssignment("Net-*", "POWER"), ns.ClearNetclassPatternAssignments()))
    call("nc.ns.p.effafter", lambda: (ns.SetNetclassPatternAssignment("Net-*", "POWER"), ns.GetEffectiveNetClass("Net-(D2-A)").GetName(), ns.ClearNetclassPatternAssignments(), ns.ClearAllCaches(), ns.GetEffectiveNetClass("Net-(D2-A)").GetName())[1::2])
    call("nc.ns.p.setnetclass", lambda: (lambda n: (ns.SetNetclass("NEW", n), ns.HasNetclass("NEW"), ns.GetNetclasses()["NEW"].GetName() , ns.ClearNetclasses(), ns.HasNetclass("POWER"))[1:])(pcbnew.NETCLASS("NEW")))
    call("nc.ns.p.setDefault", lambda: (lambda n: (n.SetClearance(123456), ns.SetDefaultNetclass(n), ns.GetDefaultNetclass().GetClearance(), ns.GetEffectiveNetClass("nonet").GetClearance(), ns.GetNetClassByName("q").GetName())[2:])(pcbnew.NETCLASS("Default")))
    call("nc.ns.p.color", lambda: (ns.SetNetColorAssignment("VCC", pcbnew.COLOR4D(1,0,0,1)), type(ns.GetNetColorAssignments()).__name__, ns.ClearNetColorAssignments()))
    call("nc.ns.p.rename", lambda: (ns.RenameNetPathPrefix("", "x"), ns.RenameNetPathPrefix("a", "a"), ns.RenameNetPathPrefix("a", "b")))
    call("nc.ns.p.rename2", lambda: (ns.SetNetColorAssignment("/a/b", pcbnew.COLOR4D(1,0,0,1)), ns.RenameNetPathPrefix("/a", "/c"), sorted(ns.GetNetColorAssignments().keys()) if hasattr(ns.GetNetColorAssignments(), "keys") else "nokeys"))
    call("nc.ns.p.recompute", lambda: ns.RecomputeEffectiveNetclasses())
    call("nc.ns.p.bus1", lambda: pcbnew.NET_SETTINGS.ParseBusVector("A[0..2]", "", []))
    call("nc.ns.p.bus2", lambda: pcbnew.NET_SETTINGS.ParseBusGroup("USB{DP DM}", "", []))
    call("nc.ns.p.bus3", lambda: pcbnew.NET_SETTINGS.ForEachBusMember("A[0..2]", lambda s: None))
    call("nc.ns.p.append", lambda: (lambda s: (s.insert("POWER"), ns.AppendNetclassLabelAssignment("xx", s), ns.HasNetclassLabelAssignment("xx"))[-1])(pcbnew.STRINGSET()))
    call("nc.ns.p.clearlabels", lambda: (ns.ClearNetclassLabelAssignments(), ns.HasNetclassLabelAssignment("xx"))[-1])
    call("nc.ns.p.nc.setmeths", lambda: (lambda c: (c.SetName("q"), c.GetName(), c.SetDescription("d"), c.GetDescription(), c.SetPriority(3), c.GetPriority(), c.SetClearance(5), c.GetClearance(), c.SetClearance(None), c.HasClearance(), c.GetClearance(), c.SetLineStyle(2), c.GetLineStyle(), c.SetPcbColor(pcbnew.COLOR4D(1,0,0,1)), c.HasPcbColor(), c.GetPcbColor().r, c.SetTuningProfile("tp"), c.HasTuningProfile(), c.GetTuningProfile(), c.ResetParameters(), c.HasClearance(), c.GetLineStyle(), c.HasPcbColor(), c.GetPriority())[1::2])(pcbnew.NETCLASS("abc")))
    call("nc.ns.p.nc.parents", lambda: (lambda c, d: (c.SetClearanceParent(d), c.GetClearanceParent().GetName(), c.ResetParents(), c.GetClearanceParent().GetName()))(pcbnew.NETCLASS("abc"), pcbnew.NETCLASS("def"))[1::2])
    call("nc.ns.p.nc.consts", lambda: (lambda c, d: (c.SetConstituentNetclasses([c, d]), c.GetName(), c.GetHumanReadableName(), c.ContainsNetclassWithName("def"), c.ContainsNetclassWithName("d*"), c.ContainsNetclassWithName("zz"), len(c.GetConstituentNetclasses())))(pcbnew.NETCLASS("abc"), pcbnew.NETCLASS("def")))
    call("nc.ns.p.nc.consts.owners", lambda: (lambda c, d: (c.SetConstituentOwners([c, d]), c.GetName(), len(c.GetConstituentOwners())))(pcbnew.NETCLASS("abc"), pcbnew.NETCLASS("def")))
    call("nc.ns.p.nc.ser", lambda: pcbnew.NETCLASS("abc").Serialize(None))
    call("nc.ns.p.nc.dflt", lambda: (lambda c: (c.IsDefault(), c.SetName("Default"), c.IsDefault(), c.SetName("x"), c.IsDefault()))(pcbnew.NETCLASS("abc")))
    call("nc.ns.p.nc.color.default", lambda: (lambda c: (c.SetPcbColor(pcbnew.COLOR4D(1,0,0,1)), c.HasPcbColor(), c.GetPcbColor().r, c.GetPcbColor(True).r))(pcbnew.NETCLASS("Default")))
    call("nc.ns.p.nc.eq", lambda: (lambda c: (c == c, c != pcbnew.NETCLASS("abc")))(pcbnew.NETCLASS("abc")))
    call("nc.ns.p.get.default.cls", lambda: pcbnew.NETCLASS.Default)
    call("nc.ns.p.list", lambda: ns.GetNetclassLabelAssignments())
    call("nc.ns.p.aliases", lambda: (type(ns.GetNetClassByName).__name__,))



guarded(netclass_calls_1)


def netclass_calls_2():
    b = copy_board()
    ns = b.GetDesignSettings().m_NetSettings
    c = pcbnew.NETCLASS("abc")
    for i, f in enumerate([
      lambda: c.SetName("q"), lambda: c.GetName(), lambda: c.SetDescription("d"), lambda: c.GetDescription(), lambda: c.SetPriority(3), lambda: c.GetPriority(),
      lambda: c.SetClearance(5), lambda: c.GetClearance(), lambda: c.SetClearance(None), lambda: c.HasClearance(), lambda: c.GetClearance(),
      lambda: c.SetClearance(2.5), lambda: c.SetClearance("x"), lambda: c.SetClearance(True), lambda: c.GetClearance(),
      lambda: c.SetLineStyle(2), lambda: c.GetLineStyle(), lambda: c.SetLineStyle(None), lambda: c.GetLineStyle(), lambda: c.HasLineStyle(), lambda: c.GetLineStyleOpt(),
      lambda: c.SetPcbColor(pcbnew.COLOR4D(1,0,0,1)), lambda: c.HasPcbColor(), lambda: c.GetPcbColor().r, lambda: c.SetPcbColor(5),
      lambda: c.SetTuningProfile("tp"), lambda: c.HasTuningProfile(), lambda: c.GetTuningProfile(), lambda: c.SetTuningProfile(5),
      lambda: c.ResetParameters(), lambda: c.HasClearance(), lambda: c.GetLineStyle(), lambda: c.HasPcbColor(), lambda: c.GetPriority(), lambda: c.GetTuningProfile(),
      lambda: c.SetClearanceParent(5), lambda: c.SetClearanceParent(None), lambda: c.GetClearanceParent(),
      lambda: c.SetViaDiameter(7), lambda: c.GetViaDiameterOpt(), lambda: c.SetuViaDrill(8), lambda: c.GetuViaDrill(), lambda: c.GetuViaDrillOpt(),
      lambda: c.SetWireWidth(9), lambda: c.GetWireWidth(), lambda: c.SetSchematicColor(pcbnew.COLOR4D(0,1,0,1)), lambda: c.GetSchematicColor().g, lambda: c.GetSchematicColor(True).g,
      lambda: c.GetConstituentNetclasses()[0].GetName() if hasattr(c.GetConstituentNetclasses(), "__getitem__") else type(c.GetConstituentNetclasses()).__name__,
      lambda: pcbnew.NETCLASS("n", False).GetViaDiameter(), lambda: pcbnew.NETCLASS("n", True).GetViaDiameter(), lambda: pcbnew.NETCLASS("n", 5), lambda: pcbnew.NETCLASS(), lambda: pcbnew.NETCLASS(5),
    ]):
        call(f"nc.nc.q.{i}", f)



guarded(netclass_calls_2)


def netclass_calls_3():
    b = copy_board()
    nets = b.GetNetInfo()
    n = b.FindNet("VCC")
    for i, f in enumerate([
      lambda: n.GetNetClass().GetName(), lambda: n.GetNetClassSlow().GetName(), lambda: n.IsCurrent(), lambda: n.SetIsCurrent(False), lambda: n.IsCurrent(),
      lambda: n.Clear(), lambda: n.GetNetClass().GetName(), lambda: n.SetNetClass(b.GetDesignSettings().m_NetSettings.GetNetClassByName("POWER")), lambda: n.GetNetClass().GetName(),
      lambda: n.SetNetClass(None), lambda: n.GetNetClass().GetName(), lambda: n.SetNetClass(5), lambda: n.GetNetClassName(),
      lambda: (lambda m: (m.GetNetClass().GetName(), m.IsCurrent(), m.GetNetClassSlow().GetName()))(pcbnew.NETINFO_ITEM(b, "zz", 777)),
      lambda: (lambda m: (m.GetNetClass().GetName(), m.IsCurrent(), m.Clear(), m.GetNetClassSlow().GetName()))(pcbnew.NETINFO_ITEM(None, "zz", 777)),
      lambda: b.FindNet("GND").GetNetClass().GetName(), lambda: b.FindNet("Net-(D2-A)").GetNetClass().GetName(), lambda: b.FindNet(0).GetNetClass().GetName(),
      lambda: b.FindNet("VCC").GetNetClass().GetName(),
    ]):
        call(f"nc.nn.q.{i}", f)



guarded(netclass_calls_3)




def board_more_calls_0():
    b = fresh_board()
    V = pcbnew.VECTOR2I
    fp0 = b.GetFootprints()[0]
    tests = {
     "ctxvars": lambda: b.GetContextualTextVars(),
     "ctxvars2": lambda: b.GetContextualTextVars([]),
     "bulkstale": lambda: b.BulkRemoveStaleTeardrops(None),
     "bulkadd": lambda: b.FinalizeBulkAdd([]),
     "bulkrem": lambda: b.FinalizeBulkRemove([]),
     "nested": lambda: b.RunOnNestedEmbeddedFiles(lambda f: None),
     "cachetri": lambda: b.CacheTriangulation(),
     "cachetri2": lambda: b.CacheTriangulation(None),
     "setproject": lambda: b.SetProject(None),
     "setproject2": lambda: b.SetProject(b.GetProject()),
     "updunits": lambda: b.UpdateUserUnits(fp0, None),
     "updunits.bad": lambda: b.UpdateUserUnits(5, None),
     "convert.edge": lambda: (lambda o: (b.ConvertBrdLayerToPolygonalContours(pcbnew.Edge_Cuts, o), o.OutlineCount()))(pcbnew.SHAPE_POLY_SET()),
     "convert.fcu": lambda: (lambda o: (b.ConvertBrdLayerToPolygonalContours(pcbnew.F_Cu, o), o.OutlineCount(), sum(o.Outline(i).PointCount() for i in range(o.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()),
     "convert.silk": lambda: (lambda o: (b.ConvertBrdLayerToPolygonalContours(pcbnew.F_SilkS, o), o.OutlineCount(), sum(o.Outline(i).PointCount() for i in range(o.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()),
     "convert.mask": lambda: (lambda o: (b.ConvertBrdLayerToPolygonalContours(pcbnew.F_Mask, o), o.OutlineCount(), sum(o.Outline(i).PointCount() for i in range(o.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()),
     "convert.bcu": lambda: (lambda o: (b.ConvertBrdLayerToPolygonalContours(pcbnew.B_Cu, o), o.OutlineCount(), sum(o.Outline(i).PointCount() for i in range(o.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()),
     "convert.bad": lambda: b.ConvertBrdLayerToPolygonalContours(pcbnew.F_Cu, 5),
     "rmunused": lambda: b.RemoveUnusedNets(None),
     "syncclass": lambda: b.SynchronizeComponentClasses(set()),
     "oncomposite": lambda: b.OnItemsCompositeUpdate([], [], []),
     "listener": lambda: (b.AddListener(None), b.RemoveListener(None), b.RemoveAllListeners()),
     "listener.bad": lambda: b.AddListener(5),
     "addnative.bad": lambda: b.AddNative(5),
     "embdel": lambda: b.SetEmbeddedFilesDelegate(None),
     "histtoken": lambda: type(b.GetHistoryLifetimeToken()).__name__,
     "savehist": lambda: b.SaveToHistory("x", []),
     "removeall.list": lambda: 0,
    }
    for k, f in tests.items():
        call("bm.bd." + k, f)
    b = fresh_board(); fp0 = b.GetFootprints()[0]
    call("bm.bd.rmnative.effect", lambda: (len(b.GetFootprints()), b.RemoveNative(fp0), len(b.GetFootprints()), b.AddNative(fp0), len(b.GetFootprints())))
    call("bm.bd.rmnative2", lambda: (len(b.GetTracks()), b.RemoveNative(b.GetTracks()[0]), len(b.GetTracks())))
    b = fresh_board()
    call("bm.bd.delallfp", lambda: (len(b.GetFootprints()), b.DeleteAllFootprints(), len(b.GetFootprints()), len(b.GetTracks())))
    b = fresh_board()
    call("bm.bd.detach", lambda: (len(b.GetFootprints()), b.DetachAllFootprints(), len(b.GetFootprints())))
    b = fresh_board()
    call("bm.bd.removeall.before", lambda: (b.GetNetCount(), len(b.GetFootprints()), len(b.GetTracks()), len(list(b.Zones())), len(b.GetDrawings()), len(b.Groups())))
    call("bm.bd.removeall.do", lambda: (b.RemoveAll(), b.GetNetCount(), len(b.GetFootprints()), len(b.GetTracks()), len(list(b.Zones())), len(b.GetDrawings()), len(b.Groups()), b.GetNodesCount())[1:])
    call("bm.bd.removeall.after", lambda: (b.FindNet("VCC"), b.FindNet(0) is None, len(b.GetNetsByName())))
    b = fresh_board()
    call("bm.bd.addarea", lambda: (lambda z: (type(z).__name__, len(list(b.Zones())), z.GetNetCode(), z.GetFirstLayer(), z.GetNumCorners(), z.GetBoundingBox().GetWidth(), z.GetHatchStyle()))(b.AddArea(None, 1, pcbnew.F_Cu, V(100, 200), 0)))
    call("bm.bd.addarea2", lambda: (lambda z: (z.GetNetCode(), z.GetFirstLayer(), z.GetNumCorners(), z.GetHatchStyle()))(b.AddArea(None, 5, pcbnew.B_Cu, V(1, 2), 2)))
    call("bm.bd.addarea.bad", lambda: b.AddArea(None, "x", pcbnew.B_Cu, V(1, 2), 2))
    call("bm.bd.addarea.bad2", lambda: b.AddArea(None, 1, pcbnew.B_Cu, 5, 2))
    b = fresh_board()
    call("bm.bd.mapnets.self", lambda: (b.MapNets(b), b.GetNetCount()))
    call("bm.bd.mapnets.bad", lambda: b.MapNets(5))



guarded(board_more_calls_0)




def bds_calls_0():
    b = copy_board()
    ds = b.GetDesignSettings()
    V = pcbnew.VECTOR2I
    def ty(v):
        return (type(v).__name__, v if isinstance(v, (int, float, str, bool, type(None))) else None)
    for n in ["m_DRCSeverities","m_DefaultFPTextItems","m_DiffPairMeanderSettings","m_DrcExclusionComments","m_DrcExclusions","m_LineThickness","m_SingleTrackMeanderSettings","m_SkewMeanderSettings","m_TeardropParamsList","m_TextItalic","m_TextSize","m_TextThickness","m_TextUpright","m_UserLayerNames","m_ZoneKeepExternalFillets","m_ZoneLayerProperties"]:
        call("bds.ds.attr." + n, lambda n=n: ty(getattr(ds, n)))
    for n in ["GetBiggestClearanceValue","GetDefaultZoneSettings","GetStackupDescriptor","GetTeadropParamsList"]:
        call("bds.ds.get." + n, lambda n=n: ty(getattr(ds, n)()))
    call("bds.ds.severity", lambda: [ds.GetSeverity(i) for i in (0, 1, 2, 3, 5, 10, 50, 100, 200, 300, -1)])
    call("bds.ds.severity.bad", lambda: ds.GetSeverity("x"))
    call("bds.ds.ignore", lambda: [ds.Ignore(i) for i in (0, 1, 2, 3, 5, 10, 50, 100, 200, 300, -1)])
    call("bds.ds.setaux", lambda: (ds.SetAuxOrigin(V(5, 6)), ds.GetAuxOrigin()))
    call("bds.ds.setaux.bad", lambda: ds.SetAuxOrigin(5))
    call("bds.ds.setgrid", lambda: (ds.SetGridOrigin(V(7, 8)), ds.GetGridOrigin()))
    call("bds.ds.setthick", lambda: (ds.SetBoardThickness(1234567), ds.GetBoardThickness()))
    call("bds.ds.setthick.bad", lambda: ds.SetBoardThickness("x"))
    call("bds.ds.setcopper", lambda: (ds.GetCopperLayerCount(), ds.SetCopperLayerCount(4), ds.GetCopperLayerCount(), b.GetCopperLayerCount(), ds.SetCopperLayerCount(2), ds.GetCopperLayerCount()))
    call("bds.ds.setuserdef", lambda: (ds.GetUserDefinedLayerCount(), ds.SetUserDefinedLayerCount(8), ds.GetUserDefinedLayerCount(), b.GetUserDefinedLayerCount()))
    call("bds.ds.setenabled", lambda: (lambda l: (ds.SetEnabledLayers(l), ds.GetEnabledLayers().Seq(), b.GetEnabledLayers().Seq()))(pcbnew.LSET.AllCuMask()))
    call("bds.ds.setenabled.bad", lambda: ds.SetEnabledLayers(5))
    call("bds.ds.setdefmaster", lambda: ds.SetDefaultMasterPad())
    call("bds.ds.zone", lambda: (lambda z: (type(z).__name__, ds.SetDefaultZoneSettings(z), type(ds.GetDefaultZoneSettings()).__name__))(pcbnew.ZONE_SETTINGS()))
    call("bds.ds.zone.bad", lambda: ds.SetDefaultZoneSettings(5))
    call("bds.ds.clonefrom", lambda: ds.CloneFrom(b.GetDesignSettings()))
    call("bds.ds.clonefrom2", lambda: (lambda o: (o.SetBoardThickness(777000), ds.CloneFrom(o), ds.GetBoardThickness()))(fresh_board().GetDesignSettings()))
    call("bds.ds.clonefrom.bad", lambda: ds.CloneFrom(5))
    call("bds.ds.loadfromfile", lambda: ds.LoadFromFile())
    call("bds.ds.loadfromfile2", lambda: ds.LoadFromFile("x"))
    call("bds.ds.loadfromfile3", lambda: ds.LoadFromFile("C:/kelvin-build/tmp-pyapi3/tmp/nonexistent.json"))
    call("bds.ds.drcsev.items", lambda: type(ds.m_DRCSeverities).__name__)
    call("bds.ds.settext", lambda: (setattr(ds, "m_TextSize", 5), ds.m_TextSize))



guarded(bds_calls_0)




def sm_calls_0():
    m = pcbnew.SETTINGS_MANAGER()
    def ty(v):
        return (type(v).__name__, v if isinstance(v, (int, float, str, bool, type(None))) else None)
    call("sm.AddNewColorSettings.0", lambda: ty(m.AddNewColorSettings(*[])))
    call("sm.AddNewColorSettings.1", lambda: ty(m.AddNewColorSettings(*['x'])))
    call("sm.AddNewColorSettings.2", lambda: ty(m.AddNewColorSettings(*[None])))
    call("sm.AddNewColorSettings.3", lambda: ty(m.AddNewColorSettings(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.AddNewColorSettings.4", lambda: ty(m.AddNewColorSettings(*[5])))
    call("sm.AddNewColorSettings.5", lambda: ty(m.AddNewColorSettings(*['x', 'y'])))
    call("sm.AddNewColorSettings.6", lambda: ty(m.AddNewColorSettings(*[None, False])))
    call("sm.BackupProject.0", lambda: ty(m.BackupProject(*[])))
    call("sm.BackupProject.1", lambda: ty(m.BackupProject(*['x'])))
    call("sm.BackupProject.2", lambda: ty(m.BackupProject(*[None])))
    call("sm.BackupProject.3", lambda: ty(m.BackupProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.BackupProject.4", lambda: ty(m.BackupProject(*[5])))
    call("sm.BackupProject.5", lambda: ty(m.BackupProject(*['x', 'y'])))
    call("sm.BackupProject.6", lambda: ty(m.BackupProject(*[None, False])))
    call("sm.ClearFileHistory.0", lambda: ty(m.ClearFileHistory(*[])))
    call("sm.ClearFileHistory.1", lambda: ty(m.ClearFileHistory(*['x'])))
    call("sm.ClearFileHistory.2", lambda: ty(m.ClearFileHistory(*[None])))
    call("sm.ClearFileHistory.3", lambda: ty(m.ClearFileHistory(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.ClearFileHistory.4", lambda: ty(m.ClearFileHistory(*[5])))
    call("sm.ClearFileHistory.5", lambda: ty(m.ClearFileHistory(*['x', 'y'])))
    call("sm.ClearFileHistory.6", lambda: ty(m.ClearFileHistory(*[None, False])))
    call("sm.FlushAndRelease.0", lambda: ty(m.FlushAndRelease(*[])))
    call("sm.FlushAndRelease.1", lambda: ty(m.FlushAndRelease(*['x'])))
    call("sm.FlushAndRelease.2", lambda: ty(m.FlushAndRelease(*[None])))
    call("sm.FlushAndRelease.3", lambda: ty(m.FlushAndRelease(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.FlushAndRelease.4", lambda: ty(m.FlushAndRelease(*[5])))
    call("sm.FlushAndRelease.5", lambda: ty(m.FlushAndRelease(*['x', 'y'])))
    call("sm.FlushAndRelease.6", lambda: ty(m.FlushAndRelease(*[None, False])))
    call("sm.GetAutosaveRootForProject.0", lambda: ty(m.GetAutosaveRootForProject(*[])))
    call("sm.GetAutosaveRootForProject.1", lambda: ty(m.GetAutosaveRootForProject(*['x'])))
    call("sm.GetAutosaveRootForProject.2", lambda: ty(m.GetAutosaveRootForProject(*[None])))
    call("sm.GetAutosaveRootForProject.3", lambda: ty(m.GetAutosaveRootForProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetAutosaveRootForProject.4", lambda: ty(m.GetAutosaveRootForProject(*[5])))
    call("sm.GetAutosaveRootForProject.5", lambda: ty(m.GetAutosaveRootForProject(*['x', 'y'])))
    call("sm.GetAutosaveRootForProject.6", lambda: ty(m.GetAutosaveRootForProject(*[None, False])))
    call("sm.GetBackupRootForProject.0", lambda: ty(m.GetBackupRootForProject(*[])))
    call("sm.GetBackupRootForProject.1", lambda: ty(m.GetBackupRootForProject(*['x'])))
    call("sm.GetBackupRootForProject.2", lambda: ty(m.GetBackupRootForProject(*[None])))
    call("sm.GetBackupRootForProject.3", lambda: ty(m.GetBackupRootForProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetBackupRootForProject.4", lambda: ty(m.GetBackupRootForProject(*[5])))
    call("sm.GetBackupRootForProject.5", lambda: ty(m.GetBackupRootForProject(*['x', 'y'])))
    call("sm.GetBackupRootForProject.6", lambda: ty(m.GetBackupRootForProject(*[None, False])))
    call("sm.GetColorSettings.0", lambda: ty(m.GetColorSettings(*[])))
    call("sm.GetColorSettings.1", lambda: ty(m.GetColorSettings(*['x'])))
    call("sm.GetColorSettings.2", lambda: ty(m.GetColorSettings(*[None])))
    call("sm.GetColorSettings.3", lambda: ty(m.GetColorSettings(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetColorSettings.4", lambda: ty(m.GetColorSettings(*[5])))
    call("sm.GetColorSettings.5", lambda: ty(m.GetColorSettings(*['x', 'y'])))
    call("sm.GetColorSettings.6", lambda: ty(m.GetColorSettings(*[None, False])))
    call("sm.GetColorSettingsPath.0", lambda: os.path.basename(m.GetColorSettingsPath()))
    call("sm.GetColorSettingsPath.1", lambda: ty(m.GetColorSettingsPath(*['x'])))
    call("sm.GetColorSettingsPath.2", lambda: ty(m.GetColorSettingsPath(*[None])))
    call("sm.GetColorSettingsPath.3", lambda: ty(m.GetColorSettingsPath(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetColorSettingsPath.4", lambda: ty(m.GetColorSettingsPath(*[5])))
    call("sm.GetColorSettingsPath.5", lambda: ty(m.GetColorSettingsPath(*['x', 'y'])))
    call("sm.GetColorSettingsPath.6", lambda: ty(m.GetColorSettingsPath(*[None, False])))
    call("sm.GetLocalHistoryDirForPath.0", lambda: ty(m.GetLocalHistoryDirForPath(*[])))
    call("sm.GetLocalHistoryDirForPath.1", lambda: ty(m.GetLocalHistoryDirForPath(*['x'])))
    call("sm.GetLocalHistoryDirForPath.2", lambda: ty(m.GetLocalHistoryDirForPath(*[None])))
    call("sm.GetLocalHistoryDirForPath.3", lambda: ty(m.GetLocalHistoryDirForPath(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetLocalHistoryDirForPath.4", lambda: ty(m.GetLocalHistoryDirForPath(*[5])))
    call("sm.GetLocalHistoryDirForPath.5", lambda: ty(m.GetLocalHistoryDirForPath(*['x', 'y'])))
    call("sm.GetLocalHistoryDirForPath.6", lambda: ty(m.GetLocalHistoryDirForPath(*[None, False])))
    call("sm.GetLocalHistoryDirForProject.0", lambda: ty(m.GetLocalHistoryDirForProject(*[])))
    call("sm.GetLocalHistoryDirForProject.1", lambda: ty(m.GetLocalHistoryDirForProject(*['x'])))
    call("sm.GetLocalHistoryDirForProject.2", lambda: ty(m.GetLocalHistoryDirForProject(*[None])))
    call("sm.GetLocalHistoryDirForProject.3", lambda: ty(m.GetLocalHistoryDirForProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetLocalHistoryDirForProject.4", lambda: ty(m.GetLocalHistoryDirForProject(*[5])))
    call("sm.GetLocalHistoryDirForProject.5", lambda: ty(m.GetLocalHistoryDirForProject(*['x', 'y'])))
    call("sm.GetLocalHistoryDirForProject.6", lambda: ty(m.GetLocalHistoryDirForProject(*[None, False])))
    call("sm.GetMigratedColorSettings.0", lambda: ty(m.GetMigratedColorSettings(*[])))
    call("sm.GetMigratedColorSettings.1", lambda: ty(m.GetMigratedColorSettings(*['x'])))
    call("sm.GetMigratedColorSettings.2", lambda: ty(m.GetMigratedColorSettings(*[None])))
    call("sm.GetMigratedColorSettings.3", lambda: ty(m.GetMigratedColorSettings(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetMigratedColorSettings.4", lambda: ty(m.GetMigratedColorSettings(*[5])))
    call("sm.GetMigratedColorSettings.5", lambda: ty(m.GetMigratedColorSettings(*['x', 'y'])))
    call("sm.GetMigratedColorSettings.6", lambda: ty(m.GetMigratedColorSettings(*[None, False])))
    call("sm.GetPathForSettingsFile.0", lambda: ty(m.GetPathForSettingsFile(*[])))
    call("sm.GetPathForSettingsFile.1", lambda: ty(m.GetPathForSettingsFile(*['x'])))
    call("sm.GetProject.0", lambda: ty(m.GetProject(*[])))
    call("sm.GetProject.1", lambda: ty(m.GetProject(*['x'])))
    call("sm.GetProject.2", lambda: ty(m.GetProject(*[None])))
    call("sm.GetProject.3", lambda: ty(m.GetProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetProject.4", lambda: ty(m.GetProject(*[5])))
    call("sm.GetProject.5", lambda: ty(m.GetProject(*['x', 'y'])))
    call("sm.GetProject.6", lambda: ty(m.GetProject(*[None, False])))
    call("sm.GetProjectBackupsPath.0", lambda: ty(m.GetProjectBackupsPath(*[])))
    call("sm.GetProjectBackupsPath.1", lambda: ty(m.GetProjectBackupsPath(*['x'])))
    call("sm.GetProjectBackupsPath.2", lambda: ty(m.GetProjectBackupsPath(*[None])))
    call("sm.GetProjectBackupsPath.3", lambda: ty(m.GetProjectBackupsPath(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetProjectBackupsPath.4", lambda: ty(m.GetProjectBackupsPath(*[5])))
    call("sm.GetProjectBackupsPath.5", lambda: ty(m.GetProjectBackupsPath(*['x', 'y'])))
    call("sm.GetProjectBackupsPath.6", lambda: ty(m.GetProjectBackupsPath(*[None, False])))
    call("sm.GetProjectForPath.0", lambda: ty(m.GetProjectForPath(*[])))
    call("sm.GetProjectForPath.1", lambda: ty(m.GetProjectForPath(*['x'])))
    call("sm.GetProjectForPath.2", lambda: ty(m.GetProjectForPath(*[None])))
    call("sm.GetProjectForPath.3", lambda: ty(m.GetProjectForPath(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetProjectForPath.4", lambda: ty(m.GetProjectForPath(*[5])))
    call("sm.GetProjectForPath.5", lambda: ty(m.GetProjectForPath(*['x', 'y'])))
    call("sm.GetProjectForPath.6", lambda: ty(m.GetProjectForPath(*[None, False])))
    call("sm.GetToolbarSettingsPath.0", lambda: os.path.basename(m.GetToolbarSettingsPath()))
    call("sm.GetToolbarSettingsPath.1", lambda: ty(m.GetToolbarSettingsPath(*['x'])))
    call("sm.GetToolbarSettingsPath.2", lambda: ty(m.GetToolbarSettingsPath(*[None])))
    call("sm.GetToolbarSettingsPath.3", lambda: ty(m.GetToolbarSettingsPath(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.GetToolbarSettingsPath.4", lambda: ty(m.GetToolbarSettingsPath(*[5])))
    call("sm.GetToolbarSettingsPath.5", lambda: ty(m.GetToolbarSettingsPath(*['x', 'y'])))
    call("sm.GetToolbarSettingsPath.6", lambda: ty(m.GetToolbarSettingsPath(*[None, False])))
    call("sm.IsProjectOpen.0", lambda: ty(m.IsProjectOpen(*[])))
    call("sm.IsProjectOpen.1", lambda: ty(m.IsProjectOpen(*['x'])))
    call("sm.IsProjectOpen.2", lambda: ty(m.IsProjectOpen(*[None])))
    call("sm.IsProjectOpen.3", lambda: ty(m.IsProjectOpen(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.IsProjectOpen.4", lambda: ty(m.IsProjectOpen(*[5])))
    call("sm.IsProjectOpen.5", lambda: ty(m.IsProjectOpen(*['x', 'y'])))
    call("sm.IsProjectOpen.6", lambda: ty(m.IsProjectOpen(*[None, False])))
    call("sm.IsProjectOpenNotDummy.0", lambda: ty(m.IsProjectOpenNotDummy(*[])))
    call("sm.IsProjectOpenNotDummy.1", lambda: ty(m.IsProjectOpenNotDummy(*['x'])))
    call("sm.IsProjectOpenNotDummy.2", lambda: ty(m.IsProjectOpenNotDummy(*[None])))
    call("sm.IsProjectOpenNotDummy.3", lambda: ty(m.IsProjectOpenNotDummy(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.IsProjectOpenNotDummy.4", lambda: ty(m.IsProjectOpenNotDummy(*[5])))
    call("sm.IsProjectOpenNotDummy.5", lambda: ty(m.IsProjectOpenNotDummy(*['x', 'y'])))
    call("sm.IsProjectOpenNotDummy.6", lambda: ty(m.IsProjectOpenNotDummy(*[None, False])))
    call("sm.IsSettingsPathValid.0", lambda: ty(m.IsSettingsPathValid(*[])))
    call("sm.IsSettingsPathValid.1", lambda: ty(m.IsSettingsPathValid(*['x'])))
    call("sm.IsSettingsPathValid.2", lambda: ty(m.IsSettingsPathValid(*[None])))
    call("sm.IsSettingsPathValid.3", lambda: ty(m.IsSettingsPathValid(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.IsSettingsPathValid.4", lambda: ty(m.IsSettingsPathValid(*[5])))
    call("sm.IsSettingsPathValid.5", lambda: ty(m.IsSettingsPathValid(*['x', 'y'])))
    call("sm.IsSettingsPathValid.6", lambda: ty(m.IsSettingsPathValid(*[None, False])))
    call("sm.Load.0", lambda: ty(m.Load(*[])))
    call("sm.Load.1", lambda: ty(m.Load(*['x'])))
    call("sm.Load.2", lambda: ty(m.Load(*[None])))
    call("sm.Load.3", lambda: ty(m.Load(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.Load.4", lambda: ty(m.Load(*[5])))
    call("sm.Load.5", lambda: ty(m.Load(*['x', 'y'])))
    call("sm.Load.6", lambda: ty(m.Load(*[None, False])))
    call("sm.LoadProject.0", lambda: ty(m.LoadProject(*[])))
    call("sm.MigrateFromPreviousVersion.0", lambda: ty(m.MigrateFromPreviousVersion(*[])))
    call("sm.Prj.0", lambda: ty(m.Prj(*[])))
    call("sm.Prj.1", lambda: ty(m.Prj(*['x'])))
    call("sm.Prj.2", lambda: ty(m.Prj(*[None])))
    call("sm.Prj.3", lambda: ty(m.Prj(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.Prj.4", lambda: ty(m.Prj(*[5])))
    call("sm.Prj.5", lambda: ty(m.Prj(*['x', 'y'])))
    call("sm.Prj.6", lambda: ty(m.Prj(*[None, False])))
    call("sm.ResetToDefaults.0", lambda: ty(m.ResetToDefaults(*[])))
    call("sm.ResetToDefaults.1", lambda: ty(m.ResetToDefaults(*['x'])))
    call("sm.ResetToDefaults.2", lambda: ty(m.ResetToDefaults(*[None])))
    call("sm.ResetToDefaults.3", lambda: ty(m.ResetToDefaults(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.ResetToDefaults.4", lambda: ty(m.ResetToDefaults(*[5])))
    call("sm.ResetToDefaults.5", lambda: ty(m.ResetToDefaults(*['x', 'y'])))
    call("sm.ResetToDefaults.6", lambda: ty(m.ResetToDefaults(*[None, False])))
    call("sm.Save.0", lambda: ty(m.Save(*[])))
    call("sm.Save.1", lambda: ty(m.Save(*['x'])))
    call("sm.Save.2", lambda: ty(m.Save(*[None])))
    call("sm.Save.3", lambda: ty(m.Save(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.Save.4", lambda: ty(m.Save(*[5])))
    call("sm.Save.5", lambda: ty(m.Save(*['x', 'y'])))
    call("sm.Save.6", lambda: ty(m.Save(*[None, False])))
    call("sm.SaveColorSettings.0", lambda: ty(m.SaveColorSettings(*[])))
    call("sm.SaveColorSettings.1", lambda: ty(m.SaveColorSettings(*['x'])))
    call("sm.SaveProject.0", lambda: ty(m.SaveProject(*[])))
    call("sm.SaveProject.1", lambda: ty(m.SaveProject(*['x'])))
    call("sm.SaveProject.2", lambda: ty(m.SaveProject(*[None])))
    call("sm.SaveProject.3", lambda: ty(m.SaveProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.SaveProject.4", lambda: ty(m.SaveProject(*[5])))
    call("sm.SaveProject.5", lambda: ty(m.SaveProject(*['x', 'y'])))
    call("sm.SaveProject.6", lambda: ty(m.SaveProject(*[None, False])))
    call("sm.SaveProjectAs.0", lambda: ty(m.SaveProjectAs(*[])))
    call("sm.SaveProjectCopy.0", lambda: ty(m.SaveProjectCopy(*[])))
    call("sm.SetKiway.0", lambda: ty(m.SetKiway(*[])))
    call("sm.SetKiway.1", lambda: ty(m.SetKiway(*['x'])))
    call("sm.SetKiway.2", lambda: ty(m.SetKiway(*[None])))
    call("sm.SetKiway.3", lambda: ty(m.SetKiway(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.SetKiway.4", lambda: ty(m.SetKiway(*[5])))
    call("sm.SetKiway.5", lambda: ty(m.SetKiway(*['x', 'y'])))
    call("sm.SetKiway.6", lambda: ty(m.SetKiway(*[None, False])))
    call("sm.TriggerBackupIfNeeded.0", lambda: ty(m.TriggerBackupIfNeeded(*[])))
    call("sm.TriggerBackupIfNeeded.1", lambda: ty(m.TriggerBackupIfNeeded(*['x'])))
    call("sm.TriggerBackupIfNeeded.2", lambda: ty(m.TriggerBackupIfNeeded(*[None])))
    call("sm.TriggerBackupIfNeeded.3", lambda: ty(m.TriggerBackupIfNeeded(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.TriggerBackupIfNeeded.4", lambda: ty(m.TriggerBackupIfNeeded(*[5])))
    call("sm.TriggerBackupIfNeeded.5", lambda: ty(m.TriggerBackupIfNeeded(*['x', 'y'])))
    call("sm.TriggerBackupIfNeeded.6", lambda: ty(m.TriggerBackupIfNeeded(*[None, False])))
    call("sm.UnloadProject.0", lambda: ty(m.UnloadProject(*[])))
    call("sm.UnloadProject.1", lambda: ty(m.UnloadProject(*['x'])))
    call("sm.UnloadProject.2", lambda: ty(m.UnloadProject(*[None])))
    call("sm.UnloadProject.3", lambda: ty(m.UnloadProject(*['C:/kelvin-build/tmp-pyapi3/tmp'])))
    call("sm.UnloadProject.4", lambda: ty(m.UnloadProject(*[5])))
    call("sm.UnloadProject.5", lambda: ty(m.UnloadProject(*['x', 'y'])))
    call("sm.UnloadProject.6", lambda: ty(m.UnloadProject(*[None, False])))
    call("sm.IsOK", lambda: ty(m.IsOK()))
    call("sm.GetCommonSettings", lambda: ty(m.GetCommonSettings()))
    call("sm.GetColorSettingsList", lambda: ty(m.GetColorSettingsList()))
    call("sm.GetOpenProjects", lambda: ty(m.GetOpenProjects()))
    call("sm.GetSettingsVersion", lambda: ty(m.GetSettingsVersion()))
    call("sm.SettingsDirectoryValid", lambda: ty(m.SettingsDirectoryValid()))
    call("sm.IsSettingsPathValid.dir", lambda: ty(m.IsSettingsPathValid(pcbnew.SETTINGS_MANAGER.GetUserSettingsPath())))
    call("sm.static.GetSettingsVersion", lambda: ty(pcbnew.SETTINGS_MANAGER.GetSettingsVersion()))



guarded(sm_calls_0)




def shape_calls_a_0():
    b = fresh_board()
    V = pcbnew.VECTOR2I
    def mk(kind):
        s = pcbnew.PCB_SHAPE(b)
        s.SetShape(kind)
        if kind == pcbnew.SHAPE_T_ARC:
            s.SetArcGeometry(V(1000000, 0), V(0, 1000000), V(-1000000, 0))
        elif kind == pcbnew.SHAPE_T_POLY:
            s.SetPolyPoints([V(0, 0), V(1000000, 0), V(1000000, 1000000)])
        elif kind == pcbnew.SHAPE_T_BEZIER:
            s.SetStart(V(0, 0)); s.SetEnd(V(3000000, 0)); s.SetBezierC1(V(1000000, 1000000)); s.SetBezierC2(V(2000000, 1000000))
        else:
            s.SetStart(V(1000000, 2000000)); s.SetEnd(V(3000000, 5000000))
        return s
    def ty(v):
        t = type(v).__name__
        if isinstance(v, (int, float, str, bool, type(None))): return (t, v)
        if hasattr(v, "x") and hasattr(v, "y"): return (t, v.x, v.y)
        if hasattr(v, "AsDegrees"): return (t, v.AsDegrees())
        if isinstance(v, (list, tuple)): return (t, [ty(i) for i in v][:6])
        return (t,)
    def P(name, fn):
        call("es1." + name, lambda: ty(fn()))
    names = {"seg": pcbnew.SHAPE_T_SEGMENT, "rect": pcbnew.SHAPE_T_RECT, "arc": pcbnew.SHAPE_T_ARC, "circ": pcbnew.SHAPE_T_CIRCLE, "poly": pcbnew.SHAPE_T_POLY, "bez": pcbnew.SHAPE_T_BEZIER}
    for n, k in names.items():
        s = mk(k)
        P(n + ".center0", lambda: s.GetCenter())
        if n in ("arc", "circ"):
            P(n + ".SetCenter", lambda: (s.SetCenter(V(7, 9)), s.GetCenter(), s.GetStart(), s.GetEnd()))
        s = mk(k)
        P(n + ".SetCenterX", lambda: (s.SetCenterX(7), s.GetStart(), s.GetEnd()))
        P(n + ".SetCenterY", lambda: (s.SetCenterY(9), s.GetStart(), s.GetEnd()))
        s = mk(k)
        if n == "circ":
            P(n + ".SetRadius", lambda: (s.SetRadius(500), s.GetStart(), s.GetEnd(), s.GetRadius()))
        else:
            P(n + ".SetRadius", lambda: (s.SetRadius(500), s.GetStart(), s.GetEnd()))
        s = mk(k)
        P(n + ".SetStart", lambda: (s.SetStart(V(5, 6)), s.GetStart(), s.GetEnd(), s.GetCenter()))
        P(n + ".SetEnd", lambda: (s.SetEnd(V(15, 16)), s.GetStart(), s.GetEnd(), s.GetCenter()))
        P(n + ".SetTop", lambda: (s.SetTop(3), s.GetStart()))
        P(n + ".SetLeft", lambda: (s.SetLeft(4), s.GetStart()))
        P(n + ".SetRight", lambda: (s.SetRight(5), s.GetEnd()))
        P(n + ".SetBottom", lambda: (s.SetBottom(6), s.GetEnd()))
        s = mk(k)
        P(n + ".SetCornerRadius", lambda: (s.SetCornerRadius(100000), s.GetCornerRadius()))
        P(n + ".SetCornerRadius.big", lambda: (s.SetCornerRadius(10**9), s.GetCornerRadius()))
        P(n + ".SetCornerRadius.neg", lambda: (s.SetCornerRadius(-5), s.GetCornerRadius()))
        if n == "rect":
            P(n + ".SetRectangleHeight", lambda: (s.SetRectangleHeight(777), s.GetEnd(), s.GetRectangleHeight()))
            P(n + ".SetRectangleWidth", lambda: (s.SetRectangleWidth(555), s.GetEnd(), s.GetRectangleWidth()))
            P(n + ".SetRectangle", lambda: (s.SetRectangle(11, 22), s.GetEnd(), s.GetRectangleWidth(), s.GetRectangleHeight()))
        s = mk(k)
        P(n + ".SetBezierC1", lambda: (s.SetBezierC1(V(3, 4)), s.GetBezierC1()))
        P(n + ".SetBezierC2", lambda: (s.SetBezierC2(V(5, 6)), s.GetBezierC2()))
        P(n + ".SetWidth", lambda: (s.SetWidth(1234), s.GetWidth()))
        P(n + ".SetFilled", lambda: (s.SetFilled(True), s.GetFillMode(), s.IsSolidFill(), s.GetFillModeProp(), s.SetFilled(False), s.GetFillMode()))
        for f in (1, 2, 3, 4, 5, 6, 7, 0, 9):
            P(n + ".SetFillMode%d" % f, lambda: (s.SetFillMode(f), s.GetFillMode(), s.IsSolidFill(), s.IsSolidFill(), s.IsAnyFill(), s.IsHatchedFill(), s.GetFillModeProp()))
        for f in (0, 1, 2, 3, 4, 5):
            P(n + ".SetFillModeProp%d" % f, lambda: (s.SetFillModeProp(f), s.GetFillMode(), s.GetFillModeProp()))
        for v in (-1, 0, 1, 2, 3, 4, 5):
            P(n + ".SetLineStyle%d" % v, lambda: (s.SetLineStyle(v), s.GetLineStyle()))
        P(n + ".SetFillColor", lambda: (s.SetFillColor(pcbnew.COLOR4D(1, 0, 0, 1)), s.GetFillColor().r))
        P(n + ".SetLineColor", lambda: (s.SetLineColor(pcbnew.COLOR4D(0, 1, 0, 1)), s.GetLineColor().g))
        P(n + ".SetIsProxyItem", lambda: (s.SetIsProxyItem(True), s.IsProxyItem(), s.SetIsProxyItem(), s.IsProxyItem()))
        P(n + ".SetHatchingDirty", lambda: s.SetHatchingDirty())



guarded(shape_calls_a_0)




def shape_calls_b_0():
    b = fresh_board()
    V = pcbnew.VECTOR2I
    def mk(kind):
        s = pcbnew.PCB_SHAPE(b)
        s.SetShape(kind)
        if kind == pcbnew.SHAPE_T_ARC:
            s.SetArcGeometry(V(1000000, 0), V(0, 1000000), V(-1000000, 0))
        elif kind == pcbnew.SHAPE_T_POLY:
            s.SetPolyPoints([V(0, 0), V(1000000, 0), V(1000000, 1000000)])
        elif kind == pcbnew.SHAPE_T_BEZIER:
            s.SetStart(V(0, 0)); s.SetEnd(V(3000000, 0)); s.SetBezierC1(V(1000000, 1000000)); s.SetBezierC2(V(2000000, 1000000))
        else:
            s.SetStart(V(1000000, 2000000)); s.SetEnd(V(3000000, 5000000))
        return s
    def ty(v):
        t = type(v).__name__
        if isinstance(v, (int, float, str, bool, type(None))): return (t, v)
        if hasattr(v, "x") and hasattr(v, "y"): return (t, v.x, v.y)
        if hasattr(v, "AsDegrees"): return (t, v.AsDegrees())
        if isinstance(v, (list, tuple)): return (t, [ty(i) for i in v][:6])
        return (t,)
    def P(name, fn):
        call("es2." + name, lambda: ty(fn()))
    names = {"seg": pcbnew.SHAPE_T_SEGMENT, "rect": pcbnew.SHAPE_T_RECT, "arc": pcbnew.SHAPE_T_ARC, "circ": pcbnew.SHAPE_T_CIRCLE, "poly": pcbnew.SHAPE_T_POLY, "bez": pcbnew.SHAPE_T_BEZIER}
    A = pcbnew.EDA_ANGLE
    for n, k in names.items():
        s = mk(k)
        o = mk(k)
        o.SetStart(V(1, 1))
        P(n + ".Compare.self", lambda: s.Compare(s))
        P(n + ".Compare.other", lambda: s.Compare(o))
        P(n + ".Compare.rev", lambda: o.Compare(s))
        P(n + ".Compare.bad", lambda: s.Compare(5))
        P(n + ".Similarity.self", lambda: s.Similarity(s))
        P(n + ".Similarity.other", lambda: s.Similarity(o))
        P(n + ".Similarity.bad", lambda: s.Similarity(5))
        P(n + ".Serialize", lambda: s.Serialize(None))
        P(n + ".Deserialize", lambda: s.Deserialize(None))
        P(n + ".GetHatching", lambda: type(s.GetHatching()).__name__)
        P(n + ".GetHatchLines", lambda: type(s.GetHatchLines()).__name__)
        P(n + ".UpdateHatching", lambda: s.UpdateHatching())
        P(n + ".MakeEffectiveShapes", lambda: type(keep(s.MakeEffectiveShapes())).__name__)
        P(n + ".MakeEffectiveShapes.t", lambda: type(keep(s.MakeEffectiveShapes(True))).__name__)
        P(n + ".MakeEffectiveShapesForHitTesting", lambda: type(keep(s.MakeEffectiveShapesForHitTesting())).__name__)
        P(n + ".MakeEffectiveShapesForStroking", lambda: type(keep(s.MakeEffectiveShapesForStroking())).__name__)
        P(n + ".Rebuild", lambda: s.RebuildBezierToSegmentsPointsList(1000))
        P(n + ".Rebuild.bp", lambda: (s.RebuildBezierToSegmentsPointsList(1000), len(s.GetBezierPoints())))
        P(n + ".ShapeGetMsgPanelInfo", lambda: s.ShapeGetMsgPanelInfo(None, []))
        P(n + ".ShapeGetMsgPanelInfo1", lambda: s.ShapeGetMsgPanelInfo(None))
        P(n + ".TransformShapeToPolygon", lambda: (lambda b: (s.TransformShapeToPolygon(b, pcbnew.F_SilkS, 0, 1000, pcbnew.ERROR_INSIDE), b.OutlineCount(), sum(b.Outline(i).PointCount() for i in range(b.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()))
        P(n + ".TransformShapeToPolygon2", lambda: (lambda b: (s.TransformShapeToPolygon(b, 0, 1000, pcbnew.ERROR_INSIDE), b.OutlineCount(), sum(b.Outline(i).PointCount() for i in range(b.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()))
        P(n + ".SwapShape", lambda: (lambda t: (s.SwapShape(t), s.GetShape(), t.GetShape()))(mk(pcbnew.SHAPE_T_CIRCLE)))
        P(n + ".SwapShape.bad", lambda: s.SwapShape(5))
        P(n + ".SetCachedArcData", lambda: (s.SetCachedArcData(V(1, 2), V(3, 4), V(5, 6), V(7, 8)), s.GetStart()))
        P(n + ".SetPolyPoints", lambda: (s.SetPolyPoints([V(0, 0), V(5, 0), V(5, 5)]), s.GetPolyShape().OutlineCount(), s.GetPointCount(), s.GetShape()))
        P(n + ".SetPolyShape", lambda: (s.SetPolyShape(mkps()), s.GetPolyShape().OutlineCount(), s.GetPolyShape().Outline(0).IsClosed(), sum(s.GetPolyShape().Outline(i).PointCount() for i in range(s.GetPolyShape().OutlineCount()))))
        P(n + ".SetFilled.True", lambda: (s.SetFilled(True), s.GetFillMode(), s.IsSolidFill()))
        P(n + ".SetWidth.str", lambda: s.SetWidth("x"))
        P(n + ".SetStart.bad", lambda: s.SetStart(5))
        P(n + ".SetStartX.f", lambda: s.SetStartX(1.5))
        P(n + ".SetFillColor.bad", lambda: s.SetFillColor(5))
        P(n + ".SetLineStyle.bad", lambda: s.SetLineStyle("x"))
        P(n + ".SetShape.bad", lambda: s.SetShape("x"))
        P(n + ".SetCornerRadius.bad", lambda: s.SetCornerRadius(1.5))
        P(n + ".SetPolyPoints.bad", lambda: s.SetPolyPoints(5))
        P(n + ".SetPolyShape.bad", lambda: s.SetPolyShape(5))
        if n == "arc":
            P(n + ".CalcArcAngles", lambda: s.CalcArcAngles())
            P(n + ".CalcArcAngles2", lambda: s.CalcArcAngles(A(), A()))
            P(n + ".GetArcAngle", lambda: (s.GetArcAngle().AsDegrees(), s.GetArcMid(), s.GetCenter(), s.GetRadius()))
            P(n + ".SetArcAngle", lambda: (s.SetArcAngle(A(90.0)), s.GetStart(), s.GetEnd(), s.GetArcAngle().AsDegrees(), s.GetArcMid(), s.EndsSwapped()))
            s = mk(k)
            P(n + ".SetArcAngle.neg", lambda: (s.SetArcAngle(A(-90.0)), s.GetStart(), s.GetEnd(), s.GetArcAngle().AsDegrees(), s.GetArcMid(), s.EndsSwapped()))
            s = mk(k)
            P(n + ".SetArcAngleAndEnd", lambda: (s.SetArcAngleAndEnd(A(-90.0)), s.GetStart(), s.GetEnd(), s.GetArcAngle().AsDegrees()))
            P(n + ".SetArcAngleAndEnd.t", lambda: (s.SetArcAngleAndEnd(A(-45.0), True), s.GetStart(), s.GetEnd(), s.GetArcAngle().AsDegrees()))
            P(n + ".SetArcAngleAndEnd.big", lambda: (s.SetArcAngleAndEnd(A(500.0)), s.GetStart(), s.GetEnd(), s.GetArcAngle().AsDegrees()))
            P(n + ".SetArcAngle.bad", lambda: s.SetArcAngle(5))
            s = mk(k)
            P(n + ".SetStart.arc", lambda: (s.SetStart(V(900000, 100000)), s.GetStart(), s.GetEnd(), s.GetCenter(), s.GetArcMid(), s.GetRadius(), s.GetArcAngle().AsDegrees()))
            P(n + ".SetCenter.arc", lambda: (s.SetCenter(V(10, 20)), s.GetStart(), s.GetEnd(), s.GetCenter(), s.GetArcMid(), s.GetRadius()))
            s = mk(k)
            P(n + ".SetArcGeometry.swap", lambda: (s.SetArcGeometry(V(-1000000, 0), V(0, 1000000), V(1000000, 0)), s.GetStart(), s.GetEnd(), s.GetCenter(), s.GetArcMid(), s.EndsSwapped(), s.IsClockwiseArc()))
            P(n + ".SetArcGeometry.cw", lambda: (s.SetArcGeometry(V(1000000, 0), V(0, -1000000), V(-1000000, 0)), s.GetStart(), s.GetEnd(), s.GetCenter(), s.GetArcMid(), s.IsClockwiseArc()))
            P(n + ".SetArcGeometry.bad", lambda: s.SetArcGeometry(1, 2, 3))
        if n == "bez":
            P(n + ".GetBezierPoints", lambda: (s.RebuildBezierToSegmentsPointsList(10000), len(s.GetBezierPoints()), s.GetBezierPoints()[:3]))
            P(n + ".IsClosed", lambda: s.IsClosed())



guarded(shape_calls_b_0)




def text_calls_a_0():
    b = fresh_board()
    V = pcbnew.VECTOR2I
    def ty(v):
        t = type(v).__name__
        if isinstance(v, (int, float, str, bool, type(None))): return (t, v)
        if hasattr(v, "x") and hasattr(v, "y"): return (t, v.x, v.y)
        if hasattr(v, "AsDegrees"): return (t, v.AsDegrees())
        if isinstance(v, (list, tuple)): return (t, [ty(i) for i in v][:6])
        return (t,)
    def P(name, fn):
        call("et." + name, lambda: ty(fn()))
    V = pcbnew.VECTOR2I
    def mkt(text="Hello"):
        t = pcbnew.PCB_TEXT(b)
        t.SetText(text)
        t.SetPosition(V(1000000, 2000000))
        t.SetLayer(pcbnew.F_SilkS)
        return t
    t = mkt(); u = mkt("World"); u.SetBold(True)
    A = pcbnew.EDA_ANGLE
    def T(name, fn): P("t." + name, fn)
    T("Compare.same", lambda: t.Compare(t))
    T("Compare.other", lambda: t.Compare(u))
    T("Compare.rev", lambda: u.Compare(t))
    T("Compare.bad", lambda: t.Compare(5))
    T("Similarity", lambda: t.Similarity(u))
    T("Similarity.self", lambda: t.Similarity(t))
    T("Similarity.bad", lambda: t.Similarity(5))
    T("Serialize", lambda: t.Serialize(None))
    T("Deserialize", lambda: t.Deserialize(None))
    T("Empty", lambda: (lambda x: (x.Empty(), x.GetText()))(mkt()))
    T("CopyText", lambda: (lambda x: (x.CopyText(u), x.GetText()))(mkt()))
    T("CopyText.bad", lambda: t.CopyText(5))
    T("EvaluateText", lambda: (lambda x: (x.EvaluateText(), x.GetText()))(mkt("${REFERENCE}")))
    T("FlipHJustify", lambda: (lambda x: (x.SetHorizJustify(pcbnew.GR_TEXT_H_ALIGN_LEFT), x.FlipHJustify(), x.GetHorizJustify()))(mkt()))
    T("Format1", lambda: t.Format(None))
    T("GetDrawFont", lambda: type(t.GetDrawFont(None)).__name__)
    T("GetDrawFont0", lambda: type(t.GetDrawFont()).__name__)
    T("GetFont", lambda: type(t.GetFont()).__name__)
    T("GetInterline", lambda: t.GetInterline())
    T("GetLinePositions", lambda: t.GetLinePositions(None, 3))
    T("GetLinePositions0", lambda: t.GetLinePositions())
    T("GetRenderCache", lambda: type(t.GetRenderCache()).__name__)
    T("GetTextBox", lambda: t.GetTextBox(None))
    T("GetTextBox0", lambda: t.GetTextBox())
    T("GetTextBox1", lambda: (lambda r: (r.GetX(), r.GetY(), r.GetWidth(), r.GetHeight()))(t.GetTextBox(None, -1)))
    T("Print", lambda: t.Print(None, V(0, 0), None))
    T("RemoveHyperlink", lambda: (lambda x: (x.SetHyperlink("https://kicad.org"), x.HasHyperlink(), x.RemoveHyperlink(), x.HasHyperlink(), x.GetHyperlink()))(mkt()))
    T("SetHyperlink", lambda: (lambda x: (x.SetHyperlink("https://kicad.org"), x.GetHyperlink(), x.HasHyperlink()))(mkt()))
    T("SetHyperlink.bad", lambda: t.SetHyperlink(5))
    T("SetActiveUrl", lambda: (lambda x: x.SetActiveUrl("u"))(mkt()))
    T("ValidateHyperlink", lambda: [pcbnew.EDA_TEXT.ValidateHyperlink(s) for s in ("https://kicad.org", "#1", "x", "", "file:///a")])
    T("ValidateHyperlink.i", lambda: t.ValidateHyperlink("https://kicad.org"))
    T("Replace", lambda: t.Replace(None))
    T("ResolveFont", lambda: t.ResolveFont(None))
    T("SetAutoThickness", lambda: (lambda x: (x.SetAutoThickness(True), x.GetAutoThickness(), x.GetTextThickness(), x.SetAutoThickness(False), x.GetAutoThickness()))(mkt()))
    T("SetFont", lambda: (lambda x: (x.SetFont(None), x.GetFontName()))(mkt()))
    T("SetFont.bad", lambda: t.SetFont(5))
    T("SetFontProp", lambda: (lambda x: (x.SetFontProp("Arial"), x.GetFontName(), x.GetFontProp(), x.SetFontProp("Default Font"), x.GetFontName(), x.GetFontProp()))(mkt()))
    T("SetFontProp.bad", lambda: t.SetFontProp(5))
    T("SetTextColor", lambda: (lambda x: (x.SetTextColor(pcbnew.COLOR4D(1, 0, 0, 1)), x.GetTextColor().r))(mkt()))
    T("SetTextColor.bad", lambda: t.SetTextColor(5))
    T("SetUnresolvedFontName", lambda: (lambda x: (x.SetUnresolvedFontName("Foo"), x.GetFontName()))(mkt()))
    T("SetupRenderCache", lambda: t.SetupRenderCache("x", None, A(), V(0, 0)))
    T("AddRenderCacheGlyph", lambda: t.AddRenderCacheGlyph(None))
    T("ClearRenderCache", lambda: t.ClearRenderCache())
    T("ClearBoundingBoxCache", lambda: t.ClearBoundingBoxCache())
    T("SwapAttributes", lambda: t.SwapAttributes(u))
    T("SwapAttributes.bad", lambda: t.SwapAttributes(5))
    T("SwapText", lambda: (lambda x, y: (x.SwapText(y), x.GetText(), y.GetText()))(mkt("a"), mkt("b")))
    T("SwapText.bad", lambda: t.SwapText(5))
    T("TextHitTest", lambda: t.TextHitTest(V(1000000, 2000000), 0))
    T("TextHitTest.far", lambda: t.TextHitTest(V(0, 0), 0))
    T("TextHitTest.box", lambda: t.TextHitTest(pcbnew.BOX2I(V(0, 0), V(5000000, 5000000)), False, 0))
    T("TextHitTest.box2", lambda: t.TextHitTest(pcbnew.BOX2I(V(0, 0), V(5000000, 5000000)), True, 0))
    T("TextHitTest.bad", lambda: t.TextHitTest(5))
    T("HitTest.pos", lambda: t.HitTest(V(1000000, 2000000)))
    T("HitTest.pos2", lambda: t.HitTest(V(1000000, 2000000), 0))
    T("KeepUpright", lambda: t.KeepUpright())
    T("TransformTextToPolySet", lambda: (lambda b2: (t.TransformTextToPolySet(b2, 0, 1000, pcbnew.ERROR_INSIDE), b2.OutlineCount()))(pcbnew.SHAPE_POLY_SET()))
    T("TransformTextToPolySet.l", lambda: (lambda b2: (t.TransformTextToPolySet(b2, pcbnew.F_SilkS, 0, 1000, pcbnew.ERROR_INSIDE), b2.OutlineCount()))(pcbnew.SHAPE_POLY_SET()))
    T("GetKnockoutCache", lambda: t.GetKnockoutCache(None, "x", 1))
    T("GetKnockoutCache0", lambda: type(t.GetKnockoutCache()).__name__)
    T("ViewGetLOD", lambda: t.ViewGetLOD(pcbnew.F_SilkS, None))
    T("ViewGetLOD0", lambda: t.ViewGetLOD(pcbnew.F_SilkS))
    T("TextAttrCompare", lambda: pcbnew.TEXT_ATTRIBUTES().Compare(pcbnew.TEXT_ATTRIBUTES()))
    T("TextAttrCompare.bad", lambda: pcbnew.TEXT_ATTRIBUTES().Compare(5))
    def attrs():
        a = pcbnew.TEXT_ATTRIBUTES()
        return a
    T("TA.m_Color", lambda: (lambda a: (type(a.m_Color).__name__, a.m_Color.r))(attrs()))
    T("TA.m_Color.set", lambda: (lambda a: (setattr(a, "m_Color", pcbnew.COLOR4D(1, 0, 0, 1)), a.m_Color.r))(attrs()))
    T("TA.m_Font", lambda: type(attrs().m_Font).__name__)
    T("TA.m_Hover", lambda: attrs().m_Hover)
    T("TA.m_Hover.set", lambda: (lambda a: (setattr(a, "m_Hover", True), a.m_Hover))(attrs()))
    T("TA.m_LineSpacing", lambda: attrs().m_LineSpacing)
    T("TA.m_LineSpacing.set", lambda: (lambda a: (setattr(a, "m_LineSpacing", 1.5), a.m_LineSpacing))(attrs()))
    T("TA.m_StoredStrokeWidth", lambda: attrs().m_StoredStrokeWidth)
    T("TA.m_StoredStrokeWidth.set", lambda: (lambda a: (setattr(a, "m_StoredStrokeWidth", 7), a.m_StoredStrokeWidth))(attrs()))
    T("TA.copy", lambda: (lambda a: (setattr(a, "m_LineSpacing", 2.0), pcbnew.TEXT_ATTRIBUTES(a).m_LineSpacing))(attrs()))



guarded(text_calls_a_0)




def text_calls_b_0():
    b = fresh_board()
    V = pcbnew.VECTOR2I
    def go(th, txt):
        t = pcbnew.PCB_TEXT(b)
        t.SetText(txt)
        t.SetPosition(V(1000000, 2000000))
        t.SetLayer(pcbnew.F_SilkS)
        if th is not None:
            t.SetTextThickness(th)
        o = pcbnew.SHAPE_POLY_SET()
        t.TransformTextToPolySet(o, 0, 1000, pcbnew.ERROR_INSIDE)
        return (o.OutlineCount(), sum(o.Outline(i).PointCount() for i in range(o.OutlineCount())), t.GetTextThickness(), t.GetEffectiveTextPenWidth(), t.GetAutoThickness())
    for th in (None, 0, 100000, 150000):
        for txt in ("Hello", "ll", "I"):
            call("eh.%s.%s" % (th, txt), lambda: go(th, txt))



guarded(text_calls_b_0)




def dim_calls_0():
    import inspect
    b = copy_board()
    V = pcbnew.VECTOR2I
    A = pcbnew.EDA_ANGLE
    fp0 = b.GetFootprints()[0]
    def D(name, fn):
        call("ed." + name, fn)
    def mkdim(cls):
        d = getattr(pcbnew, cls)(b)
        d.SetStart(V(1000000, 1000000)); d.SetEnd(V(5000000, 3000000))
        return d
    for cls in ("PCB_DIM_ALIGNED", "PCB_DIM_ORTHOGONAL", "PCB_DIM_LEADER", "PCB_DIM_RADIAL", "PCB_DIM_CENTER"):
        d = mkdim(cls)
        n = cls
        D(n + ".GetShapes", lambda: type(d.GetShapes()).__name__)
        D(n + ".GetTextAngleDegreesProp", lambda: d.GetTextAngleDegreesProp())
        D(n + ".ChangeTextAngleDegrees", lambda: (d.ChangeTextAngleDegrees(45.0), d.GetTextAngleDegreesProp(), d.GetTextAngle().AsDegrees()))
        D(n + ".SetAutoUnits", lambda: (d.SetAutoUnits(True), d.GetUnitsMode()))
        D(n + ".SetAutoUnits0", lambda: (d.SetAutoUnits(False), d.GetUnitsMode()))
        D(n + ".SetUnits", lambda: (d.SetUnits(pcbnew.EDA_UNITS_MILS), d.GetUnits(), d.GetUnitsMode()))
        D(n + ".SetUnits.bad", lambda: d.SetUnits("x"))
        D(n + ".UpdateUnits", lambda: (d.UpdateUnits(), d.GetUnits()))
        D(n + ".SetMeasuredValue", lambda: (d.SetMeasuredValue(1234), d.GetMeasuredValue()))
        D(n + ".SetMeasuredValue.bad", lambda: d.SetMeasuredValue("x"))
        D(n + ".GetMeasuredValue0", lambda: mkdim(cls).GetMeasuredValue())
        D(n + ".Update", lambda: (d.Update(), d.GetMeasuredValue(), d.GetText()))
    for cls in ("PCB_DIM_ALIGNED", "PCB_DIM_ORTHOGONAL"):
        d = mkdim(cls)
        n = cls
        D(n + ".GetAngle", lambda: d.GetAngle())
        D(n + ".GetCrossbarStart", lambda: d.GetCrossbarStart())
        D(n + ".GetCrossbarEnd", lambda: d.GetCrossbarEnd())
        D(n + ".GetHeight", lambda: d.GetHeight())
        D(n + ".ChangeHeight", lambda: (d.ChangeHeight(500000), d.GetHeight(), d.GetCrossbarStart()))
        D(n + ".ChangeExtensionHeight", lambda: (d.ChangeExtensionHeight(300000), d.GetExtensionHeight()))
        D(n + ".UpdateHeight", lambda: (d.UpdateHeight(V(0, 0), V(1000000, 0)), d.GetHeight()))
        D(n + ".UpdateHeight2", lambda: (d.UpdateHeight(V(1000000, 1000000), V(5000000, 3000000)), d.GetHeight(), d.GetCrossbarStart(), d.GetCrossbarEnd()))
        D(n + ".UpdateHeight.bad", lambda: d.UpdateHeight(5, 6))
        D(n + ".GetCrossbarStart2", lambda: d.GetCrossbarStart())
    d = mkdim("PCB_DIM_ORTHOGONAL")
    D("ortho.DIR_H", lambda: pcbnew.PCB_DIM_ORTHOGONAL.DIR_HORIZONTAL)
    D("ortho.DIR_V", lambda: pcbnew.PCB_DIM_ORTHOGONAL.DIR_VERTICAL)
    D("ortho.GetOrientation", lambda: d.GetOrientation())
    D("ortho.SetOrientation", lambda: (d.SetOrientation(1), d.GetOrientation(), d.GetCrossbarStart(), d.GetCrossbarEnd(), d.GetHeight()))
    D("ortho.SetOrientation0", lambda: (d.SetOrientation(0), d.GetOrientation(), d.GetCrossbarStart(), d.GetCrossbarEnd()))
    D("ortho.SetOrientation.bad", lambda: d.SetOrientation("x"))
    d = mkdim("PCB_DIM_LEADER")
    D("leader.GetTextBorder", lambda: d.GetTextBorder())
    D("leader.SetTextBorder", lambda: (d.SetTextBorder(2), d.GetTextBorder()))
    D("leader.SetTextBorder3", lambda: (d.SetTextBorder(3), d.GetTextBorder()))
    D("leader.SetTextBorder.bad", lambda: d.SetTextBorder("x"))
    D("leader.ChangeTextBorder", lambda: (d.ChangeTextBorder(1), d.GetTextBorder()))
    d = mkdim("PCB_DIM_RADIAL")
    D("radial.GetLeaderLength", lambda: d.GetLeaderLength())
    D("radial.SetLeaderLength", lambda: (d.SetLeaderLength(777000), d.GetLeaderLength(), d.GetKnee()))
    D("radial.ChangeLeaderLength", lambda: (d.ChangeLeaderLength(888000), d.GetLeaderLength(), d.GetKnee()))
    D("radial.GetKnee", lambda: d.GetKnee())
    D("radial.SetLeaderLength.bad", lambda: d.SetLeaderLength("x"))
    g = pcbnew.PCB_GROUP(b)
    s1 = pcbnew.PCB_SHAPE(b)
    D("group.empty.TopLevelGroup", lambda: type(g.TopLevelGroup()).__name__)
    D("group.WithinScope", lambda: g.WithinScope(g, False))
    D("group.WithinScope.bad", lambda: g.WithinScope(5, False))
    D("group.WithinScope.fp", lambda: g.WithinScope(s1, False))
    D("group.DeepClone", lambda: type(g.DeepClone()).__name__)
    D("group.DeepDuplicate", lambda: type(g.DeepDuplicate(False, None)).__name__)
    D("group.DeepDuplicate1", lambda: type(g.DeepDuplicate(False)).__name__)
    D("group.DeepDuplicate0", lambda: type(g.DeepDuplicate()).__name__)
    im = pcbnew.PCB_REFERENCE_IMAGE(b)
    D("image.GetReferenceImage", lambda: type(im.GetReferenceImage()).__name__)
    fld = fp0.Reference()
    D("field.GetOrdinal", lambda: fld.GetOrdinal())
    D("field.GetOrdinal.v", lambda: fp0.Value().GetOrdinal())
    D("field.GetCanonicalName", lambda: fld.GetCanonicalName())
    D("field.GetCanonicalName.v", lambda: fp0.Value().GetCanonicalName())
    D("field.HasHypertext", lambda: fld.HasHypertext())
    D("field.IsComponentClass", lambda: fld.IsComponentClass())
    D("field.CloneField", lambda: type(fld.CloneField()).__name__)
    D("field.CloneField.name", lambda: (lambda c: (c.GetName(), c.GetText(), c.GetOrdinal()))(fld.CloneField()))
    D("field.SetName", lambda: (lambda c: (c.SetName("Foo"), c.GetName()))(fld.CloneField()))
    D("field.SetOrdinal", lambda: (lambda c: (c.SetOrdinal(7), c.GetOrdinal()))(fld.CloneField()))
    D("field.SetOrdinal.bad", lambda: fld.CloneField().SetOrdinal("x"))
    nf = pcbnew.PCB_FIELD(fp0, 5, "Custom")
    D("field.new.GetName", lambda: (nf.GetName(), nf.GetOrdinal(), nf.GetText(), nf.GetCanonicalName()))
    tb = pcbnew.PCB_TEXTBOX(b)
    tb.SetStart(V(0, 0)); tb.SetEnd(V(5000000, 2000000))
    for m in ("GetBorderWidth", "GetLegacyTextMargin", "GetMarginBottom", "GetMarginLeft", "GetMarginRight", "GetMarginTop", "GetMinSize", "IsBorderEnabled"):
        D("tb." + m, lambda: getattr(tb, m)())
    for m, v in (("SetMarginBottom", 111), ("SetMarginLeft", 222), ("SetMarginRight", 333), ("SetMarginTop", 444), ("SetBorderWidth", 55555)):
        D("tb." + m, lambda: (getattr(tb, m)(v), tb.GetMarginBottom(), tb.GetMarginLeft(), tb.GetMarginRight(), tb.GetMarginTop(), tb.GetBorderWidth(), tb.GetWidth()))
    D("tb.SetBorderEnabled", lambda: (tb.SetBorderEnabled(False), tb.IsBorderEnabled(), tb.GetWidth(), tb.SetBorderEnabled(True), tb.IsBorderEnabled(), tb.GetWidth()))
    D("tb.SetBorderWidth.bad", lambda: tb.SetBorderWidth("x"))
    D("tb.GetMinSize2", lambda: (tb.SetText("Hello"), tb.GetMinSize()))
    rs = pcbnew.PCB_SHAPE(b); rs.SetShape(pcbnew.SHAPE_T_RECT); rs.SetStart(V(0, 0)); rs.SetEnd(V(2000000, 1000000))
    D("shape.GetCorners", lambda: rs.GetCorners())
    D("shape.Scale", lambda: (rs.Scale(2.0), rs.GetStart(), rs.GetEnd()))
    D("shape.Scale.bad", lambda: rs.Scale("x"))
    cs = pcbnew.PCB_SHAPE(b); cs.SetShape(pcbnew.SHAPE_T_CIRCLE); cs.SetStart(V(1000000, 1000000)); cs.SetEnd(V(3000000, 1000000))
    D("circ.Scale", lambda: (cs.Scale(0.5), cs.GetStart(), cs.GetEnd()))
    ps = pcbnew.PCB_SHAPE(b); ps.SetShape(pcbnew.SHAPE_T_POLY); ps.SetPolyPoints([V(0, 0), V(2000000, 0), V(2000000, 2000000)])
    D("poly.Scale", lambda: (ps.Scale(1.5), ps.GetPolyPoints()))
    D("poly.GetCorners", lambda: ps.GetCorners())
    D("shape.GetCorners.bad", lambda: rs.GetCorners(5))
    for cname, getter in (("TRACKS", lambda: b.Tracks()), ("PADS", lambda: fp0.Pads()), ("DRAWINGS", lambda: b.Drawings())):
        lst = getter()
        D(cname + ".type", lambda: type(lst).__name__)
        D(cname + ".len", lambda: len(lst))
        D(cname + ".begin", lambda: type(lst.begin()).__name__)
        D(cname + ".end", lambda: type(lst.end()).__name__)
        D(cname + ".rbegin", lambda: type(lst.rbegin()).__name__)
        D(cname + ".rend", lambda: type(lst.rend()).__name__)
        D(cname + ".get_allocator", lambda: type(lst.get_allocator()).__name__)
        D(cname + ".iterator", lambda: type(lst.iterator()).__name__)
        if cname != "DRAWINGS":
            D(cname + ".iterator.next", lambda: type(next(lst.iterator())).__name__)
        if len(lst) > 1:
            D(cname + ".pop_back", lambda: (len(lst), type(lst.pop_back()).__name__, len(lst)))
            D(cname + ".pop_front", lambda: (len(lst), type(lst.pop_front()).__name__, len(lst)))
        D(cname + ".push_front", lambda: (lambda x: (len(lst), lst.push_front(x), len(lst)))(getter()[0]))
        D(cname + ".resize", lambda: (len(lst), lst.resize(2), len(lst)))
        D(cname + ".resize.big", lambda: (lst.resize(5), len(lst)))
        D(cname + ".swap", lambda: (lambda o: (lst.swap(o), len(lst), len(o)))(getter()))
        D(cname + ".assign", lambda: (lst.assign(2, getter()[0]), len(lst)))
        D(cname + ".erase.bad", lambda: lst.erase(5))

    def E(name, fn):
        call("ef." + name, fn)
    fps = list(b.GetFootprints())
    many = max(fps, key=lambda f: len(list(f.GetFields())))
    E("many.ids", lambda: [f.GetId() for f in many.GetFields()])
    E("many.ords", lambda: [f.GetOrdinal() for f in many.GetFields()])
    E("many.names", lambda: [f.GetName() for f in many.GetFields()])
    E("many.cnames", lambda: [f.GetCanonicalName() for f in many.GetFields()])
    E("many.texts", lambda: [f.GetText() for f in many.GetFields()])
    E("many.mand", lambda: [f.IsMandatory() for f in many.GetFields()])
    E("many.vis", lambda: [f.IsVisible() for f in many.GetFields()])
    E("many.hyper", lambda: [f.HasHypertext() for f in many.GetFields()])
    E("many.getname.arg", lambda: [f.GetName(False) for f in many.GetFields()])
    E("many.getname.arg1", lambda: [f.GetName(True) for f in many.GetFields()])
    fp0 = fps[0]
    nf = pcbnew.PCB_FIELD(fp0, 5, "Custom")
    E("new.id", lambda: nf.GetId())
    E("new.ord", lambda: nf.GetOrdinal())
    E("new.name", lambda: nf.GetName())
    E("new.mand", lambda: nf.IsMandatory())
    E("new.text", lambda: nf.GetText())
    E("new.layer", lambda: nf.GetLayer())
    E("new.vis", lambda: nf.IsVisible())
    E("new.cls", lambda: nf.GetClass())
    uf = pcbnew.PCB_FIELD(fp0, 0, "Custom")
    E("user.id", lambda: uf.GetId())
    E("user.ord", lambda: uf.GetOrdinal())
    E("user.name", lambda: uf.GetName())
    E("user.name0", lambda: uf.GetName(False))
    E("user.mand", lambda: uf.IsMandatory())
    E("user.layer", lambda: uf.GetLayer())
    E("user.setname", lambda: (uf.SetName("Foo"), uf.GetName(), uf.GetCanonicalName()))
    E("user.setord", lambda: (uf.SetOrdinal(9), uf.GetOrdinal(), uf.GetId(), uf.IsMandatory(), uf.GetName()))
    un = pcbnew.PCB_FIELD(fp0, 0, "")
    E("user.empty.name", lambda: (un.GetName(), un.GetName(False), un.GetCanonicalName(), un.GetOrdinal()))
    tx = pcbnew.PCB_TEXT(b)
    tx.SetText("hello")
    ft = pcbnew.PCB_FIELD(tx, 1, "X")
    E("fromtext.id", lambda: (ft.GetId(), ft.GetOrdinal(), ft.GetText(), ft.GetName())) 
    E("clone.text", lambda: fp0.Reference().CloneField().GetText())
    E("clone.vis", lambda: fp0.Reference().CloneField().IsVisible())
    E("clone.layer", lambda: fp0.Reference().CloneField().GetLayer())
    E("clone.id", lambda: fp0.Reference().CloneField().GetId())
    E("clone.uuid", lambda: fp0.Reference().CloneField().m_Uuid.AsString() == fp0.Reference().m_Uuid.AsString())
    E("hyper", lambda: (lambda f: (f.SetText("https://kicad.org"), f.HasHypertext(), f.SetText("abc"), f.HasHypertext()))(fp0.Reference().CloneField()))
    E("compclass", lambda: (lambda f: (f.SetName("Component Class"), f.IsComponentClass()))(fp0.Reference().CloneField()))
    E("compclass.mand", lambda: (lambda f: (f.SetName("Component Class"), f.IsComponentClass(), f.GetName()))(pcbnew.PCB_FIELD(fp0, 0, "Component Class")))
    E("setname.mand", lambda: (lambda f: (f.SetName("Foo"), f.GetName(), f.GetCanonicalName()))(fp0.Reference().CloneField()))
    E("setname.bad", lambda: uf.SetName(5))
    E("ctor.bad", lambda: pcbnew.PCB_FIELD(5, 0, "x"))
    E("ctor.bad2", lambda: pcbnew.PCB_FIELD(fp0, "x", "x"))
    E("ctor.bad3", lambda: tn(pcbnew.PCB_FIELD(fp0, 0, 5)))
    E("ctor.two", lambda: tn(pcbnew.PCB_FIELD(fp0, 0)))
    E("ctor.one", lambda: pcbnew.PCB_FIELD(fp0))
    E("ctor.none", lambda: pcbnew.PCB_FIELD())

    def G(name, fn):
        call("eg." + name, fn)
    g = pcbnew.PCB_GROUP(b)
    s1 = pcbnew.PCB_SHAPE(b)
    s2 = pcbnew.PCB_SHAPE(b)
    for n in ("TopLevelGroup", "WithinScope", "DeepClone", "DeepDuplicate", "RunOnDescendants", "AddItem", "RemoveItem", "RemoveAll", "GetItems", "GetName", "SetName", "IsGroup", "Clone"):
        G("sig." + n, lambda: str(inspect.signature(getattr(pcbnew.PCB_GROUP, n))))
    G("sig.static", lambda: type(pcbnew.PCB_GROUP.__dict__["TopLevelGroup"]).__name__)
    G("sig.static2", lambda: type(pcbnew.PCB_GROUP.__dict__["WithinScope"]).__name__)
    G("tlg.none", lambda: type(g.TopLevelGroup(s1, None, False)).__name__)
    G("tlg.nogroup", lambda: type(g.TopLevelGroup(s1, g, False)).__name__)
    G("tlg.out", lambda: type(g.TopLevelGroup(s2, None, False)).__name__)
    G("tlg.bad", lambda: g.TopLevelGroup(5, None, False))
    G("tlg.badscope", lambda: g.TopLevelGroup(s1, 5, False))
    G("ws.none", lambda: g.WithinScope(s1, None, False))
    G("ws.fp", lambda: g.WithinScope(s1, None, True))
    G("ws.bad", lambda: g.WithinScope(5, None, False))
    G("ws.group", lambda: g.WithinScope(g, None, False))
    G("dc.type", lambda: type(g.DeepClone()).__name__)
    G("dc.items", lambda: (lambda c: (len(list(c.GetItems())), c.m_Uuid.AsString() == g.m_Uuid.AsString(), c.GetName()))(g.DeepClone()))
    G("dd.type", lambda: type(g.DeepDuplicate(False, None)).__name__)
    G("dd.items", lambda: (lambda c: (len(list(c.GetItems())), c.m_Uuid.AsString() == g.m_Uuid.AsString(), type(list(c.GetItems())[0]).__name__, list(c.GetItems())[0].m_Uuid.AsString() == s1.m_Uuid.AsString()))(g.DeepDuplicate(False, None)))
    G("dd.bad", lambda: g.DeepDuplicate(5, None))
    G("dd.bad2", lambda: g.DeepDuplicate(False, 5))
    G("dd.bad3", lambda: g.DeepClone(5))
    im = pcbnew.PCB_REFERENCE_IMAGE(b)
    G("im.type", lambda: type(im.GetReferenceImage()).__name__)
    G("im.arg", lambda: im.GetReferenceImage(5))



guarded(dim_calls_0)


def shape_text_class_calls_0():
    b = fresh_board()
    sh = [d for d in b.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
    tx = [d for d in b.GetDrawings() if d.GetClass() == "PCB_TEXT"]
    for i, s in enumerate(sh[:6]):
        for args in ((0, 1000, pcbnew.ERROR_INSIDE), (200000, 5000, pcbnew.ERROR_OUTSIDE)):
            for ign in (False, True):
                def run(s=s, args=args, ign=ign):
                    o = pcbnew.SHAPE_POLY_SET()
                    s.TransformShapeToPolygon(o, s.GetLayer(), args[0], args[1], args[2], ign)
                    return (o.OutlineCount(), sum(o.Outline(k).PointCount() for k in range(o.OutlineCount())))
                call(f"esc.shape.{i}.ttp.{args[0]}.{ign}", run)
                def run2(s=s, args=args, ign=ign):
                    o = pcbnew.SHAPE_POLY_SET()
                    pcbnew.EDA_SHAPE.TransformShapeToPolygon(s, o, args[0], args[1], args[2], ign, False)
                    return (o.OutlineCount(), sum(o.Outline(k).PointCount() for k in range(o.OutlineCount())))
                call(f"esc.shape.{i}.eda.{args[0]}.{ign}", run2)
    s0 = sh[0]
    call("esc.shape.serialize", lambda: s0.Serialize(5))
    call("esc.shape.deserialize", lambda: s0.Deserialize(5))
    call("esc.shape.eda.serialize", lambda: pcbnew.EDA_SHAPE.Serialize(s0, 5))
    call("esc.shape.eda.deserialize", lambda: pcbnew.EDA_SHAPE.Deserialize(s0, 5))
    call("esc.shape.eda.ttp.bad", lambda: pcbnew.EDA_SHAPE.TransformShapeToPolygon(s0, 5, 0, 1000, 0))
    t0 = tx[0]
    call("esc.text.serialize", lambda: t0.Serialize(5))
    call("esc.text.deserialize", lambda: t0.Deserialize(5))
    call("esc.text.replace", lambda: t0.Replace(5))
    call("esc.text.eda.serialize", lambda: pcbnew.EDA_TEXT.Serialize(t0, 5))
    call("esc.text.eda.deserialize", lambda: pcbnew.EDA_TEXT.Deserialize(t0, 5))
    call("esc.text.eda.replace", lambda: pcbnew.EDA_TEXT.Replace(t0, 5))


guarded(shape_text_class_calls_0)


import tempfile

def saved_item_block(board, item, tag):
    path = os.path.join(tempfile.mkdtemp(prefix="tb_", dir=os.environ.get("TMP")), "t.kicad_pcb")
    pcbnew.SaveBoard(path, board)
    text = open(path, encoding="utf-8").read().replace(item.m_Uuid.AsString(), "UUID")
    start = text.index("(" + tag)
    depth, end = 0, start
    for index in range(start, len(text)):
        if text[index] == "(":
            depth += 1
        elif text[index] == ")":
            depth -= 1
            if depth == 0:
                end = index + 1
                break
    return text[start:end]

def new_text_box(setup):
    b = pcbnew.LoadBoard(BOARD_PATH)
    tb = pcbnew.PCB_TEXTBOX(b)
    tb.SetStart(pcbnew.VECTOR2I(0, 0)); tb.SetEnd(pcbnew.VECTOR2I(5000000, 2000000)); tb.SetText("Hello")
    tb.SetLayer(pcbnew.F_SilkS)
    setup(tb)
    b.Add(tb)
    return b, tb

call("tbsave.default", lambda: (lambda r: saved_item_block(r[0], r[1], "gr_text_box"))(new_text_box(lambda t: None)))
call("tbsave.margins", lambda: (lambda r: saved_item_block(r[0], r[1], "gr_text_box"))(new_text_box(lambda t: (t.SetMarginLeft(111), t.SetMarginTop(222), t.SetMarginRight(333), t.SetMarginBottom(444)))))
call("tbsave.width", lambda: (lambda r: saved_item_block(r[0], r[1], "gr_text_box"))(new_text_box(lambda t: t.SetBorderWidth(55555))))
call("tbsave.noborder", lambda: (lambda r: saved_item_block(r[0], r[1], "gr_text_box"))(new_text_box(lambda t: t.SetBorderEnabled(False))))
call("tbsave.all", lambda: (lambda r: saved_item_block(r[0], r[1], "gr_text_box"))(new_text_box(lambda t: (t.SetMarginLeft(111), t.SetBorderWidth(77777), t.SetBorderEnabled(False)))))
def text_box_after_add():
    b, tb = new_text_box(lambda t: None)
    tb.SetMarginLeft(999); tb.SetMarginBottom(888); tb.SetBorderWidth(33333); tb.SetBorderEnabled(False)
    return saved_item_block(b, tb, "gr_text_box")
call("tbsave.after_add", text_box_after_add)
def loaded_text_box_edit():
    b = pcbnew.LoadBoard(BOARD_PATH)
    tb = pcbnew.PCB_TEXTBOX(b)
    tb.SetStart(pcbnew.VECTOR2I(0, 0)); tb.SetEnd(pcbnew.VECTOR2I(5000000, 2000000)); tb.SetText("Hello")
    b.Add(tb)
    p = os.path.join(tempfile.mkdtemp(prefix="tb_", dir=os.environ.get("TMP")), "a.kicad_pcb")
    pcbnew.SaveBoard(p, b)
    b2 = pcbnew.LoadBoard(p)
    t2 = [d for d in b2.GetDrawings() if d.GetClass() == "PCB_TEXTBOX"][0]
    t2.SetMarginTop(7777); t2.SetBorderWidth(4444)
    return [t2.GetMarginTop(), t2.GetBorderWidth()], saved_item_block(b2, t2, "gr_text_box")
call("tbsave.loaded_edit", loaded_text_box_edit)

def dimension_block(board, item, tag):
    path = os.path.join(tempfile.mkdtemp(prefix="dm_", dir=os.environ.get("TMP")), "t.kicad_pcb")
    pcbnew.SaveBoard(path, board)
    text = open(path, encoding="utf-8").read().replace(item.m_Uuid.AsString(), "UUID")
    start = text.index("(" + tag)
    depth, end = 0, start
    for index in range(start, len(text)):
        if text[index] == "(":
            depth += 1
        elif text[index] == ")":
            depth -= 1
            if depth == 0:
                end = index + 1
                break
    import re
    return re.sub(r'\(uuid "[0-9a-f-]+"\)', '(uuid "X")', text[start:end])

def dimension_case(user_units, mode_first):
    b = pcbnew.LoadBoard(BOARD_PATH)
    b.SetUserUnits(user_units)
    d = pcbnew.PCB_DIM_ALIGNED(b)
    d.SetStart(pcbnew.VECTOR2I(0, 0)); d.SetEnd(pcbnew.VECTOR2I(25400000, 0)); d.SetHeight(1000000)
    if mode_first:
        d.SetUnitsMode(pcbnew.DIM_UNITS_MODE_AUTOMATIC)
    b.Add(d)
    if not mode_first:
        d.SetUnitsMode(pcbnew.DIM_UNITS_MODE_AUTOMATIC)
    d.Update()
    return [d.GetUnits(), d.GetUnitsMode(), d.GetText(), d.GetValueText() if hasattr(d, "GetValueText") else None, dimension_block(b, d, "dimension")]
for uu, name in ((pcbnew.EDA_UNITS_INCH, "inch"), (pcbnew.EDA_UNITS_MILS, "mils"), (pcbnew.EDA_UNITS_MM, "mm")):
    for first in (True, False):
        call(f"dimu.{name}.{first}", lambda: dimension_case(uu, first))
def dimension_units_switch():
    b = pcbnew.LoadBoard(BOARD_PATH)
    d = pcbnew.PCB_DIM_ALIGNED(b)
    d.SetStart(pcbnew.VECTOR2I(0, 0)); d.SetEnd(pcbnew.VECTOR2I(25400000, 0)); d.SetHeight(1000000)
    b.Add(d)
    d.SetUnitsMode(pcbnew.DIM_UNITS_MODE_AUTOMATIC); d.Update()
    r = [d.GetUnits(), d.GetText()]
    b.SetUserUnits(pcbnew.EDA_UNITS_MILS)
    r += [d.GetUnits(), d.GetText()]
    d.UpdateUnits()
    r += [d.GetUnits(), d.GetText()]
    d.Update()
    r += [d.GetUnits(), d.GetText(), dimension_block(b, d, "dimension")]
    p = os.path.join(tempfile.mkdtemp(prefix="dm_", dir=os.environ.get("TMP")), "a.kicad_pcb")
    pcbnew.SaveBoard(p, b)
    b2 = pcbnew.LoadBoard(p)
    d2 = [x for x in b2.GetDrawings() if x.GetClass().startswith("PCB_DIM")][0]
    r += ["loaded", d2.GetUnits(), d2.GetUnitsMode(), d2.GetText()]
    b2.SetUserUnits(pcbnew.EDA_UNITS_INCH)
    d2.UpdateUnits(); d2.Update()
    r += [d2.GetUnits(), d2.GetText()]
    return r
call("dimu.switch", dimension_units_switch)


def text_box_loaded_text_only():
    board_ = pcbnew.LoadBoard(BOARD_PATH)
    box = pcbnew.PCB_TEXTBOX(board_)
    box.SetStart(pcbnew.VECTOR2I(0, 0)); box.SetEnd(pcbnew.VECTOR2I(5000000, 2000000)); box.SetText("Hello")
    box.SetMarginLeft(4321); box.SetBorderWidth(23456); box.SetBorderEnabled(False)
    board_.Add(box)
    path = os.path.join(tempfile.mkdtemp(prefix="tb_", dir=os.environ.get("TMP")), "a.kicad_pcb")
    pcbnew.SaveBoard(path, board_)
    reloaded_ = pcbnew.LoadBoard(path)
    loaded = [item for item in reloaded_.GetDrawings() if item.GetClass() == "PCB_TEXTBOX"][0]
    loaded.SetText("Changed")
    return [loaded.GetMarginLeft(), loaded.GetBorderWidth(), loaded.IsBorderEnabled(), saved_item_block(reloaded_, loaded, "gr_text_box")]


call("tbsave.loaded_text_only", text_box_loaded_text_only)
