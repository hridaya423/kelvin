#!/usr/bin/env python3
"""Checks a proposed split of crates/engine against the references in its non-test code.

Usage: engine-graph.py <engine src dir> [--cut cut.txt] [--edges A B]
Every .rs file is a module. A reference is a path that starts with `crate::` or `super::` (use trees included) outside
test code; it is resolved through `pub use` re-exports to the file that defines the name. `cut.txt` assigns files to
crates, one rule per line: `<layer> <crate> <glob> [<glob> ...]` with globs relative to src, first match wins, `**` for
a whole folder. Prints the size of each crate, every reference from a crate to a higher layer or around a cycle of
crates, and the strongly connected components. `--edges A B` lists the references from crate A to crate B.
Limits: names reached through `use crate::x::*`, macros and method calls on foreign types are not seen, so the list of
broken edges is a lower bound.
"""
import fnmatch
import os
import re
import sys
from collections import Counter, defaultdict


def strip_noise(text):
    text = re.sub(r'r(#*)"(?:.|\n)*?"\1', '""', text)
    text = re.sub(r'"(?:\\.|[^"\\])*"', '""', text)
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"/\*(?:.|\n)*?\*/", "", text)
    return re.sub(r"'(?:\\.|[^'\\])'", "' '", text)


def block_end(text, start):
    depth = 0
    for index in range(start, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return index + 1
    return len(text)


def strip_tests(text):
    """Removes items under #[cfg(test)] and returns the remaining code plus the names of test-only child modules."""
    test_modules = set()
    out, at = [], 0
    for match in re.finditer(r"#\[cfg\((?:any\()?test\b[^\]]*\]", text):
        if match.start() < at:
            continue
        rest = match.end()
        while True:
            attr = re.match(r"\s*#\[[^\]]*\]", text[rest:])
            if not attr:
                break
            rest += attr.end()
        brace, semi = text.find("{", rest), text.find(";", rest)
        if semi != -1 and (brace == -1 or semi < brace):
            declared = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)", text[rest:semi])
            if declared:
                test_modules.add(declared.group(1))
            end = semi + 1
        else:
            end = block_end(text, brace) if brace != -1 else rest
        out.append(text[at:match.start()])
        at = end
    out.append(text[at:])
    return "".join(out), test_modules


def expand(tree, prefix):
    """Expands a use tree like a::{b, c::{d as e, f}} into (path segments, local name)."""
    tree = tree.strip()
    brace = tree.find("{")
    if brace == -1:
        path, _, alias = tree.partition(" as ")
        parts = prefix + [p.strip() for p in path.split("::") if p.strip()]
        if parts and parts[-1] == "self":
            parts = parts[:-1]
        if parts:
            yield parts, alias.strip() or parts[-1]
        return
    head = prefix + [p.strip() for p in tree[:brace].split("::") if p.strip()]
    body = tree[brace + 1 : tree.rfind("}")]
    depth, start = 0, 0
    for index, char in enumerate(body + ","):
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
        elif char == "," and depth == 0:
            if body[start:index].strip():
                yield from expand(body[start:index], head)
            start = index + 1


def module_of(path, src):
    parts = os.path.relpath(path, src)[:-3].split(os.sep)
    if parts[-1] in ("mod", "lib"):
        parts = parts[:-1]
    return tuple(parts)


