import hashlib
import os
import re
import tempfile

board = pcbnew.LoadBoard(BOARD_PATH)
FN_DIR = tempfile.mkdtemp(prefix="fn_", dir=os.environ.get("TMP"))
for name in ("EnsureFileDirectoryExists", "MessageTextFromMinOptMax", "ResolveTextVars", "ResolveUriByEnvVars", "SearchHelpFileFullPath", "GetPlatformGetBitnessName", "GetVersionInfoData", "FocusOnItem", "InvokeCopperZonesEditor", "InvokeNonCopperZonesEditor", "InvokeRuleAreaEditor", "PlotDrawingSheet", "WriteDRCReport", "ExportSpecctraDSN", "ImportSpecctraSES", "ExportVRML"):
    call("fn.doc." + name, lambda: getattr(pcbnew, name).__doc__)
call("fn.bitness_args", lambda: pcbnew.GetPlatformGetBitnessName(1))
call("fn.versioninfo_bad", lambda: pcbnew.GetVersionInfoData(5, 1, 1)[:100])
for name, arguments in (("ensuredir", ("a/b/c.txt",)), ("ensuredir_empty", ("",)), ("ensuredir_two", ("e/c.txt", None))):
    call("fn." + name, lambda: pcbnew.EnsureFileDirectoryExists(*arguments))
call("fn.resolveuri_noproj", lambda: pcbnew.ResolveUriByEnvVars("${FN_TEST_VAR}/a"))
call("fn.resolveuri_bad", lambda: pcbnew.ResolveUriByEnvVars(5, None))
call("fn.resolveuri_bad2", lambda: pcbnew.ResolveUriByEnvVars("a", 5))
for name, arguments in (("resolvetext", ("plain", None)), ("resolvetext_bad", (5, None)), ("resolvetext_few", ("a",))):
    call("fn." + name, lambda: pcbnew.ResolveTextVars(*arguments))
for name, arguments in (("helpfile", ("nonexistent_zzz.html", "en")), ("helpfile3", (None, "x")), ("helpfile5", ("", ""))):
    call("fn." + name, lambda: pcbnew.SearchHelpFileFullPath(*arguments))
for name, arguments in (("minoptmax", (None, None, 5)), ("minoptmax2", (pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM, 5)), ("minoptmax3", (pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM))):
    call("fn." + name, lambda: pcbnew.MessageTextFromMinOptMax(*arguments))
call("fn.focus", lambda: pcbnew.FocusOnItem(None))
call("fn.focus2", lambda: pcbnew.FocusOnItem(None, pcbnew.F_Cu))
call("fn.focus3", lambda: pcbnew.FocusOnItem(5))
call("fn.invoke_cu_none", lambda: pcbnew.InvokeCopperZonesEditor())
call("fn.plotds", lambda: pcbnew.PlotDrawingSheet(None, None, None, None, None, None, None, None))
call("fn.plotds_few", lambda: pcbnew.PlotDrawingSheet())
call("fn.drcreport_few", lambda: pcbnew.WriteDRCReport(board))
if "issue4257" not in BOARD_PATH:
    call("fn.specctra_dsn", lambda: pcbnew.ExportSpecctraDSN(board, FN_DIR + "/b.dsn"))
    call("fn.specctra_dsn_sha", lambda: hashlib.sha256(open(FN_DIR + "/b.dsn", "rb").read().replace(FN_DIR.encode(), b"DIR")).hexdigest())
    call("fn.specctra_dsn_crlf", lambda: open(FN_DIR + "/b.dsn", "rb").read().count(bytes([13, 10])))
call("fn.specctra_dsn2", lambda: pcbnew.ExportSpecctraDSN(FN_DIR + "/c.dsn"))
call("fn.specctra_dsn_bad", lambda: pcbnew.ExportSpecctraDSN(5, "x"))
if "issue4257" not in BOARD_PATH:
    call("fn.specctra_dsn_nodir", lambda: pcbnew.ExportSpecctraDSN(board, FN_DIR + "/nodir/c.dsn"))
