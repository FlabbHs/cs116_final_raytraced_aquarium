use glam::Vec3;
use crate::light::PointLight;
use crate::shape::{Object, Hit};
use crate::film::Color;
use crate::optics::beer_lambert;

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

    // Fraction of a light's color that reaches along the segment
    // origin -> origin + t_max * direction: white = nothing in the way, black = fully blocked.
    // Opaque objects block everything; transparent ones pass their transparency,
    // further dimmed by Beer-Lambert absorption over the distance traveled inside them.
    // (Simplification: the shadow ray goes straight and isn't bent by refraction.)
    pub fn light_transmission(&self, origin: Vec3, direction: Vec3, t_max: f32) -> Color {
        let mut transmission = Color::white();
        for object in &self.objects {
            let Some(first) = object.hit(origin, direction, 0.0, t_max) else {
                continue;
            };
            let m = &object.material;
            if m.transparency <= 0.0 {
                return Color::black(); // opaque: fully in shadow
            }

            // How far the shadow ray travels inside this object
            let inside = if direction.dot(first.n) > 0.0 {
                // Normal points the way we're going: we started inside and this is the exit
                first.t
            } else {
                // Entering: look for the exit; if there is none, the light is inside
                match object.hit(origin, direction, first.t + 1e-3, t_max) {
                    Some(exit) => exit.t - first.t,
                    None => t_max - first.t,
                }
            };
            transmission = transmission * beer_lambert(m.absorption, inside) * m.transparency;
        }
        transmission
    }
}