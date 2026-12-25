// SPDX-License-Identifier: CC0-1.0
//
// Host presentation-time probe: measures commit -> presented latency on the
// host Wayland compositor (e.g. GNOME Mutter) using wp_presentation feedback.
//
// This is a development tool, not part of the tvjp application. It opens a
// small animated wl_shm window (320x240) on the host compositor. Each frame
// draws the frame number as 12 on/off blocks + a color strip (the same idea
// as tvjp's tests/frame_lag_probe.html). For every commit it requests
// presentation feedback and records the commit time (CLOCK_MONOTONIC) and
// the presented time reported by the compositor.
//
// Build (from the workspace root):
//   cargo build -p host-present-probe --release
// Run (a small window appears on the host desktop for ~20s):
//   WAYLAND_DISPLAY=/run/user/1001/wayland-0 XDG_RUNTIME_DIR=/run/user/1001 \
//     ./target/release/host-present-probe --frames 1200
//   (--frames N, default 1200; ~20s at 60Hz. Use a smaller N for a quick check.)
//
// Output: one CSV line per presented frame
//   csv,frame,commit_ns,latency_us,refresh_ns,seq,flags
// plus a summary at the end (committed/presented/discarded, elapsed_s, fps,
// latency mean/p50/p95/max/min in microseconds, refresh mean in nanoseconds).
// latency_us is presented_time - commit_time, i.e. how long the compositor
// took to show the frame after the client committed it. On GNOME Mutter
// (a GNOME Shell 50.1 desktop, 1920x1080@60) this is ~50ms (about 3 frames) of fixed
// pipeline depth, independent of load; see README.md in this directory.
//
// Companion: vbl_logger.c in the same directory logs DRM vblank timestamps
// (kernel time + local CLOCK_MONOTONIC) so wp_presentation feedback can be
// correlated with real vblanks. Build: gcc -I/usr/include/libdrm -o
// /tmp/vbl_logger vbl_logger.c -ldrm (assumes /dev/dri/card1; see README.md).
use std::collections::HashMap;
use std::env;
use std::os::fd::BorrowedFd;
use std::ptr::null_mut;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::presentation_time::client::{
    wp_presentation, wp_presentation_feedback,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

const WIDTH: i32 = 320;
const HEIGHT: i32 = 240;
const NBUFFERS: usize = 3;

fn mono_ns() -> i64 {
    let mut ts = unsafe { std::mem::zeroed::<libc::timespec>() };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as i64 * 1_000_000_000 + ts.tv_nsec as i64
}

struct Buffer {
    buffer: wl_buffer::WlBuffer,
    data: *mut u8,
    busy: bool,
}

// Held to keep the Wayland objects alive for the duration of the probe;
// they are never read after construction.
#[allow(dead_code)]
struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    xdg_wm_base: Option<xdg_wm_base::XdgWmBase>,
    presentation: Option<wp_presentation::WpPresentation>,
    surface: Option<wl_surface::WlSurface>,
    xdg_surface: Option<xdg_surface::XdgSurface>,
    toplevel: Option<xdg_toplevel::XdgToplevel>,
    buffers: Vec<Buffer>,
    next_buffer: usize,
    frame: u64,      // frames committed so far
    presented: u64,
    discarded: u64,
    target_frames: u64,
    started: bool,
    finished: bool,
    commit_ns: HashMap<u64, i64>,
    latencies_us: Vec<f64>,
    refreshes_ns: Vec<u32>,
    first_commit_ns: i64,
    last_present_ns: i64,
}

