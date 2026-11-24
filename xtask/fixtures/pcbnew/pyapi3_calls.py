def tn(value):
    return type(value).__name__


def fresh_board():
    return pcbnew.LoadBoard(BOARD_PATH)


b3 = fresh_board()
b3_footprints = list(b3.GetFootprints())
b3_fp = b3_footprints[0]
b3_tracks = list(b3.GetTracks())
b3_track = b3_tracks[0]
b3_zones = list(b3.Zones())
b3_zone = b3_zones[0] if b3_zones else None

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
call("b3.all_connected_items", lambda: [tn(b3.AllConnectedItems()), len(b3.AllConnectedItems()), sorted(item.m_Uuid.AsString() for item in b3.AllConnectedItems())[:10]])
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
call("b3.cross_references.to_refs.id", lambda: b3.ConvertKIIDsToCrossReferences("${" + b3_fp.m_Uuid.AsString() + ":VALUE}"))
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


def identity(item):
    return None if item is None else [item.GetClass(), item.m_Uuid.AsString()]


bc = fresh_board()
bc_fp = bc.GetFootprints()[0]
bc_pad = bc_fp.Pads()[0]
bc_track = bc.GetTracks()[0]
bc_drawing = bc.GetDrawings()[0]
bc_zone = list(bc.Zones())[0]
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
call("b3.cache.children.cache", lambda: (bc.CacheChildrenById(bc_fp), identity(bc.GetCachedItemById(bc_pad.m_Uuid)))[1])
call("b3.cache.subtree.uncache", lambda: (bc.UncacheItemSubtreeById(bc_fp), identity(bc.GetCachedItemById(bc_pad.m_Uuid)), identity(bc.GetCachedItemById(bc_fp.m_Uuid)))[1:])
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
    tr = b.GetTracks()[0]
    via = [t for t in b.GetTracks() if t.GetClass() == "PCB_VIA"][0]
    pad = fp.Pads()[0]
    zn = b.Zones()[0] if b.Zones() else None
    shapes = [d for d in b.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
    texts = [d for d in b.GetDrawings() if d.GetClass() == "PCB_TEXT"]
    call("ei1.classes", lambda: sorted(set(d.GetClass() for d in b.GetDrawings())))
    call("ei1.n", lambda: [len(shapes), len(texts), len(b.Zones()), len(b.Groups()), len(list(fp.GraphicalItems()))])
    UP = pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM)
    items = {"track": tr, "via": via, "pad": pad, "fp": fp, "shape": shapes[0], "text": texts[0]}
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



eda_item_calls_1()

def eda_item_calls_2():
    b = fresh_board()
    fp = b.GetFootprints()[0]
    tr = b.GetTracks()[0]
    via = [t for t in b.GetTracks() if t.GetClass() == "PCB_VIA"][0]
    pad = fp.Pads()[0]
    zn = b.Zones()[0]
    shapes = [d for d in b.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
    texts = [d for d in b.GetDrawings() if d.GetClass() == "PCB_TEXT"]
    items = {"track": tr, "via": via, "pad": pad, "fp": fp, "shape": shapes[0], "text": texts[0], "zone": zn}
    fpitems = {"fptext": list(fp.GraphicalItems())[0], "fpfield": fp.Reference()}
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
        if k not in ("pad", "fp", "fpfield", "shape", "fptext"): call(f"ei2.{k}.mirror", lambda it=it: (it.Mirror(V(0, 0), pcbnew.FLIP_DIRECTION_LEFT_RIGHT), it.GetPosition()))
        call(f"ei2.{k}.runchildren", lambda it=it: it.RunOnChildren(lambda c: None, pcbnew.RECURSE_MODE_NO_RECURSE))
        call(f"ei2.{k}.styleSettings", lambda it=it: it.StyleFromSettings(b.GetDesignSettings(), False))
        if k not in ("shape", "fptext"): call(f"ei2.{k}.polyset", lambda it=it: (lambda s: (it.TransformShapeToPolygon(s, pcbnew.F_Cu, 0, 5000, pcbnew.ERROR_INSIDE), s.OutlineCount(), sum(s.Outline(i).PointCount() for i in range(s.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()))
        if k not in ("shape", "fptext"): call(f"ei2.{k}.polyset2", lambda it=it: (lambda s: (it.TransformShapeToPolySet(s, pcbnew.F_Cu, 10000, 5000, pcbnew.ERROR_OUTSIDE), s.OutlineCount(), sum(s.Outline(i).PointCount() for i in range(s.OutlineCount()))))(pcbnew.SHAPE_POLY_SET()))
        call(f"ei2.{k}.uuid.set", lambda it=it: (lambda old: (it.SetUuid(pcbnew.KIID("12345678-1234-1234-1234-123456789abc")), it.m_Uuid.AsString(), it.ResetUuid(), it.m_Uuid.AsString() != "12345678-1234-1234-1234-123456789abc", it.SetUuid(old), it.m_Uuid.AsString() == old.AsString()))(it.m_Uuid))
        call(f"ei2.{k}.uuid.direct", lambda it=it: (lambda old: (it.SetUuidDirect(pcbnew.KIID("12345678-1234-1234-1234-123456789abc")), it.m_Uuid.AsString(), it.ResetUuidDirect(), it.m_Uuid.AsString() != "12345678-1234-1234-1234-123456789abc", it.SetUuidDirect(old)))(it.m_Uuid))
        if k not in ("fp", "zone"): call(f"ei2.{k}.copyfrom", lambda it=it: it.CopyFrom(it.Duplicate()))
        call(f"ei2.{k}.cast", lambda it=it: type(it.Cast()).__name__)
        call(f"ei2.{k}.delstruct", lambda it=it: "skip")


eda_item_calls_2()

