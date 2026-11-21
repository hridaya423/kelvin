import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PACKAGE_PATH = os.path.normpath(os.path.join(HERE, "..", "..", "..", "crates", "api", "python"))
CALLS = os.path.join(HERE, "calls.py")
MISSING_ERRORS = ("AttributeError", "NotImplementedError")
RUN_LIMIT = int(os.environ.get("KELVIN_PCBNEW_LIMIT", "400"))
CALLS_HASH = hashlib.sha256(open(CALLS, "rb").read()).hexdigest()[:12]


def copy_project(board, destination):
    os.makedirs(destination, exist_ok=True)
    folder, name = os.path.split(board)
    stem = os.path.splitext(name)[0]
    for extension in ("kicad_pcb", "kicad_pro", "kicad_dru", "kicad_prl"):
        source = os.path.join(folder, f"{stem}.{extension}")
        if os.path.isfile(source):
            target = os.path.join(destination, os.path.basename(source))
            shutil.copyfile(source, target)
            os.chmod(target, 0o666)
    return os.path.join(destination, name)


def stop_tree(process):
    if os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(process.pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    else:
        process.kill()


def run_calls(command, environment, log_path):
    with open(log_path, "w", encoding="utf-8") as log:
        process = subprocess.Popen(command, env=environment, stdout=subprocess.PIPE, stderr=log, text=True, encoding="utf-8")
        try:
            output, _ = process.communicate(timeout=RUN_LIMIT)
            return output, None
        except subprocess.TimeoutExpired:
            stop_tree(process)
            output, _ = process.communicate()
            return output or "", f"timeout after {RUN_LIMIT} s"


last_begin = [None]


def parse(output):
    calls = {}
    order = []
    for line in output.splitlines():
        if not line.startswith("{"):
            continue
        record = json.loads(line)
        if "begin" in record:
            last_begin[0] = record["begin"]
            continue
        calls[record["call"]] = record
        order.append(record["call"])
    return calls, order


def classify(oracle, kelvin):
    if kelvin is None:
        return "missing", "the call did not run"
    if oracle["ok"] and kelvin["ok"]:
        return ("equal", "") if oracle["value"] == kelvin["value"] else ("different", f"oracle {json.dumps(oracle['value'])[:300]} | kelvin {json.dumps(kelvin['value'])[:300]}")
    if oracle["ok"] and not kelvin["ok"]:
        if kelvin["error"] in MISSING_ERRORS:
            return "missing", kelvin["error"]
        return "different", f"oracle {json.dumps(oracle['value'])[:300]} | kelvin raised {kelvin['error']}"
    if not oracle["ok"] and not kelvin["ok"]:
        return ("equal", "") if oracle["error"] == kelvin["error"] else ("different", f"oracle raised {oracle['error']} | kelvin raised {kelvin['error']}")
    return "different", f"oracle raised {oracle['error']} | kelvin {json.dumps(kelvin['value'])[:300]}"


def main():
    if len(sys.argv) < 4:
        print("usage: compare.py <kelvin program> <KiCad python wrapper> <board.kicad_pcb>...")
        return 2
    kelvin, wrapper, boards = sys.argv[1], sys.argv[2], sys.argv[3:]
    work = tempfile.mkdtemp(prefix="pcbnew-compare-", dir=os.environ.get("TMP"))
    totals = {"calls": 0, "equal": 0, "different": 0, "missing": 0}
    only_kelvin = os.environ.get("KELVIN_PCBNEW_ONLY_KELVIN") == "1"
    for board in boards:
        stem = os.path.splitext(os.path.basename(board))[0]
        oracle_board = copy_project(board, os.path.join(work, "oracle", stem))
        kelvin_board = copy_project(board, os.path.join(work, "kelvin", stem))
        oracle_cache = os.environ.get("KELVIN_PCBNEW_ORACLE_CACHE")
        cache_file = os.path.join(oracle_cache, f"{stem}-{CALLS_HASH}.jsonl") if oracle_cache else None
        if cache_file and os.path.isfile(cache_file):
            oracle_output, oracle_problem = open(cache_file, encoding="utf-8").read(), None
        else:
            oracle_output, oracle_problem = run_calls([wrapper, "-I", CALLS, oracle_board], dict(os.environ), os.path.join(work, f"{stem}-oracle.log"))
            if cache_file and oracle_problem is None:
                os.makedirs(oracle_cache, exist_ok=True)
                open(cache_file, "w", encoding="utf-8").write(oracle_output)
        environment = dict(os.environ, KELVIN_BINARY=kelvin, KELVIN_PCBNEW_PATH=PACKAGE_PATH)
        kelvin_output, kelvin_problem = run_calls([sys.executable, "-I", CALLS, kelvin_board], environment, os.path.join(work, f"{stem}-kelvin.log"))
        oracle_calls, oracle_order = parse(oracle_output)
        oracle_last = last_begin[0]
        kelvin_calls, _ = parse(kelvin_output)
        if oracle_problem:
            print(f"{stem}: oracle: {oracle_problem}; the last call that started: {oracle_last}")
        if kelvin_problem:
            print(f"{stem}: kelvin: {kelvin_problem}")
        if not oracle_calls:
            print(f"{stem}: the oracle gave no calls; see {os.path.join(work, stem + '-oracle.log')}")
            totals["calls"] += 1
            totals["missing"] += 1
            continue
        for name in oracle_order:
            state, detail = classify(oracle_calls[name], kelvin_calls.get(name))
            totals["calls"] += 1
            totals[state] += 1
            if state != "equal":
                print(f"{state}: {stem}: {name}: {detail}")
    print(f"pcbnew-compare: {totals['calls']} calls, {totals['equal']} equal, {totals['different']} different, {totals['missing']} missing")
    shutil.rmtree(work, ignore_errors=True)
    return 0 if totals["different"] == 0 and totals["missing"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
