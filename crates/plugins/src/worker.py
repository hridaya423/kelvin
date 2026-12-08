import os
import sys

CACHES = ()
if getattr(sys, "pycache_prefix", None) and sys.implementation.cache_tag:
    tagged = os.path.join(sys.pycache_prefix, sys.implementation.cache_tag)
    CACHES = (sys.pycache_prefix, tagged)
    sys.pycache_prefix = os.environ["PYTHONPYCACHEPREFIX"] = tagged

import importlib.util
import io
import json
import shutil
import struct
import traceback

LIMIT = 64 * 1024 * 1024

to_host = os.fdopen(os.dup(1), "wb")
from_host = os.fdopen(os.dup(0), "rb")
os.dup2(2, 1)
sys.stdin = open(os.devnull)


def plain(value):
    if isinstance(value, (set, tuple, frozenset)):
        return list(value)
    if hasattr(value, "tolist"):
        return value.tolist()
    if hasattr(value, "item"):
        return value.item()
    raise TypeError(f"a {type(value).__name__} is not plain data")


def send(message):
    data = json.dumps(message, default=plain, allow_nan=False).encode()
    if len(data) > LIMIT:
        raise ValueError(f"a message of {len(data)} bytes is above the limit of {LIMIT}")
    to_host.write(struct.pack(">I", len(data)) + data)
    to_host.flush()


def receive():
    header = from_host.read(4)
    if len(header) < 4:
        os._exit(0)
    return json.loads(from_host.read(struct.unpack(">I", header)[0]))


class Log(io.TextIOBase):
    def __init__(self):
        self.pending = ""

    def write(self, text):
        *lines, self.pending = (self.pending + text).split("\n")
        for line in lines:
            send({"log": line[:2000]})
        return len(text)

    def finish(self):
        if self.pending:
            send({"log": self.pending[:2000]})
            self.pending = ""


class KelvinError(Exception):
    def __init__(self, failure):
        self.error = failure.get("error", "")
        self.target = failure.get("target", "")
        self.cause = failure.get("cause", "")
        self.hint = failure.get("hint", "")
        target = f" ({self.target})" if self.target else ""
        super().__init__(f"{self.error}{target}: {self.cause}")


def mm(value):
    return round(value * 1_000_000)


def mil(value):
    return round(value * 25_400)


def to_mm(value):
    return value / 1_000_000


def to_mil(value):
    return value / 25_400


class Drc:
    def __init__(self, call):
        self._call = call

    def __call__(self, **options):
        return self._call("report", {"check": "drc", "options": options})

    def local(self, **options):
        return self._call("drc_local", options)


class Board:
    def __init__(self, call):
        self._call = call

    def outline(self):
        return self._call("outline")

    def zones_at(self, points):
        return self._call("zones_at", {"points": points})

    def stitch_plan(self, **options):
        return self._call("stitch_plan", options)

    def pours(self, net):
        return self._call("pours", {"net": net})


class Export:
    def __init__(self, call):
        self._call = call

    def fab(self, **options):
        return self._call("export_fab", options)

    def ibom(self, **options):
        return self._call("export_ibom", options)

    def model(self, **options):
        return self._call("export_model", options)

    def render3d(self, **options):
        return self._call("export_render3d", options)


class Blender:
    def __init__(self, call):
        self._call = call

    def open(self, **options):
        return self._call("blender_open", options)


class Parts:
    def __init__(self, call):
        self._call = call

    def search(self, query, limit=None):
        args = {"query": query} if limit is None else {"query": query, "limit": limit}
        return self._call("query", {"name": "part.search", "args": args})

    def import_(self, **options):
        return self._call("part_import", options)

    def datasheet(self, **options):
        return self._call("datasheet", options)

    def create(self, **options):
        return self._call("part_create", options)


class Panel:
    def __init__(self, call):
        self._call = call

    def plan(self, **options):
        return self._call("panel_plan", options)

    def write(self, **options):
        return self._call("panel_write", options)


