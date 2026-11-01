#!/usr/bin/env python3
"""Summarize JUnit XML results of Java jadx's test run into a TSV (class, test, status)."""
import glob, subprocess, sys, xml.etree.ElementTree as ET
java = subprocess.run(["java", "-version"], capture_output=True, text=True).stderr.splitlines()[0]
print(f"# Java jadx 6b3116f, {java}, ./gradlew :jadx-core:test\nclass\ttest\tstatus")
for f in sorted(glob.glob(sys.argv[1] + "/*.xml")):
    for tc in ET.parse(f).getroot().iter("testcase"):
        bad = tc.find("failure") is not None or tc.find("error") is not None
        st = "fail" if bad else ("skip" if tc.find("skipped") is not None else "pass")
        print(f"{tc.get('classname')}\t{tc.get('name')}\t{st}")
