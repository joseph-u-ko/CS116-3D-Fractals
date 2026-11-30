use crate::shape::Shape;
use crate::material::PointLight;
use crate::hit::HitRecord;
use crate::ray::Ray;

pub struct Scene {
    pub shapes: Vec<Box<dyn Shape>>,
    pub lights: Vec<PointLight>,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            shapes: Vec::new(),
            lights: Vec::new(),
        }
    }

    pub fn add_shape(&mut self, shape: Box<dyn Shape>) {
        self.shapes.push(shape);
    }

    pub fn add_light(&mut self, light: PointLight) {
        self.lights.push(light);
    }

    pub fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        let mut closest_hit: Option<HitRecord> = None;
        let mut closest_t = t_max;

        for shape in &self.shapes {
            if let Some(hit) = shape.hit(ray, t_min, closest_t) {
                closest_t = hit.t;
                closest_hit = Some(hit);
            }
        }
        closest_hit
    }

    /// Evaluates if a shadow ray is occluded before reaching distance max_dist.
    pub fn is_occluded(&self, ray: &Ray, max_dist: f32) -> bool {
        for shape in &self.shapes {
            if let Some(hit) = shape.hit(ray, 1e-3, max_dist - 1e-3) {
                return true;
            }
        }
        false
    }
}