impl State {
    fn draw(&mut self, frame: u64) {
        // Find a free buffer (round-robin); if all busy, reuse the oldest.
        let mut idx = self.next_buffer;
        for _ in 0..NBUFFERS {
            if !self.buffers[idx].busy {
                break;
            }
            idx = (idx + 1) % NBUFFERS;
        }
        self.next_buffer = (idx + 1) % NBUFFERS;
        let buf = &mut self.buffers[idx];
        let stride = (WIDTH * 4) as usize;
        let base = buf.data;
        let px = |x: i32, y: i32, color: u32| unsafe {
            let p = base.add((y as usize) * stride + (x as usize) * 4) as *mut u32;
            *p = color;
        };
        let bg: u32 = 0xFF222222;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                px(x, y, bg);
            }
        }
        // 12 bit blocks, 20x20 at y=30, x=10+i*24: bit i of frame, white=1.
        for i in 0..12 {
            let on = ((frame >> i) & 1) == 1;
            let c: u32 = if on { 0xFFFFFFFF } else { 0xFF000000 };
            for y in 30..50 {
                for x in (10 + i * 24)..(10 + i * 24 + 20) {
                    px(x, y, c);
                }
            }
        }
        // Color strip, y=100..120, full width: rgb(frame mod 256, 128, 255-r).
        let r = (frame & 0xff) as u32;
        let strip: u32 = 0xFF000000 | (r << 16) | (128 << 8) | (255 - r);
        for y in 100..120 {
            for x in 0..WIDTH {
                px(x, y, strip);
            }
        }
        buf.busy = true;
    }

    fn commit_frame(&mut self, qh: &QueueHandle<State>) {
        // Pick the buffer drawn by draw() (the one marked busy most recently
        // is found via next_buffer-1; simpler: draw() already selected it).
        // We re-derive: the last selected index is (next_buffer + NBUFFERS - 1) % NBUFFERS.
        let idx = (self.next_buffer + NBUFFERS - 1) % NBUFFERS;
        let buffer = self.buffers[idx].buffer.clone();
        let surface = self.surface.as_ref().unwrap();
        let presentation = self.presentation.as_ref().unwrap();
        self.frame += 1;
        let f = self.frame;
        let t_commit = mono_ns();
        if self.first_commit_ns == 0 {
            self.first_commit_ns = t_commit;
        }
        self.commit_ns.insert(f, t_commit);
        surface.attach(Some(&buffer), 0, 0);
        surface.damage(0, 0, WIDTH, HEIGHT);
        let _feedback = presentation.feedback(surface, qh, f);
        surface.frame(qh, ());
        surface.commit();
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm::WlShm,
        _event: wl_shm::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm_pool::WlShmPool,
        _event: wl_shm_pool::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_surface::WlSurface,
        _event: wl_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            for b in state.buffers.iter_mut() {
                if &b.buffer == proxy {
                    b.busy = false;
                }
            }
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        state: &mut Self,
        _proxy: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            if state.frame >= state.target_frames {
                return; // no more frames; wait for pending feedback
            }
            state.draw(state.frame + 1);
            state.commit_frame(qh);
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            proxy.pong(serial);
        }
        let _ = state;
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            proxy.ack_configure(serial);
            if !state.started {
                state.started = true;
                // Kick off the frame loop: draw frame 1 and commit.
                state.draw(1);
                state.commit_frame(qh);
            }
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            std::process::exit(0);
        }
    }
}

