import json
import os
import re
import subprocess
import sys
import threading
import time

APP = os.environ.get("KELVIN_APP", os.path.expanduser("~/kelvin-build/target-smooth/perf/kelvin-app"))
BOARD = os.environ.get("BOARD", os.path.expanduser("~/kelvin-build/tmp-smooth/jetson/jetson-agx-thor-baseboard.kicad_pro"))
FPS = 120.0
SHOWN = re.compile(r"kelvin: route move shown ([\d.]+) ms after the pointer")
WAIT = re.compile(r"kelvin: headless (\w+) wait ([\d.]+) ms at ([\d.]+) ms")
GESTURE_TYPES = {"drag", "wheel", "click", "key", "move", "magnify", "down", "up", "double-click", "resize", "tap"}


def pct(values, p):
    if not values:
        return float("nan")
    s = sorted(values)
    return s[round((len(s) - 1) * p)]


def footprint_mb(pid):
    try:
        out = subprocess.run(["footprint", "-p", str(pid)], capture_output=True, text=True, timeout=20).stdout
        m = re.search(r"phys_footprint:\s*([\d.]+)\s*([KMG]B)", out) or re.search(r"Footprint:\s*([\d.]+)\s*([KMG]B)", out)
        if m:
            return float(m.group(1)) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[m.group(2)]
    except Exception:
        pass
    return None


def rss_mb(pid):
    out = subprocess.run(["ps", "-o", "rss=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return int(out) / 1024 if out else None


def run(name, script, extra=(), scene=None, tail=1.0, out_dir=None, rest_probe=None):
    out_dir = out_dir or os.path.expanduser("~/kelvin-build/tmp-smooth/m")
    os.makedirs(out_dir, exist_ok=True)
    script_path = os.path.join(out_dir, f"{name}.json")
    trace = os.path.join(out_dir, f"{name}.jsonl")
    with open(script_path, "w") as f:
        json.dump(script, f)
    last = max(e.get("t", 0) + e.get("dur", 0) for e in script)
    frames = int((last + tail) * FPS)
    args = [APP, BOARD, "--size", "1440x900", "--scale", "2", "--fps", str(FPS), "--frames", str(frames), "--script", script_path, "--trace", trace, *extra]
    if scene:
        args += ["--scene", scene]
    env = dict(os.environ, KELVIN_OFFLINE="1", TMPDIR=os.path.expanduser("~/kelvin-build/tmp-smooth"))
    started = time.time()
    proc = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env, cwd=out_dir)
    lines = []
    reader = threading.Thread(target=lambda: lines.extend(proc.stdout))
    reader.start()
    peak = [0.0]

    def watch():
        while proc.poll() is None:
            r = rss_mb(proc.pid)
            if r:
                peak[0] = max(peak[0], r)
            time.sleep(0.2)
    watcher = threading.Thread(target=watch)
    watcher.start()
    proc.wait()
    reader.join()
    watcher.join()
    with open(os.path.join(out_dir, f"{name}.log"), "w") as f:
        f.writelines(lines)
    waits = [(float(m.group(3)), float(m.group(2)), m.group(1)) for m in map(WAIT.search, lines) if m]
    rows = [json.loads(l) for l in open(trace) if l.startswith("{")]
    rows = [r for r in rows if "quality" in r and "t" in r]
    for at, waited, _ in waits:
        for r in rows:
            if r["t"] >= at - 0.5:
                r["quality"]["cpu_ms"] = max(0.0, r["quality"]["cpu_ms"] - waited)
                break
    marked = [e["t"] for e in script if e.get("measure")]
    t0 = (min(marked) if marked else min(e["t"] for e in script if e.get("type") in GESTURE_TYPES or "physical" in e or "shortcut" in e)) * 1000 - 1
    after = [r for r in rows if r["t"] >= t0]
    cpu = [r["quality"]["cpu_ms"] for r in after]
    thread = [r["quality"].get("thread_cpu_ms") or 0.0 for r in after]
    slow = sorted(((r["quality"]["cpu_ms"], r["t"], r["quality"].get("why")) for r in after if r["quality"]["cpu_ms"] > 8.33), reverse=True)[:12]
    canvas = [l.strip() for l in lines if l.startswith("canvas:")]
    rune = [l.strip() for l in lines if l.startswith("rune: ") and "frames" in l]
    engine = [l.strip() for l in lines if "engine command" in l or "kelvin: connectivity" in l][:20]
    result = {
        "name": name, "frames": len(cpu), "p50": pct(cpu, 0.5), "p95": pct(cpu, 0.95), "max": max(cpu) if cpu else None,
        "t50": pct(thread, 0.5), "t95": pct(thread, 0.95), "tmax": max(thread) if thread else None,
        "t_over_8_33": sum(c > 8.33 for c in thread), "t_over_16_7": sum(c > 16.7 for c in thread),
        "tslow": sorted(((r["quality"].get("thread_cpu_ms") or 0.0, r["t"], r["quality"].get("why")) for r in after if (r["quality"].get("thread_cpu_ms") or 0) > 8.33), reverse=True)[:12],
        "over_8_33": sum(c > 8.33 for c in cpu), "over_16_7": sum(c > 16.7 for c in cpu), "slow": slow,
        "waits": [(round(a), round(w, 1), k) for a, w, k in waits], "canvas": canvas, "rune": rune, "engine": engine,
        "shown_ms": [float(m.group(1)) for m in map(SHOWN.search, lines) if m],
        "peak_rss_mb": round(peak[0]), "wall_s": round(time.time() - started, 1), "exit": proc.returncode,
    }
    return result


def show(r):
    print(f"== {r['name']}: exit {r['exit']}, {r['frames']} frames after the first input, frame CPU p50 {r['p50']:.2f} p95 {r['p95']:.2f} max {r['max']:.2f} ms; >8.33 ms: {r['over_8_33']}, >16.7 ms: {r['over_16_7']}; peak RSS {r['peak_rss_mb']} MB; wall {r['wall_s']} s")
    print(f"   main-thread CPU p50 {r['t50']:.2f} p95 {r['t95']:.2f} max {r['tmax']:.2f} ms; >8.33 ms: {r['t_over_8_33']}, >16.7 ms: {r['t_over_16_7']}")
    for c, t, why in r["tslow"]:
        print(f"   thread-slow {c:7.2f} ms at t={t:8.1f} ms why={why}")
    for c, t, why in r["slow"][:5]:
        print(f"   slow {c:7.2f} ms at t={t:8.1f} ms why={why}")
    if r.get("shown_ms"):
        shown = r["shown_ms"]
        print(f"   route moves shown after the pointer: {len(shown)}, p50 {pct(shown, 0.5):.1f} p95 {pct(shown, 0.95):.1f} max {max(shown):.1f} ms")
    if r["waits"]:
        print(f"   headless waits (ms at, waited, kind): {r['waits'][:12]}")
    for l in r["canvas"] + r["engine"]:
        print("  ", l)
    sys.stdout.flush()
