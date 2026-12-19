#!/bin/sh
# Private local hardware-gate archive. Google platform-tools stay external. Do not publish.
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$root"
bin=${1:-$root/target/release/cordgeist}
"$root/scripts/check-native-linkage.sh" "$bin" "$root/build/native-prefix/lib/libaoahid.so.2"
out=${2:-$root/build}
version=$(python3 - <<'PY'
import re
print(re.search(r'(?m)^version\s*=\s*"([^"]+)"', open('Cargo.toml').read()).group(1))
PY
)
name=cordgeist-v$version-linux-x86_64
dest=$out/$name
rm -rf "$dest"
mkdir -p "$dest/bin" "$dest/lib" "$dest/third-party-notices" "$dest/docs" "$dest/assets" "$dest/packaging" "$dest/sources"
cp "$bin" "$dest/bin/cordgeist.bin"
chmod 755 "$dest/bin/cordgeist.bin"
dependencies=$(LD_LIBRARY_PATH="$root/build/native-prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ldd "$dest/bin/cordgeist.bin")
case "$dependencies" in *"not found"*) echo 'Unresolved loader dependency; package refused.' >&2; exit 1 ;; esac
# Bundle non-system dependencies and the required USB libraries even when the
# host resolves those USB libraries from system paths. This is a local candidate,
# not the final glibc-2.31 portable archive.
printf '%s\n' "$dependencies" | while read -r line; do
    case "$line" in
        *'=>'* )
            lib=${line##*=> }
            lib=${lib%% *}
            case "$lib" in
                /lib/*|/usr/lib/*|/lib64/*|not) ;;
                /*) cp -L "$lib" "$dest/lib/" ;;
            esac
            ;;
    esac
done
usbdir=$(pkg-config --variable=libdir libusb-1.0 2>/dev/null || true)
[ -n "$usbdir" ] && cp -L "$usbdir/libusb-1.0.so.0" "$dest/lib/" 2>/dev/null || true
cp -L "$root/build/native-prefix/lib/libaoahid.so.2" "$dest/lib/" 2>/dev/null || true
for required in libusb-1.0.so.0 libaoahid.so.2; do
    [ -f "$dest/lib/$required" ] || { echo "missing bundled $required" >&2; exit 1; }
done
for file in LICENSE NOTICE THIRD_PARTY_NOTICES.md CHANGELOG.md README.md; do cp "$root/$file" "$dest/"; done
cp -a "$root/vendor/notices/." "$dest/third-party-notices/"
python3 "$root/scripts/collect-notices.py" "$dest/third-party-notices/rust"
mkdir -p "$dest/third-party-notices/libaoahid"
cp "$root/vendor/libaoahid/LICENSE" "$root/vendor/libaoahid/NOTICE" "$root/vendor/libaoahid/THIRD_PARTY_NOTICES.md" "$dest/third-party-notices/libaoahid/"
for file in setup-linux.md cli.md mcp.md media.md dependencies.md api.md contracts.json remote.md tunnel.md macos.md windows.md bluetooth.md validation.md; do
    [ ! -f "$root/docs/$file" ] || cp "$root/docs/$file" "$dest/docs/"
done
for file in 51-cordgeist.rules UDEV.md PORTABLE-BUILD.md; do cp "$root/packaging/$file" "$dest/packaging/"; done
cp "$root/assets/v1-test-area.html" "$dest/assets/owned-test-area.html" 2>/dev/null || true
cp "$root/tests/fixtures/synthetic.png" "$dest/assets/owned-test.png" 2>/dev/null || true
git -C "$root" archive --format=tar HEAD | gzip -n > "$dest/sources/cordgeist-source.tar.gz"
git -C "$root" rev-parse HEAD > "$dest/SOURCE_COMMIT"
sha256sum "$dest/bin/cordgeist.bin" | awk '{print $1}' > "$dest/BINARY_SHA256"
objdump -T "$dest/bin/cordgeist.bin" "$dest/lib/"* 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -Vu | tail -1 > "$dest/GLIBC_MAX"
cat > "$dest/cordgeist" << 'WRAPPER'
#!/bin/sh
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
export LD_LIBRARY_PATH="$here/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$here/bin/cordgeist.bin" "$@"
WRAPPER
chmod 755 "$dest/cordgeist"
(
    cd "$dest"
    find . -type f ! -name MANIFEST.sha256 -exec sha256sum {} \; | LC_ALL=C sort > MANIFEST.sha256
    sha256sum -c MANIFEST.sha256 >/dev/null
)
tar -C "$out" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out/$name.tar.gz"
