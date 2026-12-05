import collections
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

usage = """edit_corpus.py KELVIN REF_KICAD OUT '{"seeds": [1, 2, 3, 4, 5], "edits": 40, "workers": 3, "timeout": 1800, "heavy_mb": 20}' [BOARD_FILTER]
Runs region_gate.py in edits mode on every .kicad_pcb under REF_KICAD/demos and REF_KICAD/qa/data, each on a copy in OUT/boards.
Boards larger than heavy_mb run one after another beside the others. A run that has a final line is not run again.
Each run audits every scene built from a base against a full one (KELVIN_SCENE_AUDIT), so it takes about twice a plain session."""
if len(sys.argv) < 5:
    raise SystemExit(usage)
kelvin, ref, out, mode = os.path.abspath(sys.argv[1]), sys.argv[2], sys.argv[3], json.loads(sys.argv[4])
pick = re.compile(sys.argv[5]) if len(sys.argv) > 5 else None
gate = os.path.join(os.path.dirname(os.path.abspath(__file__)), "region_gate.py")
seeds, edits, timeout = mode.get("seeds", [1, 2, 3, 4, 5]), mode.get("edits", 40), mode.get("timeout", 1800)
os.makedirs(os.path.join(out, "runs"), exist_ok=True)

boards = []
for top in ("demos", "qa/data"):
    for folder, _, files in os.walk(os.path.join(ref, top)):
        for name in sorted(files):
            if name.endswith(".kicad_pcb"):
                source = os.path.join(folder, name)
                slug = re.sub(r"[^A-Za-z0-9_.-]+", "_", os.path.relpath(source, ref)[: -len(".kicad_pcb")])
                if not pick or pick.search(slug):
                    boards.append((slug, source))


copying = threading.Lock()


def copy(slug, source):
    folder, stem = os.path.dirname(source), os.path.basename(source)[: -len(".kicad_pcb")]
    target = os.path.join(out, "boards", slug)
    with copying:
        if not os.path.isdir(target):
            partial = target + ".partial"
            shutil.rmtree(partial, ignore_errors=True)
            os.makedirs(partial)
            for name in os.listdir(folder):
                if name.startswith(stem + ".") and os.path.isfile(os.path.join(folder, name)):
                    shutil.copy2(os.path.join(folder, name), partial)
            os.rename(partial, target)
    project = os.path.join(target, stem + ".kicad_pro")
    return project if os.path.exists(project) else os.path.join(target, stem + ".kicad_pcb")


printing = threading.Lock()
FINAL = re.compile(r"^edits \d+, scenes from a base (\d+) .*differing from a full scene (\d+)$")


def partial(path):
    lines = open(path, errors="replace").read().splitlines()
    steps = {line.split()[1] for line in lines if line.startswith("step ")}
    return ("timeout", len(steps), sum("DIFFERS" in line for line in lines))


def outcome(path):
    if not os.path.exists(path):
        return None
    lines = open(path, errors="replace").read().splitlines()
    for line in reversed(lines):
        match = FINAL.match(line)
        if match:
            return ("ran", int(match.group(1)), int(match.group(2)))
    return None


def run(slug, source, seed):
    log = os.path.join(out, "runs", f"{slug}-{seed}.txt")
    done = outcome(log)
    if done:
        return slug, seed, done
    project = copy(slug, source)
    started = time.time()
    with open(log, "w") as sink:
        try:
            code = subprocess.run([sys.executable, "-u", gate, kelvin, project, json.dumps({"edits": edits, "seed": seed})], stdout=sink, stderr=subprocess.STDOUT, timeout=timeout, env=dict(os.environ, KELVIN_OFFLINE="1")).returncode
        except subprocess.TimeoutExpired:
            code = "timeout"
    result = outcome(log) or (partial(log) if code == "timeout" else ("failed", open(log, errors="replace").read().strip().splitlines()[-1:] or [f"exit {code}"]))
    with printing:
        print(f"{slug} seed {seed}: {result} in {time.time() - started:.0f} s", flush=True)
    return slug, seed, result


jobs = [(slug, source, seed) for slug, source in boards for seed in seeds]
is_heavy = lambda job: os.path.getsize(job[1]) > mode.get("heavy_mb", 20) * 2**20
heavy, light = [job for job in jobs if is_heavy(job)], [job for job in jobs if not is_heavy(job)]
results = collections.defaultdict(dict)
with concurrent.futures.ThreadPoolExecutor(1) as alone, concurrent.futures.ThreadPoolExecutor(max(1, mode.get("workers", 3) - 1)) as pool:
    done = [alone.submit(lambda: [run(*job) for job in heavy])] + [pool.submit(run, *job) for job in light]
    for future in done:
        outcome_of = future.result()
        for slug, seed, result in outcome_of if isinstance(outcome_of, list) else [outcome_of]:
            results[slug][seed] = result

table = []
for slug, _ in boards:
    runs = results[slug]
    ran = [result for result in runs.values() if result[0] == "ran"]
    table.append({"board": slug, "seeds_ran": len(ran), "scenes": sum(result[1] for result in ran), "differing": sum(result[2] for result in runs.values() if result[0] in ("ran", "timeout")), "timeouts": sum(result[0] == "timeout" for result in runs.values()), "steps_before_timeouts": sum(result[1] for result in runs.values() if result[0] == "timeout"), "failed": [list(result[1]) for result in runs.values() if result[0] == "failed"][:1]})
with open(os.path.join(out, "table.json"), "w") as sink:
    json.dump(table, sink, indent=1)
loaded = [row for row in table if row["seeds_ran"]]
print(f"boards {len(table)}, loaded and ran {len(loaded)}, runs {sum(row['seeds_ran'] for row in table)}, scenes from a base {sum(row['scenes'] for row in table)}, differing {sum(row['differing'] for row in table)}")
for row in table:
    if row["differing"] or row["timeouts"] or row["failed"] or row["seeds_ran"] < len(seeds):
        print(f"  {row['board']}: ran {row['seeds_ran']} of {len(seeds)}, differing {row['differing']}, timeouts {row['timeouts']} (after {row['steps_before_timeouts']} steps in all), failed {row['failed']}")
