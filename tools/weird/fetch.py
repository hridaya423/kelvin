import argparse
import concurrent.futures
import os
import pathlib
import shutil
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
PATTERNS = [
    "*.kicad_pcb", "*.kicad_sch", "*.kicad_pro", "*.kicad_prl", "*.kicad_dru", "*.kicad_sym", "*.kicad_mod",
    "*.kicad_wks", "*.sch", "*.pro", "*.lib", "*.dcm", "sym-lib-table", "fp-lib-table", "LICENSE*", "LICENCE*",
    "COPYING*",
]
SAFE = ["-c", "core.hooksPath=" + os.devnull, "-c", "core.symlinks=false", "-c", "protocol.file.allow=never",
        "-c", "core.protectNTFS=true", "-c", "core.autocrlf=false"]


def git(folder, *args):
    environment = dict(os.environ, GIT_LFS_SKIP_SMUDGE="1", GIT_TERMINAL_PROMPT="0")
    return subprocess.run(["git", *SAFE, "-C", str(folder), *args], check=True, capture_output=True, text=True,
                          env=environment, timeout=900).stdout.strip()


def fetch(out, name, url, commit):
    folder = out / name
    pin = folder / ".commit"
    if pin.is_file() and commit in ("-", pin.read_text().strip()):
        return name, pin.read_text().strip(), None
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    try:
        git(folder, "init", "-q")
        git(folder, "remote", "add", "origin", url + ".git")
        git(folder, "sparse-checkout", "set", "--no-cone", *PATTERNS)
        git(folder, "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", "HEAD" if commit == "-" else commit)
        git(folder, "checkout", "-q", "FETCH_HEAD")
        head = git(folder, "rev-parse", "HEAD")
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        shutil.rmtree(folder, ignore_errors=True)
        return name, None, (getattr(error, "stderr", "") or str(error)).strip().splitlines()[-1:]
    shutil.rmtree(folder / ".git")
    pin.write_text(head + "\n")
    return name, head, None


def main():
    parser = argparse.ArgumentParser(description="Downloads the design files of the projects of projects.tsv.")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--pin", action="store_true", help="write the fetched commits back into projects.tsv")
    args = parser.parse_args()
    table = HERE / "projects.tsv"
    rows = [line.split("\t") for line in table.read_text().splitlines() if line]
    heads = {}
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        jobs = [pool.submit(fetch, args.out.resolve(), name, url, commit) for name, url, commit, _ in rows]
        for job in concurrent.futures.as_completed(jobs):
            name, head, error = job.result()
            print(f"{name}: {head or 'FAILED ' + str(error)}", flush=True)
            if head:
                heads[name] = head
    print(f"{len(heads)} of {len(rows)} projects")
    if args.pin:
        table.write_text("".join(f"{n}\t{u}\t{heads.get(n, c)}\t{l}\n" for n, u, c, l in rows if n in heads))


if __name__ == "__main__":
    main()
