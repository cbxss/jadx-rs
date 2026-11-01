#!/usr/bin/env python3
"""Score the bridged Java test run against Java jadx's baseline.

usage: score.py <junit xml dir> <bridge log dir> <java-baseline.tsv> <out rust-results.tsv> <report dir> <test src dir> [gradle args]

rust-results.tsv has the baseline's columns (class, test, status); status is pass | fail | skip | n/a.
n/a = the test passed through IntegrationTest but its result doesn't reflect jadx-rs output (bridge
log kind 'na'), or it never reached the bridge (unit tests of Java internals), or it is listed in
JAVA_IR_ONLY (its only assertions are on Java IR state that jadx-rs output can't show). Details per test
(n/a reason, failure message) go to <report dir>/details.tsv, the comparison to compare.tsv.
"""
import collections, glob, os, subprocess, sys, xml.etree.ElementTree as ET

xml_dir, log_dir, baseline_path, out_path, report_dir, src_dir = sys.argv[1:7]
gradle_args = sys.argv[7] if len(sys.argv) > 7 else ""

# Bridged runs whose assertions only look at Java IR (the jadx-rs part is just the standard error
# check, which the bridge does count): class -> reason
JAVA_IR_ONLY = {
    # asserts root.getGradleInfoStorage() (Java pass result), not code
    "jadx.tests.integration.others.TestUsageApacheHttpClient": "ir-only",
}
subset = "--tests" in gradle_args

# Bridge notes that are not n/a reasons (besides the 'rs-*' run notes): 'java-in' marks a test on
# Java-class input; jadx-rs gets the same class files (JavaClassReader dump), so it is scored.
NOTES = {"java-in"}


def is_note(r):
    return r.startswith("rs-") or r in NOTES

# JUnit results
junit = {}
for f in sorted(glob.glob(os.path.join(xml_dir, "*.xml"))):
    for tc in ET.parse(f).getroot().iter("testcase"):
        bad = tc.find("failure") if tc.find("failure") is not None else tc.find("error")
        if bad is not None:
            st, msg = "fail", (bad.get("message") or bad.get("type") or "").strip()
        elif tc.find("skipped") is not None:
            st, msg = "skip", ""
        else:
            st, msg = "pass", ""
        junit[(tc.get("classname"), tc.get("name"))] = (st, msg)

# bridge log: class, display name, kind, detail
bridge = {}
for f in glob.glob(os.path.join(log_dir, "*.tsv")):
    for line in open(f, encoding="utf-8"):
        parts = line.rstrip("\n").split("\t")
        if len(parts) >= 3:
            bridge[(parts[0], parts[1])] = (parts[2], parts[3] if len(parts) > 3 else "")

results, details = {}, {}
for key, (st, msg) in junit.items():
    kind, detail = bridge.get(key, ("none", "not-integration"))
    if kind == "bridged" and key[0] in JAVA_IR_ONLY:
        kind, detail = "na", ",".join(x for x in [JAVA_IR_ONLY[key[0]], detail] if x)
    if st == "skip":
        status = "skip"
    elif kind == "bridged":
        status = st
    else:
        status = "n/a"
    results[key] = status
    details[key] = (status, st, kind, detail, msg.splitlines()[0][:300] if msg else "")

rev = subprocess.run(["git", "-C", os.path.dirname(os.path.abspath(out_path)), "rev-parse", "--short", "HEAD"],
                     capture_output=True, text=True).stdout.strip()
with open(out_path, "w", encoding="utf-8") as o:
    o.write(f"# jadx-rs {rev} via tools/test-bridge (Java jadx 6b3116f tests){' ' + gradle_args if gradle_args else ''}\n")
    o.write("class\ttest\tstatus\n")
    for (c, t), s in sorted(results.items()):
        o.write(f"{c}\t{t}\t{s}\n")

os.makedirs(report_dir, exist_ok=True)
with open(os.path.join(report_dir, "details.tsv"), "w", encoding="utf-8") as o:
    o.write("class\ttest\tstatus\tjunit\tbridge\tdetail\tmessage\n")
    for (c, t), d in sorted(details.items()):
        o.write("\t".join([c, t, *d]) + "\n")

# comparison against the baseline
baseline = {}
for line in open(baseline_path, encoding="utf-8"):
    if line.startswith("#") or line.startswith("class\t"):
        continue
    c, t, s = line.rstrip("\n").split("\t")
    baseline[(c, t)] = s

cmp = collections.defaultdict(list)
for key, b in baseline.items():
    r = results.get(key)
    if r is None:
        if subset:
            continue
        r = "missing"
    if r == "n/a":
        cat = "n/a"
    else:
        cat = f"{b}->{r}"
    cmp[cat].append(key)
for key in results:
    if key not in baseline:
        cmp["new(not in baseline)->" + results[key]].append(key)

with open(os.path.join(report_dir, "compare.tsv"), "w", encoding="utf-8") as o:
    o.write("category\tclass\ttest\tdetail\tmessage\n")
    for cat in sorted(cmp):
        for c, t in sorted(cmp[cat]):
            d = details.get((c, t), ("", "", "", "", ""))
            o.write(f"{cat}\t{c}\t{t}\t{d[3]}\t{d[4]}\n")

counts = collections.Counter(results.values())
print(f"\njadx-rs results: {len(results)} tests: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
print(f"java baseline:   {len(baseline)} tests: " + ", ".join(
    f"{k} {v}" for k, v in sorted(collections.Counter(baseline.values()).items())) + (" (subset run: only overlapping tests compared)" if subset else ""))
print("\nvs baseline:")
for cat in ["pass->pass", "pass->fail", "fail->pass", "fail->fail", "n/a"] + sorted(
        c for c in cmp if c not in ("pass->pass", "pass->fail", "fail->pass", "fail->fail", "n/a")):
    if cmp.get(cat):
        label = {"pass->fail": " (regressions)", "fail->pass": " (fixed vs Java)"}.get(cat, "")
        print(f"  {cat:12s} {len(cmp[cat]):5d}{label}")
na = collections.Counter()
for key in cmp.get("n/a", []):
    for r in details[key][3].split(","):
        if r and not is_note(r):
            na[r] += 1
java_in = collections.Counter(details[k][0] for k in details if "java-in" in details[k][3].split(","))
if java_in:
    print("\njava-input tests (jadx-rs on class files): " + ", ".join(f"{k} {v}" for k, v in sorted(java_in.items())))
if na:
    print("\nn/a reasons (a test may have several): " + ", ".join(f"{k} {v}" for k, v in na.most_common()))
if cmp.get("pass->fail"):
    print("\nregressions (pass->fail), first 40; all in " + os.path.join(report_dir, "compare.tsv") + ":")
    for c, t in sorted(cmp["pass->fail"])[:40]:
        print(f"  {c} {t}: {details[(c, t)][4][:140]}")
