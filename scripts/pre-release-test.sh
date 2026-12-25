#!/usr/bin/env bash
# tvjp pre-release test script
#
# Runs the automated checks that must pass before a release tag is cut.
# Live / manual checks (DRM light test, weston GUI tests, real-desktop
# confirmation) are NOT covered here; see RELEASE.md.
#
# Usage:
#   scripts/pre-release-test.sh
#       Automated checks only (no live Chrome, no network playback).
#   scripts/pre-release-test.sh --with-play [--play-channel CHANNEL]
#       Additionally runs the live headless-Chrome playback check
#       (python/check_api.py --play CHANNEL, default: abema-news).
#       Needs a working Chrome + chromedriver and network access.
#
# Checks run (from the repository root):
#   1. cargo test --workspace --release
#   2. cargo test --workspace --release --no-default-features
#   3. cargo clippy --workspace --release --all-targets
#   4. cargo build -p tvjp --release
#      (builds the cdylib libtvjp.so that cargo test does not build)
#   5. TVJP_LIB_PATH=target/release/libtvjp.so python3 python/check_api.py
#      (headless, no --play)
#   6. (with --with-play only) same as 5. with `--play CHANNEL`
set -euo pipefail

cd "$(dirname "$0")/.."

WITH_PLAY=0
PLAY_CHANNEL="abema-news"
while [ $# -gt 0 ]; do
    case "$1" in
        --with-play)
            WITH_PLAY=1
            shift
            ;;
        --play-channel)
            PLAY_CHANNEL="$2"
            shift 2
            ;;
        -h|--help)
            sed -n '2,30p' "$0"
            exit 0
            ;;
        *)
            echo "unknown argument: $1" >&2
            echo "usage: $0 [--with-play] [--play-channel CHANNEL]" >&2
            exit 2
            ;;
    esac
done

step() {
    echo "=== $* ==="
    "$@"
}

step cargo test --workspace --release
step cargo test --workspace --release --no-default-features
step cargo clippy --workspace --release --all-targets
step cargo build -p tvjp --release
step env TVJP_LIB_PATH=target/release/libtvjp.so python3 python/check_api.py

if [ "$WITH_PLAY" -eq 1 ]; then
    step env TVJP_LIB_PATH=target/release/libtvjp.so \
        python3 python/check_api.py --play "$PLAY_CHANNEL"
fi

echo "=== pre-release tests: all passed ==="
