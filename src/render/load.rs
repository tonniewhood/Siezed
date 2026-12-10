//! Loading models from files on disk. Everything that knows about `tobj` or image decoding
//! lives here, so the render types themselves stay format-agnostic.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use image::{self, ImageReader};

use crate::geometry::{TriangulationError, triangulate};
use crate::math::{Vec2, Vec3, Vec4};

use super::material::Material;
use super::mesh::{Face, Mesh, Vertex};
use super::model::Model;
use super::shader::UNLIT;
use super::texture::Texture;

#[derive(thiserror::Error, Debug)]
pub enum ModelError {
    #[error("Could not load file")]
    LoadError(#[from] tobj::LoadError),
    #[error("Could not find file")]
    IoError(#[from] std::io::Error),
    #[error("Could not load texture")]
    ImageError(#[from] image::ImageError),
    #[error("Malformed model, could not triangulate all faces")]
    Triangulation(#[from] TriangulationError),
}

#[derive(Default)]
pub struct ObjMeshData {
    pub name: Option<String>,
    pub geometric_vertices: Vec<Vec4>,
    pub texture_coords: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub faces: Vec<Vec<[i32; 3]>>, // In the form of v/vt/vn. -1 indicates not there
    pub material_id: Option<usize>,
}

impl Mesh {
    pub fn from_obj_data(obj_data: ObjMeshData) -> Result<Self, ModelError> {
        let mut mesh = Mesh::default();

        if let Some(name) = obj_data.name {
            mesh.name = name;
        }

        mesh.vertices.reserve(obj_data.geometric_vertices.len());
        obj_data.geometric_vertices.iter().for_each(|gv| {
            let mut v = Vertex::default();
            v.pos = Vec3::new(gv.x, gv.y, gv.z);
            mesh.vertices.push(v);
        });

        mesh.faces.reserve(obj_data.faces.len());
        for face in obj_data.faces.iter() {
            if face.len() == 3 {
                let v = [face[0][0] as u32, face[1][0] as u32, face[2][0] as u32];
                let vt = [face[0][1], face[1][1], face[2][1]];
                let vt_opt = if vt.iter().any(|val| *val < 0) {
                    None
                } else {
                    Some([vt[0] as u32, vt[1] as u32, vt[2] as u32])
                };
                mesh.faces.push(Face::new(v, vt_opt));
            } else {
                let polygon: Vec<Vec3> = face
                    .iter()
                    .map(|x| mesh.vertices[x[0] as usize].pos)
                    .collect();
                let new_faces = triangulate(&polygon)?;
                mesh.faces.extend(new_faces.iter().map(|f| {
                    let corner = |k: usize| face[f[k] as usize];
                    let v = [
                        corner(0)[0] as u32,
                        corner(1)[0] as u32,
                        corner(2)[0] as u32,
                    ];
                    let vt = [corner(0)[1], corner(1)[1], corner(2)[1]];
                    let vt = vt.iter().all(|&t| t >= 0).then(|| vt.map(|t| t as u32));
                    Face::new(v, vt)
                }));
            }
        }

        mesh.tex_coords = obj_data
            .texture_coords
            .iter()
            .map(|v| Vec2::new(v.x, v.y))
            .collect();

        mesh.material = obj_data.material_id;
        Ok(mesh)
    }
}

impl Model {
    pub fn convert_tobj(models: &[tobj::Model]) -> Vec<ObjMeshData> {
        let mut out: Vec<ObjMeshData> = Vec::new();
        for model in models {
            let mut obj_data = ObjMeshData::default();
            let m = &model.mesh;

            obj_data.material_id = model.mesh.material_id;
            obj_data.geometric_vertices = m
                .positions
                .chunks_exact(3)
                .map(|p| Vec4::new(p[0], p[1], p[2], 1.0))
                .collect();
            obj_data.texture_coords = m
                .texcoords
                .chunks_exact(2)
                .map(|t| Vec3::new(t[0], t[1], 0.0))
                .collect();
            obj_data.normals = m
                .normals
                .chunks_exact(3)
                .map(|n| Vec3::new(n[0], n[1], n[2]))
                .collect();

            // Empty face_arities means "all triangles"
            let arities: Box<dyn Iterator<Item = usize>> = if m.face_arities.is_empty() {
                Box::new(std::iter::repeat(3).take(m.indices.len() / 3))
            } else {
                Box::new(m.face_arities.iter().map(|&a| a as usize))
            };

            let mut start = 0;
            for arity in arities {
                let face = (start..start + arity)
                    .map(|i| {
                        let v = m.indices[i] as i32;
                        let vt = m.texcoord_indices.get(i).map_or(-1, |&t| t as i32);
                        let vn = m.normal_indices.get(i).map_or(-1, |&n| n as i32);
                        [v, vt, vn]
                    })
                    .collect();
                obj_data.faces.push(face);
                start += arity;
            }
            out.push(obj_data);
        }
        out
    }

    pub fn from_obj(obj_filename: &Path) -> Result<Model, ModelError> {
        let options = tobj::LoadOptions::default();

        let (models, materials) = tobj::load_obj(obj_filename, &options)?;
        let materials = materials?;

        let mut model = Self::default();

        let mut loaded: HashMap<String, Rc<Texture>> = HashMap::new();
        let dir = obj_filename.parent().unwrap_or(Path::new(""));
        for m in &materials {
            let texture = match &m.diffuse_texture {
                None => None,
                Some(file) => Some(match loaded.get(file) {
                    Some(t) => t.clone(),
                    None => {
                        let img = ImageReader::open(dir.join(file))?.decode()?;
                        let t = Rc::new(Texture::new(img.to_rgb8()));
                        loaded.insert(file.clone(), Rc::clone(&t));
                        t
                    }
                }),
            };

            model.materials.push(Material::new(
                texture,
                m.diffuse.map_or(0xFFFFFF, Texture::kd_to_u32),
                &UNLIT,
            ));
        }

        model.meshes = Model::convert_tobj(&models)
            .into_iter()
            .map(Mesh::from_obj_data)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(model)
    }
}
