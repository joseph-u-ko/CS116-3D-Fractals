use glam::Vec3;
use crate::material::Material;

/// Contains intersection details needed by the shader.
pub struct HitRecord<'a> {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub material: &'a Material,
    /// Optional texture coordinates in image space.  For the Earth sphere,
    /// u increases with longitude and v increases downward in the image.
    pub uv: Option<(f32, f32)>,
}