call("fn.specctra_ses", lambda: pcbnew.ImportSpecctraSES(board, FN_DIR + "/none.ses"))
call("fn.specctra_ses_few", lambda: pcbnew.ImportSpecctraSES(FN_DIR + "/none.ses"))
call("fn.vrml_few", lambda: pcbnew.ExportVRML(board, FN_DIR + "/o.wrl"))
call("fn.vrml9", lambda: pcbnew.ExportVRML(FN_DIR + "/o.wrl", 1.0, True, True, True, False, "", 0.0, 0.0))
call("fn.vrml_badbool", lambda: pcbnew.ExportVRML(FN_DIR + "/o.wrl", 1.0, 1, True, True, False, "", 0.0, 0.0))
call("fn.vrml_baddouble", lambda: pcbnew.ExportVRML(FN_DIR + "/o.wrl", "a", True, True, True, False, "", 0.0, 0.0))
SES_DIR = "D:/kelvin/oracle/specctra/ses"
SES_FILES = [name for name in os.listdir(SES_DIR) if name.endswith("__" + os.path.basename(BOARD_PATH)[:-len(".kicad_pcb")] + ".ses")] if os.path.isdir(SES_DIR) else []
SES = SES_DIR + "/" + SES_FILES[0] if SES_FILES and "One-Air-Max" not in BOARD_PATH else FN_DIR + "/none.ses"
FN_STATE = lambda: [len(board.GetTracks()), [(f.GetReference(), f.GetPosition().x, f.GetPosition().y, f.GetOrientation().AsDegrees(), f.GetLayer()) for f in board.GetFootprints()][:5], sorted((t.GetPosition().x, t.GetPosition().y, t.GetDrill(), t.GetNetname()) for t in board.GetTracks() if t.Type() == pcbnew.PCB_VIA_T)]
call("fn.ses_import", lambda: pcbnew.ImportSpecctraSES(board, SES))
call("fn.ses_after", FN_STATE)
call("fn.ses_import_dir", lambda: pcbnew.ImportSpecctraSES(board, FN_DIR))
call("fn.ses_import_badfile", lambda: pcbnew.ImportSpecctraSES(board, FN_DIR + "/b.dsn"))
call("fn.ses_import_bad", lambda: pcbnew.ImportSpecctraSES(5, SES))
if "issue4257" not in BOARD_PATH:
    call("fn.dsn_after", lambda: pcbnew.ExportSpecctraDSN(board, FN_DIR + "/after.dsn"))
    call("fn.dsn_after_sha", lambda: hashlib.sha256(chr(10).join(sorted(line.strip() for line in open(FN_DIR + "/after.dsn", encoding="utf-8").read().replace(FN_DIR, "DIR").splitlines() if line.strip().startswith(("(place", "(wire", "(via")))).encode()).hexdigest())
call("fn.settingsmgr.type", lambda: type(pcbnew.GetSettingsManager()).__name__)
call("fn.settingsmgr.ok", lambda: pcbnew.GetSettingsManager().IsOK())
call("fn.settingsmgr.common", lambda: type(pcbnew.GetSettingsManager().GetCommonSettings()).__name__)
call("fn.settingsmgr.colorlist", lambda: type(pcbnew.GetSettingsManager().GetColorSettingsList()).__name__)
call("fn.settingsmgr.projects", lambda: type(pcbnew.GetSettingsManager().GetOpenProjects()).__name__)
call("fn.settingsmgr.color", lambda: type(pcbnew.GetSettingsManager().GetColorSettings("user")).__name__)
call("fn.settingsmgr.new_each", lambda: pcbnew.GetSettingsManager() is pcbnew.GetSettingsManager())
call("fn.settingsmgr.path", lambda: pcbnew.GetSettingsManager().GetUserSettingsPath() == pcbnew.SETTINGS_MANAGER.GetUserSettingsPath())

import shutil

