use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use image::{self, ImageReader};

use crate::camera::Camera;
use crate::canvas::Canvas;
use crate::geometry::{Tri2, TriangulationError, triangulate};
use crate::math::transform::Pose;
use crate::math::{Vec2, Vec3, Vec4};
use crate::shader::Shader;
use crate::texture::Texture;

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

#[derive(Debug, Default)]
pub struct Vertex {
    pos: Vec3,
    _normal: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Face {
    v: [u32; 3],
    uv: Option<[u32; 3]>,
    default_color: u32,
}

// Kind of hacky, let it ride
impl Default for Face {
    fn default() -> Self {
        Self {
            v: [0, 0, 0],
            uv: None,
            default_color: Face::random_color(),
        }
    }
}

impl Face {
    pub fn new(v: [u32; 3], uv: Option<[u32; 3]>) -> Self {
        Self {
            v: v,
            uv: uv,
            default_color: Face::random_color(),
        }
    }

    pub fn with_color(mut self, color: u32) -> Self {
        self.default_color = color;
        self
    }

    fn random_color() -> u32 {
        let r: u32 = rand::random_range(0x0..0xFF);
        let g: u32 = rand::random_range(0x0..0xFF);
        let b: u32 = rand::random_range(0x0..0xFF);
        (r << 16) | (g << 8) | b
    }

    pub fn get_vertex_positions(&self, points: &Vec<Vertex>) -> [Vec3; 3] {
        let p0 = points[self.v[0] as usize].pos.clone();
        let p1 = points[self.v[1] as usize].pos.clone();
        let p2 = points[self.v[2] as usize].pos.clone();

        [p0, p1, p2]
    }

    /// `world` must be the face's vertices in world space (the same positions that get
    /// drawn), wound counter-clockwise when seen from the front.
    pub fn backfacing(world: &[Vec3; 3], camera_pos: &Vec3) -> bool {
        // Outward normal for counter-clockwise winding
        let n = (world[1] - world[0]).cross(world[2] - world[0]);
        // Ray from the camera to this face; any point on the face gives the same sign
        let to_face = world[0] - *camera_pos;

        // Normal pointing along the view ray = facing away from the camera
        n.dot(to_face) >= 0.0
    }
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

#[derive(Default)]
pub struct Mesh {
    name: String,
    vertices: Vec<Vertex>,
    tex_coords: Vec<Vec2>,
    faces: Vec<Face>,
    shader: Option<Rc<Shader>>,
}

impl Mesh {
    pub const DEFAULT_COLOR: u32 = 0x808080;

    pub fn from_obj_data(
        obj_data: ObjMeshData,
        shader: Option<Rc<Shader>>,
    ) -> Result<Self, ModelError> {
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

        mesh.shader = shader;
        Ok(mesh)
    }

    /// Model space -> world space: scale, then rotate, then translate. The single place this
    /// happens, so culling and drawing always agree on where a vertex is.
    fn model_to_world(&self, pose: &Pose, p: Vec3, scale_factor: f32) -> Vec3 {
        pose.pos + pose.dir.rotate(p * scale_factor)
    }

    fn world_triangle(&self, face: &Face, pose: &Pose, scale_factor: f32) -> [Vec3; 3] {
        face.get_vertex_positions(&self.vertices)
            .map(|p| self.model_to_world(pose, p, scale_factor))
    }

    fn to_screen(&self, world_vec: &Vec3, camera_view: &Camera, screen_height: f32) -> Vec3 {
        // Transform the vector into camera space
        let camera_pose = camera_view.pose();
        let res_vec = camera_pose.dir.rotate(*world_vec - camera_pose.pos);
        let mut screen_vec = Vec3::new(res_vec.x, res_vec.y, 0.0);

        // Height of the view, in world units, one unit in front of the camera. tan() takes
        // radians, and the fov is the full vertical angle in degrees.
        let screen_height_in_world = f32::tan(camera_view.fov().to_radians() / 2.0) * 2.0;
        // The camera looks down -z, so visible points have negative z; depth is -z
        let depth = -res_vec.z;
        let pixels_per_world_unit = screen_height / screen_height_in_world / depth;

        // Scale the point up to the size of the model in the world, and then the size the screen should show in the model
        // screen_vec * pixels_per_world_unit
        screen_vec *= pixels_per_world_unit;
        screen_vec.z = depth;
        screen_vec
    }

    fn screen_triangle(
        &self,
        world: &[Vec3; 3],
        camera_view: &Camera,
        screen_height: f32,
    ) -> [Vec3; 3] {
        world.map(|p| self.to_screen(&p, camera_view, screen_height))
    }

