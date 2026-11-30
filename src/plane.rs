use glam::Vec3;
use crate::ray::Ray;
use crate::hit::HitRecord;
use crate::shape::{Shape, Transform};
use crate::material::Material;

pub struct Plane {
    pub transform: Transform,
    pub material: Material,
}

impl Plane {
    pub fn new(transform: Transform, material: Material) -> Self {
        Self { transform, material }
    }
}

impl Shape for Plane {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        // Local canonical plane is at Y = 0 with normal pointing towards +Y
        let local_ray = self.transform.transform_ray(ray);
        let o = local_ray.get_o();
        let d = local_ray.get_d();

        if d.y.abs() < 1e-6 {
            return None; // Parallel ray
        }

        let t = -o.y / d.y;
        if t < t_min || t > t_max {
            return None;
        }

        let local_normal = if d.y < 0.0 { Vec3::Y } else { -Vec3::Y };
        let world_point = ray.get_o() + t * ray.get_d();
        let world_normal = self.transform.transform_normal(local_normal);

        Some(HitRecord {
            t,
            point: world_point,
            normal: world_normal,
            material: &self.material,
            uv: None,
        })
    }
}