STOCK = "D:/KiCad/share/kicad/footprints/Resistor_SMD.pretty"
LIB_DIR = tempfile.mkdtemp(prefix="lib_", dir=os.environ.get("TMP"))
LIB = LIB_DIR + "/T.pretty"
os.makedirs(LIB)
for stock_name in ("R_0603_1608Metric", "R_0805_2012Metric", "R_Array_Concave_2x0603", "R_Array_Convex_4x0612"):
    shutil.copy(STOCK + "/" + stock_name + ".kicad_mod", LIB)
open(LIB + "/note.txt", "w").write("not a footprint")


def fp_sig(fp):
    if fp is None:
        return None
    return [
        type(fp).__name__,
        fp.GetReference(),
        fp.GetValue(),
        str(fp.GetFPID().GetLibItemName()),
        str(fp.GetFPID().GetLibNickname()),
        fp.GetLayer(),
        fp.GetPosition().x,
        fp.GetPosition().y,
        fp.GetOrientationDegrees(),
        fp.GetAttributes(),
        fp.GetLibDescription(),
        fp.GetKeywords(),
        fp.GetBoard() is None,
        [(pad.GetNumber(), pad.GetPosition().x, pad.GetPosition().y, pad.GetSizeX(), pad.GetSizeY(), pad.GetShape(), pad.GetAttribute(), pad.GetDrillSizeX(), sorted(int(layer) for layer in pad.GetLayerSet().Seq()), pad.GetNetCode()) for pad in fp.Pads()],
        [(item.GetClass(), item.GetLayer()) for item in fp.GraphicalItems()],
    ]


def lib_sha(path):
    import re

    return hashlib.sha256(re.sub(rb'\(uuid "[0-9a-f-]{36}"\)', b'(uuid "U")', open(path, "rb").read())).hexdigest()


def sub_dir(text):
    return text.replace(LIB_DIR, "DIR") if isinstance(text, str) else text


PLUGIN = pcbnew.PCB_IO_MGR.FindPlugin(pcbnew.PCB_IO_MGR.KICAD_SEXP)
call("lib.enumerate", lambda: pcbnew.FootprintEnumerate(LIB))
call("lib.enumerate.type", lambda: type(pcbnew.FootprintEnumerate(LIB)).__name__)
call("lib.pyenum_false", lambda: list(PLUGIN.footprintPyEnumerate(LIB, False)))
call("lib.pyenum_true", lambda: list(PLUGIN.footprintPyEnumerate(LIB, True)))
call("lib.pluginforpath.dir", lambda: type(pcbnew.GetPluginForPath(LIB)).__name__)
call("lib.pluginforpath.file", lambda: type(pcbnew.GetPluginForPath(LIB + "/R_0603_1608Metric.kicad_mod")).__name__)
call("lib.pluginforpath.none", lambda: pcbnew.GetPluginForPath(LIB_DIR + "/none.pretty"))
call("lib.pluginforpath.legacy", lambda: type(pcbnew.GetPluginForPath("a.mod")).__name__)
call("lib.pluginforpath.empty", lambda: pcbnew.GetPluginForPath(""))
for stock_name in ("R_0603_1608Metric", "R_0805_2012Metric", "R_Array_Concave_2x0603", "R_Array_Convex_4x0612"):
    call("lib.load." + stock_name, lambda: fp_sig(pcbnew.FootprintLoad(LIB, stock_name)))
