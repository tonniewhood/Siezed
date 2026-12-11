use crate::math::Vec3;

#[derive(Clone, Copy, Debug)]
pub enum Light {
    Directional { dir_to_light: Vec3, intensity: f32 },
    Point { pos: Vec3, intensity: f32 },
}

impl Light {
    /// Diffuse contribution at a surface point with unit normal `n`.
    pub fn diffuse(&self, surface_pos: Vec3, n: Vec3) -> f32 {
        let (l, intensity) = match *self {
            Light::Directional {
                dir_to_light,
                intensity,
            } => (dir_to_light, intensity),
            Light::Point { pos, intensity } => ((pos - surface_pos).normalize(), intensity),
        };
        n.dot(l).max(0.0) * intensity
    }
}
