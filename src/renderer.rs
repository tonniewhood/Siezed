use std::path::Path;

use winit::window::WindowId;

use crate::camera::Camera;
use crate::canvas::Canvas;
use crate::fill::{FillContext, FillError};
use crate::model::{Model, ModelError};

pub struct Renderer {
    canvas: Canvas,
    depth_buffer: Vec<f32>,
    models: Vec<Model>,
    screen_height: f32,
}

impl Renderer {
    pub fn new(canvas: Canvas) -> Self {
        let (width, height) = canvas.get_dimensions();
        Self {
            canvas: canvas,
            depth_buffer: vec![f32::INFINITY; width * height],
            models: Vec::new(),
            screen_height: 1.0,
        }
    }

    pub fn add_model(&mut self, model_filename: &str, scale_factor: f32) -> Result<(), ModelError> {
        let mut model = Model::from_obj(Path::new(model_filename))?;
        model.set_scale_factor(scale_factor);
        self.models.push(model);
        Ok(())
    }

    pub fn render(&mut self, camera: &Camera) {
        // Clear the buffer contents before filling
        self.canvas.buffer_mut().fill(0x0);
        self.depth_buffer.fill(f32::INFINITY);
        self.models.iter().for_each(|m| {
            m.render(
                &mut self.canvas,
                camera,
                &mut self.depth_buffer,
                self.screen_height,
            )
        });
    }

    pub fn present(
        &self,
        window_id: WindowId,
        bg_color: u32,
        fill_ctx: &mut Option<FillContext>,
    ) -> Result<(), FillError> {
        fill_ctx
            .as_mut()
            .unwrap()
            .present(window_id, bg_color, &[&self.canvas])
    }

    pub fn update_canvas(&mut self, new_width: u32, new_height: u32) {
        self.canvas.resize(new_width as usize, new_height as usize);
        self.screen_height = new_height as f32;

        self.depth_buffer
            .resize((new_width * new_height) as usize, f32::INFINITY);
    }
}
