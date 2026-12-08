#!/usr/bin/env python3
"""Reads the files cargo opens while it resolves, so that they are in the OS file cache before cargo takes the package-cache lock.

Usage: warm-cargo-home.py   (CARGO_HOME from the environment)
Cargo holds an exclusive lock on $CARGO_HOME/.package-cache while it resolves. On a busy hard disk the resolution of this
workspace is almost only waiting for these small files (measured on the PC: `cargo metadata --offline` 442 s wall, 2.5 s CPU,
cold; 3.3 s warm), and every other cargo waits behind it. Reading them first, without a lock, keeps the lock short.
"""
import glob
import os
import time

home = os.environ.get("CARGO_HOME") or os.path.expanduser("~/.cargo")
start = time.time()
roots = glob.glob(f"{home}/registry/src/*/*") + glob.glob(f"{home}/git/checkouts/*/*") + glob.glob(f"{home}/git/checkouts/*/*/crates/*")
files = [os.path.join(root, "Cargo.toml") for root in roots]
files += glob.glob(f"{home}/registry/index/*/.cache/**/*", recursive=True)
read = total = 0
for path in files:
    try:
        with open(path, "rb") as handle:
            total += len(handle.read())
            read += 1
    except OSError:
        pass
for root in roots:
    for sub in ("src", "tests", "examples", "benches"):
        try:
            list(os.scandir(os.path.join(root, sub)))
        except OSError:
            pass
print(f"warm-cargo-home: {read} files, {total / 1e6:.0f} MB in {time.time() - start:.1f} s")
