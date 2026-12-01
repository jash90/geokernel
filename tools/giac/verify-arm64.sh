#!/usr/bin/env bash
# Replay the pinned Giac corpus through GeoGebra with a local Apple Silicon library.
set -euo pipefail

if [[ $# != 3 ]]; then
    echo 'usage: verify-arm64.sh <libjavagiac.dylib> <harness-cache-dir> <new-output-dir>' >&2
    exit 2
fi

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
root="$(cd "$here/../.." && pwd -P)"
library="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
harness="$(cd "$2" && pwd -P)"
: "${GEOGEBRA_SRC:?set GEOGEBRA_SRC to the pinned GeoGebra checkout used to build the harness}"
reference=112919f2d450ec7430a5cd3b65dba226fdc43b74
fixture_revision=11600bb53f2b2f9304d1efc01829328d5edb031b
if [[ "$(git -C "$GEOGEBRA_SRC" rev-parse HEAD)" != "$reference" ]]; then
    echo "The GeoGebra checkout must be at $reference." >&2
    exit 2
fi
git -C "$GEOGEBRA_SRC" diff HEAD --quiet
test "$(uname -sm)" = "Darwin arm64"
test "$(xcrun lipo -archs "$library")" = arm64
dependencies="$(cat "$harness/build/classpath.txt")"
java_home="$(/usr/libexec/java_home -v 17)"
harness_sources=tools/ggb-harness/src/main/java
git -C "$root" diff HEAD --quiet -- "$harness_sources"
sources=()
while IFS= read -r file; do
    sources+=("$root/$file")
done < <(git -C "$root" ls-files "$harness_sources/*.java")
test "${#sources[@]}" -gt 0

mkdir "$3"
out="$(cd "$3" && pwd -P)"
mkdir "$out/classes" "$out/recordings"
"$java_home/bin/javac" --release 17 -encoding UTF-8 -cp "$dependencies" \
    -d "$out/classes" "${sources[@]}" >"$out/javac.log" 2>&1
java_options=(-Xint -Xmx1g -Djava.awt.headless=true "-DggbHarness.giac=$library" -cp "$out/classes:$dependencies")
git -C "$root" show "$fixture_revision:tools/ggb-harness/cases/cas.json" >"$out/cas.json"
git -C "$root" show "$fixture_revision:tools/ggb-harness/cases/reference/cas.json" >"$out/cas-reference.json"
"$java_home/bin/java" "${java_options[@]}" geokernel.harness.GiacOracle >"$out/smoke.log" 2>&1
for spec in "$out/cas.json" "$out/cas-reference.json"; do
    "$java_home/bin/java" "${java_options[@]}" "-DggbHarness.giacLog=$out/exchanges.log" \
        geokernel.harness.GoldenGenerator "$spec" "$out/recordings" "$reference"
done >"$out/replay.log" 2>&1
python3 -I "$here/replay-fixture.py" "$out/exchanges.log" \
    --platform 'macOS arm64 (local rebuild, JDK 17 interpreted mode)' \
    --library "$library" --harness-revision "$(git -C "$root" rev-parse HEAD)" \
    --reference-revision "$reference" --date "$(date +%F)" \
    --command 'tools/giac/verify-arm64.sh' >"$out/exchanges.jsonl"
python3 -I - "$here/cas-exchanges-macos-intel.jsonl" "$out/exchanges.jsonl" <<'PY'
import json
from pathlib import Path
import sys

def rows(filename):
    metadata, *exchanges = map(json.loads, Path(filename).read_text(encoding="utf-8").splitlines())
    return metadata["reference_revision"], exchanges

expected_revision, expected = rows(sys.argv[1])
actual_revision, actual = rows(sys.argv[2])
if expected_revision != actual_revision or len(expected) != len(actual):
    raise SystemExit(f"Reference revision or exchange count differs ({len(expected)} vs {len(actual)})")
for index, (want, got) in enumerate(zip(expected, actual), 1):
    if want != got:
        raise SystemExit(f"Exchange {index} differs:\nexpected {want!r}\nactual   {got!r}")
print(f"{len(actual)} Giac exchanges matched in order")
PY
