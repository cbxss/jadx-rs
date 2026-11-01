#!/usr/bin/env python3
"""Build port-map.tsv: every Java source file in scope -> Rust target path, in dependency order.

Usage: scripts/port_map.py /path/to/jadx > port-map.tsv
Columns: order, java_path, rust_path, lines, deps_in_scope (count)
Order is a topological sort on same-scope imports (leaves first); cycles are broken by line count.
"""
import re, sys
from pathlib import Path

MODULES = {  # Java module -> Rust crate
    "jadx-plugins/jadx-input-api": "jadx-input-api",
    "jadx-commons/jadx-zip": "jadx-zip",
    "jadx-plugins/jadx-dex-input": "jadx-dex-input",
    "jadx-core": "jadx-core",
    "jadx-cli": "jadx-cli",
}

def snake(name):
    s = re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", name).lower()
    return s + "_" if s in {"mod", "type", "impl", "use", "ref", "match", "loop", "move", "self", "super", "crate", "fn", "struct", "enum", "trait", "where", "dyn", "box"} else s

def main(root):
    root = Path(root)
    files = {}  # fqcn -> (java_path, rust_path, lines, text)
    for mod, crate in MODULES.items():
        src = root / mod / "src/main/java"
        for p in sorted(src.rglob("*.java")):
            rel = p.relative_to(src)
            fq = ".".join(rel.with_suffix("").parts)
            parts = list(rel.with_suffix("").parts)
            if parts[0] == "jadx": parts = parts[1:]
            rust = f"crates/{crate}/src/" + "/".join(snake(x) for x in parts) + ".rs"
            text = p.read_text(errors="replace")
            files[fq] = (str(p.relative_to(root)), rust, text.count("\n"), text)
    pkg_of = {fq: fq.rsplit(".", 1)[0] for fq in files}
    by_pkg = {}
    for fq in files: by_pkg.setdefault(pkg_of[fq], []).append(fq)
    deps = {}
    for fq, (_, _, _, text) in files.items():
        d = set()
        for imp in re.findall(r"^import\s+(?:static\s+)?([\w.]+)", text, re.M):
            while imp and imp not in files: imp = imp.rpartition(".")[0]  # static/nested imports
            if imp: d.add(imp)
        # same-package references (no import needed)
        for other in by_pkg[pkg_of[fq]]:
            if other != fq and re.search(r"\b%s\b" % re.escape(other.rsplit(".", 1)[1]), text): d.add(other)
        d.discard(fq); deps[fq] = d
    order, done = [], set()
    remaining = set(files)
    while remaining:
        ready = sorted(f for f in remaining if deps[f] <= done)
        if not ready:  # cycle: take the smallest file with fewest unmet deps
            ready = [min(remaining, key=lambda f: (len(deps[f] - done), files[f][2]))]
        for f in ready: order.append(f); done.add(f); remaining.discard(f)
    print("order\tjava_path\trust_path\tlines\tdeps")
    for i, f in enumerate(order, 1):
        jp, rp, n, _ = files[f]
        print(f"{i}\t{jp}\t{rp}\t{n}\t{len(deps[f])}")

if __name__ == "__main__":
    main(sys.argv[1])
