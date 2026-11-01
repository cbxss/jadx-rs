#!/usr/bin/env python3
"""Draft OWNERSHIP.tsv: every instance field of jadx IR classes -> proposed Rust representation.

Usage: scripts/ownership.py ~/Code/jadx > OWNERSHIP.tsv
The 'rust' column is a heuristic draft from PORTING.md's arena rules; reviewers correct it by hand.
"""
import re, sys
from pathlib import Path

DIRS = ["dex/nodes", "dex/instructions", "dex/attributes", "dex/regions", "dex/info", "dex/trycatch"]
IDS = {  # Java type -> arena ID
    "RootNode": "&RootNode param", "ClassNode": "ClassId", "MethodNode": "MethodId", "FieldNode": "FieldId",
    "PackageNode": "PackageId", "BlockNode": "BlockId", "InsnNode": "InsnId", "SSAVar": "SsaVarId",
    "InsnArg": "ArgId", "RegisterArg": "ArgId", "InsnWrapArg": "ArgId", "LiteralArg": "ArgId",
    "PhiInsn": "InsnId", "IfNode": "InsnId", "InvokeNode": "InsnId", "IRegion": "RegionId", "Region": "RegionId",
    "IContainer": "Container (enum of IDs)", "IBranchRegion": "RegionId", "LoopInfo": "LoopId",
    "ExceptionHandler": "HandlerId", "TryCatchBlockAttr": "TryBlockId",
    "ClassInfo": "ClassInfoId", "MethodInfo": "MethodInfoId", "FieldInfo": "FieldInfoId",
}
PRIM = {"int": "i32", "long": "i64", "short": "i16", "byte": "i8", "char": "u16", "boolean": "bool",
        "float": "f32", "double": "f64", "String": "String"}
FIELD = re.compile(r"^[ \t]+(?:(?:private|protected|public|final|volatile|transient)\s+)*"
                   r"([A-Z][\w.]*(?:<[^;=()]*>)?(?:\[\])*|int|long|short|byte|char|boolean|float|double)\s+(\w+)\s*(?:=[^;]*)?;", re.M)

def rust(t):
    t = t.strip()
    if t in PRIM: return PRIM[t]
    if t in IDS: return IDS[t] if " " in IDS[t] else f"Option<{IDS[t]}>"
    m = re.fullmatch(r"(List|ArrayList|Set|HashSet|Collection)<(.+)>", t)
    if m:
        inner = IDS.get(m.group(2).strip(), None) or rust(m.group(2)).replace("Option<", "").rstrip(">")
        return ("Vec" if m.group(1) in ("List", "ArrayList", "Collection") else "HashSet") + f"<{inner}>"
    m = re.fullmatch(r"(Map|HashMap)<(.+?),\s*(.+)>", t)
    if m: return f"HashMap<{rust(m.group(2)).replace('Option<','').rstrip('>')}, {rust(m.group(3)).replace('Option<','').rstrip('>')}>"
    if t.endswith("[]"): return f"Vec<{rust(t[:-2])}>"
    return t  # value type: same name, ported as a Rust type

root = Path(sys.argv[1]) / "jadx-core/src/main/java/jadx/core"
print("class\tfield\tjava_type\trust\tnotes")
for d in DIRS:
    for p in sorted((root / d).rglob("*.java")):
        text = p.read_text(errors="replace")
        # instance fields only: drop static lines, method bodies are indented deeper than one tab
        for m in FIELD.finditer(text):
            line = text[text.rfind("\n", 0, m.start()) + 1: text.find("\n", m.start())]
            if " static " in f" {line} " or not line.startswith("\t") or line.startswith("\t\t"): continue
            note = "back-ref" if m.group(2) in ("root", "parentClass", "parentInsn", "parent", "parentNode") else ""
            print(f"{p.relative_to(root).with_suffix('')}\t{m.group(2)}\t{m.group(1)}\t{rust(m.group(1))}\t{note}")
