#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if grep -nE 'cargo (build|test|clippy|run|metadata) ' scripts/*.sh | grep -vE -- '--offline|check-boundaries.sh'; then
    echo 'Use cargo --offline in build and verification scripts. Prepare Cargo.lock dependencies separately in ci.yml.' >&2
    exit 1
fi
if grep -rnE --include='*.rs' '(^|[^[:alnum:]_])(input[[:space:]]+(keyevent|tap|swipe|text|motionevent)|monkey[[:space:]]+-p)' src; then
    echo 'Use tracked HID transitions in src/session_input.rs and package-scoped AndroidCommand intents in src/api/mobile.rs.' >&2
    exit 1
fi
