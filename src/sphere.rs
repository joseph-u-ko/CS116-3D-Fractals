use glam::Vec3;
use crate::ray::Ray;
use crate::hit::HitRecord;
use crate::shape::{Shape, Transform};
use crate::material::Material;

pub struct Sphere {
    pub transform: Transform,
    pub material: Material,
}

impl Sphere {
    pub fn new(transform: Transform, material: Material) -> Self {
        Self { transform, material }
    }
}

impl Shape for Sphere {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        // Transform ray into local canonical space (unit sphere centered at origin)
        let local_ray = self.transform.transform_ray(ray);
        let o = local_ray.get_o();
        let d = local_ray.get_d();

        let a = d.dot(d);
        let half_b = o.dot(d);
        let c = o.dot(o) - 1.0;

        let discriminant = half_b * half_b - a * c;
        if discriminant < 0.0 {
            return None;
        }
        let sqrt_d = discriminant.sqrt();

        let mut root = (-half_b - sqrt_d) / a;
        if root < t_min || root > t_max {
            root = (-half_b + sqrt_d) / a;
            if root < t_min || root > t_max {
                return None;
            }
        }

        let local_hit_point = o + root * d;
        let local_normal = local_hit_point; // For unit sphere at origin, normal equals point

        let world_point = ray.get_o() + root * ray.get_d();
        let world_normal = self.transform.transform_normal(local_normal);

        // Equirectangular Earth map: image top is the north pole and the
        // horizontal direction is longitude.  The seam is at the back of the
        // default (+Z) camera view, so the Americas appear naturally in front.
        let longitude = (-local_hit_point.z).atan2(local_hit_point.x);
        let u = (0.5 + longitude / (2.0 * std::f32::consts::PI)).rem_euclid(1.0);
        let v = local_hit_point.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;

        Some(HitRecord {
            t: root,
            point: world_point,
            normal: world_normal,
            material: &self.material,
            uv: Some((u, v)),
        })
    }
}
