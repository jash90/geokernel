# GMP and MPFR in the Windows x86_64 Giac library

Library: `javagiac64.dll` from `javagiac-70507-natives-windows-amd64.jar`
(GeoGebra's release repository), SHA-256
`d54fbab833cc4a6bc07cb5e7f9c3a83cb5b08c33402198b3ca0495c77bdf0d71`.

## Versions

- GMP 6.3.0: `gmp/gmp-6.3.0.tar.xz`
- MPFR 4.2.1: `mpfr/mpfr-4.2.1.tar.xz`

Both are the unmodified GNU release archives. Each comes with its GNU
detached signature (`.sig`), which `gpg --verify` checks against the GNU
keyring (<https://ftp.gnu.org/gnu/gnu-keyring.gpg>).

## Provenance

The library links GMP and MPFR statically from the Giac source tree's
`src/jni/prebuilt/windows/clang64/libgmp.a` and `libmpfr.a` (Giac mirror
commit `19a710aea9d528afa272ea582f3283f242e17af3`, SVN r70507).
`CMakeLists.txt` selects that directory when `MSYSTEM` is `CLANG64`, the
MSYS2 Clang x86_64 environment.

- The archives were added by Giac mirror commit
  `8d255d0401ff25e95a357246d847e951e78124c1` ("Update gmp and mpfr",
  SVN r70401, 2025-02-19), which also updated `src/giac/headers/gmp.h`
  (GMP 6.3.0) and `src/giac/headers/mpfr.h` (`MPFR_VERSION_STRING`
  "4.2.1").
- The version strings in the archives are `6.3.0` and `4.2.1`, without an
  MPFR patch suffix.
- The shipped library contains the MPFR 4.x message "MPFR: Maximal
  precision overflow" and paths of the MSYS2 `mingw-w64-libc++` build,
  consistent with a CLANG64 build.

## Build instructions

In an MSYS2 CLANG64 shell (`pacman -S mingw-w64-clang-x86_64-toolchain
make m4`):

```sh
tar -xf gmp/gmp-6.3.0.tar.xz
cd gmp-6.3.0
./configure --enable-static --disable-shared --with-pic
make && make check
cd ..
tar -xf mpfr/mpfr-4.2.1.tar.xz
cd mpfr-4.2.1
./configure --enable-static --disable-shared --with-pic \
    --with-gmp-include="$PWD/../gmp-6.3.0" \
    --with-gmp-lib="$PWD/../gmp-6.3.0/.libs"
make && make check
```

Copy `gmp-6.3.0/.libs/libgmp.a` and `mpfr-4.2.1/src/.libs/libmpfr.a` to
`src/jni/prebuilt/windows/clang64/` of the Giac tree, then build the JNI
library with the Giac tree's CMake build in the same shell.

The configure options are assumed: the publisher's commit records the
versions and the CLANG64 environment but not the commands. The archives
are not the current MSYS2 package (`mingw-w64-clang-x86_64-gmp 6.3.0-2`
has 696 objects, the Giac archive 530) and were not rebuilt byte for
byte.
