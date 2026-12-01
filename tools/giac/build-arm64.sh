#!/usr/bin/env bash
# Rebuild javagiac 70507 with generic GMP for native Apple Silicon.
set -euo pipefail

if [[ $# != 4 ]]; then
    echo 'usage: build-arm64.sh <giac-source.tar.gz> <gmp-6.2.1.tar.xz> <mpfr-4.1.0.tar.xz> <new-build-dir>' >&2
    exit 2
fi

giac_source="$1"
gmp_source="$2"
mpfr_source="$3"
giac_sha=a7f63cf3cd19040b81be7e35ccf0a396d2b2d9629a6db902c47529cf95ef6e36
gmp_sha=fd4829912cddd12f84181c3451cc752be224643e87fac497b69edddadc49b4f2
mpfr_sha=0c98a3f1732ff6ca4ea690552079da9c597872d30e96ec28414ee23c95558a7f

verify() {
    printf '%s  %s\n' "$1" "$2" | shasum -a 256 -c
}

if [[ "$(uname -sm)" != "Darwin arm64" ]]; then
    echo 'A native Apple Silicon macOS shell is required.' >&2
    exit 2
fi
verify "$giac_sha" "$giac_source"
verify "$gmp_sha" "$gmp_source"
verify "$mpfr_sha" "$mpfr_source"

export MACOSX_DEPLOYMENT_TARGET=11.0
SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
CC="$(xcrun --find clang)"
JAVA_HOME="$(/usr/libexec/java_home -v 17)"
export SDKROOT CC JAVA_HOME
test -e "$SDKROOT/usr/include/c++/v1/cstddef"
test -f "$JAVA_HOME/include/darwin/jni_md.h"
command -v cmake >/dev/null

mkdir "$4"
out="$(cd "$4" && pwd -P)"
gmp="$out/gmp-6.2.1"
mpfr="$out/mpfr-4.1.0"
tar -xf "$gmp_source" -C "$out"
tar -xf "$mpfr_source" -C "$out"
(
    cd "$gmp"
    ./configure --build="$(./config.guess)" --disable-assembly \
        --disable-shared --enable-static --with-pic
    nice -n 15 make -j 1
    nice -n 15 make -j 1 check
) >"$out/gmp.log" 2>&1
(
    cd "$mpfr"
    ./configure --with-gmp-include="$gmp" --with-gmp-lib="$gmp/.libs" \
        --with-pic --disable-shared --enable-static --disable-thread-safe \
        --disable-decimal-float
    nice -n 15 make -j 1
    nice -n 15 make -j 1 check
) >"$out/mpfr.log" 2>&1

source_dir="$out/source"
build_dir="$out/build"
mkdir "$source_dir"
tar -xzf "$giac_source" -C "$source_dir" --strip-components 1 \
    --exclude '*/src/jni/prebuilt/*' --exclude '*/src/giac/headers/gmp.h' \
    --exclude '*/src/giac/headers/gmpxx.h' --exclude '*/src/giac/headers/mpfr.h'
headers="$source_dir/src/giac/headers"
ln -s "$gmp/gmp.h" "$headers/gmp.h"
ln -s "$gmp/gmpxx.h" "$headers/gmpxx.h"
ln -s "$mpfr/src/mpfr.h" "$headers/mpfr.h"
deps="$source_dir/src/jni/prebuilt/osx/aarch64"
mkdir -p "$deps"
cp "$gmp/.libs/libgmp.a" "$mpfr/src/.libs/libmpfr.a" "$deps/"
python3 - "$source_dir/CMakeLists.txt" "$gmp" "$mpfr/src" "$JAVA_HOME" <<'PY'
from pathlib import Path
import sys

recipe = Path(sys.argv[1])
source = recipe.read_text()
old = "/maccatalyst/x86_64/"
misspelling = "DONT_USE_LIBLAPLACK"
if source.count(old) != 2 or source.count(misspelling) != 1:
    raise SystemExit("Unexpected javagiac CMake recipe")
source = source.replace(old, "/osx/aarch64/")
source = source.replace(misspelling, "DONT_USE_LIBLAPACK")
gmp, mpfr, java = sys.argv[2:]
recipe.write_text(source + (
    "\ntarget_include_directories(javagiac BEFORE PRIVATE "
    f'"{gmp}" "{mpfr}" "{java}/include" "{java}/include/darwin")\n'
))
PY
cmake -S "$source_dir" -B "$build_dir" -G 'Unix Makefiles' \
    -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DCMAKE_OSX_ARCHITECTURES=arm64 \
    -DCMAKE_OSX_DEPLOYMENT_TARGET="$MACOSX_DEPLOYMENT_TARGET" \
    -DCMAKE_OSX_SYSROOT="$SDKROOT" \
    -DCMAKE_CXX_STANDARD_INCLUDE_DIRECTORIES="$SDKROOT/usr/include/c++/v1" \
    -DCMAKE_BUILD_TYPE=Release >"$out/configure.log" 2>&1
for dep in libmpfr.a libgmp.a; do
    grep -Fq "$deps/$dep" "$build_dir/CMakeFiles/javagiac.dir/link.txt"
done
nice -n 15 cmake --build "$build_dir" --parallel 1 >"$out/javagiac.log" 2>&1

library="$build_dir/libjavagiac.dylib"
test "$(xcrun lipo -archs "$library")" = arm64
xcrun vtool -show-build "$library" >"$out/target.log"
grep -Eq '^[[:space:]]+minos 11\.0$' "$out/target.log"
xcrun otool -tvV "$library" >"$out/disassembly.log"
if grep -Eq '(^|[^[:alnum:]_])[wx]18([^[:alnum:]_]|$)' "$out/disassembly.log"; then
    echo 'The rebuilt library contains an instruction using reserved x18/w18.' >&2
    exit 1
fi
rm "$out/disassembly.log"

{
    printf '%s  %s\n' "$giac_sha" giac-70507-source.tar.gz
    printf '%s  %s\n' "$gmp_sha" gmp-6.2.1.tar.xz
    printf '%s  %s\n' "$mpfr_sha" mpfr-4.1.0.tar.xz
    cd "$out"
    shasum -a 256 build/libjavagiac.dylib
} >"$out/SHA256SUMS"
printf '%s\n' "$library"
