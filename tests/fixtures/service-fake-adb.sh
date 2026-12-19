#!/bin/sh
# SOFTWARE FAKE for the bounded post-action observation test.
set -eu
[ "$#" -ge 4 ] && [ "$1 $2 $3 $4" = '-H 127.0.0.1 -P 5039' ] || exit 2
shift 4
case "$*" in
    'devices -l') printf 'List of devices attached\nSYNTHETIC device usb:1-2 transport_id:8\n' ;;
    '-t 8 shell getprop ro.build.fingerprint') echo synthetic-build ;;
    '-t 8 shell dumpsys input') exec /bin/cat "$0.viewport" ;;
    '-t 8 shell am get-current-user') echo 0 ;;
    '-t 8 shell wm size') echo 'Physical size: 4x8' ;;
    '-t 8 exec-out screencap -p')
        [ ! -e "$0.fail" ] || exit 1
        exec /bin/cat "$0.png" ;;
    *) exit 2 ;;
esac
