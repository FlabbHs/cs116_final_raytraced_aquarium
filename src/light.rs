use glam::Vec3;
use crate::film::Color;

// A point light: emits light equally in all directions from one position.
pub struct PointLight {
    pub position: Vec3,
    pub intensity: Color,
}

impl PointLight {
    pub fn new(position: Vec3, intensity: Color) -> Self {
        PointLight { position, intensity }
    }
}