call("lib.load.missing", lambda: pcbnew.FootprintLoad(LIB, "nope"))
call("lib.load.keep", lambda: fp_sig(pcbnew.FootprintLoad(LIB, "R_0603_1608Metric", True)))
call("lib.load.uuid_fresh", lambda: pcbnew.FootprintLoad(LIB, "R_0603_1608Metric").m_Uuid.AsString() == pcbnew.FootprintLoad(LIB, "R_0603_1608Metric").m_Uuid.AsString())
call("lib.load.pad_uuid_fresh", lambda: pcbnew.FootprintLoad(LIB, "R_0603_1608Metric").Pads()[0].m_Uuid.AsString() == pcbnew.FootprintLoad(LIB, "R_0603_1608Metric").Pads()[0].m_Uuid.AsString())
call("lib.exists", lambda: [PLUGIN.FootprintExists(LIB, "R_0603_1608Metric"), PLUGIN.FootprintExists(LIB, "nope")])
call("lib.load.plugin_args", lambda: fp_sig(PLUGIN.FootprintLoad(LIB, "R_0603_1608Metric", False, None)))
call("lib.load.badkeep", lambda: PLUGIN.FootprintLoad(LIB, "R_0603_1608Metric", 1))
call("lib.enumerated", lambda: fp_sig(PLUGIN.GetEnumeratedFootprint(LIB, "R_0603_1608Metric")))
call("lib.timestamp.type", lambda: type(PLUGIN.GetLibraryTimestamp(LIB)).__name__)
call("lib.caches", lambda: PLUGIN.CachesEnumeratedFootprints())
call("lib.ispcbio", lambda: PLUGIN.IsPCB_IO())
call("lib.canreadfp", lambda: [PLUGIN.CanReadFootprint("a.kicad_mod"), PLUGIN.CanReadFootprint("a.txt")])
call("lib.canreadboard", lambda: [PLUGIN.CanReadBoard("none.kicad_pcb"), PLUGIN.CanReadBoard(BOARD_PATH)])
call("lib.base.noctor", lambda: pcbnew.PCB_IO())
call("lib.base.nocreate", lambda: PLUGIN.CreateLibrary(LIB_DIR + "/N.pretty"))
call("lib.base.noiswritable", lambda: pcbnew.FootprintIsWritable(LIB))
call("lib.libcreate_none", lambda: pcbnew.FootprintLibCreate(LIB_DIR + "/N.pretty"))
call("lib.libdelete_none", lambda: pcbnew.FootprintLibDelete(LIB_DIR + "/N.pretty"))
call("lib.libcreate_base", lambda: pcbnew.FootprintLibCreate(LIB))
call("lib.libdelete_base", lambda: pcbnew.FootprintLibDelete(LIB))
call("lib.getlibs", lambda: pcbnew.GetFootprintLibraries())
call("lib.getfps", lambda: pcbnew.GetFootprints("Resistor_SMD"))
call("lib.getfps_bad", lambda: pcbnew.GetFootprints(5))
call("lib.export", lambda: pcbnew.ExportFootprintsToLibrary(True))
call("lib.export2", lambda: pcbnew.ExportFootprintsToLibrary(True, "x"))
call("lib.export3", lambda: pcbnew.ExportFootprintsToLibrary(True, "x", LIB_DIR))
call("lib.export_bad", lambda: pcbnew.ExportFootprintsToLibrary(1))
call("lib.export_none", lambda: pcbnew.ExportFootprintsToLibrary())

SAVE_LIB = LIB_DIR + "/S.pretty"
os.makedirs(SAVE_LIB)
for save_name in ("R_0603_1608Metric", "R_0805_2012Metric", "R_Array_Concave_2x0603", "R_Array_Convex_4x0612"):
    call("lib.save." + save_name, lambda: (PLUGIN.FootprintSave(SAVE_LIB, pcbnew.FootprintLoad(LIB, save_name)), lib_sha(SAVE_LIB + "/" + save_name + ".kicad_mod"), os.path.getsize(SAVE_LIB + "/" + save_name + ".kicad_mod")))
