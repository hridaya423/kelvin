import atexit
import os
import shutil
import subprocess
import tempfile

from kipy import KiCad
from kipy.proto.board import board_types_pb2
from kipy.proto.common.commands import base_commands_pb2, editor_commands_pb2
from kipy.proto.common.types import KiCadObjectType as KOT
from kipy.proto.common.types import base_types_pb2

from . import _table_proto  # noqa: E402

ITEM_MESSAGES = {
    "kiapi.board.types.Track": board_types_pb2.Track,
    "kiapi.board.types.Arc": board_types_pb2.Arc,
    "kiapi.board.types.Via": board_types_pb2.Via,
    "kiapi.board.types.Pad": board_types_pb2.Pad,
    "kiapi.board.types.FootprintInstance": board_types_pb2.FootprintInstance,
    "kiapi.board.types.Field": board_types_pb2.Field,
    "kiapi.board.types.BoardGraphicShape": board_types_pb2.BoardGraphicShape,
    "kiapi.board.types.BoardText": board_types_pb2.BoardText,
    "kiapi.board.types.BoardTextBox": board_types_pb2.BoardTextBox,
    "kiapi.board.types.Zone": board_types_pb2.Zone,
    "kiapi.board.types.Group": board_types_pb2.Group,
    "kiapi.board.types.Dimension": board_types_pb2.Dimension,
    "kiapi.board.types.Barcode": board_types_pb2.Barcode,
    "kiapi.board.types.ReferenceImage": board_types_pb2.ReferenceImage,
    "kiapi.board.types.Table": _table_proto.Table,
}
from ._kelvin import KelvinTarget  # noqa: E402

ITEM_MESSAGES["kiapi.board.commands.KelvinTarget"] = KelvinTarget
MESSAGE_TYPE_URL = {message: name for name, message in ITEM_MESSAGES.items()}
DIMENSION_UNIT_OF_EDA_UNITS = {0: board_types_pb2.DU_INCHES, 5: board_types_pb2.DU_MILS, 1: board_types_pb2.DU_MILLIMETERS}

_servers = []
_folders = []


def _stop_servers():
    for process in _servers:
        if process.poll() is None:
            process.terminate()
    for folder in _folders:
        shutil.rmtree(folder, ignore_errors=True)


atexit.register(_stop_servers)


def _header_field(tag, payload):
    size, prefix = len(payload), bytearray()
    while size >= 0x80:
        prefix.append((size & 0x7F) | 0x80)
        size >>= 7
    prefix.append(size)
    return bytes([tag]) + bytes(prefix) + payload


