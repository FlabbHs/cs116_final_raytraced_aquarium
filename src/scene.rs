use glam::Vec3;
use crate::light::PointLight;
use crate::shape::{Object, Hit};

pub struct Scene {
    pub objects: Vec<Object>,
    pub lights: Vec<PointLight>,
}

impl Scene {
    pub fn new() -> Self {
        Scene { objects: Vec::new(), lights: Vec::new() }
    }

    pub fn add(&mut self, object: Object) {
        self.objects.push(object);
    }

    pub fn add_light(&mut self, light: PointLight) {
        self.lights.push(light);
    }

    // Test every object; keep the hit with the smallest t
    pub fn closest_hit(&self, origin: Vec3, direction: Vec3, t_min: f32, t_max: f32) -> Option<Hit> {
        let mut closest_t = t_max;
        let mut closest = None;

        for object in &self.objects {
            if let Some(hit) = object.hit(origin, direction, t_min, closest_t) {
                closest_t = hit.t;
                closest = Some(hit);
            }
        }
        closest
    }

    // True if anything blocks the segment origin -> origin + t_max * direction.
    // Used for shadow rays; we only need to know *whether* something is hit.
    pub fn is_occluded(&self, origin: Vec3, direction: Vec3, t_max: f32) -> bool {
        self.objects
            .iter()
            .any(|object| object.hit(origin, direction, 0.0, t_max).is_some())
    }
}