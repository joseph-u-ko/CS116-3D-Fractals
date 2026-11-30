// PolyMesh: an indexed triangle mesh implementing the `Shape` trait.
//
// Indexed method:
//   vertices:  unique positions (local space), stored once
//   normals:   unique normals (local space). Each triangle references 3 of
//              them, one per corner, so a vertex can have several normals
//              (hard edge) or share a single one (smooth surface).
//   triangles: 3 vertex indices + 3 normal indices
//
// Like Sphere and Plane, the mesh lives in local space and is placed in the
// world by its `Transform`: the ray is moved into local space, checked against
// the mesh's bounding box (a quick reject), then tested against every triangle
// (linear search), and the resulting normal is moved back to world space with
// the normal matrix.

use crate::hit::HitRecord;
use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{Shape, Transform};
use glam::Vec3;

/// One triangle: indices into the mesh's `vertices` and `normals` arrays.
#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub v: [usize; 3],
    pub n: [usize; 3],
}

impl Triangle {
    /// Ray/triangle intersection (Moller-Trumbore), which yields the
    /// barycentric coordinates directly. `p` are the three vertex positions,
    /// `n` the three vertex normals (all in the same space as `ray`).
    ///
    /// Returns `(t, normal)` where `normal` is the weighted average of the
    /// vertex normals using the barycentric weights (unit length). The ray
    /// direction does not need to be normalized; `t` is in ray-parameter units.
    pub fn hit(p: [Vec3; 3], n: [Vec3; 3], ray: &Ray, t_min: f32, t_max: f32) -> Option<(f32, Vec3)> {
        let (t, u, v) = Self::hit_barycentric(p, ray, t_min, t_max)?;
        Some((t, Self::interpolate_normal(p, n, u, v)))
    }

    /// The intersection test proper: returns `(t, u, v)` where u and v are the
    /// barycentric weights of vertices 1 and 2. It only needs the positions, so
    /// the mesh can run it on every triangle without touching the normals.
    pub fn hit_barycentric(p: [Vec3; 3], ray: &Ray, t_min: f32, t_max: f32) -> Option<(f32, f32, f32)> {
        const EPS: f32 = 1e-8;

        let o = ray.get_o();
        let d = ray.get_d();

        let e1 = p[1] - p[0];
        let e2 = p[2] - p[0];
        let pvec = d.cross(e2);
        let det = e1.dot(pvec);
        if det.abs() < EPS {
            return None; // ray parallel to the triangle's plane
        }
        let inv_det = 1.0 / det;

        let tvec = o - p[0];
        let u = tvec.dot(pvec) * inv_det; // weight of vertex 1
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let qvec = tvec.cross(e1);
        let v = d.dot(qvec) * inv_det; // weight of vertex 2
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let t = e2.dot(qvec) * inv_det;
        if t < t_min || t > t_max {
            return None;
        }
        Some((t, u, v))
    }

    /// Shadow-terminator fix. A smooth-shaded low-poly mesh is really made of
    /// flat facets, and where the surface turns from lit to unlit the shading
    /// normal says "lit" while the facet (and its neighbours) block the shadow
    /// ray, giving a ragged dark band. To avoid it, the hit point handed to the
    /// shader is nudged from the flat facet onto the smooth surface the vertex
    /// normals describe (Phong tessellation): the point is projected onto each
    /// vertex's tangent plane (only if it lies below that plane) and the three
    /// projections are blended with the barycentric weights.
    ///
    /// `p` is the local-space hit point, `a` the triangle's vertex positions,
    /// `n` its vertex normals; returns the displacement to add to `p`. It is
    /// zero for flat triangles, whose points already lie in every tangent plane.
    pub fn smooth_surface_offset(p: Vec3, a: [Vec3; 3], n: [Vec3; 3], u: f32, v: f32) -> Vec3 {
        let w = [1.0 - u - v, u, v];
        let mut shift = Vec3::ZERO;
        for k in 0..3 {
            let below = (p - a[k]).dot(n[k]).min(0.0);
            shift = shift - (w[k] * below) * n[k];
        }
        shift
    }

