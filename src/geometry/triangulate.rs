//! Polygon triangulation by ear clipping. Works on any simple (non-self-intersecting) planar
//! polygon, convex or concave, unlike the triangle fans most loaders use.
use crate::geometry::Tri2;
use crate::math::{Mat3, Vec2, Vec3};

#[derive(thiserror::Error, Debug)]
pub enum TriangulationError {
    #[error("a polygon needs at least 3 vertices, got {0}")]
    TooFewVertices(usize),
    #[error("no ear found: polygon isn't simple, or isn't wound counter-clockwise")]
    NoEar,
}

/// Triangulates a planar polygon given counter-clockwise (seen from the front). Returned
/// triangles index into `polygon` and keep its winding.
pub fn triangulate(polygon: &[Vec3]) -> Result<Vec<[u32; 3]>, TriangulationError> {
    if polygon.len() < 3 {
        return Err(TriangulationError::TooFewVertices(polygon.len()));
    }

    let n = newell_normal(polygon);
    let to_plane = plane_basis(n);

    // Flatten onto the polygon's own plane, so the 2D ear test sees its true shape
    let flat: Vec<Vec2> = polygon
        .iter()
        .map(|&p| {
            let projection = p - (p.dot(n) * n);
            let transformed = to_plane * projection;
            Vec2::new(transformed.x, transformed.y)
        })
        .collect();

    ear_clip(&flat)
}

/// Unit normal of a (roughly) planar polygon. Robust to concave and slightly non-planar
/// polygons, where a cross product of two edges can point the wrong way.
fn newell_normal(points: &[Vec3]) -> Vec3 {
    let mut n = Vec3::ZERO;

    for (i, p) in points.iter().enumerate() {
        let p_next = points[(i + 1) % points.len()];

        n.x += (p.y - p_next.y) * (p.z + p_next.z);
        n.y += (p.z - p_next.z) * (p.x + p_next.x);
        n.z += (p.x - p_next.x) * (p.y + p_next.y);
    }

    n / n.norm()
}

/// Rotation taking world space to the plane's own axes: the plane's two in-plane axes map to
/// x and y, and its normal `n` maps to z.
fn plane_basis(n: Vec3) -> Mat3 {
    let (u, v) = n.orthonormal_basis();
    Mat3 {
        x_axis: u,
        y_axis: v,
        z_axis: n,
    }
    .T()
}

fn neighbors(idx: usize, valid_idxs: &[usize]) -> (usize, usize) {
    let prev = if idx == 0 {
        valid_idxs[valid_idxs.len() - 1]
    } else {
        valid_idxs[idx - 1]
    };
    let next = valid_idxs[(idx + 1) % valid_idxs.len()];

    (prev, next)
}

/// `triangle` is `[prev, current, next]`; it's an ear if the corner at `current` is convex
/// and no other remaining vertex lies inside it.
fn is_ear(triangle: &Tri2, corner: [usize; 3], valid_idxs: &[usize], polygon: &[Vec2]) -> bool {
    // Convex (left turn) for counter-clockwise winding; also rejects collinear corners
    let [a, b, c] = triangle.0;
    if (b - a).cross(c - b) <= 0.0 {
        return false;
    }

    let Some(solver) = triangle.barycentric_solver() else {
        return false;
    };

    valid_idxs
        .iter()
        .filter(|i| !corner.contains(i))
        .all(|&i| !solver.contains(polygon[i]))
}

/// Ear clipping on a simple 2D polygon wound counter-clockwise.
fn ear_clip(polygon: &[Vec2]) -> Result<Vec<[u32; 3]>, TriangulationError> {
    let mut valid_idxs: Vec<usize> = (0..polygon.len()).collect();
    let mut triangles: Vec<[u32; 3]> = Vec::with_capacity(polygon.len() - 2);

    let mut idx: usize = 0;
    let mut vertices_since_last_triangle = 0;
    while valid_idxs.len() > 3 {
        // Went all the way around without finding an ear
        if vertices_since_last_triangle >= valid_idxs.len() {
            return Err(TriangulationError::NoEar);
        }

        let (prev, next) = neighbors(idx, &valid_idxs);
        let current = valid_idxs[idx];
        let triangle = Tri2([polygon[prev], polygon[current], polygon[next]]);

        if is_ear(&triangle, [prev, current, next], &valid_idxs, polygon) {
            triangles.push([prev as u32, current as u32, next as u32]);
            valid_idxs.remove(idx);
            // `idx` now points at what was `next`; wrap if we removed the last element
            if idx >= valid_idxs.len() {
                idx = 0;
            }
            vertices_since_last_triangle = 0;
        } else {
            idx = (idx + 1) % valid_idxs.len();
            vertices_since_last_triangle += 1;
        }
    }

    triangles.push([
        valid_idxs[0] as u32,
        valid_idxs[1] as u32,
        valid_idxs[2] as u32,
    ]);

    Ok(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_area(t: [Vec2; 3]) -> f32 {
        (t[1] - t[0]).cross(t[2] - t[0]) / 2.0
    }

    #[test]
    fn ear_clipping_concave_polygon() {
        // Counter-clockwise "arrow" with a reflex (concave) vertex at index 3
        let polygon = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(0.0, 4.0),
        ];
        let tris = ear_clip(&polygon).unwrap();
        assert_eq!(tris.len(), polygon.len() - 2);

        // Every triangle keeps the polygon's CCW winding, and together they cover its area
        let mut total = 0.0;
        for t in &tris {
            let area = signed_area(t.map(|i| polygon[i as usize]));
            assert!(area > 0.0, "triangle {t:?} is clockwise or degenerate");
            total += area;
        }
        // Shoelace area of the polygon: 16 - triangle cut out (4 * 3 / 2) = 10
        assert!((total - 10.0).abs() < 1e-5, "covered area {total}");
    }

    #[test]
    fn quad_in_3d_becomes_two_triangles() {
        // A unit square standing in the y-z plane, facing +x
        let quad = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let tris = triangulate(&quad).unwrap();
        assert_eq!(tris.len(), 2);
    }

    #[test]
    fn too_few_vertices_is_an_error() {
        let line = [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        assert!(matches!(
            triangulate(&line),
            Err(TriangulationError::TooFewVertices(2))
        ));
    }
}