    pub fn render(
        &self,
        canvas: &mut Canvas,
        camera_view: &Camera,
        model_pose: &Pose,
        depth_buffer: &mut Vec<f32>,
        screen_height: f32,
        scale_factor: f32,
    ) {
        let canvas_dimensions = canvas.get_dimensions();

        for face in self.faces.iter() {
            let world = self.world_triangle(face, model_pose, scale_factor);
            if Face::backfacing(&world, camera_view.pos()) {
                continue;
            }

            // Camera in the camera space
            let camera_triangle = self.screen_triangle(&world, &camera_view, screen_height);

            // Skip triangles with any vertex behind (or too close to) the camera. `.z` is the
            // view-space depth from `to_screen`; projecting those vertices divides by ~0 or flips.
            if camera_triangle.iter().any(|p| p.z < Model::NEAR_DIST) {
                continue;
            }

            // Move the origin of the camera, to the center of the buffer
            let triangle = Tri2(camera_triangle.map(|p| {
                Vec2::new(
                    p.x + (canvas_dimensions.0 as f32) / 2.0,
                    -p.y + (canvas_dimensions.1 as f32) / 2.0,
                )
            }));

            // Degenerate (zero-area) triangles have no solver and cover no pixels
            let Some(barycentric) = triangle.barycentric_solver() else {
                continue;
            };

            let (lo, hi) = triangle.bounds();

            // Clamp while still signed: a bound left of / above the canvas is negative, and
            // casting a negative i32 to usize wraps to a huge number
            let min_x = (lo.x.floor() as i32).max(0);
            let max_x = (hi.x.ceil() as i32).min(canvas_dimensions.0 as i32 - 1);

            let min_y = (lo.y.floor() as i32).max(0);
            let max_y = (hi.y.ceil() as i32).min(canvas_dimensions.1 as i32 - 1);

            // Entirely off-canvas
            if min_x > max_x || min_y > max_y {
                continue;
            }
            let (min_x, max_x) = (min_x as usize, max_x as usize);
            let (min_y, max_y) = (min_y as usize, max_y as usize);

            let textured = match (&self.shader, &face.uv) {
                (Some(shader), Some(uv)) => Some((shader, uv.map(|i| self.tex_coords[i as usize]))),
                _ => None,
            };

            let inv_depths = Vec3::new(
                1.0 / camera_triangle[0].z,
                1.0 / camera_triangle[1].z,
                1.0 / camera_triangle[2].z,
            );

            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    // Sample at the pixel's center
                    let pixel = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let weights = barycentric.weights(pixel);

                    if !weights.any(|w| w < 0.0) {
                        let depth = 1.0 / inv_depths.dot(weights);
                        let idx = x + y * canvas_dimensions.0;
                        if depth < depth_buffer[idx] {
                            let color = match textured {
                                Some((shader, tc)) => {
                                    let mut tex_coord = Vec2::ZERO;
                                    for i in 0..3 {
                                        tex_coord += tc[i] * (inv_depths[i] * weights[i]);
                                    }
                                    tex_coord *= depth;

                                    shader.pixel_color(tex_coord)
                                }
                                _ => face.default_color,
                            };
                            canvas.set_pixel_value(x, y, color);
                            depth_buffer[idx] = depth;
                        }
                    }
                }
            }
        }
    }
}

pub struct Model {
    meshes: Vec<Mesh>,
    shaders: Vec<Rc<Shader>>,
    pose: Pose,
    scale_factor: f32,
    screen_height: f32,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            meshes: Vec::new(),
            shaders: Vec::new(),
            pose: Pose::default(),
            scale_factor: 1.0,
            screen_height: 1.0,
        }
    }
}

impl Model {
    const NEAR_DIST: f32 = 0.1;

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

            model.shaders.push(Rc::new(Shader::new(
                texture,
                m.diffuse.map_or(0xFFFFFF, Texture::kd_to_u32),
            )));
        }

        model.meshes = Model::convert_tobj(&models)
            .into_iter()
            .map(|data| {
                let shader = data.material_id.map(|i| Rc::clone(&model.shaders[i]));
                Mesh::from_obj_data(data, shader)
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(model)
    }

    pub fn set_scale_factor(&mut self, sf: f32) {
        self.scale_factor = sf;
    }

    pub fn set_screen_height(&mut self, size: f32) {
        self.screen_height = size;
    }

    pub fn set_pose(&mut self, new_pose: Pose) {
        self.pose = new_pose
    }

    pub fn set_position(&mut self, pos: Vec3) {
        self.pose.pos = pos;
    }

    pub fn translate(&mut self, v: Vec3) {
        self.pose.pos += v;
    }

    pub fn render(
        &self,
        canvas: &mut Canvas,
        camera_view: &Camera,
        depth_buffer: &mut Vec<f32>,
        screen_height: f32,
    ) {
        self.meshes.iter().for_each(|m| {
            m.render(
                canvas,
                camera_view,
                &self.pose,
                depth_buffer,
                screen_height,
                self.scale_factor,
            )
        });
    }
}
