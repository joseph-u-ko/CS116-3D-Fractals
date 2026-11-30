// Simplified Wavefront .obj reader.
//
// Supported lines:
//   v  x y z            vertex position   (an optional 4th "w" value is ignored)
//   vn x y z            vertex normal
//   f  a b c [d ...]    face; each corner is one of
//                         v        vertex only
//                         v//vn    vertex + normal
//                         v/vt/vn  vertex + texture + normal (vt is ignored)
//                         v/vt     vertex + texture           (vt is ignored)
// Indices are 1-based; negative indices count back from the most recently
// defined element, as the format specifies. Everything else (vt, o, g, s,
// usemtl, mtllib, comments) is ignored.
//
// Triangles are the native case. Faces with more than 3 corners (quads and
// larger polygons, which real models such as the office chair contain) are
// split into a triangle fan around their first corner: (0,1,2), (0,2,3), ...
// That is correct for convex planar polygons, which is what quads and the
// round caps in typical models are. Faces with fewer than 3 corners are an
// error. If a face has no normals, each of its triangles gets its flat face
// normal; a face with normals on only some corners is an error.
//
// The indexed layout of PolyMesh matches OBJ directly: the file's `v` list
// becomes `mesh.vertices` and its `vn` list becomes `mesh.normals`, and each
// face just records the indices.

use crate::material::Material;
use crate::polymesh::PolyMesh;
use crate::shape::Transform;
use glam::Vec3;
use std::collections::HashMap;
use std::path::Path;

/// Reads an .obj file from disk into a PolyMesh.
pub fn load_obj<P: AsRef<Path>>(
    path: P,
    transform: Transform,
    material: Material,
) -> Result<PolyMesh, String> {
    let path = path.as_ref();
    let src = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    parse_obj(&src, transform, material).map_err(|e| format!("{}: {}", path.display(), e))
}

/// Parses .obj text into a PolyMesh. Errors mention the 1-based line number.
pub fn parse_obj(src: &str, transform: Transform, material: Material) -> Result<PolyMesh, String> {
    let mut mesh = PolyMesh::new(transform, material);

    for (i, raw) in src.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        let mut tok = line.split_whitespace();
        let Some(kind) = tok.next() else { continue };

        match kind {
            "v" => {
                let p = parse_vec3(tok, line_no, "v")?;
                mesh.add_vertex(p);
            }
            "vn" => {
                let n = parse_vec3(tok, line_no, "vn")?;
                mesh.add_normal(n);
            }
            "f" => {
                let tris = parse_face(tok, line_no, mesh.vertices.len(), mesh.normals.len())?;
                for tri in tris {
                    match tri.n {
                        Some(n) => mesh.add_triangle(tri.v, n),
                        None => mesh.add_flat_triangle(tri.v),
                    }
                }
            }
            _ => {} // vt, o, g, s, usemtl, mtllib, ... are ignored
        }
    }

    if mesh.triangles.is_empty() {
        return Err("file contains no triangles".to_string());
    }
    Ok(mesh)
}

/// One triangle of a (fan-triangulated) face, with 0-based indices into the
/// file's global vertex / normal lists. `n` is `None` when the face has no normals.
struct FaceTri {
    v: [usize; 3],
    n: Option<[usize; 3]>,
}

