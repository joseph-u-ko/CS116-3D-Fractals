use glam::{Mat4, Vec3};
use crate::ray::Ray;
use crate::hit::HitRecord;

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub local_to_world: Mat4,
    pub world_to_local: Mat4,
    pub normal_matrix: Mat4,
}

impl Transform {
    pub fn new(translation: Vec3, rotation_radians: Vec3, scale: Vec3) -> Self {
        let local_to_world = Mat4::from_scale_rotation_translation(
            scale,
            glam::Quat::from_euler(
                glam::EulerRot::XYZ,
                rotation_radians.x,
                rotation_radians.y,
                rotation_radians.z,
            ),
            translation,
        );
        let world_to_local = local_to_world.inverse();
        let normal_matrix = world_to_local.transpose();

        Self {
            local_to_world,
            world_to_local,
            normal_matrix,
        }
    }

    pub fn identity() -> Self {
        Self::new(Vec3::ZERO, Vec3::ZERO, Vec3::ONE)
    }

    pub fn transform_ray(&self, ray: &Ray) -> Ray {
        let origin = self.world_to_local.transform_point3(ray.get_o());
        let dir = self.world_to_local.transform_vector3(ray.get_d());
        Ray::new(origin, dir)
    }

    pub fn transform_normal(&self, local_normal: Vec3) -> Vec3 {
        self.normal_matrix.transform_vector3(local_normal).normalize()
    }
}

pub trait Shape: Send + Sync {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord>;
}