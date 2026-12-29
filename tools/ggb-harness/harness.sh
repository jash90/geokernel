#!/usr/bin/env bash
# Builds and runs the GeoGebra harness.
#
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh build
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh golden [group...]
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh chain
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh ggb [sample step [zip step]]
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh saved
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh export-snapshot [--lenient] <directory>
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh options-snapshot <directory>
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh reload <file.xml> <label>...
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh tpairs [type]
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh text-canvas
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh cas-smoke
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh fetch-giac
#   GEOGEBRA_SRC=<path to a GeoGebra checkout> tools/ggb-harness/harness.sh real-files [corpus [recordings]]
#
# `build`  builds GeoGebra's common-jre with its own Gradle wrapper, records the
#          class path in build/classpath.txt and compiles the harness.
# `golden` regenerates golden/<group>/*.json from every cases/<group>.json;
#          `golden <group>...` regenerates only the named groups.
# `ggb`    writes the construction file GeoGebra produces for every case, to
#          golden/ggb/<group>/<case id>.xml (and .ggb for every zip step-th case);
#          the sample step keeps every n-th case of each group (default 1).
#          A partial run (sample step above 1) deletes nothing; a full run
#          prunes files it did not produce and prints each one.
# `saved`  writes construction files saved after the free points were moved,
#          with GeoGebra's own values at that moment, to golden/ggb/saved/
#          (<id>.xml or <id>.ggb, and <id>.snapshot), from saved/saved.json.
# `reload` loads a saved file into a fresh GeoGebra and prints the numbers it
#          computes for the given labels.
# `export-snapshot` loads every .ggb in a directory and writes a snapshot beside it.
#          Anything GeoGebra reports while loading stops the run; with `--lenient`
#          the reports are recorded in the snapshot and loading goes on.
# `options-snapshot` loads every .ggb in a directory, runs the lines of the .txt beside
#          it and writes the options, the default styles and the new elements.
# `two-views` loads every .ggb in a directory into an application with two graphics
#          views, runs the lines of the .txt beside it and writes the views.
# `window` reads every .xml in a directory and writes what the reader took of the
#          window: the perspective, its bars and the settings beside them.
# `tpairs` replays the upstream test methods of golden/t-pairs/scripts.jsonl and
#          writes what GeoGebra returns for every step to golden/t-pairs/verified.jsonl.
#          GGB_TPAIRS_SCRIPTS and GGB_TPAIRS_OUT name other files in golden/t-pairs
#          (the supplementary pairs of cases/make_xmlnumbers.py).
# `editor-tools` records the Classic pointer editor-tool replay fixture.
# `protocol` records the rows and steps of the construction protocol.
# `redefinitions` records what a new definition of an object does to the objects that read it.
# `clipboard` records the desktop object clipboard and the selection commands.
# `slots` records the output slots of root commands through save, reopen, undo and redo;
#          GGB_SLOTS_CASES and GGB_SLOTS_OUT name other files.
# `macros` records custom tools: how they are made, run, saved and changed.
# `macros --open <directory>` opens saved files and writes what is in them.
# `text-canvas` checks text pointer interaction and integer placement.
# `chart-pixels` records the colours of charts at the pixels of cases/chart_pixels.
# `kind-hits` records object visibility, hit pixels and texts for docs/kinds.csv.
# `chain`  times the bench() chain (see README.md); extra arguments are passed on.
# `real-files` opens every .ggb under a directory (default .claude/corpus) and writes one JSON
#          recording per file (default .claude/corpus/recordings): objects, presentation, saved
#          XML, and the states after slider and click-script steps. It compiles every harness
#          source first, so the run never uses stale classes.
# `fetch-giac` downloads and checks the Giac library of this system's platform, or of
#          GGB_HARNESS_GIAC_PLATFORM, and prints its path; it needs no Java.
# `fetch-desktop-prover` prepares the pinned Linux desktop prover libraries.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
build="$here/build"
cmd="${1:-}"
shift || true

: "${GEOGEBRA_SRC:?set GEOGEBRA_SRC to the root of a GeoGebra checkout}"
ggb="$(cd "$GEOGEBRA_SRC" && pwd)"
java_opts=(-Xms4g -Xmx4g -XX:+UseG1GC)
# Further options of every JVM the script starts, separated by spaces.
read -r -a java_opts_extra <<< "${GGB_HARNESS_JAVA_OPTS:-}"
java_opts+=(${java_opts_extra[@]+"${java_opts_extra[@]}"})

