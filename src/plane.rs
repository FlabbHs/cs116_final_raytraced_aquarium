use glam::{Vec3, Vec2};
use crate::shape::{Shape, LocalHit};

// In local space: the flat y = 0 plane with normal (0, 1, 0).
// Position and tilt come from the Transform.
pub struct Plane;

impl Plane {
    pub fn new() -> Self {
        Plane
    }
}

impl Shape for Plane {
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        // t = (a - e)·n / (d·n), with a = (0,0,0) and n = (0,1,0)
        let denom = direction.y;                  // d·n
        if denom.abs() < 1e-6 {
            return None;// ray parallel to the plane
        }

        let t = -origin.y / denom; // (a - e)·n = -origin.y
        if t < t_min || t > t_max {
            return None; // behind us, or too far
        }

        let p = origin + t * direction;
        // Face the normal toward the ray (hitting from below flips it)
        let n = if denom > 0.0 { -Vec3::Y } else { Vec3::Y };

        Some(LocalHit { t, p, n, uv: Vec2::ZERO })
    }
}