/// Parses the corners of an `f` line into triangles. `n_verts` / `n_normals` are
/// how many `v` / `vn` lines have been read so far (they bound valid indices and
/// anchor negative ones).
fn parse_face<'a>(
    tok: impl Iterator<Item = &'a str>,
    line_no: usize,
    n_verts: usize,
    n_normals: usize,
) -> Result<Vec<FaceTri>, String> {
    let corners: Vec<&str> = tok.collect();
    if corners.len() < 3 {
        return Err(format!(
            "line {}: a face needs at least 3 vertices, found {}",
            line_no,
            corners.len()
        ));
    }

    // Resolve every corner to 0-based (vertex, optional normal) indices.
    let mut vs: Vec<usize> = Vec::with_capacity(corners.len());
    let mut ns: Vec<Option<usize>> = Vec::with_capacity(corners.len());
    for corner in &corners {
        let (vi, ni) = parse_corner(corner, line_no)?;
        vs.push(resolve(vi, n_verts, line_no, "vertex")?);
        ns.push(match ni {
            Some(x) => Some(resolve(x, n_normals, line_no, "normal")?),
            None => None,
        });
    }

    let with_normals = ns.iter().filter(|n| n.is_some()).count();
    if with_normals != 0 && with_normals != ns.len() {
        return Err(format!(
            "line {}: face has normals on some corners but not all",
            line_no
        ));
    }

    // Triangle fan around corner 0 (a plain triangle is the k = 1 case).
    let mut tris = Vec::with_capacity(vs.len() - 2);
    for k in 1..vs.len() - 1 {
        let n = match (ns[0], ns[k], ns[k + 1]) {
            (Some(a), Some(b), Some(c)) => Some([a, b, c]),
            _ => None,
        };
        tris.push(FaceTri { v: [vs[0], vs[k], vs[k + 1]], n });
    }
    Ok(tris)
}

/// Reads an .obj file that holds several named objects (`o name` lines) into one
/// PolyMesh per object. `make` is called once per object name and returns the
/// Transform and Material for that object's mesh (the .obj's own materials are
/// not read), so each object can be given a different look.
///
/// Indices in an .obj are global across the whole file, so each object's
/// vertices and normals are copied into its own mesh and its triangles are
/// re-indexed to match. Faces that appear before any `o` line go to an object
/// named "". Objects that end up with no triangles (e.g. only `l` lines) are
/// left out.
pub fn load_obj_objects<P: AsRef<Path>>(
    path: P,
    make: impl FnMut(&str) -> (Transform, Material),
) -> Result<Vec<(String, PolyMesh)>, String> {
    let path = path.as_ref();
    let src = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    parse_obj_objects(&src, make).map_err(|e| format!("{}: {}", path.display(), e))
}

/// Parses .obj text into one PolyMesh per `o` object; see `load_obj_objects`.
pub fn parse_obj_objects(
    src: &str,
    mut make: impl FnMut(&str) -> (Transform, Material),
) -> Result<Vec<(String, PolyMesh)>, String> {
    struct Group {
        name: String,
        mesh: PolyMesh,
        vmap: HashMap<usize, usize>, // file vertex index -> this mesh's index
        nmap: HashMap<usize, usize>, // file normal index -> this mesh's index
    }
    fn new_group(name: &str, make: &mut impl FnMut(&str) -> (Transform, Material)) -> Group {
        let (transform, material) = make(name);
        Group {
            name: name.to_string(),
            mesh: PolyMesh::new(transform, material),
            vmap: HashMap::new(),
            nmap: HashMap::new(),
        }
    }

    let mut verts: Vec<Vec3> = Vec::new();
    let mut norms: Vec<Vec3> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();

    for (i, raw) in src.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        let mut tok = line.split_whitespace();
        let Some(kind) = tok.next() else { continue };

        match kind {
            "v" => verts.push(parse_vec3(tok, line_no, "v")?),
            "vn" => norms.push(parse_vec3(tok, line_no, "vn")?),
            "o" => {
                let name = tok.collect::<Vec<_>>().join(" ");
                groups.push(new_group(&name, &mut make));
            }
            "f" => {
                let tris = parse_face(tok, line_no, verts.len(), norms.len())?;
                if groups.is_empty() {
                    groups.push(new_group("", &mut make));
                }
                // Split the borrow so the three fields can be used side by side.
                let Group { mesh, vmap, nmap, .. } = groups.last_mut().unwrap();
                for tri in tris {
                    let mut v = [0usize; 3];
                    for k in 0..3 {
                        let g = tri.v[k];
                        v[k] = *vmap.entry(g).or_insert_with(|| mesh.add_vertex(verts[g]));
                    }
                    match tri.n {
                        Some(ng) => {
                            let mut n = [0usize; 3];
                            for k in 0..3 {
                                let g = ng[k];
                                n[k] = *nmap.entry(g).or_insert_with(|| mesh.add_normal(norms[g]));
                            }
                            mesh.add_triangle(v, n);
                        }
                        None => mesh.add_flat_triangle(v),
                    }
                }
            }
            _ => {} // vt, g, s, usemtl, mtllib, l, ... are ignored
        }
    }

    let objects: Vec<(String, PolyMesh)> = groups
        .into_iter()
        .filter(|g| !g.mesh.triangles.is_empty())
        .map(|g| (g.name, g.mesh))
        .collect();
    if objects.is_empty() {
        return Err("file contains no triangles".to_string());
    }
    Ok(objects)
}