impl Dispatch<wp_presentation::WpPresentation, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wp_presentation::WpPresentation,
        _event: wp_presentation::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, u64> for State {
    fn event(
        state: &mut Self,
        _proxy: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        frame: &u64,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            wp_presentation_feedback::Event::Presented {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
                refresh,
                seq_hi,
                seq_lo,
                flags,
            } => {
                let t_present =
                    (((tv_sec_hi as i64) << 32) | tv_sec_lo as i64) * 1_000_000_000
                        + tv_nsec as i64;
                let t_commit = state.commit_ns.remove(frame).unwrap_or(0);
                let latency_us = (t_present - t_commit) as f64 / 1000.0;
                state.latencies_us.push(latency_us);
                state.refreshes_ns.push(refresh);
                state.presented += 1;
                state.last_present_ns = t_present;
                let seq = ((seq_hi as u64) << 32) | seq_lo as u64;
                println!(
                    "csv,{},{},{:.3},{},{},{:?}",
                    frame, t_commit, latency_us, refresh, seq, flags
                );
                if state.presented + state.discarded >= state.target_frames {
                    state.finished = true;
                }
            }
            wp_presentation_feedback::Event::Discarded => {
                state.discarded += 1;
                println!("discarded,{}", frame);
                if state.presented + state.discarded >= state.target_frames {
                    state.finished = true;
                }
            }
            wp_presentation_feedback::Event::SyncOutput { .. } => {}
            _ => {}
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut target_frames: u64 = 1200;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--frames" && i + 1 < args.len() {
            target_frames = args[i + 1].parse().unwrap_or(1200);
            i += 2;
        } else {
            i += 1;
        }
    }
    println!("host-present-probe: target_frames={}", target_frames);

    let conn = Connection::connect_to_env().expect("connect to Wayland display");
    let (globals, mut event_queue) =
        registry_queue_init::<State>(&conn).expect("init registry");
    let qh = event_queue.handle();

    let compositor: wl_compositor::WlCompositor = globals
        .bind(&qh, 1..=6, ())
        .expect("bind wl_compositor");
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=2, ()).expect("bind wl_shm");
    let xdg_wm_base: xdg_wm_base::XdgWmBase = globals
        .bind(&qh, 1..=7, ())
        .expect("bind xdg_wm_base");
    let presentation: wp_presentation::WpPresentation = globals
        .bind(&qh, 1..=2, ())
        .expect("bind wp_presentation");

    // Create shm buffers (one pool, NBUFFERS slots).
    let stride = WIDTH * 4;
    let buf_size = (stride * HEIGHT) as usize;
    let pool_size = buf_size * NBUFFERS;
    let fd = unsafe {
        libc::memfd_create(
            b"present-probe\0".as_ptr() as *const libc::c_char,
            libc::MFD_CLOEXEC,
        )
    };
    if fd < 0 {
        panic!("memfd_create failed");
    }
    let rc = unsafe { libc::ftruncate(fd, pool_size as libc::off_t) };
    if rc != 0 {
        panic!("ftruncate failed");
    }
    let ptr = unsafe {
        libc::mmap(
            null_mut(),
            pool_size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        panic!("mmap failed");
    }
    let pool = shm.create_pool(
        unsafe { BorrowedFd::borrow_raw(fd) },
        pool_size as i32,
        &qh,
        (),
    );
    let mut buffers = Vec::new();
    for n in 0..NBUFFERS {
        let buffer = pool.create_buffer(
            (n * buf_size) as i32,
            WIDTH,
            HEIGHT,
            stride,
            wl_shm::Format::Xrgb8888,
            &qh,
            (),
        );
        buffers.push(Buffer {
            buffer,
            data: unsafe { (ptr as *mut u8).add(n * buf_size) },
            busy: false,
        });
    }

    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = xdg_wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("present-probe".into());
    toplevel.set_app_id("present-probe".into());
    surface.commit();

    let mut state = State {
        compositor: Some(compositor),
        shm: Some(shm),
        xdg_wm_base: Some(xdg_wm_base),
        presentation: Some(presentation),
        surface: Some(surface),
        xdg_surface: Some(xdg_surface),
        toplevel: Some(toplevel),
        buffers,
        next_buffer: 0,
        frame: 0,
        presented: 0,
        discarded: 0,
        target_frames,
        started: false,
        finished: false,
        commit_ns: HashMap::new(),
        latencies_us: Vec::new(),
        refreshes_ns: Vec::new(),
        first_commit_ns: 0,
        last_present_ns: 0,
    };

    println!("csv,frame,commit_ns,latency_us,refresh_ns,seq,flags");
    while !state.finished {
        if let Err(e) = event_queue.blocking_dispatch(&mut state) {
            eprintln!("dispatch error: {}", e);
            break;
        }
    }

    // Summary.
    let mut lat = state.latencies_us.clone();
    lat.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = if lat.is_empty() {
        0.0
    } else {
        lat.iter().sum::<f64>() / lat.len() as f64
    };
    let refresh_mean = if state.refreshes_ns.is_empty() {
        0.0
    } else {
        state.refreshes_ns.iter().map(|&r| r as f64).sum::<f64>()
            / state.refreshes_ns.len() as f64
    };
    let elapsed_s = if state.first_commit_ns > 0 && state.last_present_ns > 0 {
        (state.last_present_ns - state.first_commit_ns) as f64 / 1e9
    } else {
        0.0
    };
    let fps = if elapsed_s > 0.0 {
        state.presented as f64 / elapsed_s
    } else {
        0.0
    };
    println!("--- summary ---");
    println!("committed={} presented={} discarded={}", state.frame, state.presented, state.discarded);
    println!("elapsed_s={:.3} fps={:.2}", elapsed_s, fps);
    println!(
        "latency_us mean={:.3} p50={:.3} p95={:.3} max={:.3} min={:.3}",
        mean,
        percentile(&lat, 50.0),
        percentile(&lat, 95.0),
        lat.last().copied().unwrap_or(0.0),
        lat.first().copied().unwrap_or(0.0)
    );
    println!("refresh_ns mean={:.1}", refresh_mean);
}
