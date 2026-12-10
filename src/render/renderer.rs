use std::path::Path;

use crate::canvas::Canvas;
use crate::math::transform::Pose;
use crate::render::model::ModelHandle;

use super::camera::Camera;
use super::load::ModelError;
use super::model::Model;

#[derive(Copy, Clone, Debug)]
pub struct Transform {
    pub pose: Pose,
    pub scale: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct DrawCmd {
    pub model: ModelHandle,
    pub transform: Transform,
}

pub struct Renderer {
    canvas: Canvas,
    depth_buffer: Vec<f32>,
    models: Vec<Model>,
    bg_color: u32,
}

impl Renderer {
    pub fn new(canvas: Canvas) -> Self {
        let (width, height) = canvas.get_dimensions();
        Self {
            canvas: canvas,
            depth_buffer: vec![f32::INFINITY; width * height],
            models: Vec::new(),
            bg_color: 0x0,
        }
    }

    pub fn add_model(&mut self, model_filename: &str) -> Result<(), ModelError> {
        let model = Model::from_obj(Path::new(model_filename))?;
        self.models.push(model);
        Ok(())
    }

    pub fn render(&mut self, camera: &Camera, cmds: Vec<DrawCmd>) {
        // Clear the buffer contents before filling
        self.canvas.buffer_mut().fill(self.bg_color); // Simple skybox for starters
        self.depth_buffer.fill(f32::INFINITY);
        cmds.iter().for_each(|cmd| {
            if cmd.model.id < self.models.len() {
                self.models[cmd.model.id].render(
                    &mut self.canvas,
                    camera,
                    &mut self.depth_buffer,
                    &cmd.transform,
                )
            }
        });
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn bg_color(&self) -> u32 {
        self.bg_color
    }

    pub fn update_canvas(&mut self, new_width: u32, new_height: u32) {
        self.canvas.resize(new_width as usize, new_height as usize);

        self.depth_buffer
            .resize((new_width * new_height) as usize, f32::INFINITY);
    }
}
