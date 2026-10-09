use glam::Vec3;
use crate::shape::{Shape, LocalHit};

pub struct Sphere {
    pub radius: f32,
}

impl Sphere {
    pub fn new(radius: f32) -> Self {
        Sphere { radius }
    }
}

impl Shape for Sphere {
    // Intersect in local space: the sphere sits at the origin.
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        let oc = origin; // origin - center, and center is (0, 0, 0)
        let a = direction.dot(direction);
        let b = 2.0 * direction.dot(oc);
        let c = oc.dot(oc) - self.radius * self.radius;

        let discriminant = b * b - 4.0 * a * c;
        if discriminant < 0.0 {
            return None;
        }

        let sqrt_disc = discriminant.sqrt();
        let t1 = (-b - sqrt_disc) / (2.0 * a);
        let t2 = (-b + sqrt_disc) / (2.0 * a);

        let t = if t1 >= t_min && t1 <= t_max {
            t1
        } else if t2 >= t_min && t2 <= t_max {
            t2
        } else {
            return None;
        };

        let p = origin + t * direction;
        let n = p / self.radius;

        Some(LocalHit { t, p, n })
    }
}

