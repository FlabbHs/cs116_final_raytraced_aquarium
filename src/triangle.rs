use glam::Vec3;
use crate::shape::{Shape, LocalHit};

// A single triangle with corners a, b, c (in local space).
pub struct Triangle {
    pub a: Vec3,
    pub b: Vec3,
    pub c: Vec3,
}

impl Triangle {
    pub fn new(a: Vec3, b: Vec3, c: Vec3) -> Self {
        Triangle { a, b, c }
    }
}

impl Shape for Triangle {
    // Solves origin + t*direction = a + beta*(b - a) + gamma*(c - a) for t, beta, gamma.
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        let e1 = self.b - self.a;           // the two edges leaving corner a
        let e2 = self.c - self.a;
        let p = direction.cross(e2);
        let det = e1.dot(p);                // determinant of the 3x3 system

        if det.abs() < 1e-8 {
            return None; // ray is parallel to the triangle
        }

        let inv = 1.0 / det;
        let s = origin - self.a;            // from corner a to the ray origin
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

        let point = origin + t * direction;

        // Face normal, flipped to face the ray (same idea as plane.rs)
        let n = e1.cross(e2).normalize();
        let n = if n.dot(direction) > 0.0 { -n } else { n };

        Some(LocalHit { t, p: point, n })
    }
}