    /// Weighted average of the vertex normals (weights w0 = 1 - u - v, u, v),
    /// normalized.
    pub fn interpolate_normal(p: [Vec3; 3], n: [Vec3; 3], u: f32, v: f32) -> Vec3 {
        let w = 1.0 - u - v;
        let mut normal = (w * n[0] + u * n[1] + v * n[2]).normalize_or_zero();
        if normal == Vec3::ZERO {
            // Opposing vertex normals cancelled out: fall back to the face normal.
            normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        }
        normal
    }
}

pub struct PolyMesh {
    pub transform: Transform,
    pub material: Material,
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<Triangle>,
    // Local-space axis-aligned bounding box of all vertices, kept up to date by
    // `add_vertex`. `hit` uses it to reject rays that cannot touch the mesh
    // before the (linear) per-triangle search.
    bounds_min: Vec3,
    bounds_max: Vec3,
}

impl PolyMesh {
    /// Creates an empty mesh; fill it with `add_vertex` / `add_normal` /
    /// `add_triangle`, or use one of the hardcoded test meshes below.
    pub fn new(transform: Transform, material: Material) -> Self {
        Self {
            transform,
            material,
            vertices: Vec::new(),
            normals: Vec::new(),
            triangles: Vec::new(),
            bounds_min: Vec3::splat(f32::INFINITY),
            bounds_max: Vec3::splat(f32::NEG_INFINITY),
        }
    }

    pub fn add_vertex(&mut self, p: Vec3) -> usize {
        self.vertices.push(p);
        self.bounds_min = Vec3::new(
            self.bounds_min.x.min(p.x),
            self.bounds_min.y.min(p.y),
            self.bounds_min.z.min(p.z),
        );
        self.bounds_max = Vec3::new(
            self.bounds_max.x.max(p.x),
            self.bounds_max.y.max(p.y),
            self.bounds_max.z.max(p.z),
        );
        self.vertices.len() - 1
    }

    /// Slab test of a local-space ray against the mesh's bounding box over the
    /// ray-parameter range [t_min, t_max]. The box is padded slightly so flat
    /// meshes (zero thickness) and hits exactly on a face are never rejected.
    fn ray_may_hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> bool {
        if self.vertices.is_empty() {
            return false;
        }
        let pad = 1e-4 * (self.bounds_max - self.bounds_min).length().max(1e-6);
        let lo = [self.bounds_min.x - pad, self.bounds_min.y - pad, self.bounds_min.z - pad];
        let hi = [self.bounds_max.x + pad, self.bounds_max.y + pad, self.bounds_max.z + pad];
        let o = ray.get_o();
        let d = ray.get_d();
        let (o, d) = ([o.x, o.y, o.z], [d.x, d.y, d.z]);

        let (mut near, mut far) = (t_min, t_max);
        for a in 0..3 {
            if d[a] == 0.0 {
                if o[a] < lo[a] || o[a] > hi[a] {
                    return false; // parallel to this slab and outside it
                }
            } else {
                let inv = 1.0 / d[a];
                let (t0, t1) = ((lo[a] - o[a]) * inv, (hi[a] - o[a]) * inv);
                near = near.max(t0.min(t1));
                far = far.min(t0.max(t1));
                if near > far {
                    return false;
                }
            }
        }
        true
    }

    /// Adds a normal (normalized on the way in) and returns its index.
    pub fn add_normal(&mut self, n: Vec3) -> usize {
        self.normals.push(n.normalize_or_zero());
        self.normals.len() - 1
    }

    pub fn add_triangle(&mut self, v: [usize; 3], n: [usize; 3]) {
        self.triangles.push(Triangle { v, n });
    }

    /// Flat-shaded triangle: computes the face normal, stores it once and
    /// uses it for all three corners.
    pub fn add_flat_triangle(&mut self, v: [usize; 3]) {
        let (a, b, c) = (self.vertices[v[0]], self.vertices[v[1]], self.vertices[v[2]]);
        let ni = self.add_normal((b - a).cross(c - a));
        self.add_triangle(v, [ni, ni, ni]);
    }

