use std::path::Path;

use crate::canvas::Canvas;
use crate::math::transform::Pose;
use crate::render::Skybox;
use crate::render::lights::Light;
use crate::render::model::ModelHandle;
use crate::render::shader::FrameUniforms;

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
    ambient_light: f32,
    lights: Vec<Light>,
    skybox: Option<Skybox>,
}

impl Renderer {
    pub fn new(canvas: Canvas) -> Self {
        let (width, height) = canvas.get_dimensions();
        Self {
            canvas: canvas,
            depth_buffer: vec![f32::INFINITY; width * height],
            models: Vec::new(),
            bg_color: 0x0,
            ambient_light: 0.0,
            lights: Vec::new(),
            skybox: None,
        }
    }

    pub fn append_model(&mut self, model: Model) {
        self.models.push(model);
    }

    pub fn add_model(&mut self, model_filename: &str) -> Result<(), ModelError> {
        let model = Model::from_obj(Path::new(model_filename))?;
        self.models.push(model);
        Ok(())
    }

    pub fn add_skybox(&mut self, skybox: Skybox) {
        self.skybox = Some(skybox);
    }

    pub fn set_ambient_light(&mut self, ambient: f32) {
        self.ambient_light = ambient;
    }

    pub fn add_light(&mut self, light: Light) {
        self.lights.push(light);
    }

    pub fn render(&mut self, camera: &Camera, cmds: Vec<DrawCmd>) {
        // Clear the buffer contents before filling
        self.canvas.buffer_mut().fill(self.bg_color); // Simple skybox for starters
        self.depth_buffer.fill(f32::INFINITY);
        let view_rot = camera.dir().to_mat3();
        let view_lights: Vec<Light> = self
            .lights
            .iter()
            .map(|l| match *l {
                Light::Directional {
                    dir_to_light,
                    intensity,
                } => Light::Directional {
                    dir_to_light: (view_rot * dir_to_light).normalize(),
                    intensity: intensity,
                },
                Light::Point { pos, intensity } => Light::Point {
                    pos: view_rot * (pos - *camera.pos()),
                    intensity: intensity,
                },
            })
            .collect();
        let frame = FrameUniforms::new(&view_lights, self.ambient_light, camera.pos().clone());
        cmds.iter().for_each(|cmd| {
            if cmd.model.id < self.models.len() {
                self.models[cmd.model.id].render(
                    &mut self.canvas,
                    camera,
                    &mut self.depth_buffer,
                    &cmd.transform,
                    &frame,
                )
            }
        });

        if let Some(skybox) = &self.skybox {
            skybox.render(&mut self.canvas, &self.depth_buffer, &camera);
        }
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