# The class path `build` wrote, on one line. GGB_HARNESS_CP_SED is a sed
# script for a run on another system than the one that built the harness,
# where the GeoGebra checkout and Gradle's directory have other paths
# (linux-x86_64.sh sets it).
classpath() {
  if [ -n "${GGB_HARNESS_CP_SED:-}" ]; then
    sed -e "$GGB_HARNESS_CP_SED" "$build/classpath.txt"
  else
    cat "$build/classpath.txt"
  fi
}

giac_version=70507

giac_platform() {
  case "${GGB_HARNESS_GIAC_PLATFORM:-$(uname -s):$(uname -m)}" in
    Darwin:arm64)
      giac_classifier=macosx-universal
      giac_member=libjavagiac-arm64.jnilib
      giac_sha=610da91a710e94c7cc9c1c3f21f0dc8ccd88faca692fbbcb04da82719e0816bf
      ;;
    Linux:x86_64)
      giac_classifier=linux-amd64
      giac_member=libjavagiac64.so
      giac_sha=3e30a4cac3a26372a9ee98bb377e5d52d234f9fb98270f681ceb641b8144cd29
      ;;
    *) return 1 ;;
  esac
  giac_dir="$build/giac/$giac_version/$giac_classifier"
}

fetch_giac() (
  mkdir -p "$giac_dir"
  local name="javagiac-$giac_version-natives-$giac_classifier.jar"
  local jar="$giac_dir/$name"
  local tmp
  tmp="$(mktemp -d "$giac_dir/.download.XXXXXX")"
  trap 'rm -rf "$tmp"' EXIT
  if [ ! -f "$jar" ] || ! printf '%s  %s\n' "$giac_sha" "$jar" | shasum -a 256 -c --status; then
    local release=https://repo.geogebra.net/releases/fr/ujf-grenoble/javagiac
    curl --fail --silent --show-error --location --retry 2 \
      "$release/$giac_version/$name" -o "$tmp/$name"
    printf '%s  %s\n' "$giac_sha" "$tmp/$name" | shasum -a 256 -c
    mv -f "$tmp/$name" "$jar"
  fi
  unzip -p "$jar" "$giac_member" > "$tmp/$giac_member"
  mv -f "$tmp/$giac_member" "$giac_dir/$giac_member"
)

enable_giac() {
  if ! giac_platform; then
    echo 'the Giac oracle requires macOS arm64 or Linux x86_64' >&2
    exit 2
  fi
  if [ ! -f "$giac_dir/$giac_member" ]; then
    echo 'run harness.sh build before enabling the Giac oracle' >&2
    exit 2
  fi
  java_opts+=("-DggbHarness.giac=$giac_dir/$giac_member")
}

# The undo points of UndoManagerD, for Session (`geokernel.harness.DesktopHistory`).
enable_desktop_history() {
  history="$(mktemp -d)"
  trap 'rm -rf "$history"' EXIT
  javac --release 17 -encoding UTF-8 -cp "$build/classes:$(classpath)" -d "$history" \
    "$here/src/desktop/java/geokernel/harness/DesktopHistory.java" \
    "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/main/undo/FileAppState.java"
  history_cp="$history:"
  java_opts+=("-Djava.io.tmpdir=$history" -DggbHarness.desktopHistory=true)
}

desktop_prover_dir="$build/prover-desktop"
desktop_giac_jar=javagiac-70501-natives-linux-amd64.jar
desktop_wu_jar=OpenGeoProver-20120725.jar

fetch_desktop_prover() (
  mkdir -p "$desktop_prover_dir"
  local tmp
  tmp="$(mktemp -d "$desktop_prover_dir/.download.XXXXXX")"
  trap 'rm -rf "$tmp"' EXIT
  fetch_jar() {
    local name="$1" path="$2" hash="$3" dest="$desktop_prover_dir/$1"
    if [ ! -f "$dest" ] || ! printf '%s  %s\n' "$hash" "$dest" | shasum -a 256 -c --status; then
      curl --fail --silent --show-error --location --retry 2 \
        "https://repo.geogebra.net/releases/$path/$name" -o "$tmp/$name"
      printf '%s  %s\n' "$hash" "$tmp/$name" | shasum -a 256 -c
      mv -f "$tmp/$name" "$dest"
    fi
  }
  fetch_jar "$desktop_giac_jar" fr/ujf-grenoble/javagiac/70501 \
    e70a7537dda886b2f1792d6f44ebce055253eaa56a09c86f2bd17c54c8e5817a
  fetch_jar "$desktop_wu_jar" com/ogprover/OpenGeoProver/20120725 \
    3a75cb7ebf9abc6eff84cb85ae84d1d0fa9300da7d83ec6ae6983ddfd822faee
  unzip -p "$desktop_prover_dir/$desktop_giac_jar" libjavagiac64.so > "$tmp/libjavagiac64.so"
  mv -f "$tmp/libjavagiac64.so" "$desktop_prover_dir/libjavagiac64.so"
)

