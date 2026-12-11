use glam::Vec3;

// Ray-triangle intersection (used by PolyMesh for each of its triangles).
// Solves origin + t*direction = a + beta*(b - a) + gamma*(c - a) for t, beta, gamma.
pub fn hit_triangle(origin: Vec3, direction: Vec3, a: Vec3, b: Vec3, c: Vec3, t_min: f32, t_max: f32) -> Option<(f32, f32, f32)> {
    let e1 = b - a;           // the two edges leaving corner a
    let e2 = c - a;
    let p = direction.cross(e2);
    let det = e1.dot(p);                // determinant of the 3x3 system

    if det.abs() < 1e-8 {
        return None; // ray is parallel to the triangle
    }

    let inv = 1.0 / det;
    let s = origin - a;            // from corner a to the ray origin
    let beta = s.dot(p) * inv;

    if beta < 0.0 || beta > 1.0 {
        return None; // past edge a-c (or too far toward b)
    }

    let q = s.cross(e1);
    let gamma = direction.dot(q) * inv;

    if gamma < 0.0 || beta + gamma > 1.0 {
        return None; // past edge a-b, or past edge b-c (alpha < 0)
    }

    let t = e2.dot(q) * inv;

    if t < t_min || t > t_max {
        return None; // behind us, or farther than the closest hit so far
    }
    Some((t, beta, gamma))
}