    // ---- iteration over triangles -----------------------------------------

    pub fn triangle_vertices(&self, i: usize) -> [Vec3; 3] {
        let t = &self.triangles[i];
        [self.vertices[t.v[0]], self.vertices[t.v[1]], self.vertices[t.v[2]]]
    }

    pub fn triangle_normals(&self, i: usize) -> [Vec3; 3] {
        let t = &self.triangles[i];
        [self.normals[t.n[0]], self.normals[t.n[1]], self.normals[t.n[2]]]
    }

    /// Iterates all triangles, yielding (3 vertex positions, 3 vertex normals).
    pub fn iter_triangles(&self) -> impl Iterator<Item = ([Vec3; 3], [Vec3; 3])> + '_ {
        (0..self.triangles.len()).map(move |i| (self.triangle_vertices(i), self.triangle_normals(i)))
    }

    // ---- hardcoded test meshes ---------------------------------------------

    /// Square pyramid with its base on y = 0 (corners at +-1) and apex at
    /// (0, 1, 0). Every face has its own normal, so the edges are hard; the
    /// apex vertex is referenced with four different normals.
    pub fn pyramid(transform: Transform, material: Material) -> Self {
        let mut m = Self::new(transform, material);
        let v0 = m.add_vertex(Vec3::new(-1.0, 0.0, -1.0));
        let v1 = m.add_vertex(Vec3::new(1.0, 0.0, -1.0));
        let v2 = m.add_vertex(Vec3::new(1.0, 0.0, 1.0));
        let v3 = m.add_vertex(Vec3::new(-1.0, 0.0, 1.0));
        let v4 = m.add_vertex(Vec3::new(0.0, 1.0, 0.0));

        // Counter-clockwise seen from outside, so the face normals point out.
        m.add_flat_triangle([v1, v0, v4]); // -z side
        m.add_flat_triangle([v2, v1, v4]); // +x side
        m.add_flat_triangle([v3, v2, v4]); // +z side
        m.add_flat_triangle([v0, v3, v4]); // -x side
        m.add_flat_triangle([v0, v1, v2]); // base (faces down)
        m.add_flat_triangle([v0, v2, v3]); // base (faces down)
        m
    }

    /// A curved strip of connected triangles (an arch about 1.6 wide in x and
    /// 1 deep in z, its top at y = 0).
    ///
    /// `smooth = true`:  vertices are shared and each arc position has ONE
    ///                   normal, so interpolation makes it look curved.
    /// `smooth = false`: the same geometry with a face normal per triangle,
    ///                   so every facet is visible (hard edges).
    pub fn curved_strip(transform: Transform, material: Material, smooth: bool) -> Self {
        let mut m = Self::new(transform, material);
        let segments = 6usize;
        let arc = std::f32::consts::PI * 0.6; // total bend angle
        let radius = 2.0_f32;
        let width = 1.0_f32;

        // Two vertices per arc position (z = 0 and z = width), and for the
        // smooth version one outward-pointing normal per arc position.
        for i in 0..=segments {
            let a = -arc / 2.0 + arc * (i as f32 / segments as f32);
            let (s, c) = a.sin_cos();
            let pos = Vec3::new(radius * s, radius * c - radius, 0.0);
            m.add_vertex(pos);
            m.add_vertex(pos + Vec3::new(0.0, 0.0, width));
            if smooth {
                m.add_normal(Vec3::new(s, c, 0.0));
            }
        }

        for i in 0..segments {
            let (a0, b0) = (2 * i, 2 * i + 1);
            let (a1, b1) = (2 * i + 2, 2 * i + 3);
            // Wound counter-clockwise seen from above (outside of the arch).
            if smooth {
                let (n0, n1) = (i, i + 1);
                m.add_triangle([a0, b0, a1], [n0, n0, n1]);
                m.add_triangle([b0, b1, a1], [n0, n1, n1]);
            } else {
                m.add_flat_triangle([a0, b0, a1]);
                m.add_flat_triangle([b0, b1, a1]);
            }
        }
        m
    }
}

