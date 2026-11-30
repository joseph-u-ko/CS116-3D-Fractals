// Render loop: fires one camera ray through the center of each pixel and
// colors the pixel using the closest sphere hit (or the background).

use crate::camera::Camera;
use crate::film::Film;
use crate::sphere::Sphere;
use glam::Vec3;

pub fn render(spheres: &[Sphere], camera: &Camera, width: u32, height: u32, background: Vec3) -> Film {
    let mut film = Film::new(width, height);

    for y in 0..height {
        for x in 0..width {
            // Pixel center -> normalized view-plane coordinates.
            // Image y grows downward, but t grows upward, so t is flipped.
            let s = (x as f32 + 0.5) / width as f32;
            let t = 1.0 - (y as f32 + 0.5) / height as f32;
            let ray = camera.get_ray(s, t);

            // Depth sorting: keep only the closest hit along the ray.
            let mut closest_t = f32::INFINITY;
            let mut color = background;
            for sphere in spheres {
                if let Some(hit) = sphere.intersect(&ray, 0.0, closest_t) {
                    closest_t = hit.t;
                    color = sphere.color();
                }
            }

            film.set_pixel(x, y, color);
        }
    }
    film
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const BLUE: Vec3 = Vec3::new(0.0, 0.0, 1.0);
    const BG: Vec3 = Vec3::new(0.1, 0.1, 0.1);

    fn camera() -> Camera {
        Camera::new(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::Y, 45.0, 1.0)
    }

    #[test]
    fn test_background_and_hit() {
        let spheres = [Sphere::new(Vec3::ZERO, 1.0, RED)];
        let film = render(&spheres, &camera(), 21, 21, BG);
        assert_eq!(film.get_pixel(10, 10), RED); // center pixel hits the sphere
        assert_eq!(film.get_pixel(0, 0), BG); // corner misses
    }

    // The nearer sphere must win regardless of the order in the list.
    #[test]
    fn test_depth_sorting() {
        let near = Sphere::new(Vec3::new(0.0, 0.0, 2.0), 1.0, RED);
        let far = Sphere::new(Vec3::new(0.0, 0.0, -2.0), 1.0, BLUE);

        let film_a = render(&[near, far], &camera(), 21, 21, BG);
        assert_eq!(film_a.get_pixel(10, 10), RED);

        let near = Sphere::new(Vec3::new(0.0, 0.0, 2.0), 1.0, RED);
        let far = Sphere::new(Vec3::new(0.0, 0.0, -2.0), 1.0, BLUE);
        let film_b = render(&[far, near], &camera(), 21, 21, BG);
        assert_eq!(film_b.get_pixel(10, 10), RED);
    }
}