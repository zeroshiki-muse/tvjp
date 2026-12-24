// Regression test for the live 1seg -> Web switch crash (batch 3,
// item 1): with the GUI's 32-slot event channel undrained, stopping
// the player must return promptly.
//
// The GUI drains the 32-slot event channel every frame, but while it
// is inside Player::stop() it drains nothing. When the channel is
// full, the player library's event forwarder used to block in a
// *blocking* callback send (StreamInfo / ServiceInfo / Finished /
// Error), miss its 2 s join timeout, and be detached -- while
// tv_player_stop still returned the ctx that the caller then freed
// (use-after-free; the crash in the report, whose last log line was
// exactly the detach warning). The fix: the callbacks use try_send
// (drop when full), and a detached forwarder makes tv_player_stop
// return null so the ctx is leaked, never freed under a live thread.
//
// Ignored by default: it needs a recorded TS fixture and the built
// player library. Run explicitly:
//   cargo build --workspace --release
//   cargo test --release --test stop_stall_probe -- --ignored --nocapture
// Fixture: a recorded ch27 TS (any 1seg recording with SDT/EIT will
// do); when no fixture is found the test reports the skip and passes.
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tvjp::player::{AudioChunk, HwAccel, Player, PlayerEvent};

#[test]
#[ignore]
fn stop_with_undrained_event_channel_is_fast() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let so = ["target/release/libtvjp_oneseg.so", "target/debug/libtvjp_oneseg.so"]
        .iter()
        .map(|p| format!("{manifest}/{p}"))
        .find(|p| Path::new(p).exists())
        .expect("build the workspace first (cargo build --workspace --release)");
    std::env::set_var("TVJP_PLAYER_LIB", &so);
    let ts = ["/tmp/rx1seg-recheck.ts"]
        .iter()
        .find(|p| Path::new(p).exists());
    let Some(ts) = ts else {
        println!("no recorded TS fixture found; skipping");
        return;
    };
    let (tx, _rx) = mpsc::sync_channel::<PlayerEvent>(32);
    let (atx, _arx) = mpsc::channel::<AudioChunk>();
    let mut player = Player::start(
        ts.to_string(),
        48000,
        2,
        false, // no ARIB helper threads: the only event sender is decode
        HwAccel::None,
        tx,
        atx,
    );
    // Let the decoder race through the 14 s file. Nobody drains the
    // channel, so it fills with video frames and the forwarder ends up
    // blocked in a blocking Finished/ServiceInfo send.
    std::thread::sleep(Duration::from_secs(6));
    let t0 = Instant::now();
    player.stop();
    let dt = t0.elapsed();
    println!("stop took {dt:?}");
    assert!(
        dt < Duration::from_millis(1500),
        "stop took {dt:?} (pre-fix: event forwarder detach timeout)"
    );
}
