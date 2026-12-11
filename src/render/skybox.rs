use std::path::Path;

use image::{ImageReader, RgbImage};

use crate::{canvas::Canvas, math::Vec3, render::Camera};

#[derive(thiserror::Error, Debug)]
pub enum SkyboxError {
    #[error("Could not find file")]
    IoError(#[from] std::io::Error),
    #[error("Could not load texture")]
    ImageError(#[from] image::ImageError),
}

pub struct Skybox {
    pos_x_img: RgbImage,
    neg_x_img: RgbImage,
    pos_y_img: RgbImage,
    neg_y_img: RgbImage,
    pos_z_img: RgbImage,
    neg_z_img: RgbImage,
}

impl Skybox {
    pub fn new([px, nx, py, ny, pz, nz]: [RgbImage; 6]) -> Self {
        Self {
            pos_x_img: px,
            neg_x_img: nx,
            pos_y_img: py,
            neg_y_img: ny,
            pos_z_img: pz,
            neg_z_img: nz,
        }
    }

    pub fn from_files(
        [px_file, nx_file, py_file, ny_file, pz_file, nz_file]: [&str; 6],
    ) -> Result<Self, SkyboxError> {
        let px_img = ImageReader::open(Path::new(px_file))?.decode()?.to_rgb8();
        let nx_img = ImageReader::open(Path::new(nx_file))?.decode()?.to_rgb8();
        let py_img = ImageReader::open(Path::new(py_file))?.decode()?.to_rgb8();
        let ny_img = ImageReader::open(Path::new(ny_file))?.decode()?.to_rgb8();
        let pz_img = ImageReader::open(Path::new(pz_file))?.decode()?.to_rgb8();
        let nz_img = ImageReader::open(Path::new(nz_file))?.decode()?.to_rgb8();

        Ok(Self {
            pos_x_img: px_img,
            neg_x_img: nx_img,
            pos_y_img: py_img,
            neg_y_img: ny_img,
            pos_z_img: pz_img,
            neg_z_img: nz_img,
        })
    }

    fn sample(&self, uvw: Vec3) -> u32 {
        let mut max: f32 = 0.0;
        let mut idx: usize = 0;
        for i in 0..3 {
            if uvw[i].abs() > max {
                max = uvw[i].abs();
                idx = i;
            }
        }

        // For each face: its image, and the components of `uvw` that point along the image's
        // right and up edges, as seen standing at the centre looking at that face. These follow
        // the horizontal-cross layout, with front = -z (the camera's default forward) and y up.
        let (img, right, up) = match (idx, uvw[idx] > 0.0) {
            (0, true) => (&self.pos_x_img, uvw.z, uvw.y),
            (0, false) => (&self.neg_x_img, -uvw.z, uvw.y),
            (1, true) => (&self.pos_y_img, uvw.x, uvw.z),
            (1, false) => (&self.neg_y_img, uvw.x, -uvw.z),
            (2, true) => (&self.pos_z_img, -uvw.x, uvw.y),
            (2, false) => (&self.neg_z_img, uvw.x, uvw.y),
            _ => return 0x0, // Unreachable: idx is always 0..3
        };

        // [-max, max] -> [0, 1]. Image rows count downward, hence 1 - up.
        let u = (right / max + 1.0) / 2.0;
        let v = (1.0 - up / max) / 2.0;

        let x = ((u * img.width() as f32) as u32).min(img.width() - 1);
        let y = ((v * img.height() as f32) as u32).min(img.height() - 1);

        let pixel = img.get_pixel(x, y).0;
        (pixel[0] as u32) << 16 | (pixel[1] as u32) << 8 | pixel[2] as u32
    }

    pub fn render(&self, canvas: &mut Canvas, depth_buffer: &[f32], camera: &Camera) {
        let (w, h) = canvas.get_dimensions();
        let f = (h as f32 / 2.0) / (camera.fov().to_radians() / 2.0).tan();
        let view_to_world = camera.dir().conjugate().to_mat3();

        for y in 0..h {
            for x in 0..w {
                if depth_buffer[x + y * w] != f32::INFINITY {
                    continue; // a model is already here
                }
                let dir_view = Vec3::new(
                    (x as f32 + 0.5 - w as f32 / 2.0) / f,
                    -(y as f32 + 0.5 - h as f32 / 2.0) / f,
                    -1.0,
                );
                canvas.set_pixel_value(x, y, self.sample(view_to_world * dir_view));
            }
        }
    }
}
