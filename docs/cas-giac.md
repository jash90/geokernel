# Giac as an optional CAS backend

Status: optional backend for solving and algebra rewrites. The feature is
off by default, and the default build uses the kernel's exact CAS.
Linux x86_64 is the reference for cross-platform validation.

## Why

Most of the open command forms are CAS forms: `Solve`, `NSolve`,
`Solutions` and `NSolutions` of conics, implicit curves, lines, lists and
start values; `Simplify` of conics, curves, implicit curves and lines;
`Expand`, `Factor` and `IFactor` of curves and implicit curves; and
`PlotSolve`. The reference evaluates every one of them with Giac. Eight review
rounds showed that exact agreement needs Giac's own behaviour: which roots it
finds, the order it lists them in and the exact form it prints. No EUPL source
fixes that behaviour, so the kernel cannot reproduce it by porting. The
reference embeds Giac as a library; this backend does the same.

## Which Giac

Exact agreement needs the same Giac build as the reference: **build 70507**,
the version the pinned reference loads and the Java harness already downloads
(`tools/ggb-harness/harness.sh`, `fetch_giac`). It is published on
`repo.geogebra.net` once per platform:

| Platform | Artifact | Library inside |
| --- | --- | --- |
| Linux x86_64 | `fr/ujf-grenoble/javagiac/70507/javagiac-70507-natives-linux-amd64.jar` | `libjavagiac64.so` (needs only libc and libm) |
| macOS (arm64, x86_64) | `.../javagiac-70507-natives-macosx-universal.jar` | `libjavagiac-arm64.jnilib`, `libjavagiac.jnilib` |
| Windows x86_64 | `.../javagiac-70507-natives-windows-amd64.jar` | `javagiac64.dll` (needs only the system C runtime) |
| Android (arm64-v8a, armeabi-v7a, x86, x86_64) | `org/geogebra/giac-android/70507/giac-android-70507.aar` | `jni/<abi>/libjavagiac.so` with `libc++_shared.so` |