impl Shape for PolyMesh {
    /// Intersects the whole mesh by linear search, calling `Triangle::hit` on
    /// every triangle and keeping the closest hit in [t_min, t_max].
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        // Local-space ray. The transform is affine, so the ray parameter t is
        // the same in local and world space (Sphere relies on this too).
        let local_ray = self.transform.transform_ray(ray);

        // Cheap reject: skip the per-triangle search if the ray misses the box.
        if !self.ray_may_hit(&local_ray, t_min, t_max) {
            return None;
        }

        // Linear search: run the per-triangle test on every triangle, keeping
        // the closest. Normals are only fetched/interpolated once, for the winner.
        let mut closest = t_max;
        let mut best: Option<(usize, f32, f32, f32)> = None;
        for (i, tri) in self.triangles.iter().enumerate() {
            let p = [self.vertices[tri.v[0]], self.vertices[tri.v[1]], self.vertices[tri.v[2]]];
            if let Some((t, u, v)) = Triangle::hit_barycentric(p, &local_ray, t_min, closest) {
                closest = t;
                best = Some((i, t, u, v));
            }
        }

        let (i, t, u, v) = best?;
        let (tri_p, tri_n) = (self.triangle_vertices(i), self.triangle_normals(i));
        let local_normal = Triangle::interpolate_normal(tri_p, tri_n, u, v);

        // Hit point for shading/shadow rays: nudged onto the smooth surface
        // (see `smooth_surface_offset`); the distance t stays that of the facet.
        let local_point = local_ray.get_o() + t * local_ray.get_d();
        let offset = Triangle::smooth_surface_offset(local_point, tri_p, tri_n, u, v);
        let point = ray.get_o() + t * ray.get_d() + self.transform.local_to_world.transform_vector3(offset);
        let mut normal = self.transform.transform_normal(local_normal);
        // Meshes are not closed in general (e.g. the strip): make the normal
        // face the viewer so the back of a surface is still lit correctly.
        if normal.dot(ray.get_d()) > 0.0 {
            normal = -normal;
        }

        Some(HitRecord {
            t,
            point,
            normal,
            material: &self.material,
            uv: None,
        })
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

    fn mat() -> Material {
        Material::lambert(Vec3::ONE)
    }

    #[test]
    fn test_pyramid_face_hit_has_flat_normal() {
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        let ray = Ray::new(Vec3::new(0.0, 0.3, -5.0), Vec3::Z);
        let h = m.hit(&ray, 0.0, f32::INFINITY).expect("should hit");
        assert_vec3_near(h.point, Vec3::new(0.0, 0.3, -0.7), 1e-4);
        assert_vec3_near(h.normal, Vec3::new(0.0, 1.0, -1.0).normalize(), 1e-4);
        assert!((h.t - 4.3).abs() < 1e-4);
    }

