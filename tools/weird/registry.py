import zlib

from board import Board, project

CASES = {}


def register(category, name, writer):
    key = (category, name)
    if key in CASES:
        raise ValueError(f"case {category}/{name} is registered twice")
    CASES[key] = writer


def board_case(category, name, copper=2, pro=None, dru=None, classes=(), patterns=()):
    def wrap(fn):
        def writer(folder, seed):
            board = Board(zlib.crc32(f"{seed}/{category}/{name}".encode()), copper)
            fn(board)
            (folder / f"{name}.kicad_pcb").write_text(board.text(), encoding="utf-8", newline="\n")
            (folder / f"{name}.kicad_pro").write_text(project(name, pro, classes, patterns), encoding="utf-8",
                                                      newline="\n")
            if dru is not None:
                (folder / f"{name}.kicad_dru").write_text(dru, encoding="utf-8", newline="\n")
        register(category, name, writer)
        return fn
    return wrap


def file_case(category, name):
    def wrap(fn):
        def writer(folder, seed):
            for filename, content in fn(zlib.crc32(f"{seed}/{category}/{name}".encode()), name).items():
                path = folder / filename
                path.parent.mkdir(parents=True, exist_ok=True)
                if isinstance(content, bytes):
                    path.write_bytes(content)
                else:
                    path.write_text(content, encoding="utf-8", newline="\n")
        register(category, name, writer)
        return fn
    return wrap
