import os
import shutil
import subprocess
import tempfile

from . import _constants as C
from ._geometry import VECTOR2I
from ._plotter import _program

MAP_FORMATS = {
    C.PLOT_FORMAT_PDF: "pdf",
    C.PLOT_FORMAT_POST: "ps",
    C.PLOT_FORMAT_DXF: "dxf",
    C.PLOT_FORMAT_SVG: "svg",
    C.PLOT_FORMAT_GERBER: "gerberx2",
}
ZEROS_FORMATS = {0: "decimal", 1: "suppressleading", 2: "suppresstrailing", 3: "keep"}


class GENDRILL_WRITER_BASE:
    DECIMAL_FORMAT = 0
    SUPPRESS_LEADING = 1
    SUPPRESS_TRAILING = 2
    KEEP_ZEROS = 3
    PTH_FILE = 0
    NPTH_FILE = 1
    MIXED_FILE = 2

    _drill_extension = "drl"
    _format = "excellon"

    def __init__(self, board):
        self._board = board
        self._offset = VECTOR2I(0, 0)
        self._merge = False
        self._map_format = C.PLOT_FORMAT_PDF
        self._page_info = None

    def SetMergeOption(self, merge):
        self._merge = bool(merge)

    def SetPageInfo(self, page_info):
        self._page_info = page_info

    def SetMapFileFormat(self, map_format):
        self._map_format = int(map_format)

    def GetDrillFileExt(self):
        return self._drill_extension

    def GetOffset(self):
        return self._offset

    def _arguments(self, generate_map):
        arguments = ["--format", self._format]
        aux = self._board.GetDesignSettings().GetAuxOrigin()
        if self._offset.x == 0 and self._offset.y == 0:
            arguments += ["--drill-origin", "absolute"]
        elif self._offset.x == aux.x and self._offset.y == aux.y:
            arguments += ["--drill-origin", "plot"]
        else:
            raise NotImplementedError("drill offsets other than zero and the auxiliary origin are not available in the Kelvin package")
        if generate_map:
            arguments += ["--generate-map", "--map-format", MAP_FORMATS[self._map_format]]
        return arguments

    def _run(self, arguments, target_directory, drill_files, map_files, report_target=None):
        source = self._board._export_path()
        folder = tempfile.mkdtemp(prefix="pcbnew-drill-")
        try:
            command = [_program(), "pcb", "export", "drill"] + arguments + ["--output", folder, source]
            result = subprocess.run(command, capture_output=True, text=True)
            if result.returncode != 0:
                raise RuntimeError(f"drill export failed ({result.returncode}): {result.stderr.strip() or result.stdout.strip()}")
            os.makedirs(target_directory, exist_ok=True)
            for name in sorted(os.listdir(folder)):
                is_map = "_map" in name
                if (is_map and map_files) or (not is_map and drill_files):
                    shutil.copyfile(os.path.join(folder, name), os.path.join(target_directory, name))
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        return True

    def CreateMapFilesSet(self, plot_directory, reporter=None):
        return self._run(self._arguments(True), plot_directory, False, True)

    def GenDrillReportFile(self, full_file_name, reporter=None):
        source = self._board._export_path()
        folder = tempfile.mkdtemp(prefix="pcbnew-drill-")
        try:
            command = [_program(), "pcb", "export", "drill"] + self._arguments(False) + ["--generate-report", "--report-path", full_file_name, "--output", folder, source]
            result = subprocess.run(command, capture_output=True, text=True)
            return result.returncode == 0
        finally:
            shutil.rmtree(folder, ignore_errors=True)


class EXCELLON_WRITER(GENDRILL_WRITER_BASE):
    def __init__(self, board):
        super().__init__(board)
        self._mirror = False
        self._minimal_header = False
        self._metric = True
        self._zeros = GENDRILL_WRITER_BASE.DECIMAL_FORMAT
        self._route_oval = True

    def SetRouteModeForOvalHoles(self, use_route_mode):
        self._route_oval = bool(use_route_mode)

    def SetFormat(self, metric, zeros_format=GENDRILL_WRITER_BASE.DECIMAL_FORMAT, left_digits=0, right_digits=0):
        self._metric = bool(metric)
        self._zeros = int(zeros_format)

    def SetOptions(self, mirror, minimal_header, offset, merge_pth_npth):
        self._mirror = bool(mirror)
        self._offset = VECTOR2I(offset.x, offset.y)
        self._minimal_header = bool(minimal_header)
        self._merge = bool(merge_pth_npth)

    def _arguments(self, generate_map):
        arguments = super()._arguments(generate_map)
        arguments += ["--excellon-units", "mm" if self._metric else "in"]
        arguments += ["--excellon-zeros-format", ZEROS_FORMATS[self._zeros]]
        arguments += ["--excellon-oval-format", "route" if self._route_oval else "alternate"]
        if self._mirror:
            arguments.append("--excellon-mirror-y")
        if self._minimal_header:
            arguments.append("--excellon-min-header")
        if not self._merge:
            arguments.append("--excellon-separate-th")
        return arguments

    def CreateDrillandMapFilesSet(self, plot_directory, generate_drill, generate_map, reporter=None):
        return self._run(self._arguments(generate_map), plot_directory, generate_drill, generate_map)


class GERBER_WRITER(GENDRILL_WRITER_BASE):
    _drill_extension = "gbr"
    _format = "gerber"

    def __init__(self, board):
        super().__init__(board)
        self._precision = None

    def SetFormat(self, right_digits=6):
        self._precision = int(right_digits)

    def SetOptions(self, offset):
        self._offset = VECTOR2I(offset.x, offset.y)
        self._merge = False

    def _arguments(self, generate_map):
        if self._precision is None:
            raise NotImplementedError("GERBER_WRITER without SetFormat uses 4.4 coordinates, which the Kelvin package does not write; call SetFormat(5) or SetFormat(6)")
        return super()._arguments(generate_map) + ["--gerber-precision", str(self._precision)]

    def CreateDrillandMapFilesSet(self, plot_directory, generate_drill, generate_map, generate_tenting, reporter=None):
        arguments = self._arguments(generate_map)
        if generate_tenting:
            arguments.append("--generate-tenting")
        return self._run(arguments, plot_directory, generate_drill, generate_map)


class IPC356D_WRITER:
    def __init__(self, board):
        self._board = board

    def Write(self, full_file_name):
        source = self._board._export_path()
        command = [_program(), "pcb", "export", "ipcd356", "--output", full_file_name, source]
        result = subprocess.run(command, capture_output=True, text=True)
        if result.returncode != 0:
            raise RuntimeError(f"IPC-D-356 export failed ({result.returncode}): {result.stderr.strip() or result.stdout.strip()}")
        return True
