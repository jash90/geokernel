#!/usr/bin/env python3
"""Build the GMP/MPFR corresponding-source bundle for the Giac libraries.

    python3 -I tools/giac/dependency-bundle.py OUT.tar.gz [--cache DIR]

The bundle holds, for each platform, the GNU release archives of the GMP
and MPFR versions linked into that platform's Giac library, their GNU
signatures, and BUILD.md from tools/giac/dependency-build/. Every archive
is checked against the SHA-256 pinned below. The output is byte-identical
on every machine (fixed tar metadata, stored deflate blocks), and the
script refuses a result whose SHA-256 is not BUNDLE_SHA256.
"""

import argparse
import hashlib
import io
from pathlib import Path
import struct
import sys
import tarfile
import urllib.request
import zlib

HERE = Path(__file__).resolve().parent
GNU = "https://ftp.gnu.org/gnu"

# Release archives and their detached signatures, as published by GNU.
ARCHIVES = {
    "gmp-5.1.2.tar.xz": "c7d943a6eceb4f0d3d3ab1176aec37853831cdfa281e012f8a344ba3ceefcbc2",
    "gmp-5.1.2.tar.xz.sig": "ee7b0f56a8bf194a8e449530e6ff648f2e4c9315c2bd2208938105539a29d642",
    "gmp-6.0.0a.tar.xz": "9156d32edac6955bc53b0218f5f3763facb890b73a835d5e1b901dcf8eb8b764",
    "gmp-6.0.0a.tar.xz.sig": "23e7f24a4870dea35b4f0a066229a6bfa77cf03c4376e72a885eac63c6e4adf4",
    "gmp-6.2.1.tar.xz": "fd4829912cddd12f84181c3451cc752be224643e87fac497b69edddadc49b4f2",
    "gmp-6.2.1.tar.xz.sig": "ca80ff2ec56fea0bf0e2be142d6f5df9e04fcbf7bc7a9326cf382b394dd8d87d",
    "gmp-6.3.0.tar.xz": "a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898",
    "gmp-6.3.0.tar.xz.sig": "94def8c1a731854de684689126046ec93589147abd4cd0025f12d741d323aa82",
    "mpfr-3.1.2.tar.xz": "399d0f47ef6608cc01d29ed1b99c7faff36d9994c45f36f41ba250147100453b",
    "mpfr-3.1.2.tar.xz.sig": "a8bcb3753e204b0ea387005d5122f466f818f04687957e42ca2b0892eb135c32",
    "mpfr-4.1.0.tar.xz": "0c98a3f1732ff6ca4ea690552079da9c597872d30e96ec28414ee23c95558a7f",
    "mpfr-4.1.0.tar.xz.sig": "681220885640e2918a52a6d8ac1e3fd9dc2a7f6f62d5aae0d99665b981d84cff",
    "mpfr-4.2.1.tar.xz": "277807353a6726978996945af13e52829e3abd7a9a5b7fb2793894e18f1fcbb2",
    "mpfr-4.2.1.tar.xz.sig": "9fc30cf79beae3e4b06520611ad47dbc69cc5953b06f79cb228334066ecf4e97",
}

# GMP and MPFR versions in each platform's Giac library (see each BUILD.md).
PLATFORMS = {
    "linux-x86_64": ("gmp-6.0.0a.tar.xz", "mpfr-3.1.2.tar.xz"),
    "macos-arm64": ("gmp-6.2.1.tar.xz", "mpfr-4.1.0.tar.xz"),
    "macos-x86_64": ("gmp-5.1.2.tar.xz", "mpfr-3.1.2.tar.xz"),
    "windows-x86_64": ("gmp-6.3.0.tar.xz", "mpfr-4.2.1.tar.xz"),
}

BUNDLE_NAME = "giac-70507-dependency-source.tar.gz"
BUNDLE_SHA256 = "a7e271626b33779226c5e6d8c8bf12a3b44ae8afde749453d6b2b87f323de479"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def archive(name, cache):
    """Return the bytes of a pinned GNU archive, downloading it once."""
    path = cache / name
    if path.is_file() and sha256(path.read_bytes()) == ARCHIVES[name]:
        return path.read_bytes()
    project = name.split("-", 1)[0]
    with urllib.request.urlopen(f"{GNU}/{project}/{name}", timeout=300) as response:
        data = response.read()
    if sha256(data) != ARCHIVES[name]:
        raise ValueError(f"{name} does not match its pinned SHA-256")
    cache.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return data


def entries(cache):
    """The bundle's files in archive order: (path, bytes)."""
    files = []
    for platform, (gmp, mpfr) in sorted(PLATFORMS.items()):
        files.append((f"{platform}/BUILD.md", (HERE / "dependency-build" / f"{platform}.md").read_bytes()))
        for directory, name in (("gmp", gmp), ("mpfr", mpfr)):
            for member in (name, name + ".sig"):
                files.append((f"{platform}/{directory}/{member}", archive(member, cache)))
    return files


def tar_bytes(files):
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        directories = sorted({str(Path(path).parent) for path, _ in files}
                             | {str(Path(path).parent.parent) for path, _ in files} - {"."})
        for name in directories:
            info = tarfile.TarInfo(name + "/")
            info.type, info.mode = tarfile.DIRTYPE, 0o755
            tar.addfile(info)
        for name, data in files:
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), 0o644
            tar.addfile(info, io.BytesIO(data))
    return buffer.getvalue()


def gzip_stored(data):
    """gzip with stored deflate blocks: the same bytes with every zlib."""
    out = bytearray(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\xff")
    blocks = [data[i:i + 0xFFFF] for i in range(0, len(data), 0xFFFF)] or [b""]
    for index, block in enumerate(blocks):
        out.append(1 if index == len(blocks) - 1 else 0)
        out += struct.pack("<HH", len(block), len(block) ^ 0xFFFF) + block
    out += struct.pack("<II", zlib.crc32(data) & 0xFFFFFFFF, len(data) & 0xFFFFFFFF)
    return bytes(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=Path)
    parser.add_argument("--cache", type=Path, default=HERE / "build/dependency-source")
    args = parser.parse_args()
    bundle = gzip_stored(tar_bytes(entries(args.cache)))
    digest = sha256(bundle)
    if digest != BUNDLE_SHA256:
        sys.exit(f"the bundle has SHA-256 {digest}, expected {BUNDLE_SHA256}")
    args.out.write_bytes(bundle)
    print(f"{digest}  {args.out}")


if __name__ == "__main__":
    main()
