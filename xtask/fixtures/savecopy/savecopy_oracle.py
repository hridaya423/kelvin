import json
import os
import subprocess
import sys
import time

from kipy import KiCad


def connect(socket, token, seconds):
    deadline = time.time() + seconds
    last = None
    while time.time() < deadline:
        try:
            kicad = KiCad(socket_path=socket, kicad_token=token, timeout_ms=5000)
            return kicad, kicad.get_board()
        except Exception as error:
            last = error
            time.sleep(2)
    raise SystemExit(f"no board after {seconds} s: {last}")


def run_kicad(pcbnew, board, copy):
    process = subprocess.Popen([pcbnew, board], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    print(f"pcbnew process id {process.pid}", flush=True)
    try:
        _, document = connect(None, None, 240)
        time.sleep(5)
        document.save_as(copy, overwrite=True, include_project=True)
    finally:
        subprocess.run(["taskkill", "/PID", str(process.pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            process.wait(30)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def run_kelvin(kelvin, board, copy, work):
    socket_file = os.path.join(work, "kelvin.sock").replace("\\", "/")
    process = subprocess.Popen([kelvin, "api", "serve", board, "--socket", socket_file], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    try:
        values = {}
        for _ in range(2):
            name, _, value = process.stdout.readline().strip().partition("=")
            values[name] = value
        _, document = connect(values["KICAD_API_SOCKET"], values["KICAD_API_TOKEN"], 60)
        document.save_as(copy, overwrite=True, include_project=True)
    finally:
        process.kill()
        process.wait()


def enable_api(config):
    path = os.path.join(config, "10.0", "kicad_common.json")
    with open(path, encoding="utf8") as file:
        settings = json.load(file)
    settings.setdefault("api", {})["enable_server"] = True
    with open(path, "w", encoding="utf8", newline="\n") as file:
        json.dump(settings, file, indent=2)
        file.write("\n")


def main():
    if sys.argv[1] == "config":
        enable_api(sys.argv[2])
        return
    mode, program, board, copy, work = sys.argv[1:6]
    if mode == "kicad":
        run_kicad(program, board, copy)
    else:
        run_kelvin(program, board, copy, work)
    for suffix in ("kicad_pcb", "kicad_pro", "kicad_prl", "kicad_dru"):
        path = os.path.splitext(copy)[0] + "." + suffix
        print(f"{suffix}: {'written' if os.path.exists(path) else 'absent'}")


main()
