use crate::color::apply_brightness;
use crate::math::{Vec2, Vec3};
use crate::render::lights::Light;
use crate::render::material::Material;

/// One covered pixel, as handed to a fragment shader. Everything except the pixel position
/// was interpolated across the triangle from its three corners.
pub struct Fragment {
    pub x: usize,
    pub y: usize,
    pub pos: Vec3,
    pub uv: Option<Vec2>,
    pub n: Option<Vec3>,
    pub depth: f32,
}

pub struct FrameUniforms<'a> {
    pub lights: &'a [Light],
    pub ambient_light: f32,
    pub view_pos: Vec3,
}

impl<'a> FrameUniforms<'a> {
    pub fn new(lights: &'a [Light], ambient_light: f32, view_pos: Vec3) -> Self {
        Self {
            lights: lights,
            ambient_light: ambient_light,
            view_pos: view_pos,
        }
    }
}

/// A shader is a recipe: it owns no data. Per-material inputs come from `mat`; per-pixel
/// inputs come from `frag`. (Per-frame inputs, like lights, would be a third argument.)
pub trait Shader {
    fn fragment(&self, frag: &Fragment, mat: &Material, frame: &FrameUniforms) -> u32;
}

/// No lighting: the material's texture if it has one, otherwise its flat diffuse colour.
pub struct Unlit;
pub struct LitShader;

impl Shader for Unlit {
    fn fragment(&self, frag: &Fragment, mat: &Material, _frame: &FrameUniforms) -> u32 {
        match mat.texture() {
            Some(t) => {
                if frag.uv.is_some() {
                    t.sample(frag.uv.unwrap())
                } else {
                    mat.diffuse()
                }
            }
            None => mat.diffuse(),
        }
    }
}

impl Shader for LitShader {
    fn fragment(&self, frag: &Fragment, mat: &Material, frame: &FrameUniforms) -> u32 {
        let color = match mat.texture() {
            Some(t) => {
                if frag.uv.is_some() {
                    t.sample(frag.uv.unwrap())
                } else {
                    mat.diffuse()
                }
            }
            None => mat.diffuse(),
        };

        let brightness = match frag.n {
            Some(n) => {
                frame.ambient_light
                    + frame
                        .lights
                        .iter()
                        .fold(0.0, |acc, l| acc + l.diffuse(frag.pos, n))
            }
            None => 1.0,
        };

        apply_brightness(color, brightness)
    }
}

/// Shaders hold no state, so one shared instance of each is all that's ever needed.
pub static UNLIT: Unlit = Unlit;
pub static LIT: LitShader = LitShader;
