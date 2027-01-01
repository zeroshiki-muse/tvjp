#!/bin/bash
# build-deb.sh — tvjp / tvjp-debug のバイナリdebを組み立てる
#
#   ./scripts/build-deb.sh [--out DIR] [--skip-build]
#
# --out DIR: debの出力先（既定: <repo>/deb）。debファイルはgit管理外。
# --skip-build: cargo buildを省略し、既存の target/release 成果物を使う。
#
# 設計（SPEC.md「debパッケージ」節も参照）:
# - シンプルなバイナリdeb（PPA向けのソースパッケージではない）。
#   Rustの依存関係（thirtyfour、eframe、tokioなど）はビルド時に
#   cargoが解決してバイナリに組み込むため、deb化では個別の
#   パッケージ化は不要。
# - CEFは既定で無効のため、CEFランタイムもWidevineCdmも含めない。
# - バイナリは RUSTFLAGS="--remap-path-prefix=$HOME=/build" で
#   ビルドし、埋め込まれるパスから個人パス（$HOME/...）を
#   除く。依存クレートのパニック位置文字列が cargo registry の
#   絶対パスを含むため（通常ビルドで1000件超）。
# - dpkg-deb --root-owner-group で組み立て、root以外でビルドしても
#   ファイルの所有者がroot:rootになるようにする。
# - /usr/share/tvjp/channels.toml はconffileにしない（読み取り専用
#   の既定のため、アップグレードで素直に置き換わる）。ユーザーの
#   コピー（~/tvjp/channels.toml）はパッケージ管理外。
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$REPO/deb"
SKIP_BUILD=0

while [ $# -gt 0 ]; do
    case "$1" in
        --out)
            OUT="$2"; shift 2 ;;
        --out=*)
            OUT="${1#--out=}"; shift ;;
        --skip-build)
            SKIP_BUILD=1; shift ;;
        *)
            echo "usage: $0 [--out DIR] [--skip-build]" >&2; exit 2 ;;
    esac
done

# cargoは非対話シェルではPATHにない（~/.cargo/bin）。
export PATH="$HOME/.cargo/bin:$PATH"

VERSION="$(grep -m1 '^version' "$REPO/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"
[ -n "$VERSION" ] || { echo "error: cannot read version from Cargo.toml" >&2; exit 1; }
DEB_VERSION="$VERSION-1"
MAINTAINER="zeroshiki-muse <368982255+zeroshiki-muse@users.noreply.github.com>"
HOMEPAGE="https://github.com/zeroshiki-muse/tvjp"

echo "== tvjp $DEB_VERSION =="

if [ "$SKIP_BUILD" -eq 0 ]; then
    echo "-- cargo build --workspace --release (remapped paths)"
    # CEF is opt-in and not packaged: refuse a CEF build here.
    if [ -n "${FEATURES:-}" ] && echo "$FEATURES" | grep -qw cef; then
        echo "error: FEATURES includes cef; the .deb is CEF-free" >&2
        exit 1
    fi
    # Remap build paths out of the binaries: RUSTFLAGS covers rustc,
    # CFLAGS/CXXFLAGS cover the C compiler (aws-lc-sys embeds C source
    # paths via __FILE__; RUSTFLAGS alone leaves ~100 $HOME hits).
    export CFLAGS="-ffile-prefix-map=$HOME=/build -fdebug-prefix-map=$HOME=/build -fmacro-prefix-map=$HOME=/build"
    export CXXFLAGS="$CFLAGS"
    (cd "$REPO" && RUSTFLAGS="--remap-path-prefix=$HOME=/build" \
        cargo build --workspace --release)
    echo "-- cargo build -p tvjp --release --features surface-trace (separate target dir)"
    # The surface-trace build is a separate binary (tvjp-surface-trace)
    # shipped in the tvjp-debug deb only. It builds in its own target
    # dir so target/release stays the plain default build.
    (cd "$REPO" && CARGO_TARGET_DIR="$REPO/target-surface-trace" RUSTFLAGS="--remap-path-prefix=$HOME=/build" \
        cargo build -p tvjp --release --features surface-trace)
fi

