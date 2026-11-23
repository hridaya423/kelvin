import os
import re
import shutil
import subprocess
import tempfile

from . import _constants as C
from ._layers import canonical_layer_name, is_copper_layer, copper_layers_in_order
from ._plot import PCB_PLOT_PARAMS

FORBIDDEN_FILE_CHARACTERS = '<>:"/\\|?*%.'
DEFAULT_EXTENSIONS = {
    C.PLOT_FORMAT_GERBER: "gbr",
    C.PLOT_FORMAT_POST: "ps",
    C.PLOT_FORMAT_SVG: "svg",
    C.PLOT_FORMAT_PDF: "pdf",
    C.PLOT_FORMAT_DXF: "dxf",
}
VECTOR_FORMATS = {C.PLOT_FORMAT_SVG: "svg", C.PLOT_FORMAT_POST: "ps", C.PLOT_FORMAT_PDF: "pdf", C.PLOT_FORMAT_DXF: "dxf"}
PROTEL_EXTENSIONS = {
    C.B_Adhes: "gba",
    C.F_Adhes: "gta",
    C.B_Paste: "gbp",
    C.F_Paste: "gtp",
    C.B_SilkS: "gbo",
    C.F_SilkS: "gto",
    C.B_Mask: "gbs",
    C.F_Mask: "gts",
    C.Edge_Cuts: "gm1",
}


