use crate::math::{Mat3, Vec2, Vec3};

/// A triangle in 2D (typically screen space, or a polygon flattened onto its plane).
#[derive(Clone, Copy, Debug)]
pub struct Tri2(pub [Vec2; 3]);

impl Tri2 {
    /// Axis-aligned bounding box as `(min corner, max corner)`.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let [a, b, c] = self.0;
        let min = Vec2::new(a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y));
        let max = Vec2::new(a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y));
        (min, max)
    }

    /// Builds the per-triangle solver for barycentric weights. `None` for degenerate
    /// (zero-area) triangles, which have no inverse and cover no points.
    ///
    /// The matrix's columns are the vertices in homogeneous form `(x, y, 1)`, so
    /// `M * (w0, w1, w2) = w0*a + w1*b + w2*c` (with the weights summing to 1). Its inverse
    /// maps a point back to those weights. It depends only on the triangle, so build this once
    /// per triangle and reuse it for every point tested against it.
    pub fn barycentric_solver(&self) -> Option<Barycentric> {
        let [a, b, c] = self.0;
        Mat3::new(
            Vec3::new(a.x, a.y, 1.0),
            Vec3::new(b.x, b.y, 1.0),
            Vec3::new(c.x, c.y, 1.0),
        )
        .inv()
        .ok()
        .map(Barycentric)
    }
}

/// The inverted homogeneous matrix of one triangle. Get one from [`Tri2::barycentric_solver`].
#[derive(Clone, Copy, Debug)]
pub struct Barycentric(Mat3);

impl Barycentric {
    /// Weights of `p` relative to the triangle's vertices, in vertex order. They always sum
    /// to 1; all of them are >= 0 exactly when `p` is inside (or on the edge of) the triangle.
    pub fn weights(&self, p: Vec2) -> Vec3 {
        self.0 * Vec3::new(p.x, p.y, 1.0)
    }

    /// Inside or on the edge.
    pub fn contains(&self, p: Vec2) -> bool {
        self.weights(p).all(|w| w >= 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).norm() < 1e-5
    }

    fn tri() -> Tri2 {
        Tri2([
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(0.0, 4.0),
        ])
    }

    #[test]
    fn bounds_are_min_and_max_corners() {
        let t = Tri2([
            Vec2::new(3.0, -1.0),
            Vec2::new(-2.0, 5.0),
            Vec2::new(1.0, 2.0),
        ]);
        let (min, max) = t.bounds();
        assert_eq!((min.x, min.y), (-2.0, -1.0));
        assert_eq!((max.x, max.y), (3.0, 5.0));
    }

    #[test]
    fn vertices_get_unit_weights() {
        let t = tri();
        let b = t.barycentric_solver().unwrap();
        assert!(close(b.weights(t.0[0]), Vec3::new(1.0, 0.0, 0.0)));
        assert!(close(b.weights(t.0[1]), Vec3::new(0.0, 1.0, 0.0)));
        assert!(close(b.weights(t.0[2]), Vec3::new(0.0, 0.0, 1.0)));
    }

    #[test]
    fn contains_inside_edge_and_outside() {
        let b = tri().barycentric_solver().unwrap();
        assert!(b.contains(Vec2::new(1.0, 1.0)));
        assert!(b.contains(Vec2::new(2.0, 0.0)), "edge counts as inside");
        assert!(!b.contains(Vec2::new(3.0, 3.0)));
        assert!(!b.contains(Vec2::new(-0.1, 1.0)));
    }

    #[test]
    fn degenerate_triangle_has_no_solver() {
        let flat = Tri2([
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 2.0),
        ]);
        assert!(flat.barycentric_solver().is_none());
    }
}
