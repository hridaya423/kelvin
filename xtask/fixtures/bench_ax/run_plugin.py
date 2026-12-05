import importlib.util
import inspect
import os
import sys

import pcbnew

folder, path = sys.argv[1], sys.argv[2]
board = pcbnew.LoadBoard(path)
pcbnew.GetBoard = lambda: board
pcbnew.Refresh = lambda: None
pcbnew.ActionPlugin.register = lambda self: None
sys.path[:0] = [folder, os.path.dirname(folder)]

modules = []


def load(name, file, package=None):
    spec = importlib.util.spec_from_file_location(name, file, submodule_search_locations=package)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    modules.append(module)


if os.path.exists(os.path.join(folder, "__init__.py")):
    load("bench_plugin", os.path.join(folder, "__init__.py"), [folder])
for name in sorted(os.listdir(folder)):
    if name.endswith(".py") and name != "__init__.py" and not name.startswith("test"):
        load("bench_plugin_" + name[:-3], os.path.join(folder, name))

plugins = {}
for module in modules:
    for _, cls in inspect.getmembers(module, inspect.isclass):
        if issubclass(cls, pcbnew.ActionPlugin) and cls is not pcbnew.ActionPlugin:
            plugins[cls.__qualname__] = cls
if not plugins:
    sys.exit("the plugin folder defines no pcbnew.ActionPlugin")
for cls in plugins.values():
    plugin = cls()
    plugin.defaults()
    plugin.Run()
board.Save(path)
print("ran", sorted(plugins))