class Session:
    def __init__(self, kicad, board, process=None):
        self.kicad = kicad
        self.board = board
        self.client = board._kicad
        self.document = board._doc
        self.process = process
        self.selection = None
        self.filename = ""

    @staticmethod
    def attach():
        kicad = KiCad(timeout_ms=int(os.environ.get("KELVIN_API_TIMEOUT_MS", "120000")))
        board = kicad.get_board()
        session = Session(kicad, board)
        document = board._doc
        session.filename = os.path.join(document.project.path, document.board_filename)
        return session

    @staticmethod
    def serve(filename):
        binary = os.environ.get("KELVIN_BINARY")
        if not binary:
            raise RuntimeError("LoadBoard needs the Kelvin program: set KELVIN_BINARY, or run inside a plugin with KICAD_API_SOCKET")
        socket_folder = tempfile.mkdtemp(prefix="pcbnew-")
        _folders.append(socket_folder)
        process = subprocess.Popen(
            [binary, "api", "serve", filename, "--keep-nets", "--socket", os.path.join(socket_folder, "api.sock")],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        values = {}
        for _ in range(2):
            line = process.stdout.readline().strip()
            name, _, value = line.partition("=")
            values[name] = value
        if "KICAD_API_SOCKET" not in values:
            process.kill()
            raise RuntimeError("kelvin api serve did not print its socket")
        _servers.append(process)
        kicad = KiCad(
            socket_path=values["KICAD_API_SOCKET"],
            kicad_token=values.get("KICAD_API_TOKEN"),
            timeout_ms=int(os.environ.get("KELVIN_API_TIMEOUT_MS", "120000")),
        )
        session = Session(kicad, kicad.get_board(), process)
        session.filename = filename
        return session

    def close(self):
        if self.process is not None and self.process.poll() is None:
            self.process.terminate()

    def send(self, command, response_type):
        if hasattr(command, "header"):
            command.header.document.CopyFrom(self.document)
        return self.client.send(command, response_type)

    @staticmethod
    def unpack(packed):
        message_class = ITEM_MESSAGES.get(packed.type_url.rsplit("/", 1)[-1])
        if message_class is None:
            return None
        message = message_class()
        packed.Unpack(message)
        return message

    def get_items(self, kinds):
        command = editor_commands_pb2.GetItems()
        command.types.extend(kinds)
        response = self.send(command, editor_commands_pb2.GetItemsResponse)
        return [message for message in map(self.unpack, response.items) if message is not None]

    def selected_ids(self):
        if self.process is not None:
            return set()
        response = self.send(editor_commands_pb2.GetSelection(), editor_commands_pb2.SelectionResponse)
        return {message.id.value for message in map(self.unpack, response.items) if message is not None}

    def change_selection(self, added, removed):
        for ids, message in ((added, editor_commands_pb2.AddToSelection), (removed, editor_commands_pb2.RemoveFromSelection)):
            if ids:
                command = message()
                command.items.extend(base_types_pb2.KIID(value=value) for value in sorted(ids))
                self.send(command, editor_commands_pb2.SelectionResponse)
        self.selection = (self.selection | added) - removed

    def bounding_boxes(self, ids, mode):
        command = editor_commands_pb2.GetBoundingBox()
        command.items.extend(ids)
        command.mode = mode
        response = self.send(command, editor_commands_pb2.GetBoundingBoxResponse)
        return {kiid.value: box for kiid, box in zip(response.items, response.boxes)}

    def text_shapes(self, text):
        command = base_commands_pb2.GetTextAsShapes()
        command.text.add().text.CopyFrom(text)
        response = self.client.send(command, base_commands_pb2.GetTextAsShapesResponse)
        return response.text_with_shapes[0].shapes

    def net_classes(self, net_names):
        from kipy.proto.board import board_commands_pb2 as board_commands
        from kipy.proto.common.types import base_types_pb2

        command = board_commands.GetNetClassForNets()
        for name in net_names:
            command.net.add().name = name
        response = self.client.send(command, board_commands.NetClassForNetsResponse)
        return dict(response.classes.items())

    def all_net_classes(self):
        from kipy.proto.common.commands import project_commands_pb2

        response = self.client.send(project_commands_pb2.GetNetClasses(), project_commands_pb2.NetClassesResponse)
        return list(response.net_classes)

    def move_items(self, ids, dx, dy):
        from ._kelvin import KelvinMoveItems, KelvinMoveItemsResponse

        command = KelvinMoveItems()
        for kiid in ids:
            command.items.add().value = kiid
        command.delta.x_nm, command.delta.y_nm = dx, dy
        return self.send(command, KelvinMoveItemsResponse)

    def rotate_items(self, ids, center, degrees, set_orientation=False):
        from ._kelvin import KelvinMoveItemsResponse, KelvinRotateItems

        command = KelvinRotateItems()
        for kiid in ids:
            command.items.add().value = kiid
        command.center.x_nm, command.center.y_nm = center
        command.angle.value_degrees = degrees
        command.set_orientation = set_orientation
        return self.send(command, KelvinMoveItemsResponse)

    def merge_primitives(self, pad_id, layer, error_outside):
        from ._kelvin import KelvinMergePrimitives, KelvinMergePrimitivesResponse

        command = KelvinMergePrimitives()
        command.pad.value = pad_id
        command.layer = layer
        command.error_outside = error_outside
        return self.send(command, KelvinMergePrimitivesResponse).merged

    def query(self, name, **arguments):
        import json

        from ._kelvin import KelvinQuery, KelvinQueryResponse

        command = KelvinQuery()
        command.name = name
        command.arguments = json.dumps(arguments)
        return json.loads(self.send(command, KelvinQueryResponse).result)

    def arc_centers(self):
        from ._kelvin import KelvinArcCentersResponse, KelvinGetArcCenters

        response = self.send(KelvinGetArcCenters(), KelvinArcCentersResponse)
        return {arc.id.value: (arc.center.x_nm, arc.center.y_nm) for arc in response.arcs}

    def flip_items(self, ids, left_right):
        from kipy.proto.board import board_commands_pb2

        command = board_commands_pb2.FlipItems()
        command.items.extend(ids)
        command.direction = (
            board_commands_pb2.BoardFlipDirection.BFD_LEFT_RIGHT
            if left_right
            else board_commands_pb2.BoardFlipDirection.BFD_TOP_BOTTOM
        )
        return self.send(command, board_commands_pb2.FlipItemsResponse)

    def refill_zones(self):
        from kipy.proto.board import board_commands_pb2

        from google.protobuf.empty_pb2 import Empty

        command = board_commands_pb2.RefillZones()
        command.board.CopyFrom(self.document)
        self.client.send(command, Empty)

    def fill_zones(self, zone_ids):
        from google.protobuf.empty_pb2 import Empty

        from ._kelvin import KelvinFillZones

        command = KelvinFillZones()
        for zone_id in zone_ids:
            command.zones.add().value = zone_id
        self.send(command, Empty)

    def set_item_settings(self, item_id, text_box=None, dimension_units=None):
        from google.protobuf.empty_pb2 import Empty

        from ._kelvin import KelvinSetItemSettings

        command = KelvinSetItemSettings()
        command.item.value = item_id
        if text_box is not None:
            command.text_box.border_enabled = text_box["border"]
            command.text_box.border_width.value_nm = text_box["width"]
            for field, value in zip(("margin_left", "margin_top", "margin_right", "margin_bottom"), text_box["margins"]):
                getattr(command.text_box, field).value_nm = value
        if dimension_units is not None:
            command.dimension_units = DIMENSION_UNIT_OF_EDA_UNITS.get(dimension_units, board_types_pb2.DU_UNKNOWN)
        self.send(command, Empty)

    def command(self, name, **arguments):
        import json

        from google.protobuf.empty_pb2 import Empty

        from ._kelvin import KelvinCommand

        command = KelvinCommand()
        command.name = name
        command.arguments = json.dumps(arguments)
        self.send(command, Empty)

    def export_specctra_dsn(self, path):
        from ._kelvin import KelvinExportSpecctraDsn, KelvinSpecctraDsnResponse

        command = KelvinExportSpecctraDsn()
        command.path = path
        return self.send(command, KelvinSpecctraDsnResponse).text

    def import_specctra_session(self, text):
        from google.protobuf.empty_pb2 import Empty

        from ._kelvin import KelvinImportSpecctraSession

        command = KelvinImportSpecctraSession()
        command.text = text
        self.send(command, Empty)

    def update_items(self, messages):
        self._commit(editor_commands_pb2.UpdateItems, editor_commands_pb2.UpdateItemsResponse, messages)

    def create_items(self, messages):
        return self._commit(editor_commands_pb2.CreateItems, editor_commands_pb2.CreateItemsResponse, messages)

    def delete_items(self, ids):
        if not ids:
            return
        command = editor_commands_pb2.DeleteItems()
        command.item_ids.extend(ids)
        self.send(command, editor_commands_pb2.DeleteItemsResponse)

    # BeginCommit.header (field 1) and EndCommit.header (field 4) exist since KiCad 10.0.7; kipy 0.8.0 lacks them.
    def _commit(self, command_type, response_type, messages):
        if not messages:
            return None
        header = base_types_pb2.ItemHeader()
        header.document.CopyFrom(self.document)
        header_bytes = header.SerializeToString()
        begin = editor_commands_pb2.BeginCommit()
        begin.MergeFromString(_header_field(0x0A, header_bytes))
        commit = self.client.send(begin, editor_commands_pb2.BeginCommitResponse)
        command = command_type()
        for message in messages:
            command.items.add().Pack(message)
        end = editor_commands_pb2.EndCommit()
        end.id.CopyFrom(commit.id)
        end.MergeFromString(_header_field(0x22, header_bytes))
        try:
            response = self.send(command, response_type)
        except Exception:
            end.action = editor_commands_pb2.CommitAction.CMA_DROP
            self.client.send(end, editor_commands_pb2.EndCommitResponse)
            raise
        end.action = editor_commands_pb2.CommitAction.CMA_COMMIT
        self.client.send(end, editor_commands_pb2.EndCommitResponse)
        return response

    def set_title_block(self, title_block):
        command = editor_commands_pb2.SetTitleBlockInfo()
        command.document.CopyFrom(self.document)
        info = command.title_block
        info.title = title_block.GetTitle()
        info.date = title_block.GetDate()
        info.revision = title_block.GetRevision()
        info.company = title_block.GetCompany()
        for index in range(9):
            setattr(info, f"comment{index + 1}", title_block.GetComment(index))
        from google.protobuf.empty_pb2 import Empty

        self.client.send(command, Empty)

    def save(self):
        self.board.save()

    def save_as(self, filename):
        self.board.save_as(filename, overwrite=True, include_project=False)
