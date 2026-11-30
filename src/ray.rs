/* Documentation of resources used for Project 01: Rays:

For Step 2.)
2a.) Defining the constructor: https://doc.rust-lang.org/stable/book/ch05-03-method-syntax.html
2b.) Making Ray struct visible to main.rs: https://doc.rust-lang.org/rust-by-example/mod/visibility.html
*/

// Dependencies go here
use glam::{Mat4, Vec3};
use std::fmt;

// Constructing a Ray based on the parametric form of a line: p(t) = o + t*d
pub struct Ray {
    o: Vec3, // origin point represented as a 3D vector from (0, 0, 0) to (x, y, z)
    d: Vec3, // direction vector for a 3D space: <dx, dy, dz>
    // t is a scalar parameter that determines the distance of the ray [used as a parameter in the evaluate() method]
}
impl Ray {
    // Constructor
    pub fn new(origin: Vec3, dirv: Vec3) -> Self {
        Self {
            o: origin,
            d: dirv,
        }
    }
    
    // Accessor methods
    pub fn get_o(&self) -> Vec3 {
        self.o
    }
    pub fn get_d(&self) -> Vec3 {
        self.d
    }

    // Evaluates a point of the ray given floating point value t [a scalar parameter].
    // (t = 0.0 -> o; t = 1.0 -> o + t; t < 0.0 -> behind o)
    // Uses the parametric form of a line, p(t) = o + t*d, to solve for p(t).
    pub fn evaluate(&self, t: f32) -> Vec3 {
        let result: Vec3 = self.o + (t * self.d);
        println!("Evaluating p(t) with t={}...", t);
        println!("p({0})={1}", t, result);
        result // return resulting point of the parametric line
    }

    // Translates the ray with a 4x4 matrix
    // Parameter:
    // v: the given 3D vector for the translation matrix
    pub fn translate(&mut self, v: Vec3) {
        let t = Mat4::from_translation(v); // Translation matrix
        println!("Translating the ray with the given 4x4 matrix...");
        let p = t.transform_point3(self.o); // Performs translation on origin point
        self.o = p; 
        println!("Translation was successful: The origin point of the ray is now at {}.", self.o);
    }
    
    // Rotates the ray with a 4x4 matrix
    // Parameters:
    // theta: the given radians for the rotation matrix
    // axis: the axis that the ray should rotate around (x = x-axis, y = y-axis, z = z-axis)
    pub fn rotate(&mut self, theta: f32, axis: char) {
        let mut r: Mat4;

        // Note: I set r here to this if-block to avoid dealing with out-of-scope issues.
        let r = if axis == 'x' {
                Mat4::from_rotation_x(theta) // Rotation matrix for x
            }
            else if axis == 'y' {
                Mat4::from_rotation_y(theta) // Rotation matrix for y
            }
            else if axis == 'z' {
                Mat4::from_rotation_z(theta) // Rotation matrix for z
            }
            else {
                println!("Invalid input: Axis must be x, y, or z.");
                return // safely exits the method
        };

        println!("Rotating the ray about the {}-axis with the given 4x4 matrix...", axis);
        let p = r.transform_point3(self.o); // Performs rotation on origin point
        let new_d = r.transform_vector3(self.d); // Performs rotation on direction vector
        self.o = p;
        self.d = new_d;
        println!("Rotation about {0}-axis was successful: The origin point of the ray is now at {1} and the direction vector is now {2}.", axis, self.o, self.d);
    }

    // Scales the ray with a 4x4 matrix
    // Parameter:
    // v: the given 3D vector for the scaling matrix
    pub fn scaling(&mut self, v: Vec3) {
        let s = Mat4::from_scale(v); // Scaling matrix
        println!("Scaling the ray with the given 4x4 matrix...");
        let new_d = s.transform_vector3(self.d); // Performs scaling on scaling vector
        self.d = new_d;
        println!("Scaling was successful: The direction vector is now {}.", self.d);
    }
}

// Implementing a fmt::Display for Ray (printing origin and direction) for debugging
// Note: This Display trait allows you to call .to_string() on a Ray instance.
impl fmt::Display for Ray {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.o, self.d)
    }
}

// Test module for Ray
#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use std::f32::consts::PI;
    
    // Helper for floating-point comparisons with glam vectors
    fn assert_vec3_near(actual: Vec3, expected: Vec3, epsilon: f32) {
        assert!(
            (actual - expected).length() < epsilon,
            "Expected {:?}, got {:?}",
            expected,
            actual
        );
    }

    // Testing getters and setters for Ray struct
    #[test]
    fn test_ray_creation_and_getters() {
        let origin = Vec3::new(1.0, 2.0, 3.0);
        let direction = Vec3::new(0.0, 1.0, 0.0);
        let ray = Ray::new(origin, direction);

        assert_eq!(ray.get_o(), origin);
        assert_eq!(ray.get_d(), direction);

    }
    
    // Testing translation method for Ray
    #[test]
    fn test_ray_translation() {
        let mut ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let translation = Vec3::new(5.0, -2.0, 3.0);

        ray.translate(translation);

        // Origin should shift, direction should remain unchanged
        assert_vec3_near(ray.get_o(), Vec3::new(5.0, -2.0, 3.0), 1e-5);
        assert_eq!(ray.get_d(), Vec3::Z);
    }

    // Testing if doing a rotation around Z-axis works for Ray
    #[test]
    fn test_ray_rotation_z_axis() {
        let mut ray = Ray::new(Vec3::X, Vec3::Y);

        // Rotate 90 degrees (PI / 2) around Z axis
        ray.rotate(PI / 2.0, 'z');

        // (1,0,0) rotated 90 deg around Z becomes (0,1,0)
        // (0,1,0) rotated 90 deg around Z becomes (-1,0,0)
        assert_vec3_near(ray.get_o(), Vec3::Y, 1e-5);
        assert_vec3_near(ray.get_d(), -Vec3::X, 1e-5);
    }

    // Testing if rotate() method checks for invalid input of axis (not x, y, or z)
    #[test]
    fn test_ray_rotation_invalid_axis() {
        let mut ray = Ray::new(Vec3::ONE, Vec3::Z);
        
        // Passing an invalid axis character should return early without modifying the ray
        ray.rotate(PI, 'w');

        assert_eq!(ray.get_o(), Vec3::ONE);
        assert_eq!(ray.get_d(), Vec3::Z);
    }

    // Testing if scaling works with Ray
    #[test]
    fn test_ray_scaling() {
        let mut ray = Ray::new(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0));
        let scale_factor = Vec3::new(2.0, 0.5, 3.0);

        ray.scaling(scale_factor);

        assert_vec3_near(ray.get_d(), Vec3::new(2.0, 1.0, 9.0), 1e-5);
    }

    // Testing the fmt::Display trait for Ray
    #[test]
    fn test_ray_display_formatting() {
        let ray = Ray::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        let display_string = format!("{}", ray);

        // Uses glam's standard Display formatting for vectors: [x, y, z]
        assert_eq!(display_string, "([1, 0, 0], [0, 1, 0])");
    }
}