import hashlib
import json
import os
import re
import sys
import traceback
import types

package_path = os.environ.get("KELVIN_PCBNEW_PATH")
if package_path:
    sys.path.insert(0, package_path)

import pcbnew

BOARD_PATH = sys.argv[1]
BOARD_FOLDER = os.path.dirname(BOARD_PATH)
FIXTURES = os.environ["KELVIN_PLUGIN_FIXTURES"]
SELECTED = [name for name in os.environ.get("KELVIN_PLUGIN_ONLY", "").split(",") if name]

results = []


def call(name, function):
    print(json.dumps({"begin": name}), flush=True)
    try:
        outcome = {"call": name, "ok": True, "value": function()}
    except BaseException as error:
        if isinstance(error, KeyboardInterrupt):
            raise
        traceback.print_exc(file=sys.stderr)
        outcome = {"call": name, "ok": False, "error": type(error).__name__, "message": str(error)}
    results.append(outcome)
    print(json.dumps(outcome), flush=True)


def load_package(name, folder):
    module = types.ModuleType(name)
    module.__path__ = [os.path.join(FIXTURES, folder, "plugins")]
    sys.modules[name] = module
    return module


def text_digest(path, volatile=None):
    with open(path, "rb") as handle:
        text = handle.read().decode("utf-8", "replace").replace("\r\n", "\n")
    if volatile:
        text = re.sub(volatile, "", text)
    return [len(text.split("\n")), hashlib.sha256(text.encode("utf-8")).hexdigest()]


def folder_digest(folder, volatile=None):
    if not os.path.isdir(folder):
        return None
    entries = []
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if os.path.isfile(path):
            entries.append([name, text_digest(path, volatile)])
    return entries


def track_state(board):
    rows = []
    for track in board.GetTracks():
        kind = type(track).__name__
        row = [kind, track.GetStart().x, track.GetStart().y, track.GetEnd().x, track.GetEnd().y, track.GetWidth() if kind != "PCB_VIA" else track.GetWidth(pcbnew.F_Cu), track.GetLayer(), track.GetNetCode()]
        if kind == "PCB_ARC":
            row += [track.GetMid().x, track.GetMid().y]
        rows.append(row)
    return sorted(rows)


def footprint_state(board):
    rows = []
    for footprint in board.GetFootprints():
        position = footprint.GetPosition()
        reference, value = footprint.Reference(), footprint.Value()
        rows.append([footprint.GetReference(), position.x, position.y, footprint.GetOrientation().AsDegrees(), footprint.GetLayer(), footprint.IsFlipped(), reference.GetPosition().x, reference.GetPosition().y, reference.GetTextAngleDegrees(), value.GetPosition().x, value.GetPosition().y, value.GetTextAngleDegrees()])
    return sorted(rows, key=lambda row: str(row[0]))


GERBER_VOLATILE = r"(?m)^(%TF\.GenerationSoftware|%TF\.CreationDate|G04 #@! TF\.|G04 Created by KiCad|G04 Pcbnew|; DRILL file|; date|; #@! TF\.).*$"


def stub_wx():
    try:
        import wx
    except ImportError:
        sys.modules["wx"] = types.ModuleType("wx")
        sys.modules["wx"].is_stub = True


def stub_wx_loose():
    class Anything:
        def __init__(self, *arguments, **keywords):
            pass

    class Loose(types.ModuleType):
        def __getattr__(self, name):
            if name.startswith("__"):
                raise AttributeError(name)
            value = type(name, (Anything,), {})
            setattr(self, name, value)
            return value

    try:
        import wx
        if getattr(wx, "is_stub", False):
            raise ImportError("replace the plain stub")
    except ImportError:
        loose = Loose("wx")
        loose.__path__ = []
        sys.modules["wx"] = loose
        for child in ("xrc", "adv", "grid", "lib", "dataview", "html", "richtext", "aui", "stc"):
            sys.modules["wx." + child] = Loose("wx." + child)


def selected(name):
    return not SELECTED or name in SELECTED


