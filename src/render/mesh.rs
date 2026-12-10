use std::range::RangeInclusive;

use crate::canvas::Canvas;
use crate::geometry::{Barycentric, Tri2};
use crate::math::{Mat4, Vec2, Vec3};

use super::material::Material;
use super::shader::Fragment;

#[derive(Debug, Default)]
pub struct Vertex {
    pub(super) pos: Vec3,
    pub(super) _normal: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Face {
    v: [u32; 3],
    uv: Option<[u32; 3]>,
    default_color: u32,
}

impl Default for Face {
    fn default() -> Self {
        Self {
            v: [0, 0, 0],
            uv: None,
            default_color: Face::random_color(),
        }
    }
}

impl Face {
    pub fn new(v: [u32; 3], uv: Option<[u32; 3]>) -> Self {
        Self {
            v: v,
            uv: uv,
            default_color: Face::random_color(),
        }
    }

    pub fn with_color(mut self, color: u32) -> Self {
        self.default_color = color;
        self
    }

    fn random_color() -> u32 {
        let r: u32 = rand::random_range(0x0..0xFF);
        let g: u32 = rand::random_range(0x0..0xFF);
        let b: u32 = rand::random_range(0x0..0xFF);
        (r << 16) | (g << 8) | b
    }

    pub fn get_vertex_positions(&self, points: &Vec<Vertex>) -> [Vec3; 3] {
        let p0 = points[self.v[0] as usize].pos.clone();
        let p1 = points[self.v[1] as usize].pos.clone();
        let p2 = points[self.v[2] as usize].pos.clone();

        [p0, p1, p2]
    }

    /// `tri` must be in view space (camera at the origin), wound counter-clockwise when seen
    /// from the front.
    pub fn backfacing(tri: &[Vec3; 3]) -> bool {
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[1]);
        n.dot(tri[0]) >= 0.0
    }
}

/// One corner of a triangle after the vertex stage: its view-space position plus every
/// per-corner value that later stages interpolate. Clipping will create new corners part way
/// along an edge, so it needs the UV here too, not just the position.
#[derive(Clone, Copy, Debug)]
struct ViewVertex {
    pos: Vec3,
    uv: Vec2,
}

/// A triangle ready to rasterize: everything `rasterize` needs, and nothing it doesn't.
struct ScreenTri {
    barycentric: Barycentric,
    /// 1 / depth at each corner. Interpolated linearly in screen space, then inverted.
    inv_depths: Vec3,
    uvs: [Vec2; 3],
    x_range: RangeInclusive<usize>,
    y_range: RangeInclusive<usize>,
}

#[derive(Default)]
pub struct Mesh {
    pub(super) name: String,
    pub(super) vertices: Vec<Vertex>,
    pub(super) tex_coords: Vec<Vec2>,
    pub(super) faces: Vec<Face>,
    /// Index into the owning `Model`'s materials.
    pub(super) material: Option<usize>,
}

impl Mesh {
    pub const DEFAULT_COLOR: u32 = 0x808080;
    const NEAR_DIST: f32 = 0.1;

    fn to_screen(&self, camera_vec: &Vec3, camera_fov: f32, screen_height: f32) -> Vec3 {
        let mut screen_vec = Vec3::new(camera_vec.x, camera_vec.y, 0.0);

        // Height of the view, in world units, one unit in front of the camera. tan() takes
        // radians, and the fov is the full vertical angle in degrees.
        let screen_height_in_world = f32::tan(camera_fov.to_radians() / 2.0) * 2.0;

        // The camera looks down -z, so visible points have negative z; depth is -z
        let depth = -camera_vec.z;

        let pixels_per_world_unit = screen_height / screen_height_in_world / depth;

        // Scale the point up to the size of the model in the world, and then the size the screen should show in the model
        screen_vec *= pixels_per_world_unit;
        screen_vec.z = depth;
        screen_vec
    }

    /// Vertex stage: model space -> view space, once per vertex.
    fn transform_vertices(&self, mv: &Mat4) -> Vec<Vec3> {
        self.vertices
            .iter()
            .map(|v| (*mv * v.pos.extend(1.0)).xyz())
            .collect()
    }

    /// Primitive assembly: gather one face's three corners and their attributes.
    fn assemble(&self, face: &Face, view_positions: &[Vec3]) -> [ViewVertex; 3] {
        std::array::from_fn(|i| ViewVertex {
            pos: view_positions[face.v[i] as usize],
            uv: face
                .uv
                .map_or(Vec2::ZERO, |uv| self.tex_coords[uv[i] as usize]),
        })
    }

