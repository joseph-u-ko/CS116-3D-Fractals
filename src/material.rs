use glam::Vec3;
use crate::hit::HitRecord;
use crate::scene::Scene;
use crate::ray::Ray;
use image::RgbImage;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Material {
    pub diffuse: Vec3,   // Kd
    pub specular: Vec3,  // Ks
    pub shininess: f32,  // Phong power (p)
    pub texture: Option<Arc<RgbImage>>,
}

impl Material {
    pub fn new(diffuse: Vec3, specular: Vec3, shininess: f32) -> Self {
        Self { diffuse, specular, shininess, texture: None }
    }

    /// Pure diffuse/Lambertian material helper
    pub fn lambert(diffuse: Vec3) -> Self {
        Self {
            diffuse,
            specular: Vec3::ZERO,
            shininess: 1.0,
            texture: None,
        }
    }

    pub fn with_texture(mut self, texture: Arc<RgbImage>) -> Self {
        self.texture = Some(texture);
        self
    }
}

pub struct PointLight {
    pub position: Vec3,
    pub intensity: Vec3,
}

impl PointLight {
    pub fn new(position: Vec3, intensity: Vec3) -> Self {
        Self { position, intensity }
    }
}

/// Shades an intersection point using the Blinn-Phong reflection model and hard shadows.
pub fn shade_pixel(
    hit: &HitRecord,
    ray: &Ray,
    scene: &Scene,
    ambient_light: Vec3,
) -> Vec3 {
    let albedo = match (hit.material.texture.as_ref(), hit.uv) {
        (Some(texture), Some((u, v))) => {
            let x = (u.clamp(0.0, 1.0) * (texture.width() - 1) as f32).round() as u32;
            let y = (v.clamp(0.0, 1.0) * (texture.height() - 1) as f32).round() as u32;
            let p = texture.get_pixel(x, y).0;
            Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 255.0
        }
        _ => hit.material.diffuse,
    };
    let mut color = albedo * ambient_light; // Ambient component
    let v = (-ray.get_d()).normalize();                   // View direction pointing to eye

    for light in &scene.lights {
        let light_vec = light.position - hit.point;
        let light_dist = light_vec.length();
        let l = light_vec / light_dist; // Light direction vector

        // Shadow Ray testing (shadow bias epsilon = 1e-3 to prevent shadow acne)
        let shadow_ray = Ray::new(hit.point + hit.normal * 1e-3, l);
        if scene.is_occluded(&shadow_ray, light_dist) {
            continue; // Light is blocked by another shape in the scene
        }

        let n_dot_l = hit.normal.dot(l).max(0.0);
        if n_dot_l > 0.0 {
            // Diffuse component (Lambertian)
            let diffuse = albedo * light.intensity * n_dot_l;

            // Specular component (Blinn-Phong)
            let h = (l + v).normalize(); // Halfway vector
            let n_dot_h = hit.normal.dot(h).max(0.0);
            let specular = if hit.material.specular != Vec3::ZERO && hit.material.shininess > 0.0 {
                hit.material.specular * light.intensity * n_dot_h.powf(hit.material.shininess)
            } else {
                Vec3::ZERO
            };

            color += diffuse + specular;
        }
    }

    color
}
