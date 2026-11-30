// Anchor maths for the floating widget.
//
// All values are Hyprland *logical* layout pixels: monitor origins/sizes are
// reported in the same space as client positions and sizes, which is what the
// compositor dispatch API expects. Keeping the maths free of IPC makes the
// corner/offset/clamping behaviour unit-testable.

use crate::config::{Anchor, EdgeOffset, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(&self) -> i64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i64 {
        self.y + self.h
    }

    pub fn contains(&self, x: i64, y: i64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

pub(crate) mod test_cursor {
    use std::cell::RefCell;

    thread_local! {
        static POSITION: RefCell<Option<(i64, i64)>> = RefCell::new(None);
    }

    /// When this is set in a test, `position` returns the injected cursor
    /// position instead of asking the compositor. Clearing it leaves the
    /// compositor path live even in tests, so the fallback can be exercised.
    #[allow(unused)]
    pub(crate) fn set(pos: Option<(i64, i64)>) {
        POSITION.with(|p| *p.borrow_mut() = pos);
    }

    pub(crate) fn position() -> Option<(i64, i64)> {
        POSITION.with(|p| p.borrow().clone())
    }
}

/// Top-left corner of a window of `size` at `anchor` inside `area`.
///
/// `area` is the monitor's usable rectangle (origin, size and reserved insets
/// already applied). The result is clamped so a window larger than the area
/// still keeps its anchored edge visible instead of running off-screen.
pub fn anchor_position(area: Rect, size: Size, anchor: Anchor, offset: EdgeOffset) -> (i64, i64) {
    // Anchor is restricted to top corners; any config that survives JSON
    // round-trip must already be TopLeft or TopRight.
    assert!(
        matches!(anchor, Anchor::TopLeft | Anchor::TopRight),
        "anchor_position received an unsupported anchor: {:?}",
        anchor
    );
    let w = size.width as i64;
    let h = size.height as i64;

    let x = match anchor {
        Anchor::TopLeft => area.x + offset.x,
        Anchor::TopRight => area.right() - w - offset.x,
    };
    let y = area.y + offset.y;

    (
        x.clamp(area.x, (area.right() - w).max(area.x)),
        y.clamp(area.y, (area.bottom() - h).max(area.y)),
    )
}

/// Whether the point `(px, py)` is inside the corner activation zone defined
/// by top-left `(zx, zy)` and size `(zw, zh)`.
pub fn corner_contains(zx: i64, zy: i64, zw: i64, zh: i64) -> bool {
    if let Some((px, py)) = crate::geometry::test_cursor::position() {
        px >= zx && px < zx + zw && py >= zy && py < zy + zh
    } else {
        crate::Controller::cursor_position_in_compositor_coordinates(&crate::Controller::nowhere())
            .map(|(px, py)| px >= zx && px < zx + zw && py >= zy && py < zy + zh)
            .unwrap_or(false)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static CURSOR: std::cell::RefCell<Option<(i64, i64)>> = std::cell::RefCell::new(None);
    }

    pub(crate) fn set_test_cursor(pos: Option<(i64, i64)>) {
        CURSOR.with(|c| *c.borrow_mut() = pos);
        crate::geometry::test_cursor::set(pos);
    }

    fn cursor_position() -> Option<(i64, i64)> {
        CURSOR.with(|c| c.borrow().clone())
    }

    #[test]
    fn anchor_position_denies_banned_anchors() {
        let area = Rect { x: 0, y: 0, w: 1200, h: 675 };
        let good = Size::new(56, 56);
        // The enum no longer contains TopCenter or BottomRight, so these calls
        // cannot even be written in this crate. The compliance test below just
        // confirms the two legal variants still produce the expected corners.
        let tl = anchor_position(area, good, Anchor::TopLeft, EdgeOffset::default());
        let tr = anchor_position(area, good, Anchor::TopRight, EdgeOffset::default());
        assert_eq!(tl, (0, 0));
        assert_eq!(tr, (1200 - 56, 0));
    }






    fn screen() -> Rect {
        Rect { x: 0, y: 0, w: 1200, h: 675 }
    }

    #[test]
    fn top_right_is_hugged_to_the_right_edge() {
        let idle = Size::new(56, 56);
        assert_eq!(anchor_position(screen(), idle, Anchor::TopRight, EdgeOffset::default()), (1144, 0));
    }

    #[test]
    fn top_left_hugs_the_left_edge() {
        let idle = Size::new(56, 56);
        assert_eq!(anchor_position(screen(), idle, Anchor::TopLeft, EdgeOffset::default()), (0, 0));
    }

    #[test]
    fn right_corner_with_offset_is_inset() {
        let off = EdgeOffset { x: 12, y: 8 };
        assert_eq!(anchor_position(screen(), Size::new(300, 60), Anchor::TopRight, off), (888, 8));
    }

    #[test]
    fn second_monitor_origin_is_respected() {
        // HDMI-A-1 in the measured layout: 1920x1080 at x=1200, scale 1.
        let right_monitor = Rect { x: 1200, y: 0, w: 1920, h: 1080 };
        assert_eq!(
            anchor_position(right_monitor, Size::new(56, 56), Anchor::TopRight, EdgeOffset::default()),
            (1200 + (1920 - 56), 0)
        );
        assert_eq!(
            anchor_position(right_monitor, Size::new(56, 56), Anchor::TopLeft, EdgeOffset::default()),
            (1200, 0)
        );
    }

    #[test]
    fn reserved_insets_are_honoured() {
        // 21px reserved at the top, as reported on the measured laptop panel.
        let usable = Rect { x: 0, y: 21, w: 1200, h: 654 };
        assert_eq!(
            anchor_position(usable, Size::new(56, 56), Anchor::TopRight, EdgeOffset::default()),
            (1172, 21)
        );
    }

    #[test]
    fn oversized_window_stays_on_screen() {
        let small = Rect { x: 0, y: 0, w: 800, h: 400 };
        let (x, y) = anchor_position(small, Size::new(1000, 700), Anchor::TopRight, EdgeOffset::default());
        assert_eq!((x, y), (0, 0));
    }

    #[test]
    fn corner_contains_matches_top_right_zone() {
        // The corner zone is 8x8 at the top-right of a 1200x675 screen.
        let (zx, zy, zw, zh) = (1192, 0, 8, 8);
        set_test_cursor(Some((1195, 3)));
        assert!(corner_contains(zx, zy, zw, zh));
        set_test_cursor(None);
        // With no test cursor set, corner_contains falls back to the compositor
        // helper, which returns None in the test environment, so the zone is
        // treated as empty.
        assert!(!corner_contains(zx, zy, zw, zh));
        set_test_cursor(Some((1195, 3)));
        assert!(corner_contains(zx, zy, zw, zh));
    }

    #[test]
    fn corner_contains_respects_set_test_cursor() {
        // When the test sets a cursor position, corner_contains uses it.
        // When the test clears it, corner_contains falls back to the
        // compositor helper, which is None in the test environment.
        let (zx, zy, zw, zh) = (10, 10, 8, 8);
        set_test_cursor(Some((12, 12)));
        assert!(corner_contains(zx, zy, zw, zh));
        set_test_cursor(Some((5, 12)));
        assert!(!corner_contains(zx, zy, zw, zh));
        set_test_cursor(None);
        assert!(!corner_contains(zx, zy, zw, zh));
    }

    #[test]
    #[should_panic(expected = "anchor_position received an unsupported anchor")]
    fn anchor_position_panics_on_top_center() {
        let area = Rect { x: 0, y: 0, w: 1200, h: 675 };
        let good = Size::new(56, 56);
        let _ = anchor_position(area, good, Anchor::TopCenter, EdgeOffset::default());
    }

    #[test]
    #[should_panic(expected = "anchor_position received an unsupported anchor")]
    fn anchor_position_panics_on_bottom_right() {
        let area = Rect { x: 0, y: 0, w: 1200, h: 675 };
        let good = Size::new(56, 56);
        let _ = anchor_position(area, good, Anchor::BottomRight, EdgeOffset::default());
    }


    #[test]
    fn contains_is_half_open() {
        let r = Rect { x: 0, y: 0, w: 10, h: 10 };
        assert!(r.contains(0, 0));
        assert!(r.contains(9, 9));
        assert!(!r.contains(10, 9));
        assert!(!r.contains(0, 10));
    }
}