class Engine:
    def __init__(self, src):
        self.files, test_prefixes = {}, []
        for folder, _, names in os.walk(src):
            for name in names:
                if name.endswith(".rs"):
                    path = os.path.join(folder, name)
                    code, tests = strip_tests(strip_noise(open(path, encoding="utf-8").read()))
                    module = module_of(path, src)
                    lines = sum(1 for _ in open(path, encoding="utf-8"))
                    self.files[module] = (os.path.relpath(path, src).replace(os.sep, "/"), code, lines)
                    test_prefixes += [module + (t,) for t in tests]
        for module in list(self.files):
            if any(module[: len(p)] == p for p in test_prefixes):
                del self.files[module]
        self.exports = {}
        for module, (_, code, _) in self.files.items():
            table = {}
            for match in re.finditer(r"\bpub(?:\([^)]*\))?\s+use\s+([^;]+);", code):
                for parts, local in expand(match.group(1), []):
                    absolute = self.absolute(parts, module)
                    if absolute is None and parts and module + (parts[0],) in self.files:
                        absolute = list(module) + parts
                    if absolute is not None:
                        table[local] = absolute
            self.exports[module] = table

    def absolute(self, parts, module):
        if not parts:
            return None
        if parts[0] == "crate":
            return parts[1:]
        if parts[0] in ("super", "self"):
            base = list(module)
            rest = list(parts)
            while rest and rest[0] in ("super", "self"):
                if rest.pop(0) == "super" and base:
                    base.pop()
            return base + rest
        return None

    def resolve(self, path, depth=0):
        length = 0
        while length < len(path) and tuple(path[: length + 1]) in self.files:
            length += 1
        module = tuple(path[:length])
        if length < len(path) and depth < 8:
            target = self.exports.get(module, {}).get(path[length])
            if target is not None and list(target) != list(path[: length + 1]):
                return self.resolve(list(target) + list(path[length + 1 :]), depth + 1)
        return module, (path[length] if length < len(path) else "")

    def references(self):
        for module, (name, code, _) in self.files.items():
            paths = []
            for match in re.finditer(r"\buse\s+([^;]+);", code):
                paths += [parts for parts, _ in expand(match.group(1), [])]
            body = re.sub(r"\buse\s+[^;]+;", "", code)
            paths += [m.group(0).split("::") for m in re.finditer(r"\b(?:crate|super)(?:::\w+)+", body)]
            for parts in paths:
                absolute = self.absolute(parts, module)
                if absolute is None or parts[0] == "self":
                    continue
                target, item = self.resolve(absolute)
                if target and target != module:
                    yield name, self.files[target][0], item


def load_cut(path):
    rules = []
    for line in open(path):
        words = line.split("#")[0].split()
        if words:
            rules.append((int(words[0]), words[1], words[2:]))
    return rules


def assign(name, rules):
    for layer, crate, globs in rules:
        for glob in globs:
            if glob.endswith("/**"):
                if name.startswith(glob[:-2]) or name == glob[:-3] + ".rs":
                    return layer, crate
            elif fnmatch.fnmatchcase(name, glob):
                return layer, crate
    return 99, "unassigned"


def components(graph):
    index, low, stack, on, found = {}, {}, [], set(), []

    def visit(node):
        index[node] = low[node] = len(index)
        stack.append(node)
        on.add(node)
        for nxt in graph.get(node, ()):
            if nxt not in index:
                visit(nxt)
                low[node] = min(low[node], low[nxt])
            elif nxt in on:
                low[node] = min(low[node], index[nxt])
        if low[node] == index[node]:
            group = []
            while True:
                item = stack.pop()
                on.discard(item)
                group.append(item)
                if item == node:
                    break
            found.append(group)

    sys.setrecursionlimit(10000)
    for node in list(graph):
        if node not in index:
            visit(node)
    return found


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    engine = Engine(args[0])
    refs = list(engine.references())
    here = os.path.dirname(os.path.abspath(__file__))
    cut = args[args.index("--cut") + 1] if "--cut" in args else os.path.join(here, "engine-cut.txt")
    rules = load_cut(cut)
    owner = {name: assign(name, rules) for name, _, _ in engine.files.values()}
    size = Counter()
    for name, _, lines in engine.files.values():
        size[owner[name]] += lines
    if "--edges" in args:
        a, b = args[args.index("--edges") + 1], args[args.index("--edges") + 2]
        for source, target, item in sorted(set(refs)):
            if owner[source][1] == a and owner[target][1] == b:
                print(f"{source} -> {target}::{item}")
        return
    graph = defaultdict(set)
    weight = Counter()
    for source, target, item in set(refs):
        a, b = owner[source], owner[target]
        if a != b:
            graph[a[1]].add(b[1])
            graph.setdefault(b[1], set())
            weight[(a, b)] += 1
    print(f"{len(engine.files)} non-test files, {len(set(refs))} distinct references, {len(size)} crates")
    for (layer, crate), lines in sorted(size.items()):
        print(f"  layer {layer} {crate:22} {lines:7} lines")
    upward = {(a, b): n for (a, b), n in weight.items() if b[0] > a[0]}
    print(f"upward references (crate uses a higher layer): {sum(upward.values())} in {len(upward)} crate pairs")
    for (a, b), n in sorted(upward.items(), key=lambda kv: -kv[1]):
        items = sorted({f"{t.rsplit('/', 1)[-1][:-3]}::{i}" for s, t, i in set(refs) if owner[s] == a and owner[t] == b})
        print(f"  {n:4} {a[1]} -> {b[1]}: {', '.join(items[:6])}{' ...' if len(items) > 6 else ''}")
    cycles = [group for group in components(graph) if len(group) > 1]
    print(f"cycles between crates: {len(cycles)}")
    for group in cycles:
        print(f"  {len(group)} crates: {', '.join(sorted(group))}")


main()
