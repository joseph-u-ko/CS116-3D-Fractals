//! Distance-estimated implicit fractals. All evaluation and sphere tracing is project code.
use glam::{Vec3, Vec4};
use crate::{hit::HitRecord, material::Material, ray::Ray, shape::Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Mandelbulb, Menger, Julia }
impl Kind {
    pub fn parse(s: &str) -> Option<Self> { match s { "mandelbulb" | "bulb" => Some(Self::Mandelbulb), "menger" => Some(Self::Menger), "julia" => Some(Self::Julia), _ => None } }
    pub fn name(self) -> &'static str { match self { Self::Mandelbulb => "mandelbulb", Self::Menger => "menger", Self::Julia => "julia" } }
}
#[derive(Clone, Copy)]
pub struct MarchSettings { pub epsilon: f32, pub max_steps: u32, pub max_distance: f32, pub step_scale: f32 }
impl Default for MarchSettings {
    fn default() -> Self { Self { epsilon: 0.0007, max_steps: 220, max_distance: 18.0, step_scale: 0.75 } }
}
#[derive(Clone, Copy, Debug)]
pub struct MarchHit { pub t: f32, pub steps: u32 }

pub struct Fractal { pub kind: Kind, pub material: Material, pub settings: MarchSettings }
impl Fractal {
    pub fn new(kind: Kind, material: Material, settings: MarchSettings) -> Self { Self { kind, material, settings } }
    pub fn distance(&self, p: Vec3) -> f32 {
        let d = match self.kind { Kind::Mandelbulb => mandelbulb(p), Kind::Menger => menger(p), Kind::Julia => julia(p) };
        if d.is_finite() { d.max(0.0) } else { self.settings.max_distance }
    }
    pub fn march(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<MarchHit> {
        let mut t = t_min.max(0.0);
        let limit = t_max.min(self.settings.max_distance);
        for step in 0..self.settings.max_steps {
            if t > limit { return None; }
            let d = self.distance(ray.get_o() + t * ray.get_d());
            let eps = self.settings.epsilon * (1.0 + 0.08 * t);
            if d < eps { return Some(MarchHit { t, steps: step + 1 }); }
            t += (d * self.settings.step_scale).max(eps * 0.4);
        }
        None
    }
    pub fn normal(&self, p: Vec3, t: f32) -> Vec3 {
        let e = (self.settings.epsilon * (1.5 + 0.1 * t)).max(0.00008);
        let dx = self.distance(p + Vec3::X * e) - self.distance(p - Vec3::X * e);
        let dy = self.distance(p + Vec3::Y * e) - self.distance(p - Vec3::Y * e);
        let dz = self.distance(p + Vec3::Z * e) - self.distance(p - Vec3::Z * e);
        Vec3::new(dx, dy, dz).normalize_or_zero()
    }
    /// Approximate penumbra by accumulating the distance-to-travel ratio along the light ray.
    pub fn soft_shadow(&self, p: Vec3, n: Vec3, light_dir: Vec3, max_t: f32) -> f32 {
        let mut t = self.settings.epsilon * 8.0;
        let origin = p + n * (self.settings.epsilon * 5.0);
        let mut visibility: f32 = 1.0;
        for _ in 0..72 {
            if t >= max_t { break; }
            let h = self.distance(origin + light_dir * t);
            if h < self.settings.epsilon * 1.5 { return 0.0; }
            visibility = visibility.min(12.0 * h / t.max(0.0001));
            t += (h * 0.75).clamp(0.004, 0.22);
        }
        visibility.clamp(0.0, 1.0)
    }
    /// Field-based ambient occlusion samples outward along the surface normal.
    pub fn ambient_occlusion(&self, p: Vec3, n: Vec3) -> f32 {
        let mut occlusion = 0.0;
        let mut weight = 1.0;
        for i in 1..=5 {
            let h = 0.025 * i as f32;
            occlusion += (h - self.distance(p + n * h)).max(0.0) * weight;
            weight *= 0.65;
        }
        (1.0 - 2.6 * occlusion).clamp(0.35, 1.0)
    }
}
impl Shape for Fractal {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord<'_>> {
        let m = self.march(ray, t_min, t_max)?;
        let point = ray.get_o() + m.t * ray.get_d();
        let mut normal = self.normal(point, m.t);
        if normal.length_squared() < 0.01 { normal = -ray.get_d().normalize(); }
        if normal.dot(ray.get_d()) > 0.0 { normal = -normal; }
        Some(HitRecord { t: m.t, point, normal, material: &self.material, uv: None })
    }
}

