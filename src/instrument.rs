//! Feature-gated profiling instrumentation (Tracy).
//!
//! Enable with `cargo build --features instrument` (or add
//! `--features instrument` to any cargo command). When the feature is
//! off (the default), everything in this module is a no-op and the
//! `tracy-client` dependency is not compiled at all, so a normal
//! build is unaffected.
//!
//! When the feature is on, the app exposes Tracy zones and frame
//! marks on localhost:8086. Capture headlessly with `tracy-capture`
//! (from the Tracy repository) while the app runs, e.g.
//! `tracy-capture -o out.tracy -a 127.0.0.1`, then export per-zone
//! numbers with `tracy-csvexport`. Zones are wall-clock intervals;
//! frame marks delimit one GUI frame each.
//!
//! The `zone!` macro must not be used twice in the same scope: it
//! binds a guard named `_tracy_zone`, and a second binding in the
//! same scope would shadow (and end) the first zone early. Put
//! nested zones in their own blocks.
//!
//! perf events (`perf stat` / `perf record` / `perf_event_open`) は
//! kernel.perf_event_paranoid=1 で自プロセスに対して使える
//! (2026-12-26 に設定。永続化の設定ファイルはないため再起動で既定値に
//! 戻る)。Tracy を選んだのは、壁時間の zone 区間が求める内訳そのもので、
//! present / vsync 待ちは CPU ではなく壁時間で決まるため perf の
//! サンプリングだけでは帰属できないこと、および Tracy は sysctl 設定に
//! 依存せず feature だけで動くこと。perf は CPU ホットスポットの確認に
//! 使える (例：`perf record -e cycles -p <tvjp-pid>`)。
//!
//! 測定結果の要点 (nested weston + frame-lag ページ、2026-12-26)：
//! tex_upload 平均 7.1〜7.5ms が最大の zone。CPU では RGBA→ColorImage
//! 変換と memmove が約 45%。Tracy のオーバーヘッドは約 2% (誤差範囲)。
//! 詳細は SPEC.md のフレーム遅れプローブの節を参照。

#[cfg(feature = "instrument")]
pub fn start() {
    // Client::start is idempotent; the underlying client starts only
    // once. Keep the guard alive for the life of the process.
    static CLIENT: std::sync::OnceLock<tracy_client::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(tracy_client::Client::start);
}

#[cfg(not(feature = "instrument"))]
pub fn start() {}

#[cfg(feature = "instrument")]
pub fn frame_mark() {
    tracy_client::frame_mark();
}

#[cfg(not(feature = "instrument"))]
pub fn frame_mark() {}

/// Start a Tracy zone named `$name` for the enclosing scope.
///
/// With the `instrument` feature this creates a Tracy span, ended
/// when the guard is dropped at the end of the enclosing scope.
/// Without the feature it expands to nothing.
#[macro_export]
macro_rules! zone {
    ($name:expr) => {
        #[cfg(feature = "instrument")]
        let _tracy_zone = tracy_client::span!($name);
    };
}