def interactive_html_bom():
    os.environ["INTERACTIVE_HTML_BOM_NO_DISPLAY"] = "1"
    package = load_package("ibom_plugin", "x-org.openscopeproject.InteractiveHtmlBom-2.12.0")
    from ibom_plugin.core import ibom
    from ibom_plugin.core.config import Config
    from ibom_plugin.ecad import get_parser_by_extension
    from ibom_plugin.version import version
    import argparse

    def run(label, arguments):
        destination = os.path.join(BOARD_FOLDER, "ibom", label)
        parser = argparse.ArgumentParser()
        parser.add_argument("file")
        Config.add_options(parser, version)
        args = parser.parse_args([BOARD_PATH, "--no-browser", "--dest-dir", destination, "--name-format", "bom", "--no-compression"] + arguments)
        logger = ibom.Logger(cli=True)
        config = Config(version, BOARD_FOLDER)
        config.kicad_variant = args.kicad_variant
        config.set_from_args(args)
        ibom_parser = get_parser_by_extension(BOARD_PATH, config, logger)
        ibom.main(ibom_parser, config, logger)
        return folder_digest(destination, r"(?i)\b20\d\d-\d\d-\d\d[ T]\d\d:\d\d:\d\d\S*")

    call("ibom.default", lambda: run("default", []))
    call("ibom.dark_mode", lambda: run("dark", ["--dark-mode"]))
    call("ibom.hide_pads", lambda: run("nopads", ["--hide-pads", "--no-blacklist-virtual"]))


if selected("ibom"):
    interactive_html_bom()

def fabrication_toolkit():
    stub_wx()
    load_package("fabrication_toolkit", "x-com.github.bennymeg.JLC-Plugin-for-KiCad-5.3.0")
    from fabrication_toolkit.process import ProcessManager
    from fabrication_toolkit import config

    def stage(label, function):
        directory = os.path.join(BOARD_FOLDER, "fabrication", label)
        os.makedirs(directory, exist_ok=True)
        board = pcbnew.LoadBoard(BOARD_PATH)
        manager = ProcessManager(board)
        function(manager, directory)
        return folder_digest(directory, GERBER_VOLATILE)

    call("fabrication.gerber", lambda: stage("gerber", lambda m, d: m.generate_gerber(d, None, False, False, False)))
    call("fabrication.gerber.all_layers", lambda: stage("gerber_all", lambda m, d: m.generate_gerber(d, None, False, False, True)))
    call("fabrication.gerber.extended_edge", lambda: stage("gerber_edge", lambda m, d: m.generate_gerber(d, None, True, False, False)))
    call("fabrication.drills", lambda: stage("drills", lambda m, d: m.generate_drills(d)))
    call("fabrication.netlist", lambda: stage("netlist", lambda m, d: m.generate_netlist(d)))

    def tables(manager, directory, translate, dnp):
        manager.generate_tables(directory, translate, dnp)
        manager.generate_positions(directory)
        manager.generate_bom(directory)

    call("fabrication.tables", lambda: stage("tables", lambda m, d: tables(m, d, False, False)))
    call("fabrication.tables.translate_dnp", lambda: stage("tables_translate", lambda m, d: tables(m, d, True, True)))


if selected("fabrication"):
    fabrication_toolkit()


def place_footprints():
    load_package("place_footprints_plugin", "x-com.github.MitjaNemec.PlaceFootprints-5.0.0")
    from place_footprints_plugin.place_footprints import Placer

    def run(label, arrange):
        board = pcbnew.LoadBoard(BOARD_PATH)
        placer = Placer(board)
        front = sorted(item.ref for item in placer.footprints if not item.fp.IsFlipped())
        chosen = front[:6]
        arrange(placer, chosen, chosen[0])
        return footprint_state(board)

    call("place.linear", lambda: run("linear", lambda placer, chosen, ref: placer.place_linear(chosen, ref, 2.0, 0.5, 1, 0.0, False)))
    call("place.linear.rotation", lambda: run("linear_rotation", lambda placer, chosen, ref: placer.place_linear(chosen, ref, 0.0, 3.0, 2, 90.0, False)))
    call("place.matrix", lambda: run("matrix", lambda placer, chosen, ref: placer.place_matrix(chosen, ref, 3.0, 3.0, 3, 1, 90.0, False)))
    call("place.circular", lambda: run("circular", lambda placer, chosen, ref: placer.place_circular(chosen, ref, 10.0, 15.0, 0.0, 1, 0.0, False)))
    call("place.circular.spiral", lambda: run("spiral", lambda placer, chosen, ref: placer.place_circular(chosen, ref, 8.0, 20.0, 1.0, 2, 45.0, False)))
    call("place.text_items", lambda: run("text", lambda placer, chosen, ref: placer.place_linear(chosen, ref, 2.0, 0.5, 1, 0.0, True)))


