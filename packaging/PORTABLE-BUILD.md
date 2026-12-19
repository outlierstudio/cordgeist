# Local glibc 2.31 build

## Explicit v2 input acquisition (2026-12-06)

These public inputs were acquired outside the build and checksummed before use:

- Ubuntu 20.04 image `ubuntu@sha256:8feb4d8ca5354def3d8fce243717141ce31e2c428701f6682bd2fafe15388214`.
- libusb commit archive `https://github.com/libusb/libusb/archive/87a55632db62c9bdc58cd31d3ccfa673f1bb017f.tar.gz`, SHA-256 `26733c3eee2475c062e14f80a62ece4b33ee3b33fc0c88b2758964412a42b7e0`.
- CMake 3.31.10 Linux x86_64 archive, SHA-256 `3cb3dd247b6a1de2d0f4b20c6fd4326c9024e894cebc9dc8699758887e566ca7`.
- Ninja 1.13.1 Linux zip, SHA-256 `0830252db77884957a1a4b87b05a1e2d9b5f658b8367f82999a941884cbe0238`.

`packaging/Dockerfile.glibc231` verifies the tool archive checksums while
creating `cordgeist-v2-glibc231`. The Rust 1.97.1 toolchain and Cargo registry
cache are explicit mounts; the build itself runs with `CARGO_NET_OFFLINE=true`.

The measured build uses a locally prepared Ubuntu 20.04 image named
`cordgeist-v2-glibc231`, GCC/G++ 10.5, CMake 3.31.10, Ninja, pkg-config,
autoconf/automake/libtool and the installed Rust 1.97.1 toolchain. Dependency
acquisition is a separate explicit step. The build script never fetches.

libusb source: https://github.com/libusb/libusb at
87a55632db62c9bdc58cd31d3ccfa673f1bb017f (v1.0.30), LGPL-2.1-or-later.
Extract its complete source into build/portable-libusb-src before running:

    docker run --rm --user "$(id -u):$(id -g)" \
      -v "$PWD:$PWD:ro" -v "$PWD/build:$PWD/build" \
      -v "$PWD/.tools/cargo:$PWD/.tools/cargo" \
      -v "$PWD/.tools/rustup/toolchains/1.97.1-x86_64-unknown-linux-gnu:$PWD/.tools/rustup/toolchains/1.97.1-x86_64-unknown-linux-gnu:ro" \
      -w "$PWD" \
      cordgeist-v2-glibc231 bash scripts/portable-build-inner.sh

Output is build/portable-target/release/cordgeist and build/portable-prefix/lib.
libusb is built shared, without libudev; libaoahid remains shared and pinned.
Ship corresponding libusb source, COPYING, copyright notices and this build
recipe with bundled libusb. Replace lib/libusb-1.0.so.0 with a compatible modified
shared library to use modifications; no license enforcement prevents replacement
or debugging modifications. Source for pinned libaoahid remains in vendor/.
Do not bundle host libc or silently lower libusb's >=1.0.30 requirement.

Inspect every executable/library with objdump, and actually run the staged
wrapper in Ubuntu 22.04. A no-phone doctor exit 2 proves loader/diagnostic behavior,
not phone compatibility.
