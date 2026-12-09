use glam::Vec3;
use crate::camera::Camera;
use crate::film::{Film, Color};
use crate::material::shade_pixel;
use crate::optics::{reflect, refract, fresnel_cos, schlick, beer_lambert};
use crate::scene::Scene;
use rayon::prelude::*;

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

// A transparent material a ray can travel through.
#[derive(Clone, Copy)]
pub struct Medium {
    pub ior: f32,
    pub absorption: Color, // Beer-Lambert sigma
}

// What every ray starts in: air bends nothing and absorbs nothing.
pub const AIR: Medium = Medium { ior: 1.0, absorption: Color { r: 0.0, g: 0.0, b: 0.0 } };

// Recursive ray tracing: local shading, plus mirror reflection and
// Fresnel-weighted reflection/refraction for transparent materials.
//
// media: the transparent objects the ray is currently inside, outermost first.
// The last one is the material the ray is traveling through right now; an empty
// list means air. Entering a transparent object adds it, leaving removes it.
// E.g. a ray in the tank's water has [glass, water]: when it leaves the water,
// the material on the other side is glass, not air.
pub fn trace(origin: Vec3, dir: Vec3, depth: u32, media: &[Medium], scene: &Scene) -> Color {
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

    let current = media.last().copied().unwrap_or(AIR);

    // Everything seen at this hit travels back through the current medium for
    // a distance of hit.t (d is unit length), so it all gets absorbed by this much.
    let absorbed = beer_lambert(current.absorption, hit.t);

    // Local shading: ambient + diffuse + specular, with shadow rays
    let mut color = shade_pixel(&hit, -d, scene);

    // Mirror
    if m.mirror > 0.0 {
        let r = reflect(d, n);
        color = color + trace(p + EPS * r, r, depth + 1, media, scene) * m.mirror;
    }

    // Glass
    if m.transparency > 0.0 {
        let entering = d.dot(n) < 0.0;

        // The refracted ray's list of media: add this object when entering it,
        // remove it when leaving. n1 = index on our side, n2 = index on the far side.
        let mut beyond = media.to_vec();
        let (n_f, n1, n2) = if entering {
            beyond.push(Medium { ior: m.ior, absorption: m.absorption });
            (n, current.ior, m.ior)
        } else {
            beyond.pop();
            let outside = beyond.last().copied().unwrap_or(AIR);
            (-n, m.ior, outside.ior)
        };

        let r = reflect(d, n_f);
        let t = refract(d, n_f, n1 / n2);
        let fresnel = match t {
            None => 1.0, // total internal reflection: everything reflects
            Some(t) => schlick(fresnel_cos(d, t, n_f, n1 <= n2), n1, n2),
        };

        // The reflected ray stays on the side it came from, so it keeps the same media.
        color = color + trace(p + EPS * r, r, depth + 1, media, scene) * (m.transparency * fresnel);
        if let Some(t) = t {
            color = color + trace(p + EPS * t, t, depth + 1, &beyond, scene) * (m.transparency * (1.0 - fresnel));
        }
    }

    color * absorbed
}

pub fn render(camera: &Camera, scene: &Scene) -> Film {
    let start = std::time::Instant::now();

    // Each row is independent, so rayon renders rows in parallel on all CPU
    // cores (par_iter instead of a plain for loop); results come back in order.
    let rows: Vec<Vec<Color>> = (0..HEIGHT)
        .into_par_iter()
        .map(|y| {
            (0..WIDTH)
                .map(|x| {
                    let s = (x as f32 + 0.5) / WIDTH as f32;
                    let t = 1.0 - (y as f32 + 0.5) / HEIGHT as f32;
                    let ray = camera.ray(s, t);
                    trace(ray.origin, ray.direction, 0, &[], scene)
                })
                .collect()
        })
        .collect();

    let mut film = Film::new(WIDTH, HEIGHT);
    for (y, row) in rows.into_iter().enumerate() {
        for (x, color) in row.into_iter().enumerate() {
            film.set_pixel(x as u32, y as u32, color);
        }
    }

    println!("  rendered in {:.2?}", start.elapsed());
    film
}