call("lib.save.files", lambda: sorted(os.listdir(SAVE_LIB)))
call("lib.save.enum", lambda: pcbnew.FootprintEnumerate(SAVE_LIB))
call("lib.save.reload", lambda: fp_sig(pcbnew.FootprintLoad(SAVE_LIB, "R_0603_1608Metric")))
call("lib.save.again", lambda: (pcbnew.FootprintSave(SAVE_LIB, pcbnew.FootprintLoad(SAVE_LIB, "R_0603_1608Metric")), lib_sha(SAVE_LIB + "/R_0603_1608Metric.kicad_mod")))
call("lib.save.modified", lambda: (lambda fp: (fp.SetReference("R7"), fp.SetValue("4k7"), pcbnew.FootprintSave(SAVE_LIB, fp), fp_sig(pcbnew.FootprintLoad(SAVE_LIB, "R_0603_1608Metric"))))(pcbnew.FootprintLoad(LIB, "R_0603_1608Metric")))
call("lib.save.missing_dir", lambda: (pcbnew.FootprintSave(LIB_DIR + "/gone.pretty", pcbnew.FootprintLoad(LIB, "R_0603_1608Metric")), os.path.exists(LIB_DIR + "/gone.pretty")))
call("lib.save.badfp", lambda: PLUGIN.FootprintSave(SAVE_LIB, 5))
call("lib.delete", lambda: (pcbnew.FootprintDelete(SAVE_LIB, "R_0805_2012Metric"), sorted(os.listdir(SAVE_LIB))))
call("lib.delete.enum", lambda: pcbnew.FootprintEnumerate(SAVE_LIB))

SEXPR = pcbnew.PCB_IO_KICAD_SEXPR()
NEW_LIB = LIB_DIR + "/N.pretty"
call("lib.sexpr.type", lambda: [type(SEXPR).__name__, [cls.__name__ for cls in type(SEXPR).__mro__]])
call("lib.sexpr.create", lambda: (SEXPR.CreateLibrary(NEW_LIB), os.path.isdir(NEW_LIB)))
call("lib.sexpr.writable", lambda: SEXPR.IsLibraryWritable(NEW_LIB))
call("lib.sexpr.save_single", lambda: (SEXPR.FootprintSave(NEW_LIB + "/Sole.kicad_mod", pcbnew.FootprintLoad(LIB, "R_0603_1608Metric")), sorted(os.listdir(NEW_LIB))))
call("lib.sexpr.save_single_sha", lambda: lib_sha(NEW_LIB + "/Sole.kicad_mod"))
call("lib.sexpr.enum", lambda: list(SEXPR.footprintPyEnumerate(NEW_LIB, True)))
call("lib.sexpr.import", lambda: fp_sig(SEXPR.ImportFootprint(LIB + "/R_0603_1608Metric.kicad_mod", "")))
call("lib.sexpr.options", lambda: SEXPR.GetLibraryOptions(pcbnew.str_utf8_Map()))
call("lib.sexpr.stringoutput", lambda: SEXPR.GetStringOutput(True))
call("lib.sexpr.delete", lambda: (SEXPR.DeleteLibrary(NEW_LIB), os.path.isdir(NEW_LIB)))
call("lib.sexpr.delete_again", lambda: SEXPR.DeleteLibrary(NEW_LIB))
call("lib.sexpr.writable_none", lambda: SEXPR.IsLibraryWritable(NEW_LIB))
call("lib.sexpr.descs", lambda: [type(SEXPR.GetLibraryDesc()).__name__, type(SEXPR.GetLibraryFileDesc()).__name__, type(SEXPR.GetBoardFileDesc()).__name__])

MGR = pcbnew.PCB_IO_MGR
call("lib.mgr.consts", lambda: {name: int(getattr(MGR, name)) for name in dir(MGR) if name.isupper() or name == "PCB_FILE_UNKNOWN"})
call("lib.mgr.showtype", lambda: [MGR.ShowType(number) for number in range(0, 21)])
call("lib.mgr.enumfromstr", lambda: [MGR.EnumFromStr(text) for text in ("KiCad", "Legacy", "Eagle", "xx", "", "kicad", "Table", "PADS")])
call("lib.mgr.findplugin", lambda: [type(MGR.FindPlugin(number)).__name__ for number in (0, 1, 2, 3, 8, 17, 18, 19, 99)])
call("lib.mgr.findplugin_bad", lambda: MGR.FindPlugin("x"))
call("lib.mgr.guess", lambda: [MGR.GuessPluginTypeFromLibPath(path) for path in (LIB, "a.mod", "", "a.kicad_mod", LIB_DIR + "/none.pretty")])
call("lib.mgr.guess_board", lambda: [MGR.FindPluginTypeFromBoardPath(path) for path in (BOARD_PATH, LIB_DIR + "/none.kicad_pcb")])
call("lib.mgr.instance", lambda: type(MGR()).__name__)

