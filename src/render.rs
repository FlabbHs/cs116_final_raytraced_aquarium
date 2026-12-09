use glam::Vec3;
use crate::camera::Camera;
use crate::film::{Film, Color};
use crate::material::shade_pixel;
use crate::optics::{reflect, refract, fresnel_cos, schlick, beer_lambert};
use crate::scene::Scene;

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 768;

// Stop following bounces after this many; each level can spawn two more rays.
const MAX_DEPTH: u32 = 6;

// Start secondary rays slightly off the surface so they don't re-hit it.
const EPS: f32 = 1e-3;

// Color seen by a ray that hits nothing: a dim vertical gradient, so
// reflections and refractions have something visible to show.
fn background(d: Vec3) -> Color {
    let a = 0.5 * (d.y + 1.0); // 0 looking down, 1 looking up
    Color::new(0.05, 0.05, 0.08) * (1.0 - a) + Color::new(0.25, 0.35, 0.5) * a
}

// Recursive ray tracing: local shading, plus mirror reflection and
// Fresnel-weighted reflection/refraction for transparent materials.
// medium: absorption (Beer-Lambert sigma) of the material the ray is currently
// traveling through. Black = air, which absorbs nothing.
pub fn trace(origin: Vec3, dir: Vec3, depth: u32, medium: Color, scene: &Scene) -> Color {
    if depth > MAX_DEPTH {
        return Color::black();
    }
    let d = dir.normalize();
    let hit = match scene.closest_hit(origin, d, EPS, f32::INFINITY) {
        Some(hit) => hit,
        None => return background(d),
    };
    let p = hit.p;
    let n = hit.n;
    let m = &hit.material;

    // Everything seen at this hit travels back through the current medium for
    // a distance of hit.t (d is unit length), so it all gets absorbed by this much.
    let absorbed = beer_lambert(medium, hit.t);

    // Local shading: ambient + diffuse + specular, with shadow rays
    let mut color = shade_pixel(&hit, -d, scene);

    // Mirror
    if m.mirror > 0.0 {
        let r = reflect(d, n);
        color = color + trace(p + EPS * r, r, depth + 1, medium, scene) * m.mirror;
    }

    // Glass
    if m.transparency > 0.0 {
        let entering = d.dot(n) < 0.0;
        let (n_f, eta) = if entering { (n, 1.0 / m.ior) } else { (-n, m.ior) };

        let r = reflect(d, n_f);
        let t = refract(d, n_f, eta);
        let fresnel = match t {
            None => 1.0, // total internal reflection: everything reflects
            Some(t) => schlick(fresnel_cos(d, t, n_f, entering), m.ior),
        };

        // The reflected ray stays on the side it came from, so it keeps the same medium.
        // The refracted ray crosses into this material (entering) or back out to air (exiting).
        let next_medium = if entering { m.absorption } else { Color::black() };

        color = color + trace(p + EPS * r, r, depth + 1, medium, scene) * (m.transparency * fresnel);
        if let Some(t) = t {
            color = color + trace(p + EPS * t, t, depth + 1, next_medium, scene) * (m.transparency * (1.0 - fresnel));
        }
    }

    color * absorbed
}

pub fn render(camera: &Camera, scene: &Scene) -> Film {
    let mut film = Film::new(WIDTH, HEIGHT);

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let s = (x as f32 + 0.5) / WIDTH as f32;
            let t = 1.0 - (y as f32 + 0.5) / HEIGHT as f32;

            let ray = camera.ray(s, t);
            film.set_pixel(x, y, trace(ray.origin, ray.direction, 0, Color::black(), scene));
        }
    }

    film
}
