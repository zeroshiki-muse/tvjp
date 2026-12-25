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
