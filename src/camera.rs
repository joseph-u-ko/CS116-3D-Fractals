// Camera for the ray tracer.
//
// Convention: (s, t) are normalized view-plane coordinates in [0, 1].
//   s: 0 = left edge,   1 = right edge
//   t: 0 = bottom edge, 1 = top edge
// The view plane sits 1 unit in front of the eye, so its half-height is
// tan(fov_y / 2) and its half-width is aspect * half-height.

use crate::ray::Ray;
use glam::Vec3;

pub struct Camera {
    eye: Vec3,
    // Orthonormal camera basis: u = right, v = up, w = backward (eye - target)
    u: Vec3,
    v: Vec3,
    w: Vec3,
    half_w: f32,
    half_h: f32,
}

impl Camera {
    /// Creates a camera.
    /// - `eye`: camera position
    /// - `target`: point the camera looks at
    /// - `up`: approximate world "up" direction (e.g. Vec3::Y)
    /// - `fov_y_deg`: vertical field of view in degrees
    /// - `aspect`: width / height of the image
    pub fn new(eye: Vec3, target: Vec3, up: Vec3, fov_y_deg: f32, aspect: f32) -> Self {
        let w = (eye - target).normalize();
        let u = up.cross(w).normalize();
        let v = w.cross(u);

        let half_h = (fov_y_deg.to_radians() * 0.5).tan();
        let half_w = aspect * half_h;

        Self { eye, u, v, w, half_w, half_h }
    }

    pub fn eye(&self) -> Vec3 {
        self.eye
    }

    /// Returns the camera ray through normalized view-plane coordinate (s, t).
    /// The returned direction is normalized.
    pub fn get_ray(&self, s: f32, t: f32) -> Ray {
        let x = (2.0 * s - 1.0) * self.half_w;
        let y = (2.0 * t - 1.0) * self.half_h;
        let dir = (x * self.u + y * self.v - self.w).normalize();
        Ray::new(self.eye, dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec3_near(actual: Vec3, expected: Vec3, epsilon: f32) {
        assert!(
            (actual - expected).length() < epsilon,
            "Expected {:?}, got {:?}",
            expected,
            actual
        );
    }

    #[test]
    fn test_basis_is_orthonormal() {
        let cam = Camera::new(Vec3::new(3.0, 2.0, 5.0), Vec3::new(0.0, 1.0, 0.0), Vec3::Y, 60.0, 1.5);
        assert!((cam.u.length() - 1.0).abs() < 1e-5);
        assert!((cam.v.length() - 1.0).abs() < 1e-5);
        assert!((cam.w.length() - 1.0).abs() < 1e-5);
        assert!(cam.u.dot(cam.v).abs() < 1e-5);
        assert!(cam.u.dot(cam.w).abs() < 1e-5);
        assert!(cam.v.dot(cam.w).abs() < 1e-5);
    }

    #[test]
    fn test_center_ray_points_at_target() {
        let eye = Vec3::new(0.0, 0.0, 5.0);
        let cam = Camera::new(eye, Vec3::ZERO, Vec3::Y, 90.0, 1.0);
        let ray = cam.get_ray(0.5, 0.5);
        assert_vec3_near(ray.get_o(), eye, 1e-5);
        assert_vec3_near(ray.get_d(), -Vec3::Z, 1e-5);
    }

    // Eye at origin looking down -Z, 90 degree fov, square aspect:
    // the view plane at distance 1 spans x,y in [-1, 1].
    #[test]
    fn test_corner_rays_square() {
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 90.0, 1.0);

        let corners = [
            (0.0, 0.0, Vec3::new(-1.0, -1.0, -1.0)), // bottom-left
            (1.0, 0.0, Vec3::new(1.0, -1.0, -1.0)),  // bottom-right
            (0.0, 1.0, Vec3::new(-1.0, 1.0, -1.0)),  // top-left
            (1.0, 1.0, Vec3::new(1.0, 1.0, -1.0)),   // top-right
        ];
        for (s, t, expected) in corners {
            let ray = cam.get_ray(s, t);
            assert_vec3_near(ray.get_o(), Vec3::ZERO, 1e-5);
            assert_vec3_near(ray.get_d(), expected.normalize(), 1e-5);
        }
    }

    // Aspect ratio 2:1 -> the view plane is twice as wide as it is tall.
    #[test]
    fn test_corner_rays_wide_aspect() {
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 90.0, 2.0);
        assert_vec3_near(cam.get_ray(1.0, 1.0).get_d(), Vec3::new(2.0, 1.0, -1.0).normalize(), 1e-5);
        assert_vec3_near(cam.get_ray(0.0, 0.0).get_d(), Vec3::new(-2.0, -1.0, -1.0).normalize(), 1e-5);
    }

    // Field of view of 60 degrees: half-height of the plane is tan(30 deg).
    #[test]
    fn test_fov_60() {
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 60.0, 1.0);
        let h = 30.0_f32.to_radians().tan();
        assert_vec3_near(cam.get_ray(0.5, 1.0).get_d(), Vec3::new(0.0, h, -1.0).normalize(), 1e-5);
    }

    // Camera on the +X axis looking at the origin: "right" becomes -Z.
    #[test]
    fn test_camera_off_axis() {
        let eye = Vec3::new(5.0, 0.0, 0.0);
        let cam = Camera::new(eye, Vec3::ZERO, Vec3::Y, 90.0, 1.0);
        assert_vec3_near(cam.get_ray(0.5, 0.5).get_d(), -Vec3::X, 1e-5);
        // top-right corner: -w + u + v = (-1,0,0) + (0,0,-1) + (0,1,0)
        assert_vec3_near(
            cam.get_ray(1.0, 1.0).get_d(),
            Vec3::new(-1.0, 1.0, -1.0).normalize(),
            1e-5,
        );
        assert_vec3_near(cam.get_ray(1.0, 1.0).get_o(), eye, 1e-5);
    }
}