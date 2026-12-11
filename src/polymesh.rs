use glam::{Vec3, Vec2};
use crate::shape::{Shape, LocalHit};
use crate::triangle::hit_triangle;
use crate::bvh::{Aabb, Bvh};

pub struct PolyMesh {
    pub vertices: Vec<Vec3>,        // vertex table: each position stored once
    pub normals: Vec<Vec3>,         // normal table: each normal stored once
    pub triangles: Vec<[u32; 3]>,   // per triangle: 3 indices into `vertices`
    pub tri_normals: Vec<[u32; 3]>, // per triangle: 3 indices into `normals`
    pub uvs: Vec<Vec2>,             // texture coordinate table (from "vt" lines); may be empty
    pub tri_uvs: Vec<[u32; 3]>,     // per triangle: 3 indices into `uvs` (empty = no texture coords)
    bvh: Bvh,                       // boxes around groups of triangles, for fast hits
}

impl PolyMesh {
    pub fn new(vertices: Vec<Vec3>, normals: Vec<Vec3>, triangles: Vec<[u32; 3]>, tri_normals: Vec<[u32; 3]>) -> Self {
        // One bounding box per triangle; the BVH groups them into a tree of boxes
        let boxes: Vec<Aabb> = triangles
            .iter()
            .map(|t| Aabb::from_points(&[
                vertices[t[0] as usize],
                vertices[t[1] as usize],
                vertices[t[2] as usize],
            ]))
            .collect();
        let bvh = Bvh::build(&boxes);
        PolyMesh { vertices, normals, triangles, tri_normals, uvs: Vec::new(), tri_uvs: Vec::new(), bvh }
    }

    pub fn corners(&self, triangle:usize) -> [Vec3; 3] {
        let [i,j,k] = self.triangles[triangle];
        [
            self.vertices[i as usize],
            self.vertices[j as usize],
            self.vertices[k as usize],
        ]
    }

    pub fn corner_normals(&self, triangle:usize) -> [Vec3; 3] {
        let [i,j,k] = self.tri_normals[triangle];
        [
            self.normals[i as usize],
            self.normals[j as usize],
            self.normals[k as usize],
        ]
    }

    pub fn corner_uvs(&self, triangle: usize) -> [Vec2; 3] {
        let [i, j, k] = self.tri_uvs[triangle];
        [self.uvs[i as usize], self.uvs[j as usize], self.uvs[k as usize]]
    }

    pub fn compute_vertex_normals(&mut self) {
        let mut sums = vec![Vec3::ZERO; self.vertices.len()];
        for t in 0..self.triangles.len() {
            let [a, b, c] = self.corners(t);
            let face = (b - a).cross(c - a); // not normalized: bigger faces count more
            let [i, j, k] = self.triangles[t];
            sums[i as usize] += face;
            sums[j as usize] += face;
            sums[k as usize] += face;
        }
        self.normals = Vec::new();
        for n in sums {
            self.normals.push(n.normalize());
        }
        self.tri_normals = self.triangles.clone(); // one normal per vertex now
    }

    pub fn from_obj(path: &str) -> Result<PolyMesh, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {}", path, e))?;

        let mut vertices = Vec::new();
        let mut normals = Vec::new();
        let mut triangles = Vec::new();
        let mut tri_normals = Vec::new();
        let mut uvs = Vec::new();
        let mut tri_uvs = Vec::new();

