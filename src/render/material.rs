use std::rc::Rc;

use super::shader::{Shader, UNLIT};
use super::texture::Texture;

/// What a surface is made of: which shader draws it, plus the values that shader reads.
pub struct Material {
    shader: &'static dyn Shader,
    /// `Rc` because several materials can share one texture (the loader dedupes by filename).
    texture: Option<Rc<Texture>>,
    diffuse: u32,
}

impl Material {
    pub fn new(texture: Option<Rc<Texture>>, diffuse: u32, shader: &'static dyn Shader) -> Self {
        Self {
            shader,
            texture,
            diffuse,
        }
    }

    pub fn shader(&self) -> &'static dyn Shader {
        self.shader
    }

    pub fn texture(&self) -> Option<&Texture> {
        self.texture.as_deref()
    }

    pub fn diffuse(&self) -> u32 {
        self.diffuse
    }
}

impl Default for Material {
    fn default() -> Self {
        Self {
            shader: &UNLIT,
            texture: None,
            diffuse: 0xFFFFFF,
        }
    }
}
