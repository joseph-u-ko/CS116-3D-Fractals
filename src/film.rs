// Film: a width x height buffer of RGB colors (each channel in [0, 1]).
// Pixel (0, 0) is the top-left corner of the image.

use glam::Vec3;
use image::{Rgb, RgbImage};
use std::path::Path;

pub struct Film {
    width: u32,
    height: u32,
    pixels: Vec<Vec3>,
}

impl Film {
    /// Creates a black film of the given size.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![Vec3::ZERO; (width * height) as usize],
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    fn index(&self, x: u32, y: u32) -> usize {
        assert!(
            x < self.width && y < self.height,
            "Pixel ({}, {}) is out of bounds for a {}x{} film",
            x,
            y,
            self.width,
            self.height
        );
        (y * self.width + x) as usize
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: Vec3) {
        let i = self.index(x, y);
        self.pixels[i] = color;
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Vec3 {
        self.pixels[self.index(x, y)]
    }

    /// Writes the film to a PNG file. Colors are clamped to [0, 1].
    pub fn save_png<P: AsRef<Path>>(&self, path: P) -> Result<(), image::ImageError> {
        let mut img = RgbImage::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                let c = self.get_pixel(x, y).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
                img.put_pixel(x, y, Rgb([c.x.round() as u8, c.y.round() as u8, c.z.round() as u8]));
            }
        }
        img.save(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_is_black() {
        let film = Film::new(4, 3);
        assert_eq!(film.get_pixel(3, 2), Vec3::ZERO);
    }

    #[test]
    fn test_set_and_get_pixel() {
        let mut film = Film::new(4, 3);
        film.set_pixel(1, 2, Vec3::new(0.25, 0.5, 0.75));
        assert_eq!(film.get_pixel(1, 2), Vec3::new(0.25, 0.5, 0.75));
        assert_eq!(film.get_pixel(0, 0), Vec3::ZERO);
    }

    #[test]
    #[should_panic]
    fn test_out_of_bounds_panics() {
        let film = Film::new(4, 3);
        film.get_pixel(4, 0);
    }

    // Sets pixels, writes a PNG, reads it back and checks the contents.
    #[test]
    fn test_save_png_roundtrip() {
        let mut film = Film::new(4, 3);
        film.set_pixel(0, 0, Vec3::new(1.0, 0.0, 0.0)); // red, top-left
        film.set_pixel(3, 0, Vec3::new(0.0, 1.0, 0.0)); // green, top-right
        film.set_pixel(0, 2, Vec3::new(0.0, 0.0, 1.0)); // blue, bottom-left
        film.set_pixel(3, 2, Vec3::new(2.0, -1.0, 1.0)); // out of range -> clamped to (255, 0, 255)

        let mut path = std::env::temp_dir();
        path.push("film_test_output.png");
        film.save_png(&path).expect("failed to write PNG");

        let img = image::open(&path).expect("failed to read PNG back").to_rgb8();
        assert_eq!(img.width(), 4);
        assert_eq!(img.height(), 3);
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(img.get_pixel(3, 0).0, [0, 255, 0]);
        assert_eq!(img.get_pixel(0, 2).0, [0, 0, 255]);
        assert_eq!(img.get_pixel(3, 2).0, [255, 0, 255]);
        assert_eq!(img.get_pixel(1, 1).0, [0, 0, 0]);

        let _ = std::fs::remove_file(&path);
    }
}