"""Messages of the Kelvin extension of the API (board_commands.proto, KelvinMoveItems and KelvinRotateItems), which kipy does not ship."""

from google.protobuf import descriptor_pb2, descriptor_pool, message_factory
from google.protobuf.any_pb2 import Any  # noqa: F401  (registers google/protobuf/any.proto)
from kipy.proto.common.commands import editor_commands_pb2  # noqa: F401
from kipy.proto.common.types import base_types_pb2  # noqa: F401

_FILE = "kelvin/board_extension.proto"
_PACKAGE = "kiapi.board.commands"
_MESSAGE, _ENUM, _BOOL = (
    descriptor_pb2.FieldDescriptorProto.TYPE_MESSAGE,
    descriptor_pb2.FieldDescriptorProto.TYPE_ENUM,
    descriptor_pb2.FieldDescriptorProto.TYPE_BOOL,
)
_OPTIONAL, _REPEATED = descriptor_pb2.FieldDescriptorProto.LABEL_OPTIONAL, descriptor_pb2.FieldDescriptorProto.LABEL_REPEATED


def _field(message, name, number, kind, type_name, label=_OPTIONAL):
    field = message.field.add()
    field.name, field.number, field.type, field.label = name, number, kind, label
    if type_name:
        field.type_name = type_name


def _build():
    pool = descriptor_pool.Default()
    try:
        pool.FindMessageTypeByName(f"{_PACKAGE}.KelvinMoveItems")
    except KeyError:
        proto = descriptor_pb2.FileDescriptorProto()
        proto.name, proto.package, proto.syntax = _FILE, _PACKAGE, "proto3"
        proto.dependency.extend(
            ["common/types/base_types.proto", "common/commands/editor_commands.proto", "google/protobuf/any.proto"]
        )
        request = proto.message_type.add()
        request.name = "KelvinMoveItems"
        _field(request, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(request, "items", 2, _MESSAGE, ".kiapi.common.types.KIID", _REPEATED)
        _field(request, "delta", 3, _MESSAGE, ".kiapi.common.types.Vector2")
        rotate = proto.message_type.add()
        rotate.name = "KelvinRotateItems"
        _field(rotate, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(rotate, "items", 2, _MESSAGE, ".kiapi.common.types.KIID", _REPEATED)
        _field(rotate, "center", 3, _MESSAGE, ".kiapi.common.types.Vector2")
        _field(rotate, "angle", 4, _MESSAGE, ".kiapi.common.types.Angle")
        _field(rotate, "set_orientation", 5, _BOOL, "")
        result = proto.message_type.add()
        result.name = "KelvinItemMoveResult"
        _field(result, "status", 1, _MESSAGE, ".kiapi.common.commands.ItemStatus")
        _field(result, "item", 2, _MESSAGE, ".google.protobuf.Any")
        response = proto.message_type.add()
        response.name = "KelvinMoveItemsResponse"
        _field(response, "header", 1, _MESSAGE, ".kiapi.common.types.ItemHeader")
        _field(response, "status", 2, _ENUM, ".kiapi.common.types.ItemRequestStatus")
        _field(response, "moved_items", 3, _MESSAGE, f".{_PACKAGE}.KelvinItemMoveResult", _REPEATED)
        pool.Add(proto)
    names = ("KelvinMoveItems", "KelvinMoveItemsResponse", "KelvinRotateItems")
    return [message_factory.GetMessageClass(pool.FindMessageTypeByName(f"{_PACKAGE}.{name}")) for name in names]


KelvinMoveItems, KelvinMoveItemsResponse, KelvinRotateItems = _build()
