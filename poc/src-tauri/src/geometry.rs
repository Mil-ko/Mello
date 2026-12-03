// Anchor and adaptive sizing maths for the floating widget.
//
// All values are Hyprland *logical* layout pixels: monitor origins/sizes are
// reported in the same space as client positions and sizes, which is what the
// compositor dispatch API expects. Keeping the maths free of IPC makes the
// anchor/offset/clamping/adaptive behaviour unit-testable.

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

/// Adapt `base` dimensions to the monitor's usable logical `area`.
pub fn adapt_size_to_area(area: Rect, base: Size, adaptive: bool, is_panel: bool) -> Size {
    let max_w = (area.w - 16).max(200) as u32;
    let max_h = (area.h - 16).max(28) as u32;

    if !adaptive {
        return Size::new(base.width.min(max_w), base.height.min(max_h));
    }

    let factor = if !is_panel {
        1.0
    } else if area.w < 900 {
        (area.w as f64 / 960.0).clamp(0.75, 1.0)
    } else if area.w >= 2400 {
        (area.w as f64 / 2200.0).clamp(1.0, 1.15)
    } else {
        1.0
    };

    let w = ((base.width as f64 * factor).round() as u32).clamp(160, max_w);
    let h = ((base.height as f64 * factor).round() as u32).clamp(24, max_h);
    Size::new(w, h)
}

/// Top-left corner of a window of `size` at `anchor` inside `area`.
pub fn anchor_position(area: Rect, size: Size, anchor: Anchor, offset: EdgeOffset) -> (i64, i64) {
    let w = size.width as i64;

    let x = match anchor {
        Anchor::TopLeft => area.x + offset.x,
        Anchor::TopCenter => area.x + (area.w - w) / 2 + offset.x,
        Anchor::TopRight => area.right() - w - offset.x,
    };
    let y = area.y + offset.y;

    clamp_to_area(area, size, x, y)
}

/// Keep a window of `size` inside `area`. A window larger than the area keeps
/// its origin instead of being pushed off the top-left edge.
pub fn clamp_to_area(area: Rect, size: Size, x: i64, y: i64) -> (i64, i64) {
    let w = size.width as i64;
    let h = size.height as i64;
    (
        x.clamp(area.x, (area.right() - w).max(area.x)),
        y.clamp(area.y, (area.bottom() - h).max(area.y)),
    )
}

/// Position for the panel opening from a pill the user dragged to `logo`.
pub fn around_logo(area: Rect, logo: (i64, i64), logo_size: Size, size: Size) -> (i64, i64) {
    let x = logo.0 + (logo_size.width as i64 - size.width as i64) / 2;
    clamp_to_area(area, size, x, logo.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect { x: 0, y: 0, w: 1200, h: 675 }
    }

    #[test]
    fn top_center_splits_the_remaining_space() {
        let usable = Rect { x: 21, y: 0, w: 1179, h: 675 };
        assert_eq!(
            anchor_position(usable, Size::new(176, 30), Anchor::TopCenter, EdgeOffset { x: 0, y: 8 }),
            (21 + (1179 - 176) / 2, 8)
        );
        assert_eq!(
            anchor_position(usable, Size::new(500, 240), Anchor::TopCenter, EdgeOffset { x: 0, y: 8 }),
            (21 + (1179 - 500) / 2, 8)
        );
    }

    #[test]
    fn adaptive_sizing_preserves_standard_and_scales_extremes() {
        let base = Size::new(500, 240);
        assert_eq!(adapt_size_to_area(screen(), base, true, true), base);
        assert_eq!(
            adapt_size_to_area(Rect { x: 0, y: 0, w: 1920, h: 1080 }, base, true, true),
            base
        );
        let small = adapt_size_to_area(Rect { x: 0, y: 0, w: 720, h: 480 }, base, true, true);
        assert!(small.width < base.width && small.width <= 704);
        let large = adapt_size_to_area(Rect { x: 0, y: 0, w: 2560, h: 1440 }, base, true, true);
        assert!(large.width > base.width && large.width <= 575);
    }

    #[test]
    fn second_monitor_origin_is_respected() {
        let right_monitor = Rect { x: 1200, y: 0, w: 1920, h: 1080 };
        assert_eq!(
            anchor_position(right_monitor, Size::new(496, 248), Anchor::TopCenter, EdgeOffset { x: 0, y: 8 }),
            (1200 + (1920 - 496) / 2, 8)
        );
    }

    #[test]
    fn panel_opens_around_a_dragged_pill() {
        assert_eq!(
            around_logo(screen(), (300, 12), Size::new(204, 32), Size::new(496, 248)),
            (154, 12)
        );
    }

    #[test]
    fn dragged_pill_near_an_edge_is_clamped_on_screen() {
        assert_eq!(
            around_logo(screen(), (1000, 8), Size::new(204, 32), Size::new(496, 248)),
            (1200 - 496, 8)
        );
    }
}
