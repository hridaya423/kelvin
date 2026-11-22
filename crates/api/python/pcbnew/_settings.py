import os
import sys

MAJOR_MINOR = "10.0"


def _user_config_path():
    if sys.platform.startswith("win"):
        return os.environ.get("APPDATA") or os.path.join(os.path.expanduser("~"), "AppData", "Roaming")
    if sys.platform == "darwin":
        return os.path.join(os.path.expanduser("~"), "Library", "Preferences")
    return os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config")


class SETTINGS_MANAGER:
    @staticmethod
    def GetUserSettingsPath():
        override = os.environ.get("KICAD_CONFIG_HOME")
        base = override if override else os.path.join(_user_config_path(), "kicad")
        return os.path.normpath(os.path.join(base, MAJOR_MINOR))