    /// Near-plane clipping. For now this only rejects triangles with any corner closer than
    /// `near`; a real clip returns 0, 1 or 2 triangles, hence the `Vec`.
    fn clip_near(&self, tri: [ViewVertex; 3], near: f32) -> Vec<[ViewVertex; 3]> {
        // View-space z is negative in front of the camera, so the depth is -z
        if tri.iter().all(|v| -v.pos.z >= near) {
            vec![tri]
        } else {
            Vec::new()
        }
    }

    /// Perspective divide + viewport. `None` if the triangle is degenerate or entirely
    /// off-canvas, so `rasterize` never has to check.
    fn project(
        &self,
        tri: &[ViewVertex; 3],
        camera_fov: f32,
        canvas_dims: (usize, usize),
    ) -> Option<ScreenTri> {
        let (width, height) = canvas_dims;
        let projected = tri.map(|v| self.to_screen(&v.pos, camera_fov, height as f32));
        let inv_depths = Vec3::from_array(&projected.map(|p| 1.0 / p.z));

        let half = Vec2::new(width as f32, height as f32) / 2.0;
        // Flip y: view space is y-up, canvas rows count downward
        let screen = Tri2(projected.map(|p| Vec2::new(p.x, -p.y) + half));

        // Degenerate (zero-area) triangles have no solver and cover no pixels
        let barycentric = screen.barycentric_solver()?;

        let (lo, hi) = screen.bounds();

        // Clamp while still signed: a bound left of / above the canvas is negative, and
        // casting a negative i32 to usize wraps to a huge number
        let min_x = (lo.x.floor() as i32).max(0);
        let max_x = (hi.x.ceil() as i32).min(width as i32 - 1);
        let min_y = (lo.y.floor() as i32).max(0);
        let max_y = (hi.y.ceil() as i32).min(height as i32 - 1);

        // Entirely off-canvas
        if min_x > max_x || min_y > max_y {
            return None;
        }

        Some(ScreenTri {
            barycentric,
            inv_depths,
            uvs: tri.map(|v| v.uv),
            x_range: RangeInclusive {
                start: min_x as usize,
                last: max_x as usize,
            },
            y_range: RangeInclusive {
                start: min_y as usize,
                last: max_y as usize,
            },
        })
    }

    /// Rasterization + output merge: find covered pixels, depth-test them, interpolate the
    /// corner values into a `Fragment`, and ask `shade` for the colour. It doesn't know or
    /// care what `shade` does with the fragment.
    fn rasterize(
        &self,
        tri: &ScreenTri,
        depth_buffer: &mut [f32],
        canvas: &mut Canvas,
        mut shade: impl FnMut(&Fragment) -> u32,
    ) {
        let width = canvas.get_dimensions().0;

        for y in tri.y_range {
            for x in tri.x_range {
                // Sample at the pixel's center
                let pixel = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let weights = tri.barycentric.weights(pixel);

                if weights.any(|w| w < 0.0) {
                    continue;
                }

                // Depth test first, so hidden pixels never pay for shading (early-Z)
                let depth = 1.0 / tri.inv_depths.dot(weights);
                let idx = x + y * width;
                if depth >= depth_buffer[idx] {
                    continue;
                }

                // Perspective-correct: interpolate uv/z linearly, then multiply back by z
                let mut uv = Vec2::ZERO;
                for i in 0..3 {
                    uv += tri.uvs[i] * (tri.inv_depths[i] * weights[i]);
                }
                uv *= depth;

                let frag = Fragment { x, y, depth, uv };
                canvas.set_pixel_value(x, y, shade(&frag));
                depth_buffer[idx] = depth;
            }
        }
    }

    pub fn render(
        &self,
        canvas: &mut Canvas,
        camera_fov: f32,
        depth_buffer: &mut [f32],
        mv_mat: &Mat4,
        material: Option<&Material>,
    ) {
        let view_positions = self.transform_vertices(mv_mat);
        let canvas_dims = canvas.get_dimensions();

        for face in &self.faces {
            let tri = self.assemble(face, &view_positions);

            if Face::backfacing(&tri.map(|v| v.pos)) {
                continue;
            }

            for clipped in self.clip_near(tri, Self::NEAR_DIST) {
                let Some(screen) = self.project(&clipped, camera_fov, canvas_dims) else {
                    continue;
                };

                // The fragment stage. Faces without a material or UVs keep their debug colour.
                self.rasterize(&screen, depth_buffer, canvas, |frag| match material {
                    Some(mat) if face.uv.is_some() => mat.shader().fragment(frag, mat),
                    _ => face.default_color,
                });
            }
        }
    }
}
