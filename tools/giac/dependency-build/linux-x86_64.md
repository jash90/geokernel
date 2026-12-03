# GMP and MPFR in the Linux x86_64 Giac library

Library: `libjavagiac64.so` from
`javagiac-70507-natives-linux-amd64.jar` (GeoGebra's release repository),
SHA-256 `d4c7f38357f06cc6a364d551ac3c375568b703c3abc4da76674e9642ce0316ec`.

## Versions

- GMP 6.0.0a: `gmp/gmp-6.0.0a.tar.xz`
- MPFR 3.1.2: `mpfr/mpfr-3.1.2.tar.xz`

Both are the unmodified GNU release archives. Each comes with its GNU
detached signature (`.sig`), which `gpg --verify` checks against the GNU
keyring (<https://ftp.gnu.org/gnu/gnu-keyring.gpg>).

## Provenance

The library links GMP and MPFR statically from the Giac source tree's
`src/jni/prebuilt/linux/x86-64/libgmp.a` and `libmpfr.a` (Giac mirror
commit `19a710aea9d528afa272ea582f3283f242e17af3`, SVN r70507;
`CMakeLists.txt` and `build.gradle` select that directory for Linux).

- `src/jni/prebuilt/linux/x86-64/README.txt` says: "These binaries are own
  built versions of gmp-6.0.0a and mpfr-3.1.2. They have been compiled
  under Ubuntu 14.10 (64 bit) by using the --with-pic option: first gmp
  have to be compiled and then mpfr (by using it)."
- The version strings in those archives are `6.0.0` (GMP 6.0.0a reports
  6.0.0) and `3.1.2`, without an MPFR patch suffix.
- The shipped library contains MPFR 3.x messages ("MPFR: Can't allocate
  memory") and the compiler string `GCC: (Ubuntu 4.9.1-16ubuntu6) 4.9.1`,
  the compiler of Ubuntu 14.10.

## Build instructions

On Ubuntu 14.10 x86_64 with GCC 4.9.1, as the README describes:

```sh
tar -xf gmp/gmp-6.0.0a.tar.xz
cd gmp-6.0.0
./configure --with-pic
make && make check
cd ..
tar -xf mpfr/mpfr-3.1.2.tar.xz
cd mpfr-3.1.2
./configure --with-pic --with-gmp-include="$PWD/../gmp-6.0.0" \
    --with-gmp-lib="$PWD/../gmp-6.0.0/.libs"
make && make check
```

Copy `gmp-6.0.0/.libs/libgmp.a` and `mpfr-3.1.2/src/.libs/libmpfr.a` to
`src/jni/prebuilt/linux/x86-64/` of the Giac tree, then build the JNI
library with the Giac tree's CMake or Gradle build.

The README names only `--with-pic`; other configure options are the
defaults. The publisher did not record the exact commands, and the
archives were not rebuilt byte for byte.