BIN="$REPO/target/release/tvjp"
LIB="$REPO/target/release/libtvjp_oneseg.so"
LIBTVJP="$REPO/target/release/libtvjp.so"
# host-present-probe is a workspace member (tools/host-present-probe),
# so cargo build --workspace builds it; it ships in the tvjp-debug deb.
PROBE="$REPO/target/release/host-present-probe"
# surface-trace feature build (tvjp-debug deb only, as
# /usr/bin/tvjp-surface-trace; built in its own target dir above).
SURFTRACE_BIN="$REPO/target-surface-trace/release/tvjp"
[ -x "$BIN" ] || { echo "error: $BIN not found (run without --skip-build)" >&2; exit 1; }
[ -f "$LIB" ] || { echo "error: $LIB not found (cargo build --workspace is required)" >&2; exit 1; }
[ -f "$LIBTVJP" ] || { echo "error: $LIBTVJP not found (cargo build --workspace is required)" >&2; exit 1; }
[ -x "$PROBE" ] || { echo "error: $PROBE not found (cargo build --workspace is required)" >&2; exit 1; }
[ -x "$SURFTRACE_BIN" ] || { echo "error: $SURFTRACE_BIN not found (cargo build --features surface-trace is required)" >&2; exit 1; }
# NOTE: chromedriver is NOT bundled in the .deb (2026-12-19 decision:
# the browser version varies by environment, so a bundled driver may
# not match the user's Chrome). The app downloads the matching driver
# from Chrome for Testing on first use (~/.cache/selenium/...), so no
# driver is needed at build time.

echo "-- check: no personal paths in the binaries"
# NOTE: count-based, not `grep -q`: with `set -o pipefail`, `grep -q`
# exits on the first match, `strings` then dies with SIGPIPE (141),
# and the pipeline status is 141 (nonzero), so the `if` silently
# passes even when matches exist. `grep -c` consumes all input.
bin_home_count="$(strings "$BIN" | grep -c "/home/" || true)"
if [ "$bin_home_count" -gt 0 ]; then
    echo "error: $BIN still contains /home/... strings ($bin_home_count)" >&2
    strings "$BIN" | grep "/home/" | sort -u | head -5 >&2
    exit 1
fi
lib_home_count="$(strings "$LIB" | grep -c "/home/" || true)"
if [ "$lib_home_count" -gt 0 ]; then
    echo "error: $LIB still contains /home/... strings ($lib_home_count)" >&2
    strings "$LIB" | grep "/home/" | sort -u | head -5 >&2
    exit 1
fi
libtvjp_home_count="$(strings "$LIBTVJP" | grep -c "/home/" || true)"
if [ "$libtvjp_home_count" -gt 0 ]; then
    echo "error: $LIBTVJP still contains /home/... strings ($libtvjp_home_count)" >&2
    strings "$LIBTVJP" | grep "/home/" | sort -u | head -5 >&2
    exit 1
fi
probe_home_count="$(strings "$PROBE" | grep -c "/home/" || true)"
if [ "$probe_home_count" -gt 0 ]; then
    echo "error: $PROBE still contains /home/... strings ($probe_home_count)" >&2
    strings "$PROBE" | grep "/home/" | sort -u | head -5 >&2
    exit 1
fi
surftrace_home_count="$(strings "$SURFTRACE_BIN" | grep -c "/home/" || true)"
if [ "$surftrace_home_count" -gt 0 ]; then
    echo "error: $SURFTRACE_BIN still contains /home/... strings ($surftrace_home_count)" >&2
    strings "$SURFTRACE_BIN" | grep "/home/" | sort -u | head -5 >&2
    exit 1
fi
echo "   ok: no /home/... strings in tvjp / libtvjp_oneseg.so / libtvjp.so / host-present-probe / tvjp-surface-trace"

mkdir -p "$OUT"
STAGE_TVJP="$OUT/stage-tvjp"
STAGE_DEBUG="$OUT/stage-tvjp-debug"
rm -rf "$STAGE_TVJP" "$STAGE_DEBUG"

# ---------------- tvjp ----------------
echo "-- stage tvjp"
install -Dm755 "$BIN" "$STAGE_TVJP/usr/bin/tvjp"
ln -s tvjp "$STAGE_TVJP/usr/bin/tv-viewer"
install -Dm755 "$LIB" "$STAGE_TVJP/usr/lib/tvjp/libtvjp_oneseg.so"
install -Dm755 "$LIBTVJP" "$STAGE_TVJP/usr/lib/tvjp/libtvjp.so"
install -Dm644 "$REPO/tvjp.desktop" "$STAGE_TVJP/usr/share/applications/tvjp.desktop"
install -Dm644 "$REPO/assets/tvjp.svg" "$STAGE_TVJP/usr/share/icons/hicolor/scalable/apps/tvjp.svg"
install -Dm644 "$REPO/channels.toml" "$STAGE_TVJP/usr/share/tvjp/channels.toml"
install -Dm644 "$REPO/README.md" "$STAGE_TVJP/usr/share/doc/tvjp/README.md"
install -Dm644 "$REPO/CHANGELOG.md" "$STAGE_TVJP/usr/share/doc/tvjp/CHANGELOG.md"
install -Dm644 "$REPO/CC0-1.0.txt" "$STAGE_TVJP/usr/share/doc/tvjp/CC0-1.0.txt"