def GetGerberProtelExtension(layer):
    if is_copper_layer(layer):
        if layer == C.F_Cu:
            return "gtl"
        if layer == C.B_Cu:
            return "gbl"
        return "g" + str((int(layer) - C.In1_Cu) // 2 + 1)
    return PROTEL_EXTENSIONS.get(layer, "gbr")


def GetDefaultPlotExtension(plot_format):
    return DEFAULT_EXTENSIONS.get(plot_format, "")


def BuildPlotFileName(filename, output_directory, suffix, extension):
    stem = os.path.splitext(os.path.basename(filename))[0]
    suffix = suffix.strip()
    for character in FORBIDDEN_FILE_CHARACTERS:
        suffix = suffix.replace(character, "_")
    name = stem + "-" + suffix if suffix else stem
    return os.path.join(output_directory, name + "." + extension)


class PLOT_CONTROLLER:
    def __init__(self, board):
        self._board = board
        self._layer = C.UNDEFINED_LAYER
        self._options = PCB_PLOT_PARAMS()
        self._plot_file = ""
        self._open = False
        self._color_mode = False
        self._plotted = False

    def GetPlotOptions(self):
        return self._options

    def SetLayer(self, layer):
        self._layer = int(layer)

    def GetLayer(self):
        return self._layer

    def IsPlotOpen(self):
        return self._open

    def GetPlotFileName(self):
        return self._plot_file

    def GetPlotDirName(self):
        return os.path.dirname(self._plot_file) + os.sep if self._plot_file else ""

    def SetColorMode(self, color_mode):
        if self._open:
            self._color_mode = bool(color_mode)

    def GetColorMode(self):
        return self._color_mode if self._open else False

    def GetPlotter(self):
        raise NotImplementedError("PLOT_CONTROLLER.GetPlotter: Kelvin has no PLOTTER object in the Python package")

    def ClosePlot(self):
        self._open = False
        self._color_mode = False

    def OpenPlotfile(self, suffix, plot_format, sheet_name="", sheet_path=""):
        self._options.SetFormat(plot_format)
        self.ClosePlot()
        board_file = self._board.GetFileName()
        directory = self._options.GetOutputDirectory()
        board_directory = os.path.dirname(os.path.abspath(board_file))
        output_directory = os.path.normpath(os.path.join(board_directory, directory)) if directory else board_directory
        os.makedirs(output_directory, exist_ok=True)
        extension = GetDefaultPlotExtension(plot_format)
        if plot_format == C.PLOT_FORMAT_GERBER and self._options.GetUseGerberProtelExtensions():
            extension = GetGerberProtelExtension(self._layer)
        self._plot_file = BuildPlotFileName(board_file, output_directory, suffix, extension)
        self._open = True
        self._plotted = False
        return True

    def PlotLayer(self):
        return self.PlotLayers([self._layer])

    def PlotLayers(self, layers):
        if not self._open:
            return False
        layers = list(layers)
        if not layers:
            return False
        plot_format = self._options.GetFormat()
        if plot_format == C.PLOT_FORMAT_GERBER:
            _plot_gerber_layer(self._board, self._options, layers[0], self._plot_file, layers[1:])
        elif plot_format in VECTOR_FORMATS:
            _plot_vector_layers(self._board, self._options, layers, self._plot_file, self._color_mode)
        else:
            raise NotImplementedError("PLOT_CONTROLLER plots Gerber, SVG, PDF, PostScript and DXF in the Kelvin package")
        self._plotted = True
        return True


def _program():
    binary = os.environ.get("KELVIN_BINARY")
    if not binary:
        raise RuntimeError("plotting needs the Kelvin program: set KELVIN_BINARY")
    return binary


def _plot_gerber_layer(board, options, layer, target, common=()):
    name = canonical_layer_name(layer)
    if not name:
        raise ValueError(f"no plot layer {layer}")
    source = board._export_path()
    arguments = [_program(), "pcb", "export", "gerbers", "--layers", name, "--no-protel-ext"]
    common_names = [canonical_layer_name(item) for item in dict.fromkeys(common) if item != layer]
    if common_names:
        arguments += ["--common-layers", ",".join(common_names)]
    if not options.GetUseGerberX2format():
        arguments.append("--no-x2")
    if not options.GetIncludeGerberNetlistInfo():
        arguments.append("--no-netlist")
    if options.GetSubtractMaskFromSilk():
        arguments.append("--subtract-soldermask")
    if options.GetDisableGerberMacros():
        arguments.append("--disable-aperture-macros")
    if options.GetUseAuxOrigin():
        arguments.append("--use-drill-file-origin")
    if not options.GetPlotReference():
        arguments.append("--exclude-refdes")
    if not options.GetPlotValue():
        arguments.append("--exclude-value")
    if options.GetPlotFrameRef():
        arguments.append("--include-border-title")
    if options.GetSketchPadsOnFabLayers():
        arguments.append("--sketch-pads-on-fab-layers")
    if options.GetHideDNPFPsOnFabLayers():
        arguments.append("--hide-DNP-footprints-on-fab-layers")
    if options.GetSketchDNPFPsOnFabLayers():
        arguments.append("--sketch-DNP-footprints-on-fab-layers")
    if options.GetCrossoutDNPFPsOnFabLayers():
        arguments.append("--crossout-DNP-footprints-on-fab-layers")
    arguments += ["--precision", str(options.GetGerberPrecision())]
    folder = tempfile.mkdtemp(prefix="pcbnew-plot-")
    try:
        arguments += ["--output", folder, source]
        result = subprocess.run(arguments, capture_output=True, text=True)
        produced = [entry for entry in os.listdir(folder) if entry.endswith(".gbr")]
        if result.returncode != 0 or len(produced) != 1:
            raise RuntimeError(f"gerber export failed ({result.returncode}): {result.stderr.strip() or result.stdout.strip()}")
        shutil.move(os.path.join(folder, produced[0]), target)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def _plot_vector_layers(board, options, layers, target, color_mode):
    kind = VECTOR_FORMATS[options.GetFormat()]
    names = []
    for layer in dict.fromkeys(layers):
        name = canonical_layer_name(layer)
        if not name:
            raise ValueError(f"no plot layer {layer}")
        names.append(name)
    arguments = [_program(), "pcb", "export", kind, "--mode-single", "--layers", ",".join(names)]
    arguments += ["--drill-shape-opt", str(options.GetDrillMarksType())]
    if kind == "svg" and not (options.GetPlotReference() and options.GetPlotValue()):
        raise NotImplementedError("SVG plots of the Kelvin package keep the reference and value texts: the SVG export command has no option to leave them out")
    if not options.GetPlotReference():
        arguments.append("--exclude-refdes")
    if not options.GetPlotValue():
        arguments.append("--exclude-value")
    if options.GetSketchPadsOnFabLayers():
        arguments.append("--sketch-pads-on-fab-layers")
    if options.GetHideDNPFPsOnFabLayers():
        arguments.append("--hide-DNP-footprints-on-fab-layers")
    if options.GetSketchDNPFPsOnFabLayers():
        arguments.append("--sketch-DNP-footprints-on-fab-layers")
    if options.GetCrossoutDNPFPsOnFabLayers():
        arguments.append("--crossout-DNP-footprints-on-fab-layers")
    if options.GetSubtractMaskFromSilk():
        arguments.append("--subtract-soldermask")
    scale = 0.0 if options.GetAutoScale() else options.GetScale()
    if scale != 1.0:
        arguments += ["--scale", str(scale)]
    if kind == "svg":
        if not options.GetPlotFrameRef():
            arguments.append("--exclude-drawing-sheet")
        if options.GetSvgFitPagetoBoard():
            arguments.append("--fit-page-to-board")
    elif options.GetPlotFrameRef():
        arguments.append("--include-border-title")
    if kind == "dxf":
        arguments += ["--output-units", "in" if options.GetDXFPlotUnits() == C.DXF_UNITS_INCH else "mm"]
        if options.GetDXFPlotPolygonMode():
            arguments.append("--use-contours")
        if options.GetUseAuxOrigin():
            arguments.append("--use-drill-origin")
    else:
        if options.GetMirror():
            arguments.append("--mirror")
        if options.GetNegative():
            arguments.append("--negative")
        if not color_mode:
            arguments.append("--black-and-white")
    if kind == "ps":
        arguments += ["-D", "LAYER=1"]
        if options.GetA4Output():
            arguments.append("--force-a4")
        if options.GetWidthAdjust():
            arguments += ["--track-width-correction", str(options.GetWidthAdjust() / 1e6)]
        if options.GetFineScaleAdjustX() != 1.0:
            arguments += ["--x-scale-factor", str(options.GetFineScaleAdjustX())]
        if options.GetFineScaleAdjustY() != 1.0:
            arguments += ["--y-scale-factor", str(options.GetFineScaleAdjustY())]
    folder = tempfile.mkdtemp(prefix="pcbnew-plot-")
    try:
        produced = os.path.join(folder, os.path.basename(target))
        arguments += ["--output", produced, board._export_path()]
        result = subprocess.run(arguments, capture_output=True, text=True)
        if result.returncode != 0 or not os.path.isfile(produced):
            raise RuntimeError(f"{kind} export failed ({result.returncode}): {result.stderr.strip() or result.stdout.strip()}")
        shutil.move(produced, target)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