call("lib.cache.create", lambda: type(pcbnew.FP_CACHE(SEXPR, LIB)).__name__)
call("lib.cache.create_bad", lambda: pcbnew.FP_CACHE(5, LIB))
call("lib.cache.path", lambda: sub_dir(pcbnew.FP_CACHE(SEXPR, LIB).GetPath()))
call("lib.cache.flags", lambda: (lambda cache: [cache.IsWritable(), cache.Exists(), cache.IsModified(), cache.IsPath(LIB), cache.IsPath("x")])(pcbnew.FP_CACHE(SEXPR, LIB)))
call("lib.cache.flags_none", lambda: (lambda cache: [cache.IsWritable(), cache.Exists(), cache.IsModified()])(pcbnew.FP_CACHE(SEXPR, LIB_DIR + "/none.pretty")))
call("lib.cache.footprints", lambda: type(pcbnew.FP_CACHE(SEXPR, LIB).GetFootprints()).__name__)
call("lib.cache.timestamp", lambda: type(pcbnew.FP_CACHE.GetTimestamp(LIB)).__name__)
call("lib.cache.setpath", lambda: (lambda cache: (cache.SetPath(SAVE_LIB), cache.IsPath(SAVE_LIB)))(pcbnew.FP_CACHE(SEXPR, LIB)))
call("lib.cache.load", lambda: (lambda cache: (cache.Load(), cache.IsModified()))(pcbnew.FP_CACHE(SEXPR, LIB)))
call("lib.entry.create", lambda: type(pcbnew.FP_CACHE_ENTRY(pcbnew.FootprintLoad(LIB, "R_0603_1608Metric"), 5)).__name__)

PRETTY = LIB_DIR + "/pretty.txt"
call("lib.pretty.write", lambda: (lambda f: (f.Print("(a (b c) (d e))"), f.Finish(), open(PRETTY, "rb").read()))(pcbnew.PRETTIFIED_FILE_OUTPUTFORMATTER(PRETTY)))
call("lib.pretty.mro", lambda: [cls.__name__ for cls in pcbnew.PRETTIFIED_FILE_OUTPUTFORMATTER.__mro__])
call("lib.pretty.noarg", lambda: pcbnew.PRETTIFIED_FILE_OUTPUTFORMATTER())
call("lib.pretty.mode", lambda: pcbnew.PRETTIFIED_FILE_OUTPUTFORMATTER(PRETTY, 1))
call("lib.pretty.quote", lambda: (lambda f: [f.Quotes("a b"), f.GetQuoteChar("a b"), f.GetQuoteChar("ab")])(pcbnew.PRETTIFIED_FILE_OUTPUTFORMATTER(PRETTY)))


BULK_ROOT = "D:/KiCad/share/kicad/footprints"
BULK_LIBS = ("Connector_PinHeader_2.54mm", "Package_QFP", "Package_SO", "LED_SMD", "Capacitor_THT", "Package_DIP", "MountingHole", "Connector_USB", "Diode_SMD", "Package_BGA", "Package_TO_SOT_SMD", "Crystal", "Inductor_SMD", "Button_Switch_SMD", "Package_DFN_QFN", "Connector_JST", "Relay_THT", "Potentiometer_THT", "TestPoint", "Fuse")


