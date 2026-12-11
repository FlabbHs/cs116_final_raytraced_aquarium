use glam::{Vec3, Vec2, Mat4};
use crate::material::Material;

// Local hit information in the shape's own coordinate system.
pub struct LocalHit {
    pub t: f32,
    pub p: Vec3,
    pub n: Vec3,
    pub uv: Vec2
}

// Calls shape_hit on the underlying shape, then transforms the local hit information into world space.
pub struct Hit {
    pub t: f32,
    pub p: Vec3,
    pub n: Vec3,
    pub uv: Vec2,
    pub material: Material,
}

// Send + Sync: shapes can be shared by the render threads (they're only read).
pub trait Shape: Send + Sync {
    // Every Shape must implement the hit method.
    // Returns local hit information if the ray intersects the shape, otherwise None.
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit>;
}

// Instancing: a shared shape (Arc = reference-counted pointer) is still a shape.
// Many Objects can hold clones of the same Arc<PolyMesh>, each with its own
// Transform and Material, while the mesh and its BVH exist only once in memory.
impl<T: Shape + ?Sized> Shape for std::sync::Arc<T> {
    fn shape_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<LocalHit> {
        (**self).shape_hit(origin, direction, t_min, t_max)
    }
}

// Stochastic transparency: a pseudo-random number in [0, 1) from a hit position.
// Neighboring points give unrelated numbers, and the same point always gives the
// same number, so renders are repeatable.
fn hash01(p: Vec3) -> f32 {
    let mut h = p.x.to_bits().wrapping_mul(73856093)
        ^ p.y.to_bits().wrapping_mul(19349663)
        ^ p.z.to_bits().wrapping_mul(83492791);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846ca68b);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

// After skipping a see-through hit, search again starting this much farther
// along the ray, so the same spot isn't found again.
const CUTOUT_STEP: f32 = 1e-4;

pub struct Transform {
    // Holds the rotate, scale, and translate matrices combined
    matrix: Mat4,
    inverse_matrix: Mat4,
}

impl Transform {
    pub fn new(rotate: Vec3, scale: Vec3, translate: Vec3) -> Self {
        let t = Mat4::from_translation(translate);
        let r = Mat4::from_rotation_x(rotate.x.to_radians())
              * Mat4::from_rotation_y(rotate.y.to_radians())
              * Mat4::from_rotation_z(rotate.z.to_radians());
        let s = Mat4::from_scale(scale);

        let matrix = t * r * s;              // scale first, then rotate, then translate
        let inverse_matrix = matrix.inverse();
        Transform { matrix, inverse_matrix }
    }
}

pub struct Object {
    pub shape: Box<dyn Shape>,
    pub transform: Transform,
    pub material: Material,
}

impl Object {
    pub fn new(shape: Box<dyn Shape>, transform: Transform, material: Material) -> Self {
        Object { shape, transform, material }
    }

    // origin, direction: the camera ray in world space
    // t_min, t_max: the range along the ray that counts as a hit
    pub fn hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<Hit> {
        // World -> local: the origin is a point (gets translated), the direction is not
        let local_origin = self.transform.inverse_matrix.transform_point3(origin);
        let local_dir = self.transform.inverse_matrix.transform_vector3(direction);

        // Alpha cutout: only textures with see-through texels need checking
        let cutout = self.material.texture.as_ref().filter(|tex| tex.has_alpha);

        let mut t_start = t_min;
        loop {
            // Each shape's own intersection; `?` returns None on a miss
            let local = self.shape.shape_hit(local_origin, local_dir, t_start, t_max)?;

            // Alpha cutout with stochastic transparency: treat the texel's opacity
            // as the chance this ray is blocked. Fully see-through texels (around
            // the fins) always let the ray pass; a 30%-opaque fin stops about 30% of
            // rays, and averaging the jittered samples in each pixel turns that into
            // a soft, partly see-through fin. A ray that passes pretends nothing is
            // there and keeps looking farther along.
            if let Some(tex) = cutout {
                if tex.alpha_bilinear(local.uv) <= hash01(local.p) {
                    t_start = local.t + CUTOUT_STEP;
                    continue;
                }
            }

            // Local -> world
            let p = self.transform.matrix.transform_point3(local.p);
            let n = self.transform.inverse_matrix.transpose().transform_vector3(local.n).normalize();
            return Some(Hit { t: local.t, p, n, uv: local.uv, material: self.material.clone() });
        }
    }
}