// Escape-time Mandelbulb (power 8), with derivative-based distance estimate.
fn mandelbulb(p: Vec3) -> f32 {
    let mut z = p;
    let mut dr = 1.0_f32;
    let mut r = 0.0_f32;
    for _ in 0..12 {
        r = z.length();
        if r > 4.0 { break; }
        if r < 1e-8 { return 0.0; }
        let theta = (z.z / r).clamp(-1.0, 1.0).acos();
        let phi = z.y.atan2(z.x);
        dr = 8.0 * r.powi(7) * dr + 1.0;
        let zr = r.powi(8);
        let (st, ct) = (theta * 8.0).sin_cos();
        let (sp, cp) = (phi * 8.0).sin_cos();
        z = zr * Vec3::new(st * cp, st * sp, ct) + p;
    }
    (0.5 * r.max(1e-8).ln() * r / dr.max(1e-8)).max(0.0)
}
fn box_sdf(p: Vec3, b: Vec3) -> f32 {
    let q = p.abs() - b;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0)
}
// Repeated cross-shaped removal from a cube; a conservative SDF approximation.
fn menger(p: Vec3) -> f32 {
    let mut d = box_sdf(p, Vec3::ONE);
    let mut scale = 1.0_f32;
    for _ in 0..5 {
        let q = p * scale;
        let a = Vec3::new(q.x.rem_euclid(2.0), q.y.rem_euclid(2.0), q.z.rem_euclid(2.0)) - Vec3::ONE;
        let a = Vec3::ONE - a.abs() * 3.0;
        let cross = a.x.max(a.y.min(a.z)).min(a.y.max(a.z));
        d = d.max(cross / scale);
        scale *= 3.0;
    }
    d.max(0.0)
}
// Quaternion Julia set: q -> q*q + c, using the derivative magnitude for DE.
fn julia(p: Vec3) -> f32 {
    let c = Vec4::new(-0.2, 0.7, 0.0, -0.15);
    let mut q = Vec4::new(p.x, p.y, p.z, 0.0);
    let mut dr = 1.0_f32;
    let mut r = q.length();
    for _ in 0..15 {
        r = q.length();
        if r > 4.0 { break; }
        dr = 2.0 * r * dr;
        let v = Vec3::new(q.y, q.z, q.w);
        q = Vec4::new(q.x * q.x - v.length_squared(), 2.0 * q.x * q.y, 2.0 * q.x * q.z, 2.0 * q.x * q.w) + c;
    }
    (0.5 * r.max(1e-8).ln() * r / dr.max(1e-8)).max(0.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn distances_are_finite() { for kind in [Kind::Mandelbulb, Kind::Menger, Kind::Julia] { let f = Fractal::new(kind, Material::lambert(Vec3::ONE), MarchSettings::default()); for p in [Vec3::ZERO, Vec3::splat(0.4), Vec3::splat(4.0)] { assert!(f.distance(p).is_finite()); } } }
    #[test] fn menger_has_outer_surface() { assert!(menger(Vec3::splat(4.0)) > 1.0); }
    #[test] fn far_ray_misses() { let f = Fractal::new(Kind::Mandelbulb, Material::lambert(Vec3::ONE), MarchSettings::default()); assert!(f.march(&Ray::new(Vec3::new(10.0,0.0,4.0), Vec3::Z),0.0,18.0).is_none()); }
}
