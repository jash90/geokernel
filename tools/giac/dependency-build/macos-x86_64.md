# GMP and MPFR in the macOS x86_64 Giac library

Library: `libjavagiac.jnilib` from
`javagiac-70507-natives-macosx-universal.jar` (GeoGebra's release
repository), SHA-256
`b9abc2abb81c3dbc8397754e716483a61ace680106b15ccb66e19507fca10939`.

## Versions

- GMP 5.1.2: `gmp/gmp-5.1.2.tar.xz`
- MPFR 3.1.2: `mpfr/mpfr-3.1.2.tar.xz`

Both are the unmodified GNU release archives. Each comes with its GNU
detached signature (`.sig`), which `gpg --verify` checks against the GNU
keyring (<https://ftp.gnu.org/gnu/gnu-keyring.gpg>).

## Provenance

The library links GMP and MPFR statically from the Giac source tree's
`src/jni/prebuilt/osx/x86-64/libgmp.a` and `libmpfr.a` (Giac mirror
commit `19a710aea9d528afa272ea582f3283f242e17af3`, SVN r70507;
`build.gradle` passes `-L src/jni/prebuilt/osx/<architecture>` to the
macOS link).

- `src/jni/prebuilt/osx/x86-64/README.txt` says: "These binaries are own
  built versions of gmp-5.1.2 and mpfr-3.1.2. They have been compiled
  under Mac OS X 10.9 (64 bit) by using the --with-pic option: first gmp
  have to be compiled and then mpfr (by using it)."
- The version strings in those archives are `5.1.2` and `3.1.2`.
- The shipped library contains MPFR 3.x messages ("MPFR: Can't allocate
  memory"). The tree's other Intel Mac archives
  (`src/jni/prebuilt/maccatalyst/x86_64/`, GMP 6.3.0 and MPFR 4.2.1)
  carry the MPFR 4.x message "MPFR: Maximal precision overflow" instead,
  which the library does not contain.

## Build instructions

On Mac OS X 10.9 x86_64 with the Xcode command-line tools of that
release, as the README describes:

```sh
tar -xf gmp/gmp-5.1.2.tar.xz
cd gmp-5.1.2
./configure --with-pic
make && make check
cd ..
tar -xf mpfr/mpfr-3.1.2.tar.xz
cd mpfr-3.1.2
./configure --with-pic --with-gmp-include="$PWD/../gmp-5.1.2" \
    --with-gmp-lib="$PWD/../gmp-5.1.2/.libs"
make && make check
```

Copy `gmp-5.1.2/.libs/libgmp.a` and `mpfr-3.1.2/src/.libs/libmpfr.a` to
`src/jni/prebuilt/osx/x86-64/` of the Giac tree, then build the JNI
library with the Giac tree's Gradle build.

The README names only `--with-pic`; other configure options are the
defaults. The publisher did not record the exact commands, and the
archives were not rebuilt byte for byte.
