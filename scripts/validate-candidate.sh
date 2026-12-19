#!/usr/bin/env bash
# Pre-hardware candidate validator. This never replaces the physical release gate.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# -eq 1 ]] || { echo 'usage: validate-candidate.sh ARCHIVE' >&2; exit 2; }
archive=$(realpath "$1")
[[ -f $archive && -f $archive.sha256 ]] || { echo 'archive or sha256 sidecar missing' >&2; exit 1; }
(cd "$(dirname "$archive")" && sha256sum -c "$(basename "$archive").sha256" >/dev/null)
tmp=$(mktemp -d build/candidate-validate.XXXXXX)
trap 'rm -rf "$tmp"' EXIT
tar -xzf "$archive" -C "$tmp"
root=$(find "$tmp" -mindepth 1 -maxdepth 1 -type d | head -1)
[[ -n $root && -x $root/cordgeist && -f $root/MANIFEST.sha256 ]] || { echo 'candidate layout invalid' >&2; exit 1; }
(cd "$root" && sha256sum -c MANIFEST.sha256 >/dev/null)
[[ $(cat "$root/SOURCE_COMMIT") == $(git rev-parse HEAD) ]] || { echo 'candidate source differs from exact HEAD' >&2; exit 1; }
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
[[ $root == *"cordgeist-v$version-linux-x86_64" ]] || { echo 'candidate version/name mismatch' >&2; exit 1; }
[[ $(cat "$root/BINARY_SHA256") == $(sha256sum "$root/bin/cordgeist.bin" | awk '{print $1}') ]] || { echo 'binary digest mismatch' >&2; exit 1; }
./scripts/check-native-linkage.sh "$root/bin/cordgeist.bin" "$root/lib/libaoahid.so.2"
[[ -f $root/docs/remote.md && -f $root/docs/validation.md && -f $root/sources/cordgeist-source.tar.gz && -s $root/GLIBC_MAX ]] || { echo 'required docs/source missing' >&2; exit 1; }
runtime="$tmp/runtime"; mkdir -m 700 "$runtime"
set +e
CORDGEIST_ADB=/definitely/missing/adb "$root/cordgeist" --runtime "$runtime" doctor --json >"$tmp/doctor.json" 2>"$tmp/doctor.err"
code=$?
set -e
[[ $code -eq 2 ]] || { echo "extracted doctor expected exit 2 without adb/phone, got $code" >&2; exit 1; }
"$root/cordgeist" --version | grep -q "$version" || { echo 'extracted version mismatch' >&2; exit 1; }
glibc_max=$(cat "$root/GLIBC_MAX")
portable=$(python3 - "$glibc_max" <<'PYCOMPARE'
import sys
v=tuple(int(x) for x in sys.argv[1].split('.'))
print('yes' if v <= (2,31) else 'no')
PYCOMPARE
)
echo "Pre-hardware candidate passed structural/extracted checks; final release remains blocked pending physical hardware evidence."
if [[ $portable == yes ]]; then
    echo "Archive maximum glibc symbol requirement: $glibc_max (meets the glibc <=2.31 portable-build gate)."
else
    echo "Archive maximum glibc symbol requirement: $glibc_max (local-only candidate; does not meet the glibc <=2.31 portable-build gate)."
fi