if selected("place"):
    place_footprints()


def round_tracks():
    stub_wx_loose()
    load_package("round_tracks_plugin", "x-com.github.mitxela.kicad-round-tracks-1.6")
    from round_tracks_plugin.round_tracks_action import RoundTracks

    class Progress:
        def Pulse(self, message):
            pass

    class Host:
        def __init__(self, board):
            self.board = board
            self.prog = Progress()

    def run(scaling, native, netclass):
        board = pcbnew.LoadBoard(BOARD_PATH)
        only = [int(code) for code in os.environ.get("KELVIN_PLUGIN_NETCODES", "").split(",") if code]
        if only:
            every = board.GetNetsByNetcode()
            board.GetNetsByNetcode = lambda: {code: every[code] for code in only}
        RoundTracks.addIntermediateTracks(Host(board), scaling, netclass, native, False, False, "")
        return track_state(board)

    board = pcbnew.LoadBoard(BOARD_PATH)
    classes = sorted({net.GetNetClassName() for net in board.GetNetsByNetcode().values()})
    for netclass in classes[:2]:
        call(f"round_tracks.subdivision.{netclass}", lambda: run(0.5, False, netclass))
        call(f"round_tracks.native.{netclass}", lambda: run(0.5, True, netclass))
        call(f"round_tracks.native.large.{netclass}", lambda: run(2.0, True, netclass))


if selected("round_tracks"):
    round_tracks()


def replicate_layout():
    stub_wx_loose()
    load_package("replicate_layout_plugin", "x-com.github.MitjaNemec.ReplicateLayout-5.0.1")
    from replicate_layout_plugin.replicate_layout import Replicator, Settings

    def without_groups(path):
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
        pieces, index = [], 0
        for match in re.finditer(r"\n\t\(group\b", text):
            if match.start() < index:
                continue
            depth, cursor = 0, match.start() + 1
            while True:
                character = text[cursor]
                if character == "(":
                    depth += 1
                elif character == ")":
                    depth -= 1
                    if depth == 0:
                        break
                elif character == '"':
                    cursor += 1
                    while text[cursor] != '"':
                        cursor += 2 if text[cursor] == "\\" else 1
                cursor += 1
            pieces.append(text[index : match.start()])
            index = cursor + 1
        pieces.append(text[index:])
        target = os.path.join(os.path.dirname(path), "ungrouped.kicad_pcb")
        with open(target, "w", encoding="utf-8", newline="\n") as handle:
            handle.write("".join(pieces))
        return target

    ungrouped = without_groups(BOARD_PATH)

    def prepare():
        board = pcbnew.LoadBoard(ungrouped)
        refs = sorted(footprint.GetReference() for footprint in board.GetFootprints() if footprint.GetSheetfile())
        by_file = {}
        for footprint in board.GetFootprints():
            if footprint.GetSheetfile():
                by_file.setdefault(footprint.GetSheetfile(), set()).add(footprint.GetSheetname())
        repeated = {name for name, sheets in by_file.items() if len(sheets) > 1}
        anchors = sorted(footprint.GetReference() for footprint in board.GetFootprints() if footprint.GetSheetfile() in repeated)
        return board, anchors

    board, anchors = prepare()
    if not anchors:
        return

    def run(settings):
        board, anchors = prepare()
        replicator = Replicator(board, anchors[0])
        source = replicator.get_fp_by_ref(anchors[0])
        sheets = replicator.get_sheets_to_replicate(source, source.sheet_id[0])
        replicator.replicate_layout(source, source.sheet_id[0:1], sheets, settings, False)
        return [footprint_state(board), track_state(board), len(list(board.Zones())), len(list(board.GetDrawings()))]

    call("replicate.sheets", lambda: (lambda replicator: replicator.get_sheets_to_replicate(replicator.get_fp_by_ref(anchors[0]), replicator.get_fp_by_ref(anchors[0]).sheet_id[0]))(Replicator(prepare()[0], anchors[0])))
    call("replicate.footprints_only", lambda: run(Settings(rep_tracks=False, rep_zones=False, rep_text=False, rep_drawings=False)))
    call("replicate.tracks", lambda: run(Settings(rep_tracks=True, rep_zones=False, rep_text=False, rep_drawings=False)))
    call("replicate.all", lambda: run(Settings()))


if selected("replicate"):
    replicate_layout()


print("DONE", len(results), flush=True)
