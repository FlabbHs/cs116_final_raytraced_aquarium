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

pub struct Transform {
    pub rotate: Vec3,
    pub scale: Vec3,
    pub translate: Vec3,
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
        Transform { rotate, scale, translate, matrix, inverse_matrix }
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

        // Each shape's own intersection; `?` returns None on a miss
        let local = self.shape.shape_hit(local_origin, local_dir, t_min, t_max)?;

        // Local -> world
        let p = self.transform.matrix.transform_point3(local.p);
        let n = self.transform.inverse_matrix.transpose().transform_vector3(local.n).normalize();
        Some(Hit { t: local.t, p, n, uv: local.uv, material: self.material.clone() })
    }
}