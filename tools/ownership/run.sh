#!/usr/bin/env bash
# Regenerate TYPES.tsv and OWNERSHIP.tsv. Needs JDK 17+ and javaparser-core 3.27.0 in ~/.m2
# (mvn dependency:get -Dartifact=com.github.javaparser:javaparser-core:3.27.0).
set -euo pipefail
REPO=$(cd "$(dirname "$0")/../.." && pwd)
JP=$HOME/.m2/repository/com/github/javaparser/javaparser-core/3.27.0/javaparser-core-3.27.0.jar
java -cp "$JP" "$REPO/tools/ownership/OwnershipGen.java" "${JADX:-$HOME/Code/jadx}" "$REPO"
