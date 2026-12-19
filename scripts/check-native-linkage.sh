#!/bin/sh
set -eu
export LC_ALL=C
readelf -d "$1" | grep -F 'Shared library: [libaoahid.so.2]' >/dev/null || {
    echo 'Build cordgeist with --features native-aoa before packaging.' >&2
    exit 1
}
readelf -d "$2" | grep -F 'Shared library: [libusb-1.0.so.0]' >/dev/null || {
    echo 'Use the real libaoahid from scripts/build-native.sh.' >&2
    exit 1
}
symbols=$(nm -D "$2")
case "$symbols" in
    *cg_test_discovery_seed*) echo 'Software-fake native library refused.' >&2; exit 1 ;;
esac