mkdir -p "$STAGE_TVJP/DEBIAN"
cat > "$STAGE_TVJP/DEBIAN/control" <<EOF
Package: tvjp
Version: $DEB_VERSION
Section: video
Priority: optional
Architecture: amd64
Depends: google-chrome-stable | chromium-browser
Suggests: libavformat62, libavcodec62, libavdevice62, libswscale9, libswresample6, libavutil60, gr-isdbt-jp
Maintainer: $MAINTAINER
Homepage: $HOMEPAGE
Description: TV viewer for Japanese 1seg and internet channels
 TVJP plays Japanese terrestrial 1seg broadcasts (via gr-isdbt-jp
 rx1seg and FFmpeg) and internet TV channels (TVer, ABEMA, NHK ONE,
 R channel, YouTube Live and more) in one window.
 .
 1seg playback needs the suggested FFmpeg libraries and gr-isdbt-jp;
 without them the application still starts and web channels work.
 .
 chromedriver is NOT bundled: the browser version varies by
 environment, so a bundled driver may not match the user's Chrome.
 The app downloads the matching driver from Chrome for Testing on
 first use (~/.cache/selenium/chromedriver/linux64/<version>/).
 A per-user driver in ~/.local/bin/chromedriver still takes
 precedence when it matches.
EOF

cat > "$STAGE_TVJP/DEBIAN/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: tvjp
Upstream-Contact: $MAINTAINER
Source: $HOMEPAGE

Files: *
Copyright: 2026 zeroshiki-muse
License: CC0-1.0
 The TVJP Rust sources are dedicated to the public domain under
 CC0 1.0 Universal. The full license text is shipped as
 /usr/share/doc/tvjp/CC0-1.0.txt.
 .
 The 1seg player library (libtvjp_oneseg.so) links the system FFmpeg
 libraries (LGPL) at run time through dlopen; those libraries are
 not shipped in this package. 1seg reception uses rx1seg from the
 separate gr-isdbt-jp package (GPL), run as its own process.

