use image::RgbImage;

use crate::math::Vec2;

#[derive(Debug, Default)]
pub struct Texture {
    img: RgbImage,
    width: u32,
    height: u32,
}

impl Texture {
    pub fn new(img: RgbImage) -> Self {
        let img_dims = img.dimensions();
        Self {
            img: img,
            width: img_dims.0,
            height: img_dims.1,
        }
    }

    pub fn kd_to_u32(kd: [f32; 3]) -> u32 {
        let red = ((kd[0] * 255.0) as u32).min(255);
        let green = ((kd[1] * 255.0) as u32).min(255);
        let blue = ((kd[2] * 255.0) as u32).min(255);

        return red << 16 | green << 8 | blue;
    }

    pub fn sample(&self, uv: Vec2) -> u32 {
        let x = (uv.x.clamp(0.0, 1.0) * (self.width - 1) as f32) as u32;
        let y = ((1.0 - uv.y).clamp(0.0, 1.0) * (self.height - 1) as f32) as u32;

        let pixel = self.img.get_pixel(x, y).0;
        (pixel[0] as u32) << 16 | (pixel[1] as u32) << 8 | pixel[2] as u32
    }
}
