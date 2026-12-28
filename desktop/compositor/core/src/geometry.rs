//! Integer rectangle geometry in logical pixels.
//!
//! The compositor works in logical coordinates: output scale is applied when
//! rendering, never to the window model. That keeps hit testing and snapping
//! independent of fractional scaling.

/// A point in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }
}

/// A size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Size { width, height }
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// An axis-aligned rectangle in logical pixels.
///
/// Coordinates may be negative: a monitor placed left of the primary output has
/// negative `x`. Width and height are clamped to zero rather than going
/// negative, so area and intersection math cannot produce nonsense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Rect {
            x,
            y,
            width: if width < 0 { 0 } else { width },
            height: if height < 0 { 0 } else { height },
        }
    }

    pub fn from_size(origin: Point, size: Size) -> Self {
        Rect::new(origin.x, origin.y, size.width, size.height)
    }

    pub fn left(self) -> i32 {
        self.x
    }

    pub fn top(self) -> i32 {
        self.y
    }

    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub fn center(self) -> Point {
        Point::new(self.x + self.width / 2, self.y + self.height / 2)
    }

    pub fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn area(self) -> i64 {
        self.width as i64 * self.height as i64
    }

    pub fn contains(self, point: Point) -> bool {
        point.x >= self.left()
            && point.x < self.right()
            && point.y >= self.top()
            && point.y < self.bottom()
    }

    /// True when the rectangle is fully inside `other`.
    pub fn is_inside(self, other: Rect) -> bool {
        self.left() >= other.left()
            && self.top() >= other.top()
            && self.right() <= other.right()
            && self.bottom() <= other.bottom()
    }

    pub fn intersect(self, other: Rect) -> Option<Rect> {
        let x = self.left().max(other.left());
        let y = self.top().max(other.top());
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= x || bottom <= y {
            None
        } else {
            Some(Rect::new(x, y, right - x, bottom - y))
        }
    }

    /// Shrinks the rectangle by `amount` on every side, saturating at empty.
    pub fn inset(self, amount: i32) -> Rect {
        self.inset_xy(amount, amount)
    }

    pub fn inset_xy(self, dx: i32, dy: i32) -> Rect {
        let width = (self.width - dx * 2).max(0);
        let height = (self.height - dy * 2).max(0);
        Rect::new(self.x + dx, self.y + dy, width, height)
    }

    /// Moves the rectangle so its top-left is at `point`.
    pub fn at(self, point: Point) -> Rect {
        Rect::new(point.x, point.y, self.width, self.height)
    }

    /// Moves the rectangle as little as possible to fit inside `bounds`.
    pub fn clamp_inside(self, bounds: Rect) -> Rect {
        let width = self.width.min(bounds.width);
        let height = self.height.min(bounds.height);
        let x = self
            .x
            .clamp(bounds.left(), (bounds.right() - width).max(bounds.left()));
        let y = self
            .y
            .clamp(bounds.top(), (bounds.bottom() - height).max(bounds.top()));
        Rect::new(x, y, width, height)
    }
}

/// Linear interpolation between two rectangles, used for window animations.
pub fn lerp_rect(from: Rect, to: Rect, t: f64) -> Rect {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: i32, b: i32| -> i32 {
        let value = a as f64 + (b as f64 - a as f64) * t;
        value.round() as i32
    };
    Rect::new(
        mix(from.x, to.x),
        mix(from.y, to.y),
        mix(from.width, to.width),
        mix(from.height, to.height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_center() {
        let rect = Rect::new(10, 20, 100, 50);
        assert_eq!(rect.right(), 110);
        assert_eq!(rect.bottom(), 70);
        assert_eq!(rect.center(), Point::new(60, 45));
        assert_eq!(rect.area(), 5000);
    }

    #[test]
    fn negative_sizes_are_clamped() {
        let rect = Rect::new(0, 0, -50, -10);
        assert_eq!(rect.size(), Size::new(0, 0));
        assert!(rect.is_empty());
    }

    #[test]
    fn contains_uses_half_open_bounds() {
        let rect = Rect::new(0, 0, 100, 100);
        assert!(rect.contains(Point::new(0, 0)));
        assert!(rect.contains(Point::new(99, 99)));
        assert!(!rect.contains(Point::new(100, 99)));
        assert!(!rect.contains(Point::new(-1, 0)));
    }

    #[test]
    fn intersection_and_disjoint() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, 50, 100, 100);
        assert_eq!(a.intersect(b), Some(Rect::new(50, 50, 50, 50)));
        assert_eq!(a.intersect(Rect::new(200, 0, 10, 10)), None);
        // Touching edges do not overlap.
        assert_eq!(a.intersect(Rect::new(100, 0, 10, 10)), None);
    }

    #[test]
    fn inset_saturates() {
        let rect = Rect::new(0, 0, 100, 100);
        assert_eq!(rect.inset(10), Rect::new(10, 10, 80, 80));
        assert_eq!(rect.inset(60), Rect::new(60, 60, 0, 0));
    }

    #[test]
    fn clamp_inside_handles_offscreen_windows() {
        let bounds = Rect::new(0, 0, 1920, 1080);
        let offscreen = Rect::new(-500, 2000, 800, 600);
        let clamped = offscreen.clamp_inside(bounds);
        assert!(clamped.is_inside(bounds));
        assert_eq!(clamped, Rect::new(0, 480, 800, 600));
    }

    #[test]
    fn clamp_inside_shrinks_oversized() {
        let bounds = Rect::new(0, 0, 800, 600);
        let huge = Rect::new(0, 0, 1600, 1200);
        assert_eq!(huge.clamp_inside(bounds), Rect::new(0, 0, 800, 600));
    }

    #[test]
    fn lerp_endpoints_and_midpoint() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(100, 200, 300, 400);
        assert_eq!(lerp_rect(a, b, 0.0), a);
        assert_eq!(lerp_rect(a, b, 1.0), b);
        assert_eq!(lerp_rect(a, b, 0.5), Rect::new(50, 100, 200, 250));
        // Out-of-range progress clamps rather than overshooting.
        assert_eq!(lerp_rect(a, b, 2.0), b);
    }

    #[test]
    fn negative_origin_math() {
        let rect = Rect::new(-1920, 0, 1920, 1080);
        assert_eq!(rect.right(), 0);
        assert!(rect.contains(Point::new(-100, 100)));
    }
}