On macOS arm64 the application uses the same Giac 70507 source rebuilt by
`tools/giac/build-arm64.sh`, not the publisher's `libjavagiac-arm64.jnilib`
(see [macOS arm64 crash](#macos-arm64-crash)).

Web builds of the reference use a JavaScript build of Giac; that is out of
scope here.

## How the kernel calls it

Every one of these libraries is a JNI library: its entry points are the
`Java_javagiac_giacJNI_*` functions that the reference's Java classes call.
The C++ API of Giac is exported by the Linux build but not by the Windows
build, so the JNI entry points are the only interface present on every
platform. They are also exactly the functions the reference calls.

The reference uses only three Giac operations (`GenImpl`, `ContextImpl` in
its JRE binding): build an expression from text in a context, evaluate it at
level 1, and print it in that context. The matching entry points are

| Operation | Entry point |
| --- | --- |
| `new context()` | `new_1context_1_1SWIG_10` |
| `new gen(String, context)` | `new_1gen_1_1SWIG_125` |
| `gen.eval(int, context)` | `gen_1eval` |
| `gen.print(context)` | `gen_1print_1_1SWIG_10` |
| destructors | `delete_1gen`, `delete_1context` |

These wrappers use their `JNIEnv` argument only to read the bytes of the input
string (`GetStringUTFChars`, `ReleaseStringUTFChars`), to build the output
string (`NewStringUTF`) and, for a null argument, to raise an exception
(`FindClass`, `ThrowNew`, `ExceptionClear`). `crates/geo-giac` supplies a
function table with exactly those slots; every other slot aborts with a
message. So the library is called **without a Java virtual machine and without
a C++ shim**: the crate loads it at run time with `libloading` and calls the
wrappers through that table.

Options considered and rejected:

- *Link the C++ library from the same release.* The release ships no headers
  and no separate C++ library; the Windows DLL does not export the C++ API, and
  mixing our C++ standard library with the copy statically linked into the
  Linux build is fragile.
- *A thin C shim over the C++ API.* Same export problem on Windows, plus a C++
  toolchain on every target.
- *A process boundary* (a helper program that owns Giac). Keeps Giac out of the
  kernel's address space, but every target needs a helper executable and
  Android cannot easily spawn one; it can be added later on top of the same
  crate if crash isolation turns out to matter.
- *Embedding a JVM* was excluded by the task.

### Protocol

The reference resets Giac before every evaluation (`CASgiacB.init`,
`EvalFunction.evalRaw`). `geo_giac::eval_raw` reproduces that sequence:

1. `caseval("init geogebra")`;
2. `restart`, `warn_equal_in_prog(0)`, `proba_epsilon:=0;` and every helper of
   `CASgiac.CustomFunctions` whose name occurs in the input, followed by its
   prerequisites in the reference's order;
3. `caseval("timeout 5")`, `caseval("ckevery 20")`;
4. `srand(seed)`: 9 for inputs that call `fsolve` (as in the reference). The
   reference seeds other inputs randomly; the kernel passes a fixed seed so
   runs are reproducible;
5. `caseval(evalfa(input))`, printed; surrounding quotes removed; results
   longer than 10,000 UTF-16 units become `?`. The worker refuses input
   larger than 64 KiB before sending it to the library.

One worker thread with a 256 MiB stack owns the library and its context:
Giac's context is not thread-safe (the reference serialises calls too) and it
recurses deeply. One call is in flight at a time, and a caller waits at most
the time limit plus five seconds. After that the call returns
`Error::Timeout`; the worker thread keeps running the stuck Giac call (it
cannot be interrupted from outside, and a second copy of the library would
share Giac's global state), every later call returns `Error::Busy` at once,
and the worker takes calls again as soon as Giac returns. Giac's own limit is
in whole seconds; a limit under a second rounds up to one.

Before loading, the crate checks the file's SHA-256 against the pinned
Giac 70507 build for the platform (Linux x86_64, macOS arm64 and x86_64,
Windows x86_64, the four Android ABIs) and refuses anything else with
`Error::Integrity`; `tools/giac/fetch.sh` checks the jar, the extracted
library and any cached copy against the same values. The macOS arm64 pin
is the rebuilt library
`6a67d4fef5d15d029c1b2011c94fd113293b85510ce1d747f4bdedc16047ecfa`, which
`fetch.sh` downloads from the `giac-70507-r1` release asset. A null handle from Giac
is an error, never passed back to it.

### Backends and failures

With the feature compiled in, the backend is chosen once per process, at the
first CAS evaluation or the first parse of a form only Giac evaluates, and
kept for the process's lifetime (`geo_giac::backend()`):

| Situation | Backend | What CAS commands do |
| --- | --- | --- |
| No bundled library found, or the explicit path is empty or missing | `KernelOnly` | Exactly the default build: the kernel's own solver answers, and the parser refuses what the default build refuses (start values, numbers and unknown names as the second argument, `PlotSolve`). The golden data give the default build's numbers and use `known-gaps.toml` alone. |
| The library is configured, passes the hash check and loads | `Giac` | Translated forms go to Giac. A failed Giac call (time limit, busy worker, worker gone, null handle, Giac error) makes that result undefined, as a failed CAS call does in the reference; a later recompute can succeed once Giac answers again. A form without a translation keeps the kernel's solver, unless it is `PlotSolve` or has a second argument only Giac accepts: then it is undefined, never answered with that argument ignored. |
| The library is configured but has another hash, the platform has no pinned build, or it does not load | `Failed` | Every CAS result that would go to Giac is undefined, with no fallback; the reason is printed once on standard error (`geo_giac::backend_reason()`). The parser takes the same forms as with `Giac`. |

### Fidelity check

Each fixture contains a provenance header followed by **1,966** complete
input/output pairs from the harness case files
`tools/ggb-harness/cases/cas.json` and `tools/ggb-harness/cases/reference/cas.json`.
The header identifies the platform, pinned library and SHA-256, harness and
GeoGebra revisions, recording date, and recording command. Four logged inputs
had no printed result. To recreate a fixture, record both case files to the
same fresh log with `-DggbHarness.giacLog=<file>` (see the
[harness README](../tools/ggb-harness/README.md)). Run
`python3 -I tools/giac/replay-fixture.py --help` for the converter's metadata
arguments. The converter hashes the library file and writes the header.

| Job | Fixture under `tools/giac/` |
| --- | --- |
| `giac-linux` | `cas-exchanges.jsonl` |
| `giac-macos` | `cas-exchanges-macos-intel.jsonl` |
| `giac-windows` | `cas-exchanges-windows.jsonl` |

The Windows fixture is a complete recording with the pinned 70507 DLL
and Temurin 17.0.12+7 under Wine 9.0. Interpreted mode (`-Xint`) let
the JVM complete under Rosetta. All 1,966 rows match the previous Intel
recording with three Windows overrides. Compared with Intel, Windows
changes decimal formatting in `cas-start-006` and `cas-edge-017` and
returns `-8.881784197001E-06` for one cancellation in `cas-edge-004`.

```sh
GEO_GIAC_LIBRARY="$(tools/giac/fetch.sh)" \
  cargo run -p geo-giac --features giac --example replay -- tools/giac/cas-exchanges.jsonl
```

The three jobs require each of the 1,966 recorded (case ID, input) pairs
exactly once. The header's SHA-256 must match the pinned Giac library for
the running target. Any output difference fails the replay. Set
`GEO_GIAC_REPLAY_TRACE=1` to log each case and input before evaluation.
The Giac-enabled golden steps set `GEO_GOLDEN_REQUIRE_GIAC=1` to require a
successful kernel `PlotSolve` exchange before comparing the corpus.

## What the kernel ports

Giac is used, not ported. What the kernel ports from the reference's EUPL
sources is the conversation with Giac:

- the command translation: the algorithm's GeoGebra command text (for example
  `AlgoSolve.compute`), the per-command Giac templates of `Ggb2giac` and the
  Giac serialisation of expression trees (`StringTemplate.giacTemplate`);
- the output side: `CASgiac.postProcess`, the Giac-mode parse of the result
  and the conversion back into construction objects
  (`AlgebraProcessor.evaluateToList` for the solving commands).

The kernel's own exact CAS stays the default. With the feature on, a CAS
form that has a Giac translation is evaluated through Giac; a form without one
keeps the default path.

### What is translated (`crates/geo-kernel/src/expr/cas/giac.rs`)

`Solve`, `Solutions`, `NSolve`, `NSolutions` and `PlotSolve` from the
algebra input, as `AlgoSolve` sends them (`PlotSolve` exists only with the
feature; it takes one list, equation or function, as `CmdSolve` does):

- arguments print as the reference's Giac template prints the definition it
  parsed back: every operand bracketed (`(L)+(R)`), `-(x)` for a negated
  term, typed decimals as `(digits/10^k)` (`convertScientificNotationGiac`),
  computed numbers through their 15-significant-digit text rounded half up,
  `+ -` turned into `-`; lines without a definition as `GeoLine`'s implicit
  or explicit text; function objects as their expression; `%%n` placeholders
  with the numeric template (decimals as written);
- the second argument is printed from its text (variables, lists of them,
  start values `variable = value`, numbers, other names as
  `ggbtmpvar<name>`); a list of equations gets its sorted variables.
  Beyond lists of variables the parser takes only the shapes the reference
  takes (one name, or `name = number`); inequalities, plain literals and
  start values in a list stay refused;
- the one- and two-argument `Ggb2giac` templates of the four commands, and
  `PointList.1` around `Solve.1` for `PlotSolve`;
- Giac's printed list is read back as `evaluateToList` does for these
  results: lines from linear equations, numbers, points, functions of the one
  free variable (polynomials exactly, other expressions sampled from Giac's
  printed form), conics and implicit curves from equations, parametric
  curves from coordinate pairs, nested lists, and `AlgoSolve`'s extra list
  around the solutions of a list of equations. An unevaluated `fsolve`
  or an unknown name makes the list undefined. An affine coordinate pair
  with a free variable reads as a line, and a single free variable can be
  `x`, `y`, or `z`. Implicit curves that contain `z` keep their
  two-dimensional coefficient matrix. CAS lists display the coordinates of
  a curve and the equation of a conic or implicit curve. Affine pairs retain
  their user form, `X = (…, …)`, alongside the carrier coefficients.

Circles made by commands use their center and radius equation. Other
constructed conics use the selected form of their value text, with computed
coefficients printed at 15 significant digits.

`Simplify`, `Expand`, `Factor` and `IFactor` use the single-argument templates
from `Ggb2giac`. `CmdSimplify` converts a line or conic to its function where
it has one. Cartesian curves rewrite each coordinate and reuse the source
bounds. The coordinates recompute when inputs change. Typed number objects
keep their original decimal text in rewrite inputs, including when a negative
term is written as a subtraction. Implicit curves rewrite
the equation's left side minus its right side and read the result as a
polynomial equal to zero. `Factor` and `IFactor` keep the returned equation
as the display form.

## Results (Linux x86_64)

`GEO_GIAC_LIBRARY=$(tools/giac/fetch.sh) cargo test -p geo-golden --features
giac --test golden -- --nocapture` runs the golden data with the feature.
When Giac is active, `crates/geo-golden/known-gaps-giac.toml` overlays
`known-gaps.toml`. An `agrees = true` entry removes a default gap. A
difference entry adds or replaces a gap and gives the reason it differs.

The replay includes 7,310 cases, 7,309 of them from the harness.

| Profile | Agree | Known gaps |
| --- | ---: | ---: |
| Default build | 6,825 | 485 |
| `giac` feature, library present | 7,236 | 74 |
| `giac` feature, no library | 6,825 | 485 |

A nested `Simplify` of a graph, such as `f(x) = 1 + Simplify(g)` for
`g: 2x + 3y = 6`, uses the same Giac rewrite as a standalone
`Simplify(g)`. The result is refreshed when its input changes.
Without Giac, the kernel handles nested graphs it can express with exact
rational arithmetic. The reference refuses `Expand` and `Factor` of a
line or conic in the same position (`cas-nestedrewrite-001` through `-006`).

The Giac profile closes 97 of the 171 effective gaps at the start of this
work. The remaining gaps include 73 inherited cases outside these CAS
commands and `cas-plot-022`. For `PlotSolve(f, x)`, GeoGebra reports
“Illegal number of arguments: 2”. The reject handler in
`GoldenGenerator.java:263` copies the fixture's kernel-specific
`unknown command` text. The enabled kernel reports `invalid arguments`.

The list display has a few spelling differences for coordinate expressions
outside the recorded CAS cases. For example, the kernel prints `exp(y)`,
`sin(y)²`, and `(1 + y) * (1 - y)` where GeoGebra prints `ℯ^y`,
`sin²(y)`, and `(1 + y) (1 - y)`.

All 71 forms of `Solve`, `Solutions`, `NSolve`, `NSolutions`, `PlotSolve`,
`Simplify`, `Expand`, `Factor`, and `IFactor` have command-matrix evidence.
Rows that require the feature use `giac = true` in
`tools/command-matrix/form-evidence.toml`. The matrix tests check every
recorded case that may call each done form against its profile.

Desktop feature checks run in `giac-linux`, `giac-macos` and `giac-windows`
(.github/workflows/ci.yml).

## CAS view rows

`Construction::evaluate_cas_row` evaluates an independent row against
the current construction. It gives the cell's output text, its LaTeX and,
for exact results, an expression in CAS syntax. The default build evaluates
rationals and polynomials using the kernel's exact arithmetic. The CAS-view
command forms listed in the matrix require Giac.

The headless harness records standalone rows in `golden/cascell` and
CAS-view commands in `golden/cas`. GeoGebra's `Ggb2giac` table supplies
the CAS-view translations. The algebra input bar uses `CAScmdProcessor`
to report that these commands belong in the CAS view. `SolveQuartic` is
a disabled preview feature in the pinned reference.

## Crate layout and feature

- `crates/geo-giac`: the loader, the JNI table and the protocol. Without its
  `giac` feature it compiles to an empty shell whose calls return
  `Error::Disabled`; it contains no Giac code either way.
- Set `GEO_GIAC_LIBRARY` to override the library location. When it is unset,
  desktop builds look for the platform's pinned library next to the
  executable, then in `Contents/Frameworks` for a macOS bundle. An empty
  override selects the kernel alone. `tools/giac/fetch.sh` verifies the
  pinned desktop artifact and prints the library path.
- On Android, call `geo_giac::initialize_from_android_dir` with
  `ApplicationInfo.nativeLibraryDir` before any backend query or evaluation.
  The app uses the ABI selected at install time. The worker checks both
  library hashes, preloads the C++ runtime, and loads Giac by absolute
  path. An incomplete or relative directory is rejected before backend
  selection.
- `geo-kernel` gets an optional `giac` feature that depends on
  `geo-giac/giac`. `cargo build --workspace` and every existing gate build
  without it.

## Licence

Giac is free software under the GNU General Public License, version 3 or
later. Nothing of Giac is in this repository or compiled into any crate.
However:

- A program built with the `giac` feature and **distributed together with a
  Giac library** (or designed so that it cannot work without one) is a combined
  work with Giac and must be distributed under the terms of the GPL version 3
  or later, including the complete corresponding source of the whole program.
- The kernel's own source is EUPL-1.2. EUPL-1.2 lists the GPL version 3 as a
  compatible licence (Article 5 and its Appendix), so the EUPL code may be
  distributed as part of such a GPL-licensed combined work.
- Builds without the feature contain no Giac and stay EUPL-1.2 only.
- The Giac binaries are downloaded from the publisher at build or test time
  and are never committed. Whoever redistributes them must also offer Giac's
  source as the GPL requires.

See `NOTICE`.

## Platforms

Evidence as of 2026-11-24:

| Platform | Check | Result |
| --- | --- | --- |
| Linux x86_64 | `giac-linux` | The previous CI run passed both golden checks. The job now also gates the Linux transcript. |
| macOS arm64 | `giac-macos-arm64` on `macos-latest` | The publisher's library reproduced the Giac 70507 fault on 2026-11-24. The rebuilt library matched all 1,966 exchanges (`cas-exchanges-macos-arm64.jsonl`, the Intel transcript byte for byte) and passed the golden data with the Intel allow-list locally on 2026-12-02. |
| macOS x86_64 | `giac-macos` on `macos-15-intel` | The local Intel run passed both golden checks and matched all 1,966 exchanges. |
| Windows x86_64 | `giac-windows` on `windows-latest` | The complete Wine recording matched all 1,966 outputs from the previous hosted replay. |
| Android | AAR extraction and host unit tests | Pinned AAR verified and both libraries extracted for all four ABIs. Directory resolution and refusal tests passed. Emulator replay pending. |
| Web | Outside scope | The reference uses a JavaScript build of Giac. |

### macOS arm64 crash

On macOS 27.2.1 (arm64), Giac 70507's `libjavagiac-arm64.jnilib` crashed
during the native replay at `cas-order-018`. The call was
`Java_javagiac_giacJNI_gen_1eval` for this input:

```text
caseval(evalfa(ggbsort(normal(solve((((((x)^(2))+(((6)*(x))*(y)))-((3)*((y)^(2))))-((6)*(y)))-(3)=0,x,'!=')))))
```

The crash report records `EXC_BAD_ACCESS` / `SIGBUS` in `__gmpn_mul_1`
under `mpfr_exp`. Other replay and golden runs recorded `SIGSEGV` inside
`__gmpn_sqr_diag_addlsh1` or `__gmpn_sub_n`. The same isolated exchange
passed three fresh processes. Disassembling the pinned binary shows that
its GMP assembly uses `x18` as a loop counter, for example
`lsr x18, x3, #2` and `sub x18, x18, #1` in `__gmpn_sub_n`.
The Apple ARM64 ABI reserves `x18`. macOS can clear it on a context
switch. A counter cleared
mid-loop can underflow and run past the operand buffers, consistent with the
register state and memory faults in the crash reports. See the [Apple ARM64 ABI](https://developer.apple.com/documentation/xcode/writing-arm64-code-for-apple-platforms)
and the [GMP fault report](https://gnats.netbsd.org/60904).

The fix belongs in
the published arm64 library's GMP build. Until upstream publishes one, the
application pins a library rebuilt from the same Giac source with GMP built
without assembly (see
[Rebuilding Giac on Apple Silicon](#rebuilding-giac-on-apple-silicon)). The
`giac-macos-arm64` job tests it; the `giac-macos` job still tests the
publisher's Intel library, which the Intel GPL package ships.

### Desktop golden allow-lists

The Giac-enabled allow-lists on macOS (Intel, and arm64 with the rebuilt
library) and Windows all use
[the 165 list permutations in 45 CAS cases](../crates/geo-golden/desktop-giac-orders.json).
Each row names a case, snapshot step, and object label and gives the
zero-based permutation of its expected elements. The original 146 entries
come from comparisons of the Linux and Intel macOS harness snapshots,
confirmed against the Windows recording under Wine on 2026-11-24.
The other 19 entries cover two-branch conic solutions in `cas-conic-057`
and `cas-order-094`, `-096` and `-097`. The Intel macOS and Windows
transcripts both reverse the Linux branch order at those sites.
The comparator checks every list element in the listed order at the
existing tolerance.

- Intel macOS also expects `M` at step 0 of `misc-maximizepoint-015` to
  be `(4.000000050592005, 3.9999999494079943)` with and without Giac.
  The hosted Intel Rust run and local Rosetta run reported that point.
  An Intel Java harness rerun agreed with the Linux golden, so this
  exception records the Intel Rust optimizer's deviation of about
  `5e-8` per coordinate.
- Windows with Giac also expects the single solution `-8.881784197001E-6`
  at step 0 of `cas-edge-004`, label `r2`, from the Windows Java harness.
  The Windows no-library golden run uses the shared expectations.

The test applies these values in memory at the listed sites. The Linux
golden files and known-gap overlays are the shared baseline.

### Android emulator replay

`tools/giac/android.sh` verifies the SHA-256 of
`giac-android-70507.aar` and prints the extracted `jniLibs` root in the
ignored build directory. The four ABI folders each contain
`libjavagiac.so` and `libc++_shared.so`.

The next validation step is a replay on a booted x86_64 emulator. It
requires a transcript recorded with the Android x86_64 library, with its
own library SHA-256 in the header. Set `ANDROID_GIAC_FIXTURE` to that
transcript once available. Set `ANDROID_NDK_HOME` and use the host
prebuilt directory for your NDK installation (the example uses Linux).

```sh
rustup target add x86_64-linux-android
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang"
cargo build -p geo-giac --features giac --target x86_64-linux-android --example replay
jni_libs="$(tools/giac/android.sh)"
adb shell mkdir -p /data/local/tmp/geokernel-giac
adb push target/x86_64-linux-android/debug/examples/replay \
  "$jni_libs/x86_64/libjavagiac.so" "$jni_libs/x86_64/libc++_shared.so" /data/local/tmp/geokernel-giac/
adb push "$ANDROID_GIAC_FIXTURE" /data/local/tmp/geokernel-giac/cas-exchanges-android.jsonl
adb shell chmod 755 /data/local/tmp/geokernel-giac/replay
adb shell /data/local/tmp/geokernel-giac/replay /data/local/tmp/geokernel-giac/cas-exchanges-android.jsonl /data/local/tmp/geokernel-giac
```

## Desktop distribution

The manual **Package desktop builds** workflow uploads the unsigned
`geokernel-<platform>.tar.gz` archive under EUPL-1.2 for Linux x86_64,
Windows x86_64, and macOS x86_64. It contains the CLI, desktop app, `NOTICE`,
`LICENSE`, and `REVISION`.

This workflow builds no GPL archive; the GPL packages come from the
release workflow below. Its dispatch inputs, `giac_source_url`
and `giac_source_sha256`, identify the Giac tree. GeoGebra's [release repository][javagiac-70507] publishes the
70507 binaries. The source is in GeoGebra's Giac mirror at
[commit `19a710aea9d5`][giac-mirror-70507], whose SVN import records
`trunk/geogebra/giac@70507`. Use the [publisher's source tarball][giac-source-70507]
(or a byte-identical HTTPS mirror) and its pinned SHA-256
`a7f63cf3cd19040b81be7e35ccf0a396d2b2d9629a6db902c47529cf95ef6e36`.

Before considering a GPL build or staging a local package, the source check
requires the pinned digest and the mirror's top-level source directory.
It checks the Giac core source and header, the JNI wrapper,
`src/test/regression` (the mirror's regression checks), and the CMake,
Gradle, deploy and Jenkins build files. Local staging puts the verified
tarball beside the executables as `giac-70507-source.archive` and records
its digest in `NOTICE`. It also includes the GPL licence, the
application's source archive and `SOURCE-OFFER.txt`.

The mirror contains prebuilt GMP and MPFR archives for the desktop
targets. GeoGebra documents its [Linux build][linux-deps] (GMP 6.0.0a,
MPFR 3.1.2) and [Intel macOS build][mac-deps] (GMP 5.1.2, MPFR 3.1.2).
The [Windows dependency update][win-deps] supplies the binary archives
(GMP 6.3.0, MPFR 4.2.1). The version strings in the archives and the
MPFR 3 or 4 messages in each shipped library agree with these versions;
`tools/giac/dependency-build/<platform>.md` records the evidence. The
release workflow ships the GNU source of those versions in the dependency
bundle described below.

[javagiac-70507]: https://repo.geogebra.net/releases/fr/ujf-grenoble/javagiac/70507/
[giac-mirror-70507]: https://github.com/geogebra/giac/commit/19a710aea9d528afa272ea582f3283f242e17af3
[giac-source-70507]: https://codeload.github.com/geogebra/giac/tar.gz/19a710aea9d528afa272ea582f3283f242e17af3
[linux-deps]: https://github.com/geogebra/giac/blob/19a710aea9d528afa272ea582f3283f242e17af3/src/jni/prebuilt/linux/x86-64/README.txt
[mac-deps]: https://github.com/geogebra/giac/blob/19a710aea9d528afa272ea582f3283f242e17af3/src/jni/prebuilt/osx/x86-64/README.txt
[win-deps]: https://github.com/geogebra/giac/commit/8d255d0401ff

The pinned native library is beside the executables. The macOS app bundle
also puts it in `Contents/Frameworks` and links to it from
`Contents/MacOS`. Dispatches without a source URL run only the EUPL
builds.

### Native release packages

The [Release packages](../.github/workflows/release.yml) workflow builds
the EUPL-1.2 app ZIP, disk image and installer package on macOS, an Inno
Setup installer on Windows, and an AppImage and Debian package on Linux.
The default dispatch and pull-request runs upload CI artifacts, release
notes and `SHA256SUMS`. To publish, manually dispatch the workflow on the
default branch or the existing release tag, select the matching version
and set `publish` to true. The tag and the packaged commit must match.

For GPL packages the workflow uses the pinned Giac source URL and
SHA-256 by default; a dispatch input or the repository variables
`GIAC_SOURCE_URL` and `GIAC_SOURCE_SHA256` override them. The GMP and MPFR
source comes from the dependency bundle that
`tools/giac/dependency-bundle.py` builds from the GNU release archives,
each checked against a pinned SHA-256 and shipped with its GNU signature.
The bundle is a gzip-compressed tar archive with these entries for each
of `linux-x86_64`, `macos-arm64`, `macos-x86_64` and `windows-x86_64`:

- `<platform>/gmp/` with the GMP release archive and its signature.
- `<platform>/mpfr/` with the MPFR release archive and its signature.
- `<platform>/BUILD.md` with the build instructions and provenance, from
  `tools/giac/dependency-build/`.

The script writes the same bytes on every machine and refuses any result
other than the pinned SHA-256. The bundle is an asset of the
`giac-70507-r1` GitHub release, and the workflow downloads it from there
by default (see [release.md](release.md#giac-build-inputs)). The workflow
checks both archives before adding the GPL build matrix, includes them
alongside the combined-work notice and application source in every
x86_64 GPL package, and attaches the bundle to the version's release.
Each library remains byte-identical to its pinned build. The
publisher's Intel macOS library is unsigned, and signing either macOS
library would change its pinned SHA-256. The macOS Giac packages are
therefore unsigned and un-notarized.

Signing defaults to off. To enable it, select `macos_sign` or
`windows_sign` on a trusted dispatch. Signing takes place only when every
credential for that platform is present:

- macOS uses the secrets `APPLE_CERTIFICATE` (base64 PKCS#12 containing both
  Developer ID identities), `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`, `APPLE_INSTALLER_IDENTITY`,
  `APPLE_API_KEY` (base64 App Store Connect API key),
  `APPLE_API_KEY_ID`, and `APPLE_API_ISSUER` (see `docs/release.md` for the
  names the packaging step reads them under).
- Windows uses `WINDOWS_SIGN_PFX` (base64 PKCS#12) and
  `WINDOWS_SIGN_PASSWORD`.

The release notes record the signing operations and smoke tests that
passed for each platform and variant.

### Rebuilding Giac on Apple Silicon

A local Apple Silicon rebuild uses the verified 70507 archive, GMP
6.2.1 without assembly, and MPFR 4.1.0 built against that GMP. Three
rebuilds on one Mac produced the same library, SHA-256
`6a67d4fef5d15d029c1b2011c94fd113293b85510ce1d747f4bdedc16047ecfa`.
It matched all 1,966 recorded exchanges in the Java harness, and in the
Rust bridge with the loader pin swapped in a scratch copy.

To rebuild on Apple Silicon, install the Xcode command-line tools,
CMake, Python 3, and a JDK 17. Pass the three source archives and a new
output directory to the build script:

```sh
tools/giac/build-arm64.sh giac-70507-source.tar.gz \
    gmp-6.2.1.tar.xz mpfr-4.1.0.tar.xz arm64-giac
```

The script checks the archive hashes, runs both dependency test suites,
and builds `arm64-giac/build/libjavagiac.dylib` for macOS 11.0.
It verifies the architecture, deployment target, and absence of
instructions using reserved `x18` or `w18`. The output directory
contains the build logs and SHA-256 values. The release pin and native
installer acceptance remain separate from this build recipe.

Run the reference replay from a checkout that has the fixture revision
in its history. Use the cached Java dependency classpath from the pinned
GeoGebra checkout. The verifier compiles the tracked harness with
`javac --release 17`.

```sh
GEOGEBRA_SRC=/path/to/geogebra tools/giac/verify-arm64.sh \
    arm64-giac/build/libjavagiac.dylib tools/ggb-harness arm64-replay
```

The verifier checks the GeoGebra revision, runs the JNI smoke test, and
compares each of the 1,966 recorded exchanges in order with the Intel
macOS fixture. It writes transcripts and the candidate's library digest
to the new output directory. Rust bridge and installer acceptance use
their respective verification steps.

The application loader accepts only the pinned digest. The macOS
`aarch64` pin in `crates/geo-giac/src/native.rs` is the rebuilt library
`6a67d4fe…`, and that library is the `libjavagiac-arm64.jnilib` asset of
the `giac-70507-r1` release. `tools/giac/fetch.sh` and the release
workflow download it from there; the workflow's `arm64-gate` refuses any
other digest. A rebuild that gives different bytes needs a new pin, a new
replay transcript and a new asset release; see [release.md](release.md).