def bulk_one(library, step, offset):
    source = BULK_ROOT + "/" + library + ".pretty"
    names = pcbnew.FootprintEnumerate(source)
    chosen = names[offset::step]
    target = LIB_DIR + "/bulk_" + library + ".pretty"
    os.makedirs(target, exist_ok=True)
    answer = []
    for chosen_name in chosen:
        original = open(source + "/" + chosen_name + ".kicad_mod", "rb").read()
        footprint = pcbnew.FootprintLoad(source, chosen_name, b"(group" in original)
        PLUGIN.FootprintSave(target, footprint)
        written = open(target + "/" + chosen_name + ".kicad_mod", "rb").read()
        stripped = re.sub(rb'\(uuid "[0-9a-f-]{36}"\)', b'(uuid "U")', written)
        answer.append([chosen_name, hashlib.sha256(stripped).hexdigest(), len(footprint.Pads()), len(footprint.GraphicalItems())])
    return answer


for bulk_library in BULK_LIBS:
    call("lib.bulk." + bulk_library, lambda: bulk_one(bulk_library, 17, 3))


SPECIAL = re.compile(rb"^\s*\(zone$|^\s*\(group |\(xyz -0 |\(xyz [-0-9.]+ -0 |\(xyz [-0-9.]+ [-0-9.]+ -0\)", re.M)
ANY_UUID = re.compile(rb'"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"')


def special_one(library):
    source = BULK_ROOT + "/" + library
    target = LIB_DIR + "/special_" + library
    os.makedirs(target, exist_ok=True)
    answer = []
    for name in pcbnew.FootprintEnumerate(source):
        original = open(source + "/" + name + ".kicad_mod", "rb").read()
        if not SPECIAL.search(original):
            continue
        footprint = pcbnew.FootprintLoad(source, name, b"(group" in original)
        PLUGIN.FootprintSave(target, footprint)
        written = open(target + "/" + name + ".kicad_mod", "rb").read()
        answer.append([name, hashlib.sha256(ANY_UUID.sub(b'"U"', written)).hexdigest()])
    return answer


for special_library in sorted(entry for entry in os.listdir(BULK_ROOT) if entry.endswith(".pretty")):
    call("lib.special." + special_library, lambda: special_one(special_library))



import json

SB_ROOT = tempfile.mkdtemp(prefix="sb_", dir=os.environ.get("TMP"))
SB_BOARD = pcbnew.LoadBoard(BOARD_PATH)


def sb_files(folder):
    return sorted(os.listdir(folder))


def sb_json(path):
    if not os.path.isfile(path):
        return None
    return json.loads(open(path, encoding="utf-8").read())


call("sb.save", lambda: pcbnew.SaveBoard(SB_ROOT + "/s.kicad_pcb", SB_BOARD))
call("sb.files", lambda: sb_files(SB_ROOT))
call("sb.pro", lambda: sb_json(SB_ROOT + "/s.kicad_pro"))
call("sb.prl", lambda: sb_json(SB_ROOT + "/s.kicad_prl"))


def sb_variants_block(path):
    text = open(path, encoding="utf-8").read()
    start = text.find("\t(variants")
    return text[start : text.index("\n\t(", start + 3)] if start >= 0 else None


SB_VARIANT_PATH = SB_ROOT + "/v.kicad_pcb"
SB_VARIANT_BOARD = pcbnew.LoadBoard(BOARD_PATH)
call("sb.variant.edit", lambda: (SB_VARIANT_BOARD.AddVariant("Alpha"), SB_VARIANT_BOARD.AddVariant("Beta"), SB_VARIANT_BOARD.SetVariantDescription("Beta", "second"), SB_VARIANT_BOARD.CopyVariant("Beta", "Gamma", "third"), SB_VARIANT_BOARD.RenameVariant("Alpha", "Zeta"), SB_VARIANT_BOARD.SetCurrentVariant("gamma"), list(SB_VARIANT_BOARD.GetVariantNamesForUI())))
call("sb.variant.save", lambda: pcbnew.SaveBoard(SB_VARIANT_PATH, SB_VARIANT_BOARD))
call("sb.variant.block", lambda: sb_variants_block(SB_VARIANT_PATH))
call("sb.variant.files", lambda: sb_files(SB_ROOT))
call("sb.variant.reload", lambda: (lambda reloaded: (list(reloaded.GetVariantNamesForUI()), [reloaded.GetVariantDescription(name) for name in reloaded.GetVariantNamesForUI()], reloaded.GetCurrentVariant()))(pcbnew.LoadBoard(SB_VARIANT_PATH)))
call("sb.variant.delete", lambda: (lambda reloaded: (reloaded.DeleteVariant("beta"), pcbnew.SaveBoard(SB_ROOT + "/w.kicad_pcb", reloaded), sb_variants_block(SB_ROOT + "/w.kicad_pcb"))[2])(pcbnew.LoadBoard(SB_VARIANT_PATH)))


