#!/usr/bin/env python3
"""PORTING.md 25 L1: check that every type holding a body ID is traced by the sweep.

`Unit::sweep` (crates/jadx-core/src/ir/sweep.rs) frees the arena objects of a retained unit that
are not reachable from its roots. Reachability is computed by `Trace` impls (and the `trace`
methods of the `Attr` and `ITypeBound` traits) written next to every struct that holds a body ID.
A holder that is stored in a body or an attribute but has no trace would let the sweep free an
object that is still referenced (the read then panics with "swept object").

This script lists every struct / enum of jadx-core whose fields name a body ID type
(`InsnId`, `ArgId`, `SsaVarId`, `RegionId`, `CondId`, `CompareId`, `CodeVarId`, `BlockId`, ...),
a `BodyRef` or an `InsnTree`, and fails when one of them has
no `Trace` impl and is not in PASS_LOCAL (types that only live in locals / pass state while a pass
runs, never in a body or an attribute). Run from the repository root:

    python3 tools/sweep_trace_audit.py
"""
import os
import re
import sys

SRC = "crates/jadx-core/src"
SEEDS = (
    "BlockId InsnId ArgId SsaVarId RegionId InsnContainerId LoopId HandlerId TryBlockId CondId "
    "CompareId CodeVarId BodyRef InsnTree"
).split()

# Types that hold body IDs only while a pass or codegen runs (locals, visitor state, keys of
# pass-local maps, ID translation helpers). Never stored in a body or an attribute.
PASS_LOCAL = set(
    """
    CondStack LoopTypeData BlockKey CleanSuccessors Edge BlockRef SubBlocksSrc IfInfo HandlerKey
    TryEdge TryEdgeScope TryEdgeScopeGroupMap HandlerMapKey DotGraphVisitor EnumData FieldInitInfo
    CentralityState TryExtractInfo GlobalTraverserSourceState PostMergeStatus
    IdentifiedScopeWithTerminatorStateFactory IdentifiedScopeWithTerminatorTraverserState
    NoBlockStateFactory NoBlockTraverserState MatchedInsnSet TraverserBlockInfo
    UnknownAdvanceStrategyTraverserState TryCatchEdgeBlockMap EnumMapInfo BlocksInRegionsVisitor
    BlockDepthEntry State InsertBreaksVisitor ProcessLambda BaseSwitchRegionVisitor CaseData
    SwitchData TracedRegionVisitor CollectUsageRegionVisitor UsePlace VarUsage ArgsInfo ArgsList
    WrapInfo RenameState PlacePhiScratch AbstractTypeConstraint ArgsSource InvokeUpdateCallback
    MoveTypeConstraint PhiTypeConstraint TypeSearchVarInfo TypeUpdateEntry TypeUpdateInfo
    TypeUpdateRequest BlockInsnPair BlockPair BlockSetIterator DFSIteration BlockRegionsTracedVisitor
    DotGraphUtils ConstValue InsnList InsnRemover Attach Collect Detach Recorder ForeignSsaVar
    ArgsListUpdateCallback TypeUpdate TypeSearch TypeInferenceVisitor
    MethodBody RareArenas Unit Marker BodyMarks
    """.split()
)

# Traced inline by their container's `trace` (named here so the check stays exhaustive).
TRACED_BY_CONTAINER = {
    "CaseInfo": "SwitchRegion",
    "InsnArgKind": "InsnArg",
    "AbstractRegionKind": "AbstractRegion",
    "LoopTypeKind": "LoopType",
    "TypeBounds": "TypeInfo",
    "TypeBoundKey": "TypeInfo",
    "Typed": "InsnArg",
    "LineAttrNode": "InsnNode",
    "NotificationAttrNode": "ClassNode/MethodNode/FieldNode attributes (Unit::sweep)",
}


def strip_comments(src):
    return re.sub(r"//[^\n]*", "", src)


def items(path):
    src = strip_comments(open(path, encoding="utf-8").read())
    for m in re.finditer(r"\b(?:pub(?:\([^)]*\))?\s+)?(struct|enum)\s+(\w+)[^{;(]*([{(])", src):
        start = m.end() - 1
        op = src[start]
        cl = "}" if op == "{" else ")"
        depth = 0
        i = start
        while i < len(src):
            if src[i] == op:
                depth += 1
            elif src[i] == cl:
                depth -= 1
                if depth == 0:
                    break
            i += 1
        yield m.group(2), src[start:i]


def main():
    defs = {}
    traced = set()
    trace_impl = re.compile(r"impl(?:<[^>]*>)?\s+(?:crate::ir::sweep::|\$crate::ir::sweep::)?Trace\s+for\s+(\w+)")
    attr_trace = re.compile(r"impl(?:<[^>]*>)?\s+(?:Attr|ITypeBound)\s+for\s+(\w+)[^{]*\{\s*fn trace\(&self,\s*m:")
    for dp, _, fns in os.walk(SRC):
        for fn in fns:
            if not fn.endswith(".rs"):
                continue
            p = os.path.join(dp, fn)
            for name, body in items(p):
                defs.setdefault(name, []).append((p, body))
            src = strip_comments(open(p, encoding="utf-8").read())
            traced.update(trace_impl.findall(src))
            traced.update(attr_trace.findall(src))
            for m in re.finditer(r"trace_root_ids!\(([^)]*)\)|trace_none!\(([^)]*)\)", src):
                traced.update(x.strip() for x in (m.group(1) or m.group(2)).split(","))
    # Direct holders only: transitive closure by type name is unusable here (unrelated types share
    # short names such as `State`, `Kind`, `SwitchData`). A type that holds a body ID only through
    # another type (`IfRegion` through `Container`) must still be traced by its container, which
    # this check finds as a direct holder or lists in TRACED_BY_CONTAINER.
    pat = re.compile(r"\b(" + "|".join(SEEDS) + r")\b")
    holders = {name for name, lst in defs.items() if name not in SEEDS and any(pat.search(body) for _, body in lst)}
    missing = []
    for name in sorted(holders):
        if name in traced or name in PASS_LOCAL or name in TRACED_BY_CONTAINER:
            continue
        missing.append((name, defs[name][0][0]))
    for name, p in missing:
        print(f"untraced body-ID holder: {name} ({p})")
    stale = sorted(n for n in PASS_LOCAL if n not in holders and n not in defs)
    for n in stale:
        print(f"note: PASS_LOCAL entry {n} is not a defined type any more")
    print(f"{len(holders)} body-ID holder types, {len(missing)} untraced")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