class Kelvin:
    KelvinError = KelvinError
    mm = staticmethod(mm)
    mil = staticmethod(mil)
    to_mm = staticmethod(to_mm)
    to_mil = staticmethod(to_mil)

    def __init__(self):
        self.board = Board(self._call)
        self.export = Export(self._call)
        self.blender = Blender(self._call)
        self.parts = Parts(self._call)
        self.panel = Panel(self._call)
        self.drc = Drc(self._call)

    def _call(self, op, args=None):
        send({"call": op, "args": args or {}})
        reply = receive()
        if "err" in reply:
            raise KelvinError(reply["err"])
        return reply["ok"]

    def query(self, name, args=None, **named):
        return self._call("query", {"name": name, "args": {**(args or {}), **named}})

    def apply(self, calls, args=None, preview=False):
        if isinstance(calls, str):
            calls = [{"command": calls, "args": args or {}}]
        elif isinstance(calls, dict):
            calls = [calls]
        return self._call("apply", {"calls": list(calls), "preview": preview})

    def attempt(self, body):
        mark = self._call("mark")
        try:
            value = body()
        except KelvinError as error:
            self._call("rewind", {"mark": mark})
            return {"ok": False, "error": error}
        except BaseException:
            self._call("rewind", {"mark": mark})
            raise
        if value is False:
            self._call("rewind", {"mark": mark})
            return {"ok": False, "value": value}
        self._call("release", {"mark": mark})
        return {"ok": True, "value": value}

    def summary(self, of=None):
        return self._call("summary", {} if of is None else {"of": of})

    def find(self, **query):
        return self._call("find", query)

    def near(self, place, **options):
        return self._call("near", {**options, "place": place})

    def documents(self):
        return self.query("summary")["documents"]

    def items(self, **filter):
        return self._call("items", filter)

    def footprints(self, refs=None):
        return self._call("parts", {"kind": "footprint", "refs": refs})

    def symbols(self, refs=None):
        return self._call("parts", {"kind": "symbol", "refs": refs})

    def footprint(self, ref):
        hits = self.footprints(ref)
        if len(hits) != 1:
            raise KelvinError({"error": "bad arguments", "target": "kelvin.footprint", "cause": f"{ref!r} names {len(hits)} footprints"})
        return hits[0]

    def nets(self):
        return self.query("nets")["nets"]

    def layers(self):
        return self.query("layers")

    def pads(self, refs=None):
        return self._call("pads", {"refs": refs})

    def properties(self, id):
        return self._call("properties", {"id": id})

    def erc(self, **options):
        return self._call("report", {"check": "erc", "options": options})

    def selection(self):
        return self._call("selection")

    def plugins(self):
        return self._call("plugins")

    def plugin(self, id, params=None):
        return self._call("plugin", {"id": id, "params": params})

    def commands(self, filter=""):
        return self._call("commands", {"filter": filter})

    def help(self, name):
        return self._call("help", {"name": name})

    def log(self, *values):
        print(*values)


kelvin = Kelvin()


def offline():
    import socket

    def refused(*args, **named):
        target = next((str(arg) for arg in args if isinstance(arg, (tuple, str))), "")
        send({"refused": target})
        raise OSError("network access is off (KELVIN_OFFLINE=1 or a scene run)")

    socket.socket.connect = refused
    socket.socket.connect_ex = refused
    socket.socket.sendto = refused
    socket.create_connection = refused
    socket.getaddrinfo = refused


def forget_cached(directory):
    for folder in {os.path.abspath(directory), os.path.realpath(directory)}:
        if folder[1:2] == ":":
            folder = folder[2:]
        for cache in CACHES:
            mirrored = os.path.join(cache, folder.lstrip(os.sep + (os.altsep or "")))
            if mirrored.startswith(os.path.join(cache, "")):
                shutil.rmtree(mirrored, ignore_errors=True)


def load(directory, entry):
    inside = os.path.join(os.path.realpath(directory), "")
    for name, module in list(sys.modules.items()):
        if os.path.realpath(getattr(module, "__file__", None) or "/").startswith(inside):
            del sys.modules[name]
    forget_cached(directory)
    path = os.path.join(directory, entry)
    spec = importlib.util.spec_from_file_location("kelvin_plugin", path)
    if spec is None:
        raise ImportError(f"{entry} is not a Python file")
    module = importlib.util.module_from_spec(spec)
    module.kelvin = kelvin
    with open(path, "rb") as source:
        exec(compile(source.read(), path, "exec"), module.__dict__)
    return module


def failure(directory, error):
    if isinstance(error, SyntaxError) and error.filename:
        frames = [(error.filename, error.lineno, (error.text or "").strip())]
    else:
        frames = [(frame.filename, frame.lineno, (frame.line or "").strip()) for frame in traceback.extract_tb(error.__traceback__)]
    inside = os.path.join(os.path.realpath(directory), "")
    own = [frame for frame in frames if not frame[0].startswith("<") and os.path.realpath(frame[0]).startswith(inside)]
    place, line = "", ""
    if own:
        path, number, text = own[-1]
        place = f"{os.path.basename(path)}:{number}"
        line = f"\n  at line: {text}" if text else ""
    if isinstance(error, KelvinError):
        target = ", ".join(part for part in (error.target, place) if part)
        return {"error": error.error, "target": target, "cause": error.cause + line, "hint": error.hint}
    hint = "pip install the module for the Python that KELVIN_PYTHON names" if isinstance(error, ModuleNotFoundError) else ""
    if isinstance(error, SystemExit):
        return {"error": "the plugin called exit", "target": place, "cause": f"exit({error.code!r}){line}", "hint": "return a value from run, or raise an exception"}
    message = error.msg if isinstance(error, SyntaxError) else str(error)
    return {"error": type(error).__name__, "target": place, "cause": message + line, "hint": hint}


def main():
    if not CACHES:
        sys.dont_write_bytecode = True
    if os.environ.get("KELVIN_OFFLINE") == "1":
        offline()
    directory = sys.argv[1]
    sys.path.insert(0, directory)
    log = Log()
    sys.stdout = sys.stderr = log
    while True:
        run = receive()["run"]
        try:
            module = load(directory, run["entry"])
            main_function = getattr(module, "run", None)
            if not callable(main_function):
                raise AttributeError(f"{run['entry']} defines no function run(kelvin, params)")
            value = main_function(kelvin, run["params"])
            log.finish()
            send({"done": value})
        except BaseException as error:
            log.finish()
            send({"error": failure(directory, error)})


main()
