# Releasing the desktop packages

This is the operator's guide to the [Release packages](../.github/workflows/release.yml)
workflow. The build, packaging, smoke tests, checksums and publication are
automated. The owner supplies the signing secrets, uploads the Giac build
inputs once (see [Giac build inputs](#giac-build-inputs)), takes the
decisions listed at the end, then runs the manual checklist.
[tools/release/README.md](../tools/release/README.md) lists the pinned
build inputs. [cas-giac.md](cas-giac.md) explains the GPL edition.
[release-local-check.md](release-local-check.md) records the last local run
of these steps on a Mac. The separate manual
[Package desktop builds](../.github/workflows/package-desktop.yml) workflow
produces plain `.tar.gz` archives for testing, not release assets.

## Packages

| System | Edition | Runner | Assets | Signing |
| --- | --- | --- | --- | --- |
| macOS arm64 | EUPL | `macos-latest` | `.app.zip`, `.dmg`, `.pkg` | optional, Developer ID and notarization |
| macOS x86_64 | GPL | `macos-15-intel` | `.app.zip`, `.dmg`, `.pkg` | never (the publisher's Intel Giac library is unsigned) |
| macOS arm64 | GPL | `macos-latest` | `.app.zip`, `.dmg`, `.pkg` | never (signing would change the pinned rebuilt library) |
| Windows x86_64 | EUPL, GPL | `windows-latest` | `-setup.exe` (Inno Setup, per user) | optional, Authenticode |
| Linux x86_64 | EUPL, GPL | `ubuntu-latest`, Ubuntu 24.04 container | `.AppImage`, `.deb` | none |

The GPL rows exist only when the Giac gates pass (see
[Giac build inputs](#giac-build-inputs)); pull requests build the EUPL rows
only. Each job builds with Rust
1.100.0 and `--locked`, then installs every asset into a scratch or system
location and checks that `--version` prints
`geokernel <version> | EUPL-1.2 | Giac disabled` or
`geokernel <version> | GPL-3.0-or-later with Giac | Giac loaded`. It also checks
that the installed notices, licence texts and sources match the staged ones.
Each package carries `LICENSE`, `NOTICE`, `REVISION`, `geokernel-source.tar.gz`,
and font, crate and Rust licences. A GPL package also carries `GPL-3.0.txt`,
`SOURCE-OFFER.txt` and the Giac sources.

## Dispatch inputs

| Input | Default | Meaning |
| --- | --- | --- |
| `version` | `1.0.0` | Package version. A tag run uses the tag name without `v`. |
| `product` | `geokernel` | Display name (decision D7). It must not contain "geogebra". |
| `identifier` | `org.example.geokernel` | Reverse-DNS identifier (D8). The GPL edition appends `.giac`. |
| `macos_sign` | false | Sign and notarize the macOS EUPL assets (D9). |
| `windows_sign` | false | Sign the Windows executable and installer (D10). |
| `linux_formats` | `both` | `appimage`, `deb` or `both` (D11). |
| `giac_source_url`, `giac_source_sha256` | repository variables, else the pinned values below | Giac 70507 publisher archive. |
| `giac_macos_arm64_url`, `giac_macos_arm64_sha256` | repository variables, else the `giac-70507-r1` asset | Rebuilt Apple Silicon Giac library (see below). |
| `publish` | false | Publish the verified assets to the existing `v<version>` tag. |

Signing runs only on a dispatch from a `v*` tag or the default branch. Pull
requests and other branches always build unsigned packages, and the release
notes state the signing status of every asset.

## Giac build inputs

The GPL rows need four inputs. The workflow has pinned defaults for all of
them, so no repository variable has to be set:

| Input | Default | SHA-256 |
| --- | --- | --- |
| Giac 70507 publisher source | `https://codeload.github.com/geogebra/giac/tar.gz/19a710aea9d528afa272ea582f3283f242e17af3` | `a7f63cf3cd19040b81be7e35ccf0a396d2b2d9629a6db902c47529cf95ef6e36` |
| GMP/MPFR corresponding source | asset `giac-70507-dependency-source.tar.gz` of the release `giac-70507-r1` | `a7e271626b33779226c5e6d8c8bf12a3b44ae8afde749453d6b2b87f323de479` |
| Rebuilt Apple Silicon Giac library | asset `libjavagiac-arm64.jnilib` of the release `giac-70507-r1` | `6a67d4fef5d15d029c1b2011c94fd113293b85510ce1d747f4bdedc16047ecfa` |
| GMP 6.2.1 and MPFR 4.1.0 for that library | `ftp.gnu.org` | pinned in `tools/release/packaging_release.py` |

The `giac-70507-r1` release holds only these two assets. The owner creates
it once, before the first GPL release, from files that anyone can
reproduce:

- `python3 -I tools/giac/dependency-bundle.py giac-70507-dependency-source.tar.gz`
  downloads the GNU release archives and signatures, checks each against
  its pinned SHA-256 and writes the bundle. It refuses a result other than
  the pinned SHA-256, and gives the same bytes on every machine.
- `tools/giac/build-arm64.sh` builds the library (see
  [Giac for Apple Silicon](#giac-for-apple-silicon)). Rename
  `build/libjavagiac.dylib` to `libjavagiac-arm64.jnilib`.

The bundle is a `.tar.gz` with `<platform>/gmp/`, `<platform>/mpfr/` and
`<platform>/BUILD.md` for each of `linux-x86_64`, `macos-arm64`,
`macos-x86_64` and `windows-x86_64`. The two directories hold the GNU
release archive of the GMP or MPFR version linked into that platform's
Giac library and its GNU signature. `BUILD.md` (from
[tools/giac/dependency-build](../tools/giac/dependency-build)) gives the
evidence for the versions and the build steps.

The plan job downloads the bundle and checks its digest and layout
(`packaging_release.py source-gate`). It checks that the library digest is
the loader pin (`arm64-gate`) and downloads the library. When an input
fails, the plan prints "Omitted" for those GPL rows, and the EUPL rows run
unchanged. The collect job attaches both assets to the run's release
assets, so `SHA256SUMS` covers them. The publish job checks them against
the pinned digests again before it creates the release.

To use other copies, set both values of a pair as repository variables
(`gh variable set NAME --body VALUE`) or pass the dispatch inputs:
`GIAC_SOURCE_URL` and `GIAC_SOURCE_SHA256`,
`GIAC_DEPENDENCY_SOURCE_URL` and `GIAC_DEPENDENCY_SOURCE_SHA256`,
`GIAC_MACOS_ARM64_URL` and `GIAC_MACOS_ARM64_SHA256`. A different library
digest also needs a new loader pin.

## Secrets

Set them with `gh secret set NAME < file` (Settings → Secrets and variables →
Actions → Secrets). Never paste them into issues, logs or dispatch inputs.
The workflow passes them only to the packaging step of the matching platform,
and only when that platform's signing input is true.

Base64 values must be one line without wrapping, because the decoder is
strict. macOS `base64 -i` and `base64 -w0` on Linux produce that.

| Secret | Content | How to produce it |
| --- | --- | --- |
| `APPLE_CERTIFICATE` | base64 PKCS#12 with both identities below | Export "Developer ID Application" and "Developer ID Installer" with their keys from Keychain Access as one `.p12`, then `base64 -i certs.p12 -o certs.p12.b64` |
| `APPLE_CERTIFICATE_PASSWORD` | the `.p12` export password | |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` | `security find-identity -v -p codesigning` |
| `APPLE_INSTALLER_IDENTITY` | e.g. `Developer ID Installer: Name (TEAMID)` | `security find-identity -v` |
| `APPLE_API_KEY` | base64 App Store Connect API key (`AuthKey_<id>.p8`) | App Store Connect → Users and Access → Integrations → Team Keys (Developer role), then `base64 -i AuthKey_ID.p8 -o key.b64` |
| `APPLE_API_KEY_ID` | the key ID | shown beside the key |
| `APPLE_API_ISSUER` | the issuer UUID | shown above the key list |
| `WINDOWS_SIGN_PFX` | base64 PKCS#12 code-signing certificate with its key | `base64 -w0 cert.pfx > cert.pfx.b64` (Linux) or `certutil -encodehex -f cert.pfx cert.b64 0x40000001` (Windows) |
| `WINDOWS_SIGN_PASSWORD` | the `.pfx` password | |

The Apple secret names are the same in every repository that signs for macOS. The workflow
hands them to the packaging step under the names the commands below use: `APPLE_CERTIFICATE`
as `APPLE_CERTIFICATES_P12`, `APPLE_CERTIFICATE_PASSWORD` as `APPLE_CERTIFICATES_PASSWORD`,
`APPLE_SIGNING_IDENTITY` as `APPLE_APPLICATION_IDENTITY`, and `APPLE_API_KEY`, `APPLE_API_KEY_ID`,
`APPLE_API_ISSUER` as `APPLE_NOTARY_KEY`, `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER`.

Signing for a platform happens only when all of its secrets are present.
With a missing secret the job still passes and labels the asset unsigned.
Check the release notes for the word "signed" before publishing.

## What the signed jobs run

macOS (EUPL only), in
[packaging_release.py](../tools/release/packaging_release.py) `package_macos`:

```sh
security create-keychain -p "$RANDOM_PASSWORD" release.keychain-db
security import apple.p12 -k release.keychain-db -f pkcs12 -P "$APPLE_CERTIFICATES_PASSWORD" \
    -T /usr/bin/codesign -T /usr/bin/productsign
codesign --force --options runtime --timestamp --keychain release.keychain-db \
    --sign "$APPLE_APPLICATION_IDENTITY" "geokernel.app"
xcrun notarytool submit app.zip --wait --key notary.p8 --key-id "$APPLE_NOTARY_KEY_ID" \
    --issuer "$APPLE_NOTARY_ISSUER"
xcrun stapler staple "geokernel.app"
# The same codesign, notarytool and stapler steps for the .dmg, then:
productsign --keychain release.keychain-db --sign "$APPLE_INSTALLER_IDENTITY" unsigned.pkg signed.pkg
xcrun notarytool submit signed.pkg --wait ...; xcrun stapler staple signed.pkg
```

Windows, in `package_windows`:

```sh
signtool sign /fd SHA256 /f windows.pfx /p "$WINDOWS_SIGN_PASSWORD" \
    /tr http://timestamp.digicert.com /td SHA256 geokernel-app.exe
signtool verify /pa geokernel-app.exe
# The same two commands for the installer *-setup.exe.
```

To check a downloaded asset by hand:

```sh
# macOS
codesign --verify --deep --strict --verbose=2 "/Applications/geokernel.app"
spctl --assess --type execute --verbose "/Applications/geokernel.app"
xcrun stapler validate geokernel-1.0.0-macos-arm64.dmg
pkgutil --check-signature geokernel-1.0.0-macos-arm64.pkg
spctl --assess --type install --verbose geokernel-1.0.0-macos-arm64.pkg
# Windows (Developer PowerShell)
signtool verify /pa /v geokernel-1.0.0-windows-x86_64-setup.exe
Get-AuthenticodeSignature geokernel-1.0.0-windows-x86_64-setup.exe
# Every system
sha256sum --check SHA256SUMS      # shasum -a 256 -c SHA256SUMS on macOS
```

## Running a release

0. Once: create the `giac-70507-r1` release with its two assets (see
   [Giac build inputs](#giac-build-inputs)).
1. Run a dry run: dispatch the workflow on the default branch with
   `publish` false and the chosen inputs. Download the
   `release-assets-<version>` artifact and read `RELEASE-NOTES.md`.
2. Run the [manual checklist](#manual-checklist-k12) on those assets.
3. Create and push the tag `v<version>` on the same commit.
4. Dispatch again on that tag (or on the default branch at that commit) with
   `publish` true. The publish job refuses to run unless the tag points to the
   packaged commit and every checksum still matches.
5. The publishing run builds and signs the packages again, so its assets are
   not byte-identical to the ones tested in step 2. Repeat the install,
   signature and `--version` checks on the published assets.

## Giac for Apple Silicon

The publisher's arm64 build uses the reserved `x18` register, so the macOS
arm64 GPL package ships Giac 70507 rebuilt from source.
[build-arm64.sh](../tools/giac/build-arm64.sh) builds it on an Apple
Silicon Mac from the verified archives (GMP 6.2.1 and MPFR 4.1.0 come from
`ftp.gnu.org`), and [verify-arm64.sh](../tools/giac/verify-arm64.sh)
replays the recorded exchanges through GeoGebra with it. Both scripts are
described in [cas-giac.md](cas-giac.md#rebuilding-giac-on-apple-silicon).

Locally, repeated rebuilds on one Mac gave the same SHA-256 (see
[release-local-check.md](release-local-check.md))
`6a67d4fef5d15d029c1b2011c94fd113293b85510ce1d747f4bdedc16047ecfa`. The
macOS `aarch64` `PINNED` digest in
[crates/geo-giac/src/native.rs](../crates/geo-giac/src/native.rs) is that
digest, and the loader refuses every other one. The library replays all
1,966 recorded exchanges exactly as the Intel library does
(`tools/giac/cas-exchanges-macos-arm64.jsonl`), and CI tests it in the
`giac-macos-arm64` job. A CI runner with another Xcode may produce
different bytes, so the workflow downloads the one replayed library
instead of rebuilding it.

The plan job's `arm64-gate` fails when the digest is the publisher's
`x18` build or differs from the loader pin. Once the gate passes, the
matrix has a `macos arm64 (gpl)` row. That package carries the Giac
archive, the GMP and MPFR release archives, and `build-arm64.sh` as its
corresponding source. It does not need the x86_64 dependency bundle. The
Intel GPL package is still built on `macos-15-intel`.

## Local packaging check on a Mac

The jobs' commands also run on a developer Mac. The final step,
`sudo installer -pkg … -target /`, needs an administrator password and stops
if the application is already in `/Applications`. To install into a scratch
directory instead, expand the package:

```sh
export RELEASE_VERSION=1.0.0 PRODUCT_NAME=geokernel APP_IDENTIFIER=org.example.geokernel LINUX_FORMATS=both
GEOKERNEL_RELEASE_VERSION=$RELEASE_VERSION cargo +1.100.0 build --release --locked -p geo-app \
    --message-format=json-render-diagnostics > target/release-build.jsonl
python3 tools/release/packaging_release.py package macos arm64 eupl \
    target/release/geokernel-app dist --build-messages target/release-build.jsonl
pkgutil --expand-full dist/geokernel-1.0.0-macos-arm64.pkg /tmp/geokernel-pkg
/tmp/geokernel-pkg/component.pkg/Payload/geokernel.app/Contents/MacOS/geokernel-app --version
```

## Manual checklist (K12)

Run each item on macOS (arm64; also Intel for the Intel GPL package), Windows
10 or 11 x64, and Ubuntu 24.04 (Wayland and X11 sessions), for both editions.
Record the system version, asset name, SHA-256 prefix, and pass or fail with
a note.

Install and identity:

- [ ] The installer runs without errors. macOS: a signed `.pkg` installs
  without a Gatekeeper warning. An unsigned build needs right-click → Open
  once, and its notes call it unsigned. Windows: SmartScreen shows the
  publisher on a signed build. Linux: `sudo apt install ./geokernel-*.deb`
  and `chmod +x *.AppImage && ./geokernel-*.AppImage` both start.
- [ ] The name, icon (triangle) and identifier are the chosen ones in the
  Dock, task bar or launcher, and in About.
- [ ] The two editions can be installed side by side ("geokernel" and
  "geokernel with Giac").

Window:

- [ ] The window opens at a sensible size. Resizing, maximising, full screen
  and moving between monitors with different scaling keep the canvas sharp.
- [ ] Menus, toolbar, Algebra, Graphics, Graphics 2, CAS, Spreadsheet and the
  construction protocol open and close. Keyboard shortcuts work (Cmd on
  macOS, Ctrl elsewhere).
- [ ] Construct a triangle with the Polygon tool, drag a vertex, type
  `c = Circle(A, 2)` in the input bar, then undo and redo.
- [ ] Save a `.ggb`, close the window and reopen it from the Recent list and
  from File → Open. The construction is unchanged. (The packages register no
  file association yet, so double-clicking a `.ggb` does not open it.)
- [ ] Open a `.ggb` saved by GeoGebra and compare it with GeoGebra.
- [ ] Copy an object, paste it into a second window, and paste an image from
  the system clipboard.
- [ ] Start an animation and export a GIF. The GIF plays in a browser.
- [ ] Quitting with unsaved changes asks to save. Cancel keeps the window.

Edition-specific:

- [ ] Both editions: in the CAS view, `Factor(x^2 - 1)` gives
  `(x + 1) (x - 1)` and `Solve(x^2 = 1)` gives `{x = -1, x = 1}`, as in the
  recorded cases `cascell-exact-005` and `cascell-exact-007`.
- [ ] EUPL: `--version` ends with `EUPL-1.2 | Giac disabled`.
- [ ] GPL: `--version` ends with `GPL-3.0-or-later with Giac | Giac loaded`.
  In the input bar, `r4 = Solve(x + y = -0.75, y)` answers `y = -x - 3/4`,
  as GeoGebra does in the recorded case `cas-literal-001`. The EUPL edition
  answers differently there, which is a known gap.
- [ ] GPL: `GPL-3.0.txt`, `SOURCE-OFFER.txt`, `NOTICE` and the Giac source
  archives are next to the application (`Contents/Resources`, the
  installation directory, or `/usr/share/doc/geokernel-giac`).

Removal:

- [ ] Uninstall (drag to Trash, Settings → Apps, or `sudo apt remove`).
  Nothing is left in the application directory.

## Decisions still open

| Decision | Recommended default |
| --- | --- |
| Signing secrets (D9, D10) | Apple Developer ID and an OV code-signing certificate for Windows. Until then, publish unsigned, as labelled. |
| Review of the GMP/MPFR bundle | The versions follow the Giac tree's prebuilt archives and the shipped libraries; the publisher recorded no exact configure commands (each `BUILD.md` says what is assumed). Review before the first GPL release. |
| Signing the GPL package on macOS | Keep unsigned for 1.0. To sign it later, sign the rebuilt library first and pin the signed digest. |
| Name, identifier and icon (D7, D8) | `geokernel`, a domain the owner controls in place of `org.example`, and the generated triangle icon |
| Manual tests (K12) | The checklist above, on one machine per system |
| Approval of exceptions | Review DIFFERENCES.md and the known-gaps ledgers before tagging |
