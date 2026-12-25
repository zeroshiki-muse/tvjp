# host-present-probe

Host Wayland compositor presentation-time probe (development tool, not part
of the tvjp application).

## What it measures

commit -> presented latency on the host compositor, using `wp_presentation`
feedback. A small animated wl_shm window (320x240) is opened on the host
compositor; each frame draws the frame number as 12 on/off blocks + a color
strip (the same encoding as `tests/frame_lag_probe.html`). For every commit
the probe requests presentation feedback and records the commit time
(CLOCK_MONOTONIC) and the presented time reported by the compositor.

## How to run

From the workspace root:

```sh
cargo build -p host-present-probe --release
WAYLAND_DISPLAY=/run/user/1001/wayland-0 XDG_RUNTIME_DIR=/run/user/1001 \
  ./target/release/host-present-probe --frames 1200
```

`--frames N` (default 1200, ~20s at 60Hz). A small window appears on the
host desktop while it runs; it exits by itself when done. Needs a Wayland
compositor that supports `wp_presentation` (GNOME Mutter does).

## How to read the output

One CSV line per presented frame:

```
csv,frame,commit_ns,latency_us,refresh_ns,seq,flags
```

plus a summary:

```
committed=1200 presented=1200 discarded=0
elapsed_s=20.167 fps=59.50
latency_us mean=49510.000 p50=49650.000 p95=49910.000 max=94460.000 min=39910.000
refresh_ns mean=16666667.0
```

`latency_us` is presented_time - commit_time: how long the compositor took
to show the frame after the client committed it.

Measured on a GNOME Shell 50.1 desktop (1920x1080@60): mean ~50ms, p95
~50ms — about 3 frames of fixed pipeline depth, independent of load
(loadavg 9.9 and 2.7 gave the same latency). The presented time equals the
DRM vblank time (verified against `vbl_logger`, offset 0.000ms), so the
~50ms is the compositor's queue depth, not a measurement artifact.

## vbl_logger.c (companion)

Continuous DRM vblank logger: opens /dev/dri/card1 as a non-master client
and records the kernel vblank timestamp for each vblank, alongside the
local CLOCK_MONOTONIC time. Read-only (no modesetting). Used to correlate
`wp_presentation` feedback timestamps with real vblanks.

Build (needs libdrm headers):

```sh
gcc -I/usr/include/libdrm -o /tmp/vbl_logger vbl_logger.c -ldrm
/tmp/vbl_logger [count]   # default 1300 ~= 21s at 60Hz
```

Output CSV: `idx,seq,kernel_sec,kernel_usec,local_mono_us`.

Note: the device path is hardcoded to `/dev/dri/card1` (the i915 GPU on this machine). Adjust it for other machines.
