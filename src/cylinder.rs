use glam::{Vec2, Vec3};
use std::f32::consts::TAU;
use crate::shape::{Shape, LocalHit};

// In local space: a closed cylinder around the y axis, from y = 0 (bottom cap)
// up to y = height (top cap). Position and tilt come from the Transform.
// Normals always point outward, so refraction can tell entering from exiting.
pub struct Cylinder {
    pub radius: f32,
    pub height: f32,
}

impl Cylinder {
    pub fn new(radius: f32, height: f32) -> Self {
        Cylinder { radius, height }
    }
}

impl Shape for Cylinder {
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        let mut best: Option<LocalHit> = None;
        let mut closest = t_max;

        // Side wall: x^2 + z^2 = r^2 (the y part of the ray doesn't matter)
        let a = direction.x * direction.x + direction.z * direction.z;
        if a > 1e-12 {
            let b = 2.0 * (origin.x * direction.x + origin.z * direction.z);
            let c = origin.x * origin.x + origin.z * origin.z - self.radius * self.radius;
            let discriminant = b * b - 4.0 * a * c;
            if discriminant >= 0.0 {
                let sqrt_disc = discriminant.sqrt();
                for t in [(-b - sqrt_disc) / (2.0 * a), (-b + sqrt_disc) / (2.0 * a)] {
                    if t < t_min || t > closest {
                        continue;
                    }
                    let p = origin + t * direction;
                    if p.y < 0.0 || p.y > self.height {
                        continue; // hits the infinite tube above or below the cylinder
                    }
                    let n = Vec3::new(p.x, 0.0, p.z) / self.radius;
                    let u = (-p.z).atan2(p.x).rem_euclid(TAU) / TAU;
                    let uv = Vec2::new(u, p.y / self.height);
                    closest = t;
                    best = Some(LocalHit { t, p, n, uv });
                }
            }
        }

        // Caps: the planes y = 0 and y = height, inside the radius
        if direction.y.abs() > 1e-12 {
            for (cap_y, n) in [(0.0, -Vec3::Y), (self.height, Vec3::Y)] {
                let t = (cap_y - origin.y) / direction.y;
                if t < t_min || t > closest {
                    continue;
                }
                let p = origin + t * direction;
                if p.x * p.x + p.z * p.z > self.radius * self.radius {
                    continue;
                }
                let uv = Vec2::new(0.5 + 0.5 * p.x / self.radius, 0.5 + 0.5 * p.z / self.radius);
                closest = t;
                best = Some(LocalHit { t, p, n, uv });
            }
        }

        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_side_from_outside() {
        let cyl = Cylinder::new(1.0, 2.0);
        let hit = cyl.shape_hit(Vec3::new(0.0, 1.0, 5.0), -Vec3::Z, 0.0, f32::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < 1e-5);
        assert!((hit.n - Vec3::Z).length() < 1e-5);
    }

    #[test]
    fn hits_side_from_inside_with_outward_normal() {
        let cyl = Cylinder::new(1.0, 2.0);
        let hit = cyl.shape_hit(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 1e-3, f32::INFINITY).unwrap();
        assert!((hit.t - 1.0).abs() < 1e-5);
        assert!((hit.n - Vec3::X).length() < 1e-5); // outward, same way the ray travels
    }

    #[test]
    fn hits_top_cap_from_above() {
        let cyl = Cylinder::new(1.0, 2.0);
        let hit = cyl.shape_hit(Vec3::new(0.3, 5.0, 0.0), -Vec3::Y, 0.0, f32::INFINITY).unwrap();
        assert!((hit.t - 3.0).abs() < 1e-5);
        assert!((hit.n - Vec3::Y).length() < 1e-5);
    }

    #[test]
    fn misses_above_and_beside() {
        let cyl = Cylinder::new(1.0, 2.0);
        assert!(cyl.shape_hit(Vec3::new(0.0, 3.0, 5.0), -Vec3::Z, 0.0, f32::INFINITY).is_none());
        assert!(cyl.shape_hit(Vec3::new(2.0, 1.0, 5.0), -Vec3::Z, 0.0, f32::INFINITY).is_none());
    }
}
