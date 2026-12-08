//! Geometry that isn't tied to any one model or drawing path: triangle math shared by the
//! rasterizer and the triangulator, polygon triangulation, and the older 2D mesh code.
pub mod legacy;
pub mod triangle;
pub mod triangulate;

pub use triangle::{Barycentric, Tri2};
pub use triangulate::{TriangulationError, triangulate};
