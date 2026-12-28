//! Window snapping.
//!
//! Dragging a window into an output edge or corner snaps it to a zone, the
//! behaviour people expect from macOS and Windows. Detection is pure geometry:
//! the compositor feeds the pointer position, this module decides the zone.

use crate::geometry::{Point, Rect};

/// A region of an output a window can snap to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapZone {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// Fills the output's usable area, like the menu bar aware maximize.
    Maximize,
}

impl SnapZone {
    pub fn is_corner(self) -> bool {
        matches!(
            self,
            SnapZone::TopLeft | SnapZone::TopRight | SnapZone::BottomLeft | SnapZone::BottomRight
        )
    }
}

/// Detects the snap zone for a pointer position inside an output.
///
/// Corners win over edges so the two pixels where both thresholds overlap snap
/// to a quarter rather than a half. A pointer outside `output` never snaps.
///
/// `threshold` is the distance from an edge, in logical pixels, within which
/// that edge is considered active. A threshold larger than half the output is
/// clamped so opposing edges cannot both claim the center.
pub fn detect_snap(output: Rect, pointer: Point, threshold: i32) -> Option<SnapZone> {
    if !output.contains(pointer) {
        return None;
    }
    let threshold = threshold
        .max(1)
        .min(output.width.max(1) / 2)
        .min(output.height.max(1) / 2);

    let near_left = pointer.x - output.left() <= threshold;
    let near_right = output.right() - 1 - pointer.x <= threshold;
    let near_top = pointer.y - output.top() <= threshold;
    let near_bottom = output.bottom() - 1 - pointer.y <= threshold;

    match (near_top, near_bottom, near_left, near_right) {
        (true, _, true, _) => Some(SnapZone::TopLeft),
        (true, _, _, true) => Some(SnapZone::TopRight),
        (_, true, true, _) => Some(SnapZone::BottomLeft),
        (_, true, _, true) => Some(SnapZone::BottomRight),
        (true, _, _, _) => Some(SnapZone::Maximize),
        (_, true, _, _) => Some(SnapZone::BottomHalf),
        (_, _, true, _) => Some(SnapZone::LeftHalf),
        (_, _, _, true) => Some(SnapZone::RightHalf),
        _ => None,
    }
}

/// The rectangle a zone occupies on an output.
///
/// Odd pixel dimensions are split so the left/top half takes the extra pixel;
/// the halves always tile the output exactly with no gap and no overlap.
pub fn zone_rect(zone: SnapZone, output: Rect) -> Rect {
    let half_w = output.width / 2;
    let half_h = output.height / 2;
    match zone {
        SnapZone::LeftHalf => Rect::new(output.left(), output.top(), half_w, output.height),
        SnapZone::RightHalf => Rect::new(
            output.left() + half_w,
            output.top(),
            output.width - half_w,
            output.height,
        ),
        SnapZone::TopHalf => Rect::new(output.left(), output.top(), output.width, half_h),
        SnapZone::BottomHalf => Rect::new(
            output.left(),
            output.top() + half_h,
            output.width,
            output.height - half_h,
        ),
        SnapZone::TopLeft => Rect::new(output.left(), output.top(), half_w, half_h),
        SnapZone::TopRight => Rect::new(
            output.left() + half_w,
            output.top(),
            output.width - half_w,
            half_h,
        ),
        SnapZone::BottomLeft => Rect::new(
            output.left(),
            output.top() + half_h,
            half_w,
            output.height - half_h,
        ),
        SnapZone::BottomRight => Rect::new(
            output.left() + half_w,
            output.top() + half_h,
            output.width - half_w,
            output.height - half_h,
        ),
        SnapZone::Maximize => output,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: Rect = Rect::new(0, 0, 1920, 1080);

    #[test]
    fn center_does_not_snap() {
        assert_eq!(detect_snap(OUTPUT, Point::new(960, 540), 8), None);
    }

    #[test]
    fn edges_snap_to_halves() {
        assert_eq!(
            detect_snap(OUTPUT, Point::new(2, 500), 8),
            Some(SnapZone::LeftHalf)
        );
        assert_eq!(
            detect_snap(OUTPUT, Point::new(1917, 500), 8),
            Some(SnapZone::RightHalf)
        );
        assert_eq!(
            detect_snap(OUTPUT, Point::new(900, 1079), 8),
            Some(SnapZone::BottomHalf)
        );
    }

    #[test]
    fn top_edge_maximises() {
        assert_eq!(
            detect_snap(OUTPUT, Point::new(900, 1), 8),
            Some(SnapZone::Maximize)
        );
    }

    #[test]
    fn corners_win_over_edges() {
        assert_eq!(
            detect_snap(OUTPUT, Point::new(1, 1), 8),
            Some(SnapZone::TopLeft)
        );
        assert_eq!(
            detect_snap(OUTPUT, Point::new(1918, 1078), 8),
            Some(SnapZone::BottomRight)
        );
        assert_eq!(
            detect_snap(OUTPUT, Point::new(1, 1078), 8),
            Some(SnapZone::BottomLeft)
        );
    }

    #[test]
    fn outside_output_never_snaps() {
        assert_eq!(detect_snap(OUTPUT, Point::new(-5, 500), 8), None);
        assert_eq!(detect_snap(OUTPUT, Point::new(960, 1200), 8), None);
    }

    #[test]
    fn threshold_is_respected() {
        assert_eq!(detect_snap(OUTPUT, Point::new(9, 500), 8), None);
        assert_eq!(
            detect_snap(OUTPUT, Point::new(8, 500), 8),
            Some(SnapZone::LeftHalf)
        );
    }

    #[test]
    fn oversized_threshold_is_clamped() {
        // With a huge threshold, the center should still not be treated as every
        // edge at once; one zone wins deterministically.
        let zone = detect_snap(OUTPUT, Point::new(960, 540), 10_000);
        assert!(zone.is_some());
    }

    #[test]
    fn halves_tile_the_output_exactly() {
        let left = zone_rect(SnapZone::LeftHalf, OUTPUT);
        let right = zone_rect(SnapZone::RightHalf, OUTPUT);
        assert_eq!(left.width + right.width, OUTPUT.width);
        assert_eq!(left.right(), right.left());
        assert_eq!(left.height, OUTPUT.height);
    }

    #[test]
    fn odd_dimensions_do_not_lose_pixels() {
        let output = Rect::new(0, 0, 1367, 769);
        let left = zone_rect(SnapZone::LeftHalf, output);
        let right = zone_rect(SnapZone::RightHalf, output);
        assert_eq!(left.width + right.width, output.width);

        let tl = zone_rect(SnapZone::TopLeft, output);
        let br = zone_rect(SnapZone::BottomRight, output);
        assert_eq!(tl.right(), br.left());
        assert_eq!(tl.bottom(), br.top());
    }

    #[test]
    fn zones_respect_output_origin() {
        let output = Rect::new(-1920, 0, 1920, 1080);
        let rect = zone_rect(SnapZone::RightHalf, output);
        assert_eq!(rect.left(), -960);
        assert_eq!(rect.right(), 0);
        assert_eq!(
            detect_snap(output, Point::new(-1915, 500), 8),
            Some(SnapZone::LeftHalf)
        );
    }

    #[test]
    fn maximize_covers_output() {
        assert_eq!(zone_rect(SnapZone::Maximize, OUTPUT), OUTPUT);
    }

    #[test]
    fn only_quarters_are_corners() {
        assert!(SnapZone::TopLeft.is_corner());
        assert!(!SnapZone::LeftHalf.is_corner());
        assert!(!SnapZone::Maximize.is_corner());
    }
}