        for (line_num, line) in text.lines().enumerate() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("v") => {
                    vertices.push(parse_vec3(words, line_num)?);
                }
                Some("vn") => {
                    normals.push(parse_vec3(words, line_num)?);
                }
                Some("vt") => {
                    // OBJ puts v = 0 at the BOTTOM of the image, but our textures
                    // store row 0 at the top, so flip v.
                    let mut num = || -> Result<f32, String> {
                        words.next()
                            .ok_or(format!("line {}: vt needs u and v", line_num + 1))?
                            .parse::<f32>()
                            .map_err(|_| format!("line {}: bad number in vt", line_num + 1))
                    };
                    let u = num()?;
                    let v = num()?;
                    uvs.push(Vec2::new(u, 1.0 - v));
                }
                Some("f") => {
                    // Each word looks like "7", "7/2", "7//3" or "7/2/3": 1st piece = vertex
                    // number, 2nd = texture coordinate number, 3rd = normal number (all 1-based).
                    let mut vs = Vec::new();
                    let mut ts = Vec::new();
                    let mut ns = Vec::new();
                    for word in words {
                        let mut pieces = word.split('/');
                        vs.push(parse_index(pieces.next().unwrap_or(""), line_num)?);
                        if let Some(t) = pieces.next() {
                            if !t.is_empty() {
                                ts.push(parse_index(t, line_num)?);
                            }
                        }
                        if let Some(n) = pieces.next() {
                            if !n.is_empty() {
                                ns.push(parse_index(n, line_num)?);
                            }
                        }
                    }
                    if vs.len() < 3 {
                        return Err(format!("line {}: face needs at least 3 vertices", line_num + 1));
                    }
                    // Fan-triangulate: a quad (or bigger polygon) 0,1,2,3 becomes 0,1,2 and 0,2,3
                    for i in 1..vs.len() - 1 {
                        triangles.push([vs[0], vs[i], vs[i + 1]]);
                        if ns.len() == vs.len() {
                            tri_normals.push([ns[0], ns[i], ns[i + 1]]);
                        }
                        if ts.len() == vs.len() {
                            tri_uvs.push([ts[0], ts[i], ts[i + 1]]);
                        }
                    }
                }
                _ => {} // comments, vt, o, g, s, usemtl ...: not needed, skip
            }
        }

        // Catch bad indices now instead of panicking later in corners()
        for (t, tri) in triangles.iter().enumerate() {
            if tri.iter().any(|&i| i as usize >= vertices.len()) {
                return Err(format!("{}: triangle {} uses a vertex index out of range", path, t));
            }
        }
        for (t, tri) in tri_normals.iter().enumerate() {
            if tri.iter().any(|&i| i as usize >= normals.len()) {
                return Err(format!("{}: triangle {} uses a normal index out of range", path, t));
            }
        }

        for (t, tri) in tri_uvs.iter().enumerate() {
            if tri.iter().any(|&i| i as usize >= uvs.len()) {
                return Err(format!("{}: triangle {} uses a texture coordinate index out of range", path, t));
            }
        }

        let mut mesh = PolyMesh::new(vertices, normals, triangles, tri_normals);
        // Only keep texture coordinates if every face has them
        if tri_uvs.len() == mesh.triangles.len() {
            mesh.uvs = uvs;
            mesh.tri_uvs = tri_uvs;
        }
        // No vn lines, or some faces didn't say which normals to use
        if mesh.normals.is_empty() || mesh.tri_normals.len() != mesh.triangles.len() {
            mesh.compute_vertex_normals();
        }
        Ok(mesh)
    }

}

// Reads the next 3 words as numbers, e.g. the "1.0 2.5 -3" of "v 1.0 2.5 -3".
fn parse_vec3<'a>(words: impl Iterator<Item = &'a str>, line_num: usize) -> Result<Vec3, String> {
    let nums = words
        .take(3)
        .map(|w| w.parse::<f32>())
        .collect::<Result<Vec<f32>, _>>()
        .map_err(|e| format!("line {}: bad number: {}", line_num + 1, e))?;
    if nums.len() < 3 {
        return Err(format!("line {}: expected 3 numbers", line_num + 1));
    }
    Ok(Vec3::new(nums[0], nums[1], nums[2]))
}

// OBJ indices start at 1; ours start at 0.
fn parse_index(word: &str, line_num: usize) -> Result<u32, String> {
    let i: u32 = word
        .parse()
        .map_err(|_| format!("line {}: bad index '{}'", line_num + 1, word))?;
    if i == 0 {
        return Err(format!("line {}: OBJ indices start at 1", line_num + 1));
    }
    Ok(i - 1)
}

impl Shape for PolyMesh {
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        // Nearest hit so far: which triangle, and its beta and gamma
        let mut nearest_triangle: Option<(usize, f32, f32)> = None;

        // BVH search: only triangles whose boxes the ray passes through get tested
        let closest_t = self.bvh.closest_hit(origin, direction, t_min, t_max, |triangle, closest| {
            let [a, b, c] = self.corners(triangle);
            let (t, beta, gamma) = hit_triangle(origin, direction, a, b, c, t_min, closest)?;
            nearest_triangle = Some((triangle, beta, gamma));
            Some(t)
        })?; // No triangle hit -> return None
        let (tri, beta, gamma) = nearest_triangle?;

        // Blend the 3 corner normals with the barycentric weights 
        let alpha = 1.0 - beta - gamma;
        let [na, nb, nc] = self.corner_normals(tri);
        let n = (alpha * na + beta * nb + gamma * nc).normalize();
        let n = if n.dot(direction) > 0.0 { -n } else { n }; // face the ray

        // Texture coordinates: blended from the 3 corners the same way as the normal
        let uv = if self.tri_uvs.is_empty() {
            Vec2::ZERO
        } else {
            let [ta, tb, tc] = self.corner_uvs(tri);
            alpha * ta + beta * tb + gamma * tc
        };

        let point = origin + closest_t * direction;
        Some(LocalHit { t: closest_t, p: point, n, uv })
    }
}

