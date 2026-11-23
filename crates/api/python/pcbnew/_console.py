import code
import sys

PROMPT_MARK = "\x01"


def _prompt(more):
    print(PROMPT_MARK + ("... " if more else ">>> "), flush=True)


def main():
    import pcbnew

    namespace = {"__name__": "__console__", "pcbnew": pcbnew}
    exec("from pcbnew import *", namespace)
    try:
        namespace["board"] = pcbnew.GetBoard()
    except Exception as error:
        print(f"The open board is not reachable: {error}")
    sys.stderr = sys.stdout
    console = code.InteractiveConsole(namespace)
    print(f"Python {sys.version.split()[0]} with the pcbnew package of Kelvin. The open board is `board`.")
    _prompt(False)
    for line in sys.stdin:
        _prompt(console.push(line.rstrip("\r\n")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
