use crate::canvas::Canvas;
use crate::math::Mat4;
use crate::render::renderer::Transform;
use crate::render::shader::FrameUniforms;

use super::camera::Camera;
use super::material::Material;
use super::mesh::Mesh;

#[derive(Copy, Clone, Debug, Default)]
pub struct ModelHandle {
    pub id: usize,
}

/// A loaded asset: its meshes, and the materials those meshes use. Each mesh refers to its
/// material by index into `materials`, the same way the .obj/.mtl files do.
#[derive(Default)]
pub struct Model {
    pub(super) meshes: Vec<Mesh>,
    pub(super) materials: Vec<Material>,
}

impl Model {
    pub fn render(
        &self,
        canvas: &mut Canvas,
        camera_view: &Camera,
        depth_buffer: &mut Vec<f32>,
        transform: &Transform,
        frame: &FrameUniforms,
    ) {
        let model = Mat4::affine(
            transform.pose.dir.to_mat3() * transform.scale,
            transform.pose.pos,
        );

        let view_rot = camera_view.dir().to_mat3();
        let view = Mat4::affine(view_rot, -(view_rot * *camera_view.pos()));

        let mv_mat = view * model;
        let normal_mat = view_rot * transform.pose.dir.to_mat3();
        for mesh in &self.meshes {
            let material = mesh.material.map(|i| &self.materials[i]);
            mesh.render(
                canvas,
                camera_view.fov(),
                depth_buffer,
                &mv_mat,
                &normal_mat,
                material,
                frame,
            );
        }
    }
}