    #[test]
    fn test_pyramid_miss() {
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        let ray = Ray::new(Vec3::new(5.0, 0.3, -5.0), Vec3::Z);
        assert!(m.hit(&ray, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn test_closest_triangle_wins() {
        // From above at x = 0.5: the +x face (y = 1 - x) is hit before the base.
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        let ray = Ray::new(Vec3::new(0.5, 5.0, 0.0), -Vec3::Y);
        let h = m.hit(&ray, 0.0, f32::INFINITY).unwrap();
        assert!((h.point.y - 0.5).abs() < 1e-4);
        assert_vec3_near(h.normal, Vec3::new(1.0, 1.0, 0.0).normalize(), 1e-4);
    }

    #[test]
    fn test_t_range_is_respected() {
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        let ray = Ray::new(Vec3::new(0.0, 0.3, -5.0), Vec3::Z);
        assert!(m.hit(&ray, 0.0, 4.0).is_none()); // near face is at t = 4.3
        // Skipping the near face, the ray exits through the far (+z) face at t = 5.7.
        let far = m.hit(&ray, 4.5, f32::INFINITY).expect("far face");
        assert!((far.t - 5.7).abs() < 1e-4);
        assert!(m.hit(&ray, 6.0, f32::INFINITY).is_none());
    }

    #[test]
    fn test_interpolates_vertex_normals() {
        let mut m = PolyMesh::new(Transform::identity(), mat());
        let a = m.add_vertex(Vec3::new(0.0, 0.0, 0.0));
        let b = m.add_vertex(Vec3::new(1.0, 0.0, 0.0));
        let c = m.add_vertex(Vec3::new(0.0, 1.0, 0.0));
        let n0 = m.add_normal(Vec3::new(0.0, 0.0, 1.0));
        let n1 = m.add_normal(Vec3::new(1.0, 0.0, 1.0));
        let n2 = m.add_normal(Vec3::new(0.0, 1.0, 1.0));
        m.add_triangle([a, b, c], [n0, n1, n2]);

        // Through the centroid every vertex normal has weight 1/3.
        let centroid = Vec3::new(1.0 / 3.0, 1.0 / 3.0, 0.0);
        let ray = Ray::new(centroid + Vec3::Z * 5.0, -Vec3::Z);
        let h = m.hit(&ray, 0.0, f32::INFINITY).unwrap();
        let expected = ((m.normals[n0] + m.normals[n1] + m.normals[n2]) / 3.0).normalize();
        assert_vec3_near(h.normal, expected, 1e-4);

        // Straight above vertex b the normal is exactly b's normal.
        let ray = Ray::new(Vec3::new(0.999, 0.0005, 5.0), -Vec3::Z);
        let h = m.hit(&ray, 0.0, f32::INFINITY).unwrap();
        assert_vec3_near(h.normal, m.normals[n1], 2e-2);
    }

    #[test]
    fn test_iterator_yields_vertices_and_normals() {
        let m = PolyMesh::curved_strip(Transform::identity(), mat(), true);
        assert_eq!(m.iter_triangles().count(), m.triangles.len());
        assert_eq!(m.triangles.len(), 12);
        for (_, n) in m.iter_triangles() {
            for v in n {
                assert!((v.length() - 1.0).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn test_pyramid_apex_has_multiple_normals() {
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        // Vertex 4 (the apex) is used by four side triangles, each with its own normal.
        let mut apex_normals: Vec<usize> = Vec::new();
        for t in &m.triangles {
            for k in 0..3 {
                if t.v[k] == 4 && !apex_normals.contains(&t.n[k]) {
                    apex_normals.push(t.n[k]);
                }
            }
        }
        assert_eq!(apex_normals.len(), 4);
    }

    #[test]
    fn test_smooth_strip_normal_varies_but_flat_strip_does_not() {
        let down = |x: f32| Ray::new(Vec3::new(x, 10.0, 0.5), -Vec3::Y);

        let smooth = PolyMesh::curved_strip(Transform::identity(), mat(), true);
        let n_a = smooth.hit(&down(0.1), 0.0, f32::INFINITY).unwrap().normal;
        let n_b = smooth.hit(&down(0.2), 0.0, f32::INFINITY).unwrap().normal;
        assert!((n_a - n_b).length() > 1e-3, "smooth normals must change inside one facet");

        let flat = PolyMesh::curved_strip(Transform::identity(), mat(), false);
        let n_a = flat.hit(&down(0.1), 0.0, f32::INFINITY).unwrap().normal;
        let n_b = flat.hit(&down(0.2), 0.0, f32::INFINITY).unwrap().normal;
        assert_vec3_near(n_a, n_b, 1e-4); // same facet, same flat normal
    }

    #[test]
    fn test_normals_face_the_viewer() {
        // Looking at the strip from below: the hit normal must still point
        // toward the ray origin (downwards here).
        let m = PolyMesh::curved_strip(Transform::identity(), mat(), true);
        let ray = Ray::new(Vec3::new(0.1, -10.0, 0.5), Vec3::Y);
        let h = m.hit(&ray, 0.0, f32::INFINITY).unwrap();
        assert!(h.normal.dot(ray.get_d()) < 0.0);
    }

    #[test]
    fn test_transform_translation_and_scale() {
        // Pyramid scaled x2 and moved to x = 10: apex at (10, 2, 0).
        let t = Transform::new(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, Vec3::splat(2.0));
        let m = PolyMesh::pyramid(t, mat());
        let ray = Ray::new(Vec3::new(10.0, 10.0, 0.0), -Vec3::Y);
        let h = m.hit(&ray, 0.0, f32::INFINITY).unwrap();
        assert!((h.point.y - 2.0).abs() < 1e-3);

        // Missing where the unmoved pyramid would be.
        let ray = Ray::new(Vec3::new(0.0, 10.0, 0.0), -Vec3::Y);
        assert!(m.hit(&ray, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn test_non_uniform_scale_keeps_normals_perpendicular() {
        // Squash the pyramid in y: the +x face then has normal ~ (h, w) not (1, 1).
        let t = Transform::new(Vec3::ZERO, Vec3::ZERO, Vec3::new(1.0, 0.5, 1.0));
        let m = PolyMesh::pyramid(t, mat());
        let ray = Ray::new(Vec3::new(0.5, 5.0, 0.0), -Vec3::Y);
        let h = m.hit(&ray, 0.0, f32::INFINITY).unwrap();
        // Face plane in world space: y = 0.5 * (1 - x)  ->  normal ~ (0.5, 1, 0)
        assert_vec3_near(h.normal, Vec3::new(0.5, 1.0, 0.0).normalize(), 1e-4);
    }

    #[test]
    fn test_works_through_scene_with_shadow_ray() {
        use crate::scene::Scene;
        let mut scene = Scene::new();
        scene.add_shape(Box::new(PolyMesh::pyramid(Transform::identity(), mat())));
        // A ray from beside the pyramid toward a point behind it is occluded.
        let ray = Ray::new(Vec3::new(-5.0, 0.2, 0.0), Vec3::X);
        assert!(scene.is_occluded(&ray, 10.0));
        let ray = Ray::new(Vec3::new(-5.0, 3.0, 0.0), Vec3::X);
        assert!(!scene.is_occluded(&ray, 10.0));
        assert!(scene.hit(&Ray::new(Vec3::new(0.0, 5.0, 0.0), -Vec3::Y), 0.0, f32::INFINITY).is_some());
    }

    #[test]
    fn test_pyramid_face_normals_point_outward() {
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        let inside = Vec3::new(0.0, 0.3, 0.0);
        for i in 0..m.triangles.len() {
            let p = m.triangle_vertices(i);
            let centre = (p[0] + p[1] + p[2]) / 3.0;
            let n = m.triangle_normals(i)[0];
            assert!(n.dot(centre - inside) > 0.0, "triangle {} faces inward", i);
        }
    }

    #[test]
    fn test_bounding_box_rejects_misses_but_keeps_boundary_hits() {
        let m = PolyMesh::pyramid(Transform::identity(), mat());
        // Parallel to the xz-plane (d.y == 0) but above the box: miss.
        assert!(m.hit(&Ray::new(Vec3::new(-5.0, 3.0, 0.0), Vec3::X), 0.0, f32::INFINITY).is_none());
        // Pointing away from the box: miss.
        assert!(m.hit(&Ray::new(Vec3::new(0.0, 0.5, 5.0), Vec3::Z), 0.0, f32::INFINITY).is_none());
        // Hit exactly on the box's bottom face (the base at y = 0) from below.
        let h = m.hit(&Ray::new(Vec3::new(0.2, -5.0, 0.1), Vec3::Y), 0.0, f32::INFINITY).unwrap();
        assert!((h.point.y).abs() < 1e-4);
        // Empty mesh never hits.
        let empty = PolyMesh::new(Transform::identity(), mat());
        assert!(empty.hit(&Ray::new(Vec3::ZERO, Vec3::X), 0.0, f32::INFINITY).is_none());
    }

    // ---- shadow-terminator fix ------------------------------------------------

    /// Low-poly UV sphere (radius 1) with smooth vertex normals = positions.
    fn uv_sphere(rings: usize, segs: usize) -> PolyMesh {
        let mut m = PolyMesh::new(Transform::identity(), mat());
        for i in 0..=rings {
            let theta = std::f32::consts::PI * i as f32 / rings as f32;
            for j in 0..segs {
                let phi = 2.0 * std::f32::consts::PI * j as f32 / segs as f32;
                let p = Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin());
                m.add_vertex(p);
                m.add_normal(p);
            }
        }
        for i in 0..rings {
            for j in 0..segs {
                let a = i * segs + j;
                let b = i * segs + (j + 1) % segs;
                let c = (i + 1) * segs + j;
                let d = (i + 1) * segs + (j + 1) % segs;
                m.add_triangle([a, b, c], [a, b, c]);
                m.add_triangle([b, d, c], [b, d, c]);
            }
        }
        m
    }

    #[test]
    fn test_smooth_surface_offset_is_zero_for_flat_and_outward_for_curved() {
        // Flat triangle: all normals equal the face normal, so no shift.
        let a = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let flat = [Vec3::Z; 3];
        let p = Vec3::new(0.3, 0.3, 0.0);
        assert_vec3_near(Triangle::smooth_surface_offset(p, a, flat, 0.3, 0.3), Vec3::ZERO, 1e-6);

        // Octant of a unit sphere: the facet centroid (|p| = 0.577) is pushed
        // out along the normal to |p| ~ 0.96, close to the true sphere.
        let a = [Vec3::X, Vec3::Y, Vec3::Z];
        let c = Vec3::splat(1.0 / 3.0);
        let off = Triangle::smooth_surface_offset(c, a, a, 1.0 / 3.0, 1.0 / 3.0);
        let moved = c + off;
        assert!(moved.length() > 0.94 && moved.length() < 1.0, "{}", moved.length());
        assert_vec3_near(moved.normalize(), Vec3::splat(1.0).normalize(), 1e-4);
    }

    #[test]
    fn test_hit_point_stays_close_to_the_facet_hit() {
        // The reported point is only nudged, never moved far from the facet.
        let m = uv_sphere(8, 12);
        let r = Ray::new(Vec3::new(0.2, 0.1, 5.0), -Vec3::Z);
        let h = m.hit(&r, 0.0, f32::INFINITY).unwrap();
        let facet_point = r.get_o() + h.t * r.get_d();
        let moved = (h.point - facet_point).length();
        assert!(moved > 1e-4 && moved < 0.2, "moved {}", moved);
    }

    #[test]
    fn test_convex_smooth_mesh_does_not_shadow_itself() {
        // A convex object cannot shadow itself. Every point whose smooth
        // normal faces the light must therefore have an unblocked shadow ray,
        // cast the way `shade_pixel` casts it (origin lifted 1e-3 along the normal).
        let m = uv_sphere(10, 14);
        let light = Vec3::new(15.0, 40.0, 25.0);
        let (mut lit, mut blocked) = (0, 0);
        for iy in -19..=19 {
            for ix in -19..=19 {
                let (x, y) = (ix as f32 * 0.05, iy as f32 * 0.05);
                let eye_ray = Ray::new(Vec3::new(x, y, 10.0), -Vec3::Z);
                let Some(h) = m.hit(&eye_ray, 0.0, f32::INFINITY) else { continue };
                let to_light = light - h.point;
                let dist = to_light.length();
                let l = to_light / dist;
                if h.normal.dot(l) < 0.02 {
                    continue; // unlit by its own (smooth) normal: shading ignores it
                }
                lit += 1;
                let shadow = Ray::new(h.point + h.normal * 1e-3, l);
                if m.hit(&shadow, 1e-3, dist - 1e-3).is_some() {
                    blocked += 1;
                }
            }
        }
        assert!(lit > 300, "only {} lit samples", lit);
        assert_eq!(blocked, 0, "{} of {} lit points were shadowed by their own mesh", blocked, lit);
    }
}
