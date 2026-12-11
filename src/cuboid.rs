use glam::{Vec2, Vec3};
use crate::bvh::Aabb;
use crate::shape::{Shape, LocalHit};

// In local space: a closed, axis-aligned box standing on y = 0, centered on the
// y axis: x from -width/2 to width/2, y from 0 to height, z from -depth/2 to depth/2.
// Position and tilt come from the Transform. Normals always point outward, so
// refraction can tell entering from exiting.
pub struct Cuboid {
    pub bounds: Aabb,
}

impl Cuboid {
    pub fn new(width: f32, height: f32, depth: f32) -> Self {
        let half = Vec3::new(width / 2.0, 0.0, depth / 2.0);
        Cuboid {
            bounds: Aabb {
                min: Vec3::new(-half.x, 0.0, -half.z),
                max: Vec3::new(half.x, height, half.z),
            },
        }
    }
}

impl Shape for Cuboid {
    // Slab method: the ray is inside the box while it is between both x planes,
    // both y planes and both z planes at once. It enters at the LATEST of the
    // three "near" crossings and leaves at the EARLIEST of the three "far" ones.
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        let inv = direction.recip();
        let t1 = (self.bounds.min - origin) * inv;
        let t2 = (self.bounds.max - origin) * inv;
        let near = t1.min(t2);
        let far = t1.max(t2);
        let t_enter = near.max_element();
        let t_exit = far.min_element();
        if t_enter > t_exit {
            return None; // the three slab intervals don't overlap: miss
        }

        // Entering from outside, or (if the ray starts inside) leaving through the far side
        let (t, entering) = if t_enter >= t_min && t_enter <= t_max {
            (t_enter, true)
        } else if t_exit >= t_min && t_exit <= t_max {
            (t_exit, false)
        } else {
            return None;
        };

        // Which face: the axis whose crossing gave t. Its outward normal points
        // against the ray when entering, along the ray when leaving.
        let crossings = if entering { near } else { far };
        let axis = if crossings.x == t { 0 } else if crossings.y == t { 1 } else { 2 };
        let mut n = Vec3::ZERO;
        let toward_ray = if entering { -direction[axis].signum() } else { direction[axis].signum() };
        n[axis] = toward_ray;

        let p = origin + t * direction;
        Some(LocalHit { t, p, n, uv: Vec2::ZERO })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Cuboid {
        Cuboid::new(2.0, 2.0, 2.0) // x, z in -1..1, y in 0..2
    }

    #[test]
    fn hits_front_face_from_outside() {
        let hit = cube().shape_hit(Vec3::new(0.0, 1.0, 5.0), -Vec3::Z, 0.0, f32::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < 1e-5);
        assert!((hit.n - Vec3::Z).length() < 1e-5);
    }

    #[test]
    fn hits_top_from_above() {
        let hit = cube().shape_hit(Vec3::new(0.2, 5.0, 0.3), -Vec3::Y, 0.0, f32::INFINITY).unwrap();
        assert!((hit.t - 3.0).abs() < 1e-5);
        assert!((hit.n - Vec3::Y).length() < 1e-5);
    }

    #[test]
    fn from_inside_hits_far_wall_with_outward_normal() {
        let hit = cube().shape_hit(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 1e-3, f32::INFINITY).unwrap();
        assert!((hit.t - 1.0).abs() < 1e-5);
        assert!((hit.n - Vec3::X).length() < 1e-5); // outward = same way the ray goes
    }

    #[test]
    fn slanted_ray_enters_through_the_right_face() {
        // Comes in from the upper right: crosses the x = 1 plane last, so enters the side
        let d = Vec3::new(-1.0, -0.2, 0.0).normalize();
        let hit = cube().shape_hit(Vec3::new(3.0, 1.5, 0.0), d, 0.0, f32::INFINITY).unwrap();
        assert!((hit.n - Vec3::X).length() < 1e-5);
        assert!((hit.p.x - 1.0).abs() < 1e-4);
    }

    #[test]
    fn misses() {
        assert!(cube().shape_hit(Vec3::new(3.0, 1.0, 5.0), -Vec3::Z, 0.0, f32::INFINITY).is_none()); // beside
        assert!(cube().shape_hit(Vec3::new(0.0, 1.0, 5.0), Vec3::Z, 0.0, f32::INFINITY).is_none());  // away
    }
}