Files: debian/*
Copyright: 2026 zeroshiki-muse
License: CC0-1.0
EOF

cat > "$STAGE_TVJP/DEBIAN/postinst" <<'EOF'
#!/bin/sh
# tvjp postinst: refresh the desktop database and icon cache.
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f /usr/share/icons/hicolor || true
fi
#DEBHELPER#
EOF
chmod 755 "$STAGE_TVJP/DEBIAN/postinst"

# ---------------- tvjp-debug ----------------
echo "-- stage tvjp-debug"
install -Dm755 "$REPO/scripts/gui-debug.sh" "$STAGE_DEBUG/usr/bin/tvjp-gui-debug"
install -Dm755 "$PROBE" "$STAGE_DEBUG/usr/bin/tvjp-host-present-probe"
install -Dm755 "$SURFTRACE_BIN" "$STAGE_DEBUG/usr/bin/tvjp-surface-trace"
mkdir -p "$STAGE_DEBUG/usr/share/doc/tvjp-debug"
cat > "$STAGE_DEBUG/usr/share/doc/tvjp-debug/README" <<'EOF'
tvjp-debug — Xvfb-based agent debugging tools for TVJP
=======================================================

tvjp-gui-debug is the GUI debug harness (scripts/gui-debug.sh in the
source repository). It starts Xvfb + a window manager, runs tvjp
under it, takes screenshots, clicks with automatic frame-offset
calibration, and collects a failure bundle. Run it on the machine
with the display:

  tvjp-gui-debug start [--display :98]   start Xvfb + xfwm4 (reuse if running)
  tvjp-gui-debug run [tvjp args...]      run tvjp detached (DISPLAY, chromedriver, RUST_LOG, TVJP_DEBUG_STATE)
  tvjp-gui-debug shot <name>             full-screen screenshot to shots/<name>.png
  tvjp-gui-debug click <x> <y> [--root|--window]
                                         click; --root = screenshot coords (default),
                                         --window = client-area coords (frame offset applied)
  tvjp-gui-debug status                  processes, /tmp usage, offsets, log tail, debug state
  tvjp-gui-debug stop                    stop only the PIDs this harness started (never pkill -f)
  tvjp-gui-debug calibrate [--verify]    measure the frame offset; --verify clicks the スポーツ genre
                                         radio and checks the debug-state file
  tvjp-gui-debug dump [name]             collect screenshot + logs + processes + diagnostics into dumps/<ts>

tvjp-host-present-probe measures the host Wayland compositor's
commit -> presented latency with wp_presentation feedback. It opens a
small animated window (320x240) on the host compositor and prints one
CSV line per presented frame plus a latency summary (mean/p50/p95/max).
On a GNOME Mutter desktop (1920x1080@60) this is about 50ms — 3 frames
of fixed pipeline depth, independent of load. The window closes by
itself when done:

  tvjp-host-present-probe [--frames 1200]   default 1200 frames (~20s at 60Hz)

Needs a Wayland compositor that supports wp_presentation (GNOME Mutter
does). See tools/host-present-probe/README.md in the source repository
for details (including vbl_logger.c, the DRM vblank logger used to
correlate presentation timestamps with real vblanks).

tvjp-surface-trace is the tvjp binary built with the `surface-trace`
feature (see src/surface_trace.rs). It records, per Wayland surface
commit, which surface Chrome draws its video on and which route the
buffer took (dmabuf passthrough vs RGBA readback), as CSV. Run it
exactly like tvjp, with TVJP_SURFACE_TRACE=1 (or a CSV path):

  TVJP_SURFACE_TRACE=1 tvjp-surface-trace --channels ... --web <channel>

The CSV defaults to ~/.local/share/tvjp/surface-trace.csv (one row per
surface create/destroy/role/commit; commit rows carry the surface id,
parent id, role, buffer id/type/size/format/modifier, route, and
read/desc/total timings in microseconds). The default tvjp binary
contains no measurement code; use this binary when the surface route
is what is being measured. See docs/measurements/dmabuf-feedback/ in
the source repository for the archived samples and their conclusions.

State lives under /tmp/tvjp-gui-debug/ (state, shots/, logs/, dumps/).

The app itself also has diagnostics: `tvjp --diagnostics` prints
resolved paths, backends, channel counts and build info as JSON;
TVJP_DEBUG_STATE=1 makes the GUI write its live state to
~/.cache/tvjp/debug-state.json every ~2s. See SPEC.md ("デバッグの
仕組み") and AGENTS.md in the source repository for details:
https://github.com/zeroshiki-muse/tvjp
EOF

mkdir -p "$STAGE_DEBUG/DEBIAN"
cat > "$STAGE_DEBUG/DEBIAN/control" <<EOF
Package: tvjp-debug
Version: $DEB_VERSION
Section: devel
Priority: optional
Architecture: amd64
Depends: tvjp, xvfb, maim, xdotool, x11-utils
Maintainer: $MAINTAINER
Homepage: $HOMEPAGE
Description: Debugging tools for TVJP
 Agent debugging harness for TVJP: starts Xvfb, runs tvjp under it,
 takes screenshots, clicks with automatic frame-offset calibration,
 and collects diagnostics. See tvjp-gui-debug --help. Also ships
 tvjp-host-present-probe, which measures the host Wayland compositor's
 commit -> presented latency with wp_presentation feedback, and
 tvjp-surface-trace, a tvjp build with the surface-trace feature that
 records which Wayland surface Chrome draws video on and which route
 (dmabuf passthrough vs RGBA readback) each buffer takes.
EOF

cat > "$STAGE_DEBUG/DEBIAN/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: tvjp
Upstream-Contact: $MAINTAINER
Source: $HOMEPAGE

Files: *
Copyright: 2026 zeroshiki-muse
License: CC0-1.0
 The tvjp-gui-debug harness is dedicated to the public domain under
 CC0 1.0 Universal. See /usr/share/doc/tvjp/CC0-1.0.txt (in the tvjp
 package) for the full license text.
EOF

# ---------------- build ----------------
echo "-- normalize permissions (umask may leave dirs 775 / files 664)"
find "$STAGE_TVJP" "$STAGE_DEBUG" -type d -exec chmod 755 {} +
find "$STAGE_TVJP" "$STAGE_DEBUG" -type f -perm /111 -exec chmod 755 {} +
find "$STAGE_TVJP" "$STAGE_DEBUG" -type f ! -perm /111 -exec chmod 644 {} +

echo "-- dpkg-deb -b"
dpkg-deb --root-owner-group -b "$STAGE_TVJP" "$OUT/tvjp_${DEB_VERSION}_amd64.deb"
dpkg-deb --root-owner-group -b "$STAGE_DEBUG" "$OUT/tvjp-debug_${DEB_VERSION}_amd64.deb"

echo "-- verify: no personal paths / hostname in staged text files"
# NOTE: the check uses the builder's own $HOME and hostname, so no
# personal path or hostname literal appears in this script. Docs use
# "$HOME" as a placeholder for the home dir, which the expanded $HOME
# pattern does not match.
if grep -rIn -e "$HOME" -e "$(hostname)" "$STAGE_TVJP" "$STAGE_DEBUG" --exclude="tvjp" --exclude="libtvjp_oneseg.so" --exclude="libtvjp.so" --exclude="tvjp-gui-debug" --exclude="tvjp-host-present-probe" --exclude="tvjp-surface-trace" 2>/dev/null; then
    echo "error: personal paths found in staged files" >&2
    exit 1
fi
echo "   ok"

ls -la "$OUT"/*.deb
echo "done: $OUT/tvjp_${DEB_VERSION}_amd64.deb $OUT/tvjp-debug_${DEB_VERSION}_amd64.deb"