#[cfg(test)]
mod obj_tests {
    use super::*;

    // Writes a small .obj file to the temp folder and returns its path
    fn write(name: &str, text: &str) -> String {
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().to_string()
    }

    #[test]
    fn reads_vertices_faces_and_normals() {
        let p = write("t1.obj", "v -1 0 1\nv 1 0 1\nv 1 0 -1\nv -1 0 -1\nv 0 1.5 0\n\
                                 vn 0 -1 0\nvn 0 0.55 0.83\n\
                                 f 1//1 4//1 3//1\nf 1//1 3//1 2//1\nf 1//2 2//2 5//2\n");
        let m = PolyMesh::from_obj(&p).unwrap();
        assert_eq!(m.vertices.len(), 5);
        assert_eq!(m.triangles, vec![[0, 3, 2], [0, 2, 1], [0, 1, 4]]);
        assert_eq!(m.tri_normals, vec![[0, 0, 0], [0, 0, 0], [1, 1, 1]]);
    }

    #[test]
    fn splits_quads_and_computes_missing_normals() {
        let p = write("t2.obj", "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nf 1/1 2/1 3/1 4/1\n");
        let m = PolyMesh::from_obj(&p).unwrap();
        assert_eq!(m.triangles, vec![[0, 1, 2], [0, 2, 3]]);
        assert_eq!(m.normals.len(), 4);
    }

    #[test]
    fn reads_and_interpolates_texture_coordinates() {
        // A square in the z = 0 plane with u = x and v = y (before the flip)
        let p = write("t5.obj", "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\n\
                                 vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
                                 f 1/1 2/2 3/3 4/4\n");
        let m = PolyMesh::from_obj(&p).unwrap();
        assert_eq!(m.tri_uvs, vec![[0, 1, 2], [0, 2, 3]]);

        // Ray straight at the point (0.25, 0.75): u = 0.25, v flipped to 1 - 0.75
        let hit = m.shape_hit(Vec3::new(0.25, 0.75, 1.0), -Vec3::Z, 1e-4, f32::INFINITY).unwrap();
        assert!((hit.uv - Vec2::new(0.25, 0.25)).length() < 1e-5, "uv = {:?}", hit.uv);
    }

    #[test]
    fn mesh_without_texture_coordinates_has_none() {
        let p = write("t6.obj", "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
        let m = PolyMesh::from_obj(&p).unwrap();
        assert!(m.tri_uvs.is_empty());
    }

    #[test]
    fn rejects_bad_files() {
        assert!(PolyMesh::from_obj(&write("t3.obj", "v 0 0 0\nf 1 2 3\n")).is_err()); // index too big
        assert!(PolyMesh::from_obj(&write("t4.obj", "v 0 0\n")).is_err());           // only 2 numbers
        assert!(PolyMesh::from_obj("no_such_file.obj").is_err());
        assert!(PolyMesh::from_obj(&write("t7.obj", "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nf 1/1 2/2 3/1\n")).is_err()); // vt index too big
    }

    // Old linear search: tests every triangle. Used to check the BVH gives the same answers.
    fn linear_hit(mesh: &PolyMesh, origin: Vec3, direction: Vec3) -> Option<(f32, usize)> {
        let mut best = None;
        let mut closest = f32::INFINITY;
        for tri in 0..mesh.triangles.len() {
            let [a, b, c] = mesh.corners(tri);
            if let Some((t, _, _)) = hit_triangle(origin, direction, a, b, c, 1e-4, closest) {
                closest = t;
                best = Some((t, tri));
            }
        }
        best
    }

    #[test]
    fn bvh_matches_linear_search_on_tetra() {
        let mesh = PolyMesh::from_obj("assets/tetra.obj").unwrap(); // ~1000 triangles, ~0.36 long
        let mut seed: u32 = 12345;
        let mut rand = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0 // -1..1
        };
        let mut hits = 0;
        for _ in 0..2000 {
            // Rays from points around the fish aimed at points near its middle
            let origin = Vec3::new(rand(), rand(), rand()) * 0.8;
            let target = Vec3::new(rand(), rand(), rand()) * Vec3::new(0.04, 0.05, 0.15);
            let direction = (target - origin).normalize();

            let expected = linear_hit(&mesh, origin, direction);
            let got = mesh.shape_hit(origin, direction, 1e-4, f32::INFINITY);
            match (expected, got) {
                (None, None) => {}
                (Some((t, _)), Some(hit)) => {
                    assert!((t - hit.t).abs() < 1e-4, "t differs: {} vs {}", t, hit.t);
                    hits += 1;
                }
                _ => panic!("BVH and linear search disagree on whether the ray hits"),
            }
        }
        assert!(hits > 200, "test rays should hit the mesh often, only {} did", hits);
    }
}
