use glam::{Vec3, Vec2};
use crate::shape::{Shape, LocalHit};
use crate::triangle::hit_triangle;

pub struct PolyMesh {
    pub vertices: Vec<Vec3>,        // vertex table: each position stored once
    pub normals: Vec<Vec3>,         // normal table: each normal stored once
    pub triangles: Vec<[u32; 3]>,   // per triangle: 3 indices into `vertices`
    pub tri_normals: Vec<[u32; 3]>, // per triangle: 3 indices into `normals`
}

impl PolyMesh {
    pub fn new(vertices: Vec<Vec3>, normals: Vec<Vec3>, triangles: Vec<[u32; 3]>, tri_normals: Vec<[u32; 3]>) -> Self {
        PolyMesh { vertices, normals, triangles, tri_normals }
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

        for (line_num, line) in text.lines().enumerate() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("v") => {
                    vertices.push(parse_vec3(words, line_num)?);
                }
                Some("vn") => {
                    normals.push(parse_vec3(words, line_num)?);
                }
                Some("f") => {
                    // Each word looks like "7", "7/2", "7//3" or "7/2/3":
                    // 1st piece = vertex number, 3rd piece = normal number (both 1-based).
                    let mut vs = Vec::new();
                    let mut ns = Vec::new();
                    for word in words {
                        let mut pieces = word.split('/');
                        vs.push(parse_index(pieces.next().unwrap_or(""), line_num)?);
                        pieces.next(); // texture coordinate index: not needed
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

        let mut mesh = PolyMesh::new(vertices, normals, triangles, tri_normals);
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
        let mut closest_t = t_max;

        // Linear search: test every triangle, keep the nearest 
        for triangle in 0..self.triangles.len() {
            let [a, b, c] = self.corners(triangle);
            if let Some((t, beta, gamma)) = hit_triangle(origin, direction, a, b, c, t_min, closest_t) {
                closest_t = t;
                nearest_triangle = Some((triangle, beta, gamma));
            }
        }

        // No triangle hit -> return None
        let (tri, beta, gamma) = nearest_triangle?;

        // Blend the 3 corner normals with the barycentric weights 
        let alpha = 1.0 - beta - gamma;
        let [na, nb, nc] = self.corner_normals(tri);
        let n = (alpha * na + beta * nb + gamma * nc).normalize();
        let n = if n.dot(direction) > 0.0 { -n } else { n }; // face the ray

        let point = origin + closest_t * direction;
        Some(LocalHit { t: closest_t, p: point, n, uv: Vec2::ZERO })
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
    fn rejects_bad_files() {
        assert!(PolyMesh::from_obj(&write("t3.obj", "v 0 0 0\nf 1 2 3\n")).is_err()); // index too big
        assert!(PolyMesh::from_obj(&write("t4.obj", "v 0 0\n")).is_err());           // only 2 numbers
        assert!(PolyMesh::from_obj("no_such_file.obj").is_err());
    }
}