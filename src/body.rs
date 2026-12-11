use crate::math::transform::Pose;
use crate::render::model::ModelHandle;
use crate::render::renderer::{DrawCmd, Transform};

#[derive(Default)]
pub struct Body {
    pose: Pose,
    model: ModelHandle,
    scale: f32,
}

impl Body {
    pub fn new(pose: Pose, model: ModelHandle, scale: f32) -> Self {
        Self {
            pose: pose,
            model: model,
            scale: scale,
        }
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    pub fn draw_cmd(&self) -> DrawCmd {
        DrawCmd {
            model: self.model.clone(),
            transform: Transform {
                pose: self.pose.clone(),
                scale: self.scale,
            },
        }
    }
}
