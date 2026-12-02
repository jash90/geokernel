#!/usr/bin/env bash
# Stage one already-built desktop variant and print the resulting archive.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$here/../.."
variant="${1:?usage: package-desktop.sh <variant> <binaries-dir> <cargo-build-messages>}"
binaries="${2:?missing binaries directory}"
messages="${3:?missing JSON build messages of the cargo build}"
case "$variant" in
  geokernel | geokernel-giac) ;;
  *) echo "invalid variant: $variant" >&2; exit 2 ;;
esac

if [ "$variant" = geokernel-giac ]; then
  source_path="$("$here/fetch-source.sh")"
fi

verify() {
  if command -v shasum >/dev/null; then
    printf '%s  %s\n' "$1" "$2" | shasum -a 256 -c --status
  else
    printf '%s  %s\n' "$1" "$2" | sha256sum -c --status
  fi
}

suffix=''
python=python3
case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  MINGW* | MSYS* | CYGWIN*) os=windows; suffix=.exe; python=python ;;
  *) echo 'unsupported packaging host' >&2; exit 2 ;;
esac
platform="$os-$(uname -m)"
out=target/dist
mkdir -p "$out"
tmp="$(mktemp -d "$out/.stage.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
root="$tmp/$variant"
mkdir -p "$root"
cp NOTICE LICENSE "$root/"
# NOTICE names these files; the binaries embed the fonts and crates.
mkdir "$root/licenses"
cp -R tools/release/licenses/fonts "$root/licenses/fonts"
"$python" -I - "$messages" "$root/licenses" <<'PY'
import sys
from pathlib import Path

sys.path.insert(0, str(Path.cwd() / "tools/release"))
from dependency_notices import copy_crate_notices, copy_rust_notices

messages, licenses = map(Path, sys.argv[1:])
copy_crate_notices(messages, licenses / "crates")
copy_rust_notices(licenses / "rust")
PY
cp "$binaries/geokernel$suffix" "$root/"
printf 'geokernel %s\nPlatform %s\n' "$(git rev-parse HEAD)" "$platform" > "$root/REVISION"

app_dir="$root"
if [ "$os" = macos ]; then
  contents="$root/geokernel.app/Contents"
  app_dir="$contents/MacOS"
  mkdir -p "$app_dir"
  cat > "$contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>geokernel-app</string>
  <key>CFBundleIdentifier</key><string>org.geokernel.app</string>
  <key>CFBundleName</key><string>geokernel</string>
  <key>CFBundlePackageType</key><string>APPL</string>
</dict>
</plist>
PLIST
fi
cp "$binaries/geokernel-app$suffix" "$app_dir/"

if [ "$variant" = geokernel-giac ]; then
  source_archive=giac-70507-source.archive
  cp "$source_path" "$root/$source_archive"
  printf '\nGiac 70507 corresponding source\nSHA-256: %s  %s\n' \
    "$GIAC_SOURCE_SHA256" "$source_archive" >> "$root/NOTICE"
  library="$("$here/fetch.sh")"
  cp "$library" "$root/"
  if [ "$os" = macos ]; then
    mkdir "$contents/Frameworks"
    cp "$library" "$contents/Frameworks/"
    ln -s "../Frameworks/$(basename "$library")" "$app_dir/$(basename "$library")"
  fi
  printf 'Giac javagiac 70507 (%s)\n' "$(basename "$library")" >> "$root/REVISION"
  cp "$here/source-offer.txt" "$root/SOURCE-OFFER.txt"
  git archive --format=tar.gz --prefix=geokernel-source/ HEAD > "$root/geokernel-source.tar.gz"
  gpl_sha=3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986
  curl --fail --silent --show-error --location --retry 2 \
    https://www.gnu.org/licenses/gpl-3.0.txt -o "$root/GPL-3.0.txt"
  verify "$gpl_sha" "$root/GPL-3.0.txt"
fi

archive="$variant-$platform.tar.gz"
tar -C "$tmp" -czf "$tmp/$archive" "$variant"
mv -f "$tmp/$archive" "$out/$archive"
echo "$out/$archive"