enable_desktop_prover() {
  if [ "$(uname -s):$(uname -m)" != Linux:x86_64 ] || [ ! -f "$desktop_prover_dir/libjavagiac64.so" ]; then
    echo 'record desktop proofs through linux-x86_64.sh' >&2
    exit 2
  fi
  local sources="$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop"
  local classes="$desktop_prover_dir/classes"
  local wu="$desktop_prover_dir/$desktop_wu_jar"
  mkdir -p "$classes"
  javac --release 17 -encoding UTF-8 -cp "$build/classes:$(classpath):$wu" -d "$classes" \
    "$here/src/main/java/geokernel/harness/ProverOracle.java" \
    "$sources/util/ProverD.java" "$sources/kernel/prover/ProverReciosMethodD.java"
  desktop_prover_cp="$classes:$wu:"
  java_opts+=("-DggbHarness.giac=$desktop_prover_dir/libjavagiac64.so" "-DggbHarness.prover=desktop")
}

if [ "${GGB_HARNESS_CAS:-0}" = 1 ] || [ "$cmd" = cas-smoke ]; then
  if [ "$cmd" != build ]; then enable_giac; fi
fi

case "$cmd" in
  fetch-desktop-prover)
    fetch_desktop_prover
    ;;
  build)
    mkdir -p "$build/classes"
    if giac_platform; then fetch_giac; fi
    "$ggb/gradlew" -p "$ggb/source/shared" --console=plain -q \
      -I "$here/gradle/classpath.init.gradle" \
      "-DggbHarness.classpathFile=$build/classpath.txt" \
      :common-jre:ggbHarnessClasspath
    rm -rf "$build/classes"
    mkdir -p "$build/classes"
    # GifExport and ChartPixels need desktop classes and are compiled by their
    # commands below.
    javac --release 17 -encoding UTF-8 -Xlint:all,-processing \
      -cp "$(cat "$build/classpath.txt")" -d "$build/classes" \
      $(find "$here/src/main/java" -name '*.java' ! -name GifExport.java ! -name ChartPixels.java | sort)
    echo "built into $build/classes"
    ;;
  golden)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    if [ "$#" -eq 1 ] && [ "$1" = parity-scenarios ]; then
      probe="$(mktemp -d)"
      trap 'rm -rf "$probe"' EXIT
      cp="$build/classes:$(classpath)"
      src="$here/src/main/java/geokernel/harness"
      sources=("$src/ToolPointer.java" "$src/Session.java" "$src/Json.java" "$src/GiacOracle.java" "$src/ProverOracle.java"
        "$src/HistoryApp.java" "$here/src/desktop/java/geokernel/harness/DesktopHistory.java")
      harness_revision="$(cat "${sources[@]}" | sha256sum)"
      javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "${sources[@]}" \
        "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/main/undo/FileAppState.java"
      java "${java_opts[@]}" -Djava.io.tmpdir="$probe" -cp "$probe:$cp" geokernel.harness.ToolPointer --parity \
        "$here/cases/pointer/parity-scenarios.json" \
        "$repo/crates/geo-mcp/tests/fixtures/parity_scenario_capture.json" "$commit" "${harness_revision%% *}"
      exit
    fi
    if [ "$#" -gt 0 ]; then
      files=()
      for group in "$@"; do
        files+=("$here/cases/$group.json")
        reference="$here/cases/reference/$group.json"
        if [ -f "$reference" ]; then files+=("$reference"); fi
      done
    else
      shopt -s nullglob
      files=("$here"/cases/*.json "$here"/cases/reference/*.json)
    fi
    for file in "${files[@]}"; do
      (
        output="$repo/golden"
        run_golden() {
          java "${java_opts[@]}" -cp "${desktop_prover_cp:-}${history_cp:-}$build/classes:$(classpath)" \
            geokernel.harness.GoldenGenerator "$file" "$output" "$commit" "$@"
        }
        if [ "${file##*/}" = parsefunctions.json ]; then
          # Identical cases exercise two different Desktop installations.
          # Keep the no-CAS files even when explicitly requesting Giac.
          if [ "${GGB_HARNESS_CAS:-0}" != 1 ]; then
            run_golden ${GGB_HARNESS_TOPICS:+"$GGB_HARNESS_TOPICS"}
          fi
          topics=""
          for topic in fractionalpart fractionalcas casreuse caslifetime casconstants casrename casbindings; do
            case ",${GGB_HARNESS_TOPICS:-}," in
              ,,|*,"$topic",*) topics="${topics:+$topics,}$topic" ;;
            esac
          done
          if [ -n "$topics" ]; then
            if [ "${GGB_HARNESS_CAS:-0}" != 1 ]; then enable_giac; fi
            output="$repo/crates/geo-golden/tests/fixtures/giac"
            run_golden "$topics"
          fi
          exit
        fi
        if [ "${GGB_HARNESS_CAS:-0}" != 1 ]; then
          case "${file##*/}" in
            calculus.json)
              run_golden '!degree'
              enable_giac
              run_golden degree
              exit
              ;;
            funcanalysis.json)
              run_golden '!asymptote,discontinuity,curvatureupstream'
              enable_giac
              run_golden 'asymptote,discontinuity,curvatureupstream'
              exit
              ;;
            odesymbolic.json)
              run_golden nocas
              enable_giac
              run_golden '!nocas'
              exit
              ;;
            curvepairs.json)
              run_golden nocas
              enable_giac
              run_golden '!nocas'
              exit
              ;;
            cas.json|cascell.json|casview.json|locusequation.json|envelope.json|rootgrowth.json) enable_giac ;;
          esac
        fi
        case "${file##*/}" in
          prove.json|relationdetails.json) enable_desktop_prover ;;
          spreadsheet_drawing.json) enable_desktop_history ;;
        esac
        if [ -n "${GGB_HARNESS_TOPICS:-}" ]; then
          run_golden "$GGB_HARNESS_TOPICS"
        else
          run_golden
        fi
      )
    done
    ;;
  chain)
    java "${java_opts[@]}" -cp "$build/classes:$(classpath)" \
      geokernel.harness.ChainTiming "$@"
    ;;
  ggb)
    sample="${1:-1}"
    zipstep="${2:-50}"
    if [ "$#" -gt 2 ]; then
      files=("$here/cases/$3.json")
    else
      files=("$here"/cases/*.json)
    fi
    for file in "${files[@]}"; do
      # CAS-only cases have no construction output to export.
      if [ "${file##*/}" = cascell.json ]; then continue; fi
      (
        if [ "${GGB_HARNESS_CAS:-0}" != 1 ]; then
          case "${file##*/}" in
            cas.json|casview.json|odesymbolic.json|locusequation.json|envelope.json|curvepairs.json|prove.json|relationdetails.json)
              enable_giac ;;
          esac
        fi
        case "${file##*/}" in
          prove.json|relationdetails.json) java_opts+=("-DggbHarness.prover=1") ;;
        esac
        java "${java_opts[@]}" -cp "$build/classes:$(classpath)" \
          geokernel.harness.GgbExporter "$file" "$repo/golden/ggb" "$sample" "$zipstep"
      )
    done
    ;;
  saved)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -cp "$cp" -d "$probe" "$src/SavedExporter.java" "$src/SavedImages.java"
    java "${java_opts[@]}" -cp "$probe:$cp" \
      geokernel.harness.SavedExporter "$here/saved/saved.json" "$repo/golden/ggb/saved" "$@"
    ;;
  tool-pointer)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -cp "$cp" -d "$probe" "$src/ToolPointer.java" "$src/Session.java" "$src/Json.java" "$src/GiacOracle.java" "$src/ProverOracle.java" "$src/HistoryApp.java"
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.ToolPointer \
      "$here/cases/pointer/tool_pointer.json" "$repo/crates/geo-mcp/tests/fixtures/pointer_scenarios.json" \
      "$repo/crates/geo-mcp/tests/fixtures/tool_pointer_capture.json" "$GEOGEBRA_REV"
    ;;
  canvas-review)
    # Compile only the review probes against the existing harness build.
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -cp "$cp" -d "$probe" "$src/SavedExporter.java" "$src/CanvasReview.java"
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.SavedExporter \
      "$here/saved/saved.json" "$repo/golden/ggb/saved" input-rounding canvas-sector
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.CanvasReview \
      "$here/cases/canvas.json" "$here/cases/controls.json" \
      "$repo/golden/ggb/saved/saved-input-box-001.xml"
    ;;
  tpairs)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    java "${java_opts[@]}" -cp "$build/classes:$(classpath)" \
      geokernel.harness.TPairs "$repo/golden/t-pairs/${GGB_TPAIRS_SCRIPTS:-scripts.jsonl}" \
      "$repo/golden/t-pairs/${GGB_TPAIRS_OUT:-verified.jsonl}" "$commit" "$@"
    ;;
  gif-export)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    desktop="$ggb/source/desktop"
    awt="$desktop/canvas-desktop/src/main/java/org/geogebra/desktop/awt"
    util="$desktop/desktop/src/main/java/org/geogebra/desktop/gui/util"
    cp="$(classpath)"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" \
      "$awt"/*.java "$util"/{AnimatedGifEncoder,LZWEncoder,NeuQuant}.java \
      "$here/src/main/java/geokernel/harness/GifExport.java"
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.GifExport "$@"
    ;;
  chart-pixels)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" \
      "$ggb/source/desktop/canvas-desktop/src/main/java/org/geogebra/desktop/awt"/*.java \
      "$src/Json.java" "$src/ChartPixels.java"
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.ChartPixels \
      "$here/cases/chart_pixels/inputs.json" "$repo/golden/ggb/saved" \
      "$repo/crates/geo-app/tests/fixtures/chart_pixels.txt" "$commit" "$@"
    ;;
  export-snapshot)
    exec java "${java_opts[@]}" -Xms32m -Xmx512m -Djava.awt.headless=true -cp "$build/classes:$(classpath)" \
      geokernel.harness.ExportSnapshot "$@"
    ;;
  options-snapshot)
    exec java "${java_opts[@]}" -Xms32m -Xmx512m -Djava.awt.headless=true -cp "$build/classes:$(classpath)" \
      geokernel.harness.OptionsSnapshot "$@"
    ;;
  reload)
    java "${java_opts[@]}" -cp "$build/classes:$(classpath)" \
      geokernel.harness.Reload "$@"
    ;;
  editor-tools)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath):$ggb/source/shared/common-jre/build/libs/common-jre-test-fixtures.jar"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -cp "$cp" -d "$probe" "$src/Json.java" "$src/EditorTools.java"
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.EditorTools       "$here/cases/editor_tools/inputs.json" "$repo/crates/geo-mcp/tests/fixtures/editor_tool_scenarios.json"
    ;;
  protocol)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/ProtocolRows.java" \
      "$src/HistoryApp.java" "$here/src/desktop/java/geokernel/harness/DesktopHistory.java" \
      "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/main/undo/FileAppState.java"
    java "${java_opts[@]}" -Djava.io.tmpdir="$probe" -cp "$probe:$cp" geokernel.harness.ProtocolRows \
      "$here/cases/protocol/inputs.json" "$repo/crates/geo-app-core/tests/fixtures/protocol.json"
    ;;
  redefinitions)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/Redefinitions.java" \
      "$src/HistoryApp.java" "$here/src/desktop/java/geokernel/harness/DesktopHistory.java" \
      "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/main/undo/FileAppState.java"
    java "${java_opts[@]}" -Djava.io.tmpdir="$probe" -cp "$probe:$cp" geokernel.harness.Redefinitions \
      "${1:-$here/cases/redefinitions/inputs.json}" \
      "${2:-$repo/crates/geo-golden/tests/fixtures/redefinitions.json}"
    ;;
  clipboard)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/ClipboardProbe.java" \
      "$src/HistoryApp.java" "$here/src/desktop/java/geokernel/harness/DesktopHistory.java" \
      "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/main/undo/FileAppState.java" \
      "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/util/CopyPasteD.java"
    java "${java_opts[@]}" -Djava.io.tmpdir="$probe" -cp "$probe:$cp" geokernel.harness.ClipboardProbe \
      "$here/cases/clipboard/inputs.json" "$repo/crates/geo-golden/tests/fixtures/clipboard.json" "$commit"
    ;;
  slots)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/SlotProbe.java" \
      "$src/HistoryApp.java" "$here/src/desktop/java/geokernel/harness/DesktopHistory.java" \
      "$ggb/source/desktop/desktop/src/main/java/org/geogebra/desktop/main/undo/FileAppState.java"
    java "${java_opts[@]}" -Djava.io.tmpdir="$probe" -cp "$probe:$cp" geokernel.harness.SlotProbe \
      "${GGB_SLOTS_CASES:-$here/cases/slots/inputs.json}" \
      "${GGB_SLOTS_OUT:-$repo/crates/geo-app-core/tests/fixtures/output_slots.json}" "$commit"
    ;;
  two-views)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -cp "$cp" -d "$probe" "$src/Json.java" "$src/GiacOracle.java" "$src/TwoViews.java"
    java "${java_opts[@]}" -Xms32m -Xmx512m -Djava.awt.headless=true -cp "$probe:$cp" \
      geokernel.harness.TwoViews "$@"
    ;;
  window)
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -cp "$cp" -d "$probe" "$src/Json.java" "$src/LayoutSnapshot.java"
    java "${java_opts[@]}" -Xms32m -Xmx512m -Djava.awt.headless=true -cp "$probe:$cp" \
      geokernel.harness.LayoutSnapshot "$@"
    ;;
  macros)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/ExportSnapshot.java" \
      "$src/MacroProbe.java"
    if [ "${1:-}" = --open ]; then
      java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.MacroProbe "$@"
      exit
    fi
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.MacroProbe \
      "$here/cases/macros/inputs.json" "$repo/crates/geo-golden/tests/fixtures/macros.json" "$commit"
    ;;
  toolbars)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/ToolbarProbe.java"
    if [ "${1:-}" = --open ]; then
      java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.ToolbarProbe "$@"
      exit
    fi
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.ToolbarProbe \
      "$here/cases/toolbars/inputs.json" "$repo/crates/geo-golden/tests/fixtures/toolbars.json" "$commit"
    ;;
  text-canvas)
    java "${java_opts[@]}" -cp "$build/classes:$(classpath)" \
      geokernel.harness.TextCanvas
    ;;
  kind-hits)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$build/classes:$(classpath)"
    src="$here/src/main/java/geokernel/harness"
    javac --release 17 -encoding UTF-8 -cp "$cp" -d "$probe" "$src/Json.java" "$src/KindHits.java"
    java "${java_opts[@]}" -cp "$probe:$cp" geokernel.harness.KindHits \
      "$here/cases/kindhits/inputs.json" "$repo/crates/geo-golden/tests/fixtures/kind_hits.json" "$commit"
    ;;
  real-files)
    commit="${GEOGEBRA_REV:-$(git -C "$ggb" rev-parse HEAD)}"
    corpus="${1:-$repo/.claude/corpus}"
    recordings="${2:-$corpus/recordings}"
    probe="$(mktemp -d)"
    trap 'rm -rf "$probe"' EXIT
    cp="$(classpath)"
    javac --release 17 -encoding UTF-8 -nowarn -cp "$cp" -d "$probe" \
      $(find "$here/src/main/java" -name '*.java' ! -name GifExport.java ! -name ChartPixels.java | sort)
    java "${java_opts[@]}" -Xms32m -Xmx2g -Djava.awt.headless=true -cp "$probe:$cp" \
      geokernel.harness.RealFiles "$corpus" "$recordings" "$commit"
    ;;
  cas-smoke)
    java "${java_opts[@]}" -cp "$build/classes:$(classpath)" \
      geokernel.harness.GiacOracle
    ;;
  fetch-giac)
    if ! giac_platform; then
      echo 'the Giac oracle requires macOS arm64 or Linux x86_64' >&2
      exit 2
    fi
    fetch_giac
    echo "$giac_dir/$giac_member"
    ;;
  *)
    echo "usage: GEOGEBRA_SRC=<checkout> $0 build|golden|chain|ggb|saved|gif-export|chart-pixels|export-snapshot|options-snapshot|reload|tpairs|editor-tools|protocol|redefinitions|clipboard|slots|two-views|window|macros|text-canvas|kind-hits|real-files|cas-smoke|fetch-giac" >&2
    exit 2
    ;;
esac
