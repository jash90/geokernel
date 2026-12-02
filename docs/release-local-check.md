# Local release check, 2026-12-01

These checks ran on an Apple Silicon Mac with macOS 27.2.1, the Command Line
Tools 27.2 (Apple clang 21.0.0) and Rust 1.100.0. The packages were built
from `stack-base-16` (dc0af209) and staged with the release scripts of the
same branch. The EUPL package used the workflow's own build and packaging
commands. The GPL binary was cross-compiled with `--target x86_64-apple-darwin`,
and the Giac scripts ran through an x86_64 `bash` wrapper, because the
workflow builds that row on an Intel runner. Signing was off, as in an
unsigned dispatch.
[release.md](release.md) describes the workflow.

## Giac for Apple Silicon

| Step | Result |
| --- | --- |
| `tools/giac/build-arm64.sh` from the verified Giac 70507, GMP 6.2.1 and MPFR 4.1.0 archives | passed in 22 min 16 s (single job, `nice`) |
| GMP `make check` | 175 tests, 0 failures |
| MPFR `make check` | 183 tests, 3 skipped, 0 failures |
| Library | `libjavagiac.dylib`, arm64 only, `minos 11.0`, 18,131,584 bytes, no `x18`/`w18` instruction |
| SHA-256 | `6a67d4fef5d15d029c1b2011c94fd113293b85510ce1d747f4bdedc16047ecfa`, the same as three earlier rebuilds on this Mac |
| `tools/giac/verify-arm64.sh` (pinned GeoGebra 112919f2, JDK 17, `-Xint`) | JNI smoke `NextPrime(100)` = 101. All 1,966 Giac exchanges matched the Intel macOS fixture in order (92 s). |
| Rust bridge (`geo-giac` example `replay`, loader pin swapped in a scratch copy only) | 1,966 same, 0 different |
| `packaging_release.py arm64-gate` with that digest | refused, as intended: the loader still pins the publisher build `a2ed7741…` |

## Packages

| Edition | Assets (bytes) | Installed app | `--version` |
| --- | --- | --- | --- |
| EUPL, macOS arm64 | `.app.zip` 19,885,561 · `.dmg` 21,402,905 · `.pkg` 19,134,279 | 33 MB | `geokernel 1.0.0 \| EUPL-1.2 \| Giac disabled` |
| GPL, macOS x86_64 (run under Rosetta 2) | `.app.zip` 57,800,124 · `.dmg` 60,371,162 · `.pkg` 56,997,414 | 82 MB | `geokernel 1.0.0 \| GPL-3.0-or-later with Giac \| Giac loaded` |

The script checked `--version` and the packaged notices in the extracted
ZIP and in the mounted disk image. The installer package was expanded with
`pkgutil --expand-full` into a scratch directory and checked the same way.
The script's final `sudo installer` step did not run here. For EUPL it
stopped because `/Applications/geokernel.app` already exists. For GPL it
stopped at the sudo password prompt. CI runs that step for the EUPL rows on
pull requests that touch the release paths. No GPL package has been
installed in CI yet, because the GPL rows need the source inputs.

EUPL bundle contents: `Contents/MacOS/geokernel-app` (the only Mach-O file),
`Info.plist`, and `Resources/` with `LICENSE`, `NOTICE`, `REVISION`,
`geokernel-source.tar.gz`, `geokernel.icns` and `licenses/` (`crates` for 159
crates, `fonts`, `rust`). The Giac scan found no file named `*giac*`, no
`Java_javagiac_giacJNI_` or `libjavagiac` string, and no Giac library. The
binary links only system frameworks. Its one `dlopen` import comes from
`wgpu-hal` through `libloading`. `geo-giac` is compiled without its `giac`
feature, which carries no loader. The only text hits for "Giac" are the
version string (`Giac disabled`), `NOTICE`, and the application's own source
archive.

GPL bundle contents: everything above, plus
`Frameworks/libjavagiac.jnilib`, which is the publisher's Intel build with the
pinned SHA-256 `b9abc2ab…`. `Resources/` also holds `GPL-3.0.txt` (GNU text,
SHA-256 `3972dc97…`), `SOURCE-OFFER.txt`, `giac-70507-source.archive` (the
verified `a7f63cf3…`) and `giac-dependency-source.tar.gz`. `NOTICE` records
both source digests. `CFBundleIdentifier` is `org.example.geokernel.giac`.

The GPL run needs the owner-reviewed GMP/MPFR bundle
(`GIAC_DEPENDENCY_SOURCE_URL`). None exists yet, so the workflow's
`source-gate` stops with "download requires an HTTPS URL and a lowercase
SHA-256". For this check, an uncommitted driver supplied a local stand-in in
its place. The stand-in held the signed GNU release archives of the
documented versions, and each `BUILD.md` says it is not the corresponding
source. Every other step and download was the workflow's own. The GPL
package above therefore shows the layout. It is not a publishable artifact.

## Static checks

- `actionlint 1.7.12` passed for `release.yml` and `package-desktop.yml`.
- `shellcheck` passed for every script in `tools/giac` and `tools/release`.
- `python3 -m unittest discover -s tools/release` passed 16 tests.
- `release_matrix.py false` gives the three EUPL rows. `release_matrix.py
  true` adds the Linux, Windows and Intel macOS GPL rows. A `true` second
  argument adds the opt-in arm64 GPL row and nothing else.
