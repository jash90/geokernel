# GMP and MPFR in the macOS arm64 Giac library

Library: `libjavagiac-arm64.jnilib`, rebuilt from the Giac 70507 source by
`tools/giac/build-arm64.sh` of the geokernel repository, SHA-256
`6a67d4fef5d15d029c1b2011c94fd113293b85510ce1d747f4bdedc16047ecfa`. The
publisher's arm64 build is not used: its GMP assembly uses the reserved
`x18` register.

## Versions

- GMP 6.2.1: `gmp/gmp-6.2.1.tar.xz`
- MPFR 4.1.0: `mpfr/mpfr-4.1.0.tar.xz`

Both are the unmodified GNU release archives. Each comes with its GNU
detached signature (`.sig`), which `gpg --verify` checks against the GNU
keyring (<https://ftp.gnu.org/gnu/gnu-keyring.gpg>). These are also the
versions of the Giac tree's `src/jni/prebuilt/osx/aarch64/` archives.

## Build instructions

`build-arm64.sh` is the exact recipe. It needs an Apple Silicon Mac with
the Xcode command-line tools, CMake, Python 3 and JDK 17, and the
verified Giac archive
(<https://codeload.github.com/geogebra/giac/tar.gz/19a710aea9d528afa272ea582f3283f242e17af3>,
SHA-256 `a7f63cf3cd19040b81be7e35ccf0a396d2b2d9629a6db902c47529cf95ef6e36`):

```sh
tools/giac/build-arm64.sh giac-70507-source.tar.gz \
    gmp/gmp-6.2.1.tar.xz mpfr/mpfr-4.1.0.tar.xz arm64-giac
```

It sets `MACOSX_DEPLOYMENT_TARGET=11.0` and builds, in order:

```sh
# GMP, without assembly so that no code touches x18
./configure --build="$(./config.guess)" --disable-assembly \
    --disable-shared --enable-static --with-pic
make && make check
# MPFR against that GMP
./configure --with-gmp-include="$gmp" --with-gmp-lib="$gmp/.libs" \
    --with-pic --disable-shared --enable-static --disable-thread-safe \
    --disable-decimal-float
make && make check
```

It then links Giac's JNI library with CMake and checks the architecture,
the deployment target and the absence of `x18`/`w18` instructions. Three
rebuilds on one Mac gave the SHA-256 above. Another Xcode release may give
different bytes.
