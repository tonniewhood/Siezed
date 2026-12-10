use crate::math::Vec2;

use super::material::Material;

/// One covered pixel, as handed to a fragment shader. Everything except the pixel position
/// was interpolated across the triangle from its three corners.
pub struct Fragment {
    pub x: usize,
    pub y: usize,
    /// View-space distance from the camera.
    pub depth: f32,
    /// Texture coordinate, already perspective-corrected.
    pub uv: Vec2,
}

/// A shader is a recipe: it owns no data. Per-material inputs come from `mat`; per-pixel
/// inputs come from `frag`. (Per-frame inputs, like lights, would be a third argument.)
pub trait Shader {
    fn fragment(&self, frag: &Fragment, mat: &Material) -> u32;
}

/// No lighting: the material's texture if it has one, otherwise its flat diffuse colour.
pub struct Unlit;

impl Shader for Unlit {
    fn fragment(&self, frag: &Fragment, mat: &Material) -> u32 {
        match mat.texture() {
            Some(t) => t.sample(frag.uv),
            None => mat.diffuse(),
        }
    }
}

/// Shaders hold no state, so one shared instance of each is all that's ever needed.
pub static UNLIT: Unlit = Unlit;