fn parse_vec3<'a>(
    mut tok: impl Iterator<Item = &'a str>,
    line_no: usize,
    what: &str,
) -> Result<Vec3, String> {
    let mut c = [0.0f32; 3];
    for slot in c.iter_mut() {
        let s = tok
            .next()
            .ok_or_else(|| format!("line {}: '{}' needs 3 numbers", line_no, what))?;
        *slot = s
            .parse::<f32>()
            .map_err(|_| format!("line {}: bad number '{}'", line_no, s))?;
    }
    Ok(Vec3::new(c[0], c[1], c[2]))
}

/// Parses one face corner ("v", "v/vt", "v//vn", "v/vt/vn") into
/// (vertex index, optional normal index), still in OBJ's 1-based/negative form.
fn parse_corner(s: &str, line_no: usize) -> Result<(i64, Option<i64>), String> {
    let mut parts = s.split('/');
    let idx = |p: &str| -> Result<i64, String> {
        p.parse::<i64>()
            .map_err(|_| format!("line {}: bad face index '{}'", line_no, p))
    };

    let v = idx(parts.next().unwrap_or(""))?;
    let _vt = parts.next(); // texture coordinate: ignored
    let vn = match parts.next() {
        Some(p) if !p.is_empty() => Some(idx(p)?),
        _ => None,
    };
    if parts.next().is_some() {
        return Err(format!("line {}: too many '/' in '{}'", line_no, s));
    }
    Ok((v, vn))
}

