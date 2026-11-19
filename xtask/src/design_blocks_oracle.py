# What PCB_EDIT_FRAME::SaveSelectionAsDesignBlock writes as the block's board for one selection case, reproduced
# step by step from KiCad 10.0.8 pcbnew/pcb_design_block_utils.cpp with KiCad's own Python module.
# Arguments: the board, the case, the output file. Prints the uuids of the selection, one per line.
# KiCad's Python module has no wrapper for generators (tuning patterns): board.Generators() yields opaque objects,
# so a selection leaves generators out.
import json
import os
import sys

import pcbnew


def cast(item):
    return pcbnew.Cast_to_BOARD_ITEM(item).Cast()


def project_text_vars(path):
    pro = os.path.splitext(path)[0] + ".kicad_pro"
    if not os.path.exists(pro):
        return {}
    with open(pro, encoding="utf-8") as file:
        return json.load(file).get("text_variables", {})


def top_level(item):
    return item.GetParentGroup() is None


def selection(board, case):
    footprints = list(board.GetFootprints())
    drawings = list(board.GetDrawings())
    tracks = list(board.GetTracks())
    zones = list(board.Zones())
    groups = [cast(g) for g in board.Groups()]
    if case == "footprints":
        items = footprints
    elif case == "tracks":
        items = tracks
    elif case == "drawings":
        items = drawings
    elif case == "zones":
        items = zones
    elif case == "groups":
        items = groups
    elif case == "all":
        items = footprints + drawings + tracks + zones + groups
    else:
        raise SystemExit("unknown case " + case)
    return [item for item in items if top_level(item)]


def save(path, board, items, out):
    if len(items) == 1 and items[0].Type() == pcbnew.PCB_GROUP_T:
        items = [cast(child) for child in items[0].GetItemsDeque()]

    temp = pcbnew.BOARD()
    temp.SetDesignSettings(board.GetDesignSettings())
    properties = pcbnew.MAP_STRING_STRING()
    for key, value in project_text_vars(path).items():
        properties[key] = value
    temp.SetProperties(properties)
    for layer in board.GetEnabledLayers().Seq():
        temp.SetLayerName(layer, board.GetLayerName(layer))

    def add_net_if_needed(item):
        if not isinstance(item, pcbnew.BOARD_CONNECTED_ITEM):
            return
        info = item.GetNet()
        if info is None:
            return
        existing = temp.FindNet(info.GetNetname())
        if existing is not None:
            item.SetNet(existing)
        else:
            net = pcbnew.NETINFO_ITEM(temp, info.GetNetname())
            temp.Add(net)
            item.SetNet(net)

    def add_children(group):
        for child in group.GetItemsDeque():
            child = cast(child)
            child.thisown = 0
            temp.AddNative(child, pcbnew.ADD_MODE_APPEND, False)
            add_net_if_needed(child)
            if child.Type() in (pcbnew.PCB_GROUP_T, pcbnew.PCB_GENERATOR_T):
                add_children(child)

    for item in items:
        if item.Type() in (pcbnew.PCB_GROUP_T, pcbnew.PCB_GENERATOR_T):
            copy = cast(item.DeepClone())
            copy.SetParentGroup(None)
            copy.thisown = 0
            temp.AddNative(copy, pcbnew.ADD_MODE_APPEND, False)
            add_children(copy)
            continue
        copy = cast(item.Clone())
        copy.thisown = 0
        temp.AddNative(copy, pcbnew.ADD_MODE_APPEND, False)
        copy.SetParentGroup(None)
        if copy.Type() == pcbnew.PCB_FOOTPRINT_T:
            for pad in copy.Pads():
                add_net_if_needed(pad)
            for zone in copy.Zones():
                add_net_if_needed(zone)
        else:
            add_net_if_needed(copy)

    pcbnew.PCB_IO_MGR.Save(pcbnew.PCB_IO_MGR.KICAD_SEXP, out, temp)


def main():
    path, case, out = sys.argv[1:4]
    board = pcbnew.LoadBoard(path)
    items = selection(board, case)
    for item in items:
        print(item.m_Uuid.AsString())
    if items:
        save(path, board, items, out)


main()
