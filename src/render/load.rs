//! Loading models from files on disk. Everything that knows about `tobj` or image decoding
//! lives here, so the render types themselves stay format-agnostic.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use image::{self, ImageReader};

use crate::geometry::{TriangulationError, triangulate};
use crate::math::{Vec2, Vec3, Vec4};

use super::material::Material;
use super::mesh::{Face, Mesh};
use super::model::Model;
use super::shader::LIT;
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
    pub faces: Vec<Vec<[Option<usize>; 3]>>, // In the form of v/vt/vn. None indicates not there
    pub material_id: Option<usize>,
}

impl Mesh {
    fn face_from_corners(corners: [[Option<usize>; 3]; 3]) -> Option<Face> {
        let [[v0, t0, n0], [v1, t1, n1], [v2, t2, n2]] = corners;

        let uv = (|| Some([t0?, t1?, t2?]))();
        let n = (|| Some([n0?, n1?, n2?]))();

        Some(Face::new([v0?, v1?, v2?], uv, n))
    }

    pub fn from_obj_data(obj_data: ObjMeshData) -> Result<Self, ModelError> {
        let mut mesh = Mesh::default();

        if let Some(name) = obj_data.name {
            mesh.name = name;
        }

        mesh.vertices = obj_data
            .geometric_vertices
            .iter()
            .map(|v| v.xyz())
            .collect();

        mesh.tex_coords = obj_data.texture_coords.iter().map(|vt| vt.xy()).collect();

        mesh.normals = obj_data.normals.iter().map(|vn| vn.clone()).collect();

        mesh.faces.reserve(obj_data.faces.len());
        for face in obj_data.faces.iter() {
            let tri = |indices: [usize; 3]| Mesh::face_from_corners(indices.map(|k| face[k]));
            if face.len() == 3 {
                mesh.faces.extend(tri([0, 1, 2]));
            } else {
                let polygon: Vec<Vec3> =
                    face.iter().map(|x| mesh.vertices[x[0].unwrap()]).collect();
                for f in triangulate(&polygon)? {
                    mesh.faces.extend(tri(f.map(|k| k as usize)));
                }
            }
        }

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
                .map(|p| Vec3::from_array(p).extend(1.0))
                .collect();
            obj_data.texture_coords = m
                .texcoords
                .chunks_exact(2)
                .map(|t| Vec2::from_array(t).extend(0.0))
                .collect();
            obj_data.normals = m
                .normals
                .chunks_exact(3)
                .map(|n| Vec3::from_array(n))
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
                        let v = Some(m.indices[i] as usize);
                        let vt = m.texcoord_indices.get(i).map(|&t| t as usize);
                        let vn = m.normal_indices.get(i).map(|&n| n as usize);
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
                &LIT,
            ));
        }

        model.meshes = Model::convert_tobj(&models)
            .into_iter()
            .map(Mesh::from_obj_data)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(model)
    }
}