/// Converts an OBJ index (1-based, or negative = relative to the end) into a
/// 0-based index, checking it against the number of elements defined so far.
fn resolve(i: i64, count: usize, line_no: usize, what: &str) -> Result<usize, String> {
    let zero_based = if i > 0 {
        i - 1
    } else if i < 0 {
        count as i64 + i
    } else {
        -1
    };
    if zero_based < 0 || zero_based >= count as i64 {
        return Err(format!(
            "line {}: {} index {} is out of range ({} defined)",
            line_no, what, i, count
        ));
    }
    Ok(zero_based as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    fn mat() -> Material {
        Material::lambert(Vec3::ONE)
    }

    fn parse(src: &str) -> Result<PolyMesh, String> {
        parse_obj(src, Transform::identity(), mat())
    }

    fn assert_vec3_near(actual: Vec3, expected: Vec3, epsilon: f32) {
        assert!(
            (actual - expected).length() < epsilon,
            "Expected {:?}, got {:?}",
            expected,
            actual
        );
    }

    const TRI_WITH_NORMALS: &str = "\
# one triangle with per-vertex normals
v 0 0 0
v 1 0 0
v 0 1 0
vn 0 0 1
vn 1 0 1
vn 0 1 1
f 1//1 2//2 3//3
";

    #[test]
    fn test_vertices_normals_triangles_are_read() {
        let m = parse(TRI_WITH_NORMALS).unwrap();
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.normals.len(), 3);
        assert_eq!(m.triangles.len(), 1);
        assert_eq!(m.triangles[0].v, [0, 1, 2]);
        assert_eq!(m.triangles[0].n, [0, 1, 2]);
        assert_vec3_near(m.vertices[1], Vec3::X, 1e-6);
        // vn lines are normalized on the way in
        assert_vec3_near(m.normals[1], Vec3::new(1.0, 0.0, 1.0).normalize(), 1e-6);
    }

    #[test]
    fn test_face_formats_and_ignored_lines() {
        let src = "\
mtllib stuff.mtl
o thing
v 0 0 0 1.0
v 1 0 0
v 0 1 0
vt 0 0
vt 1 0
vt 0 1
vn 0 0 1
usemtl m
s off
f 1/1/1 2/2/1 3/3/1
f 1//1 2//1 3//1
";
        let m = parse(src).unwrap();
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.normals.len(), 1);
        assert_eq!(m.triangles.len(), 2);
        assert_eq!(m.triangles[0].n, [0, 0, 0]);
    }

    #[test]
    fn test_normals_shared_by_several_corners() {
        // One vertex referenced with two different normals (hard edge).
        let src = "\
v 0 0 0
v 1 0 0
v 0 1 0
v 0 0 1
vn 0 0 1
vn 0 1 0
f 1//1 2//1 3//1
f 1//2 4//2 2//2
";
        let m = parse(src).unwrap();
        assert_eq!(m.triangles[0].n[0], 0);
        assert_eq!(m.triangles[1].n[0], 1);
        assert_eq!(m.triangles[0].v[0], m.triangles[1].v[0]);
    }

    #[test]
    fn test_negative_indices() {
        let src = "\
v 0 0 0
v 1 0 0
v 0 1 0
vn 0 0 1
f -3//-1 -2//-1 -1//-1
";
        let m = parse(src).unwrap();
        assert_eq!(m.triangles[0].v, [0, 1, 2]);
        assert_eq!(m.triangles[0].n, [0, 0, 0]);
    }

    #[test]
    fn test_missing_normals_fall_back_to_flat_normal() {
        let m = parse("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert_eq!(m.normals.len(), 1);
        assert_vec3_near(m.normals[0], Vec3::Z, 1e-6);
        assert_eq!(m.triangles[0].n, [0, 0, 0]);
    }

    #[test]
    fn test_quad_is_split_into_two_triangles_with_its_normals() {
        let src = "\
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
vn 0 0 1
vn 0 0 1
vn 0 0 1
vn 0 0 1
f 1//1 2//2 3//3 4//4
";
        let m = parse(src).unwrap();
        assert_eq!(m.triangles.len(), 2);
        assert_eq!(m.triangles[0].v, [0, 1, 2]);
        assert_eq!(m.triangles[0].n, [0, 1, 2]);
        assert_eq!(m.triangles[1].v, [0, 2, 3]);
        assert_eq!(m.triangles[1].n, [0, 2, 3]);

        // Every point of the unit square is covered by exactly one of the halves.
        for (x, y) in [(0.9, 0.1), (0.1, 0.9), (0.5, 0.5001), (0.2, 0.3)] {
            let r = Ray::new(Vec3::new(x, y, 5.0), -Vec3::Z);
            assert!(m.hit(&r, 0.0, f32::INFINITY).is_some(), "({}, {}) missed", x, y);
        }
        assert!(m.hit(&Ray::new(Vec3::new(1.5, 0.5, 5.0), -Vec3::Z), 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn test_polygon_fan_and_flat_fallback() {
        // A pentagon without normals: 3 triangles, each with its own flat normal.
        let src = "\
v 0 0 0
v 2 0 0
v 3 1 0
v 1 2 0
v -1 1 0
f 1 2 3 4 5
";
        let m = parse(src).unwrap();
        assert_eq!(m.triangles.len(), 3);
        for t in &m.triangles {
            assert_eq!(t.v[0], 0);
        }
        assert_eq!(m.normals.len(), 3);
        for n in &m.normals {
            assert_vec3_near(*n, Vec3::Z, 1e-6);
        }

        // Mixed normals on a quad are still an error.
        let bad = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 3//1 4\n";
        assert!(parse(bad).err().unwrap().contains("not all"));
    }

    #[test]
    fn test_comments_and_blank_lines() {
        let src = "\n  # header\nv 0 0 0  # origin\nv 1 0 0\n\nv 0 1 0\nf 1 2 3 # tri\n";
        assert_eq!(parse(src).unwrap().triangles.len(), 1);
    }

    #[test]
    fn test_errors() {
        let e = parse("v 0 0 0\nv 1 0 0\nf 1 2\n").err().unwrap();
        assert!(e.contains("line 3") && e.contains("at least 3"), "{}", e);

        let e = parse("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 4\n").err().unwrap();
        assert!(e.contains("out of range"), "{}", e);

        let e = parse("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n").err().unwrap();
        assert!(e.contains("out of range"), "{}", e);

        let e = parse("v 0 zero 0\n").err().unwrap();
        assert!(e.contains("line 1") && e.contains("bad number"), "{}", e);

        let e = parse("v 0 0\n").err().unwrap();
        assert!(e.contains("3 numbers"), "{}", e);

        let mixed = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2 3\n";
        let e = parse(mixed).err().unwrap();
        assert!(e.contains("not all"), "{}", e);

        assert!(parse("# nothing here\n").is_err());
        assert!(load_obj("/no/such/file.obj", Transform::identity(), mat()).is_err());
    }

    #[test]
    fn test_loaded_mesh_can_be_hit_and_interpolates_normals() {
        let m = parse(TRI_WITH_NORMALS).unwrap();
        let centroid = Vec3::new(1.0 / 3.0, 1.0 / 3.0, 0.0);
        let ray = Ray::new(centroid + Vec3::Z * 5.0, -Vec3::Z);
        let h = m.hit(&ray, 0.0, f32::INFINITY).expect("should hit");
        let expected = ((m.normals[0] + m.normals[1] + m.normals[2]) / 3.0).normalize();
        assert_vec3_near(h.normal, expected, 1e-4);
    }

    #[test]
    fn test_pyramid_obj_file_matches_hardcoded_pyramid() {
        let loaded = load_obj(
            concat!(env!("CARGO_MANIFEST_DIR"), "/models/pyramid.obj"),
            Transform::identity(),
            mat(),
        )
        .unwrap();
        let built = PolyMesh::pyramid(Transform::identity(), mat());
        assert_eq!(loaded.triangles.len(), built.triangles.len());

        // Same hits (t and normal) from several directions.
        let rays = [
            Ray::new(Vec3::new(0.0, 0.3, -5.0), Vec3::Z),
            Ray::new(Vec3::new(0.5, 5.0, 0.0), -Vec3::Y),
            Ray::new(Vec3::new(-5.0, 0.4, 0.2), Vec3::X),
            Ray::new(Vec3::new(0.2, -5.0, 0.1), Vec3::Y),
        ];
        for r in &rays {
            let a = loaded.hit(r, 0.0, f32::INFINITY).expect("loaded hit");
            let b = built.hit(r, 0.0, f32::INFINITY).expect("built hit");
            assert!((a.t - b.t).abs() < 1e-4);
            assert_vec3_near(a.normal, b.normal, 1e-4);
        }
    }

    #[test]
    fn test_strip_obj_file_matches_hardcoded_smooth_strip() {
        let loaded = load_obj(
            concat!(env!("CARGO_MANIFEST_DIR"), "/models/strip.obj"),
            Transform::identity(),
            mat(),
        )
        .unwrap();
        let built = PolyMesh::curved_strip(Transform::identity(), mat(), true);
        assert_eq!(loaded.vertices.len(), built.vertices.len());
        assert_eq!(loaded.normals.len(), built.normals.len());
        assert_eq!(loaded.triangles.len(), built.triangles.len());
        for x in [-1.4f32, -0.7, 0.05, 0.6, 1.3] {
            let r = Ray::new(Vec3::new(x, 10.0, 0.5), -Vec3::Y);
            let a = loaded.hit(&r, 0.0, f32::INFINITY).expect("loaded hit");
            let b = built.hit(&r, 0.0, f32::INFINITY).expect("built hit");
            assert!((a.t - b.t).abs() < 1e-3);
            assert_vec3_near(a.normal, b.normal, 1e-3);
        }
    }

    // ---- per-object loading ------------------------------------------------

    fn parse_objects(src: &str) -> Result<Vec<(String, PolyMesh)>, String> {
        parse_obj_objects(src, |_| (Transform::identity(), mat()))
    }

    #[test]
    fn test_objects_are_split_and_reindexed() {
        // Object B uses global vertices 4..6 and shares global normal 1 with A.
        let src = "\
o A
v 0 0 0
v 1 0 0
v 0 1 0
vn 0 0 1
f 1//1 2//1 3//1
o B
v 5 0 0
v 6 0 0
v 5 1 0
f 4//1 5//1 6//1
";
        let objs = parse_objects(src).unwrap();
        assert_eq!(objs.len(), 2);
        assert_eq!(objs[0].0, "A");
        assert_eq!(objs[1].0, "B");

        let b = &objs[1].1;
        assert_eq!(b.vertices.len(), 3);
        assert_eq!(b.normals.len(), 1);
        assert_eq!(b.triangles[0].v, [0, 1, 2]);
        assert_eq!(b.triangles[0].n, [0, 0, 0]);
        assert_vec3_near(b.vertices[0], Vec3::new(5.0, 0.0, 0.0), 1e-6);
        assert_vec3_near(b.vertices[2], Vec3::new(5.0, 1.0, 0.0), 1e-6);
        assert_vec3_near(b.normals[0], Vec3::Z, 1e-6);

        // Each object can be hit on its own, at its own place.
        let ray = Ray::new(Vec3::new(5.2, 0.2, 3.0), -Vec3::Z);
        assert!(objs[1].1.hit(&ray, 0.0, f32::INFINITY).is_some());
        assert!(objs[0].1.hit(&ray, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn test_objects_make_callback_gets_names_and_empty_objects_are_dropped() {
        let src = "\
o Lines Only
v 0 0 0
v 1 0 0
l 1 2
o Real Thing
v 0 0 0
v 1 0 0
v 0 1 0
f 1 2 3
";
        let mut seen: Vec<String> = Vec::new();
        let objs = parse_obj_objects(src, |name| {
            seen.push(name.to_string());
            (Transform::identity(), mat())
        })
        .unwrap();
        assert_eq!(seen, vec!["Lines Only", "Real Thing"]);
        assert_eq!(objs.len(), 1);
        assert_eq!(objs[0].0, "Real Thing");
        // Vertices 1-2 belong to the dropped object; the triangle refs 1, 2, 3.
        assert_eq!(objs[0].1.vertices.len(), 3);
    }

    #[test]
    fn test_faces_before_any_object_line_go_to_unnamed_object() {
        let objs = parse_objects("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert_eq!(objs.len(), 1);
        assert_eq!(objs[0].0, "");
        assert!(parse_objects("o Empty\nv 0 0 0\n").is_err());
    }

    #[test]
    fn test_mesh_render_scene_obj_has_vase_table_and_backdrop() {
        let objs = load_obj_objects(
            concat!(env!("CARGO_MANIFEST_DIR"), "/models/mesh_render_scene.obj"),
            |_| (Transform::identity(), mat()),
        )
        .unwrap();
        let names: Vec<&str> = objs.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Vase", "Table", "Backdrop"]);

        // Quads split into 2 triangles each: 1312, 340 and 2 quads.
        assert_eq!(objs[0].1.triangles.len(), 2 * 1312);
        assert_eq!(objs[1].1.triangles.len(), 2 * 340);
        assert_eq!(objs[2].1.triangles.len(), 2 * 2);

        // The vase stands on the table top (y ~ 17.6) and is taller than it.
        let max_y = |m: &PolyMesh| m.vertices.iter().map(|v| v.y).fold(f32::MIN, f32::max);
        let min_y = |m: &PolyMesh| m.vertices.iter().map(|v| v.y).fold(f32::MAX, f32::min);
        assert!((min_y(&objs[0].1) - 17.5).abs() < 0.2);
        assert!((max_y(&objs[1].1) - 17.6).abs() < 0.2);
        assert!(max_y(&objs[0].1) > 47.0);

        // A ray straight down through the middle of the vase hits it, and a ray
        // through the table top beside the vase hits the table.
        let down = |x: f32, z: f32| Ray::new(Vec3::new(x, 200.0, z), -Vec3::Y);
        let on_vase = objs[0].1.hit(&down(6.0, 0.0), 0.0, f32::INFINITY).expect("vase");
        assert!(on_vase.point.y > 20.0);
        let on_table = objs[1].1.hit(&down(15.0, 15.0), 0.0, f32::INFINITY).expect("table");
        assert!((on_table.point.y - 17.58).abs() < 0.2);
        assert!(objs[0].1.hit(&down(15.0, 15.0), 0.0, f32::INFINITY).is_none());
    }
}