def rs_footprint_blocks(path):
    blocks, current = {}, None
    for line in open(path, encoding="utf-8").read().split("\n"):
        if line.startswith("\t(footprint "):
            current = []
        if current is not None:
            current.append(line)
            if line == "\t)":
                text = re.sub(r'"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"', '"U"', "\n".join(current))
                reference = re.search(r'\(property "Reference" "([^"]*)"', text)
                blocks[reference.group(1) if reference else str(len(blocks))] = text
                current = None
    return blocks


def rs_resend():
    board_ = pcbnew.LoadBoard(BOARD_PATH)
    path = os.path.join(SB_ROOT, "rs_before.kicad_pcb")
    pcbnew.SaveBoard(path, board_)
    before = rs_footprint_blocks(path)
    for footprint in board_.GetFootprints():
        footprint.SetValue(footprint.GetValue() + "x")
    path = os.path.join(SB_ROOT, "rs_after.kicad_pcb")
    pcbnew.SaveBoard(path, board_)
    after = rs_footprint_blocks(path)
    answer = []
    for reference, text in sorted(before.items()):
        changed = after.get(reference)
        lines_before = text.split("\n")
        lines_after = (changed or "").split("\n")
        differing = [[a, b] for a, b in zip(lines_before, lines_after) if a != b and "\"Value\"" not in a]
        if differing or len(lines_before) != len(lines_after):
            answer.append([reference, len(lines_before), len(lines_after), differing[:3]])
    return [len(before), len(after), answer]


call("rs.resend", rs_resend)


def fi_case(kind):
    board_ = pcbnew.LoadBoard(BOARD_PATH)
    board_.SetUserUnits(pcbnew.EDA_UNITS_MILS)
    footprint = sorted(board_.GetFootprints(), key=lambda candidate: candidate.GetReference())[0]
    reference = footprint.GetReference()
    path = os.path.join(SB_ROOT, "fi_before.kicad_pcb")
    pcbnew.SaveBoard(path, board_)
    before = rs_footprint_blocks(path)[reference].split("\n")
    if kind == "box":
        item = pcbnew.PCB_TEXTBOX(footprint)
        item.SetStart(pcbnew.VECTOR2I(0, 0))
        item.SetEnd(pcbnew.VECTOR2I(5000000, 2000000))
        item.SetText("Hello")
        item.SetLayer(pcbnew.F_SilkS)
        item.SetMarginLeft(4321)
        item.SetMarginTop(1234)
        item.SetMarginRight(2345)
        item.SetMarginBottom(3456)
        item.SetBorderWidth(23456)
        item.SetBorderEnabled(False)
    else:
        item = pcbnew.PCB_DIM_ALIGNED(footprint)
        item.SetStart(pcbnew.VECTOR2I(0, 0))
        item.SetEnd(pcbnew.VECTOR2I(25400000, 0))
        item.SetHeight(1000000)
        item.SetLayer(pcbnew.F_SilkS)
        item.SetUnitsMode(pcbnew.DIM_UNITS_MODE_AUTOMATIC)
    footprint.Add(item)
    if kind == "dimension":
        item.Update()
    path = os.path.join(SB_ROOT, "fi_after.kicad_pcb")
    pcbnew.SaveBoard(path, board_)
    after = rs_footprint_blocks(path)[reference].split("\n")
    return [line for line in after if line not in before]


call("fi.textbox", lambda: fi_case("box"))
call("fi.dimension", lambda: fi_case("dimension"))
