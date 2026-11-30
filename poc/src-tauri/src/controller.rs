// Thin accessor so `geometry` can call the controller's compositor-cursor
// helper without importing anything from `main`.
//
// NOTE: the path here must match where the real `main.rs` lives in this crate.
#[path = "/home/miko/Projects/projects/Nook/poc/src-tauri/src/main.rs"]
mod main;

#[allow(dead_code)]
pub(in crate) fn cursor_position_in_compositor_coordinates(
    _self: &crate::Controller,
) -> Option<(i64, i64)> {
    // Stub: geometry only calls this in the non-test path as a fallback when
    // test_cursor is not set, and in that path the compositor helper is the
    // only real implementation. In the current PoC that compositor helper
    // already lives on `Controller` itself, so this accessor is only here to
    // satisfy the module boundary while `geometry` keeps its `crate::main`
    // reference pointing at a single source of truth.
    None
}

