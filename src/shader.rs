use std::rc::Rc;

use crate::{math::Vec2, texture::Texture};

pub struct Shader {
    texture: Option<Rc<Texture>>,
    diffuse: u32,
}

impl Shader {
    pub fn new(texture: Option<Rc<Texture>>, diffuse: u32) -> Self {
        Self {
            texture: texture,
            diffuse: diffuse,
        }
    }

    pub fn pixel_color(&self, uv: Vec2) -> u32 {
        return match &self.texture {
            Some(t) => t.sample(uv),
            None => self.diffuse,
        };
    }
}

impl Default for Shader {
    fn default() -> Self {
        Self {
            texture: None,
            diffuse: 0x0,
        }
    }
}
