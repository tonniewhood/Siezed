use serde::{Deserialize, Deserializer};

use crate::{
    math::{Quat, Vec3, transform::Pose},
    render::lights::Light,
};

#[derive(Debug, Deserialize)]
#[serde(tag = "dir_type", content = "dir", rename_all = "snake_case")]
enum Orientation {
    EulerDeg([f32; 3]),
    EulerRad([f32; 3]),
    Quat([f32; 4]),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LightFile {
    Directional { dir: [f32; 3], intensity: f32 },
    Point { pos: [f32; 3], intensity: f32 },
}

#[derive(Debug, Deserialize)]
struct PoseFile {
    pos: [f32; 3],
    #[serde(flatten)]
    dir: Orientation,
}

impl From<PoseFile> for Pose {
    fn from(pf: PoseFile) -> Self {
        let dir = match pf.dir {
            Orientation::EulerDeg([phi, theta, psi]) => {
                Quat::from_euler(phi.to_radians(), theta.to_radians(), psi.to_radians())
            }
            Orientation::EulerRad([phi, theta, psi]) => Quat::from_euler(phi, theta, psi),
            Orientation::Quat([x, y, z, w]) => Quat { x, y, z, w },
        };

        Pose {
            pos: Vec3::from_array(&pf.pos),
            dir,
        }
    }
}

impl From<LightFile> for Light {
    fn from(lf: LightFile) -> Self {
        match lf {
            LightFile::Directional { dir, intensity } => Light::Directional {
                dir_to_light: Vec3::from_array(&dir).normalize(),
                intensity: intensity,
            },
            LightFile::Point { pos, intensity } => Light::Point {
                pos: Vec3::from_array(&pos),
                intensity: intensity,
            },
        }
    }
}

fn read_pose<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Pose, D::Error> {
    PoseFile::deserialize(deserializer).map(Pose::from)
}

#[derive(Debug, Deserialize)]
pub struct ModelInfo {
    pub name: String,
    pub filepath: String,
    #[serde(deserialize_with = "read_pose")]
    pub pose: Pose,
    pub scale_factor: f32,
}

#[derive(Debug, Deserialize)]
pub struct SkyboxFiles {
    pub pos_x: String,
    pub neg_x: String,
    pub pos_y: String,
    pub neg_y: String,
    pub pos_z: String,
    pub neg_z: String,
}

impl SkyboxFiles {
    pub fn files(&self) -> [&str; 6] {
        [
            self.pos_x.as_str(),
            self.neg_x.as_str(),
            self.pos_y.as_str(),
            self.neg_y.as_str(),
            self.pos_z.as_str(),
            self.neg_z.as_str(),
        ]
    }
}

#[derive(Debug, Deserialize)]
pub struct CameraInfo {
    pub fov: f32,
    #[serde(deserialize_with = "read_pose")]
    pub pose: Pose,
}

#[derive(Debug, Deserialize)]
pub struct Scene {
    pub name: String,
    pub models: Vec<ModelInfo>,
    pub camera: CameraInfo,
    pub lights: Vec<LightFile>,
    pub ambient_light: f32,
    pub skybox: SkyboxFiles,
}
