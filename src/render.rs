use glam::Vec3;
use crate::camera::Camera;
use crate::film::{Film, Color};
use crate::material::shade_pixel;
use crate::optics::{reflect, refract, fresnel_cos, schlick, beer_lambert};
use crate::scene::Scene;
use rayon::prelude::*;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};

// Default image size for test scenes (render() takes the size, so a scene can use another)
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

// Small, fast random numbers for jittering samples. Each pixel gets its own
// seed (from its x, y), so every render of a scene comes out identical and
// threads never share random state.
pub fn pixel_seed(x: u32, y: u32) -> u32 {
    // Integer hash: mixes the bits so neighboring pixels get unrelated seeds
    let mut h = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846ca68b);
    h ^ (h >> 16)
}

// Next random number in [0, 1) (a linear congruential generator).
pub fn next_random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}

// Color of pixel (x, y) by jittered supersampling: split the pixel into an
// n x n grid of cells, shoot one ray through a random point in each cell, and
// average. Random points hide the stair-step edges (aliasing) of one ray
// through the pixel center; one ray per cell keeps samples spread out evenly.
// With n = 1 this is the old renderer: a single ray through the pixel center.
fn pixel_color(camera: &Camera, scene: &Scene, x: u32, y: u32, width: u32, height: u32, n: u32) -> Color {
    if n <= 1 {
        let s = (x as f32 + 0.5) / width as f32;
        let t = 1.0 - (y as f32 + 0.5) / height as f32;
        let ray = camera.ray(s, t);
        return trace(ray.origin, ray.direction, 0, &[], scene);
    }

    let mut seed = pixel_seed(x, y);
    let mut sum = Color::black();
    for i in 0..n {
        for j in 0..n {
            // A random point inside cell (i, j) of this pixel
            let dx = (i as f32 + next_random(&mut seed)) / n as f32;
            let dy = (j as f32 + next_random(&mut seed)) / n as f32;
            let s = (x as f32 + dx) / width as f32;
            let t = 1.0 - (y as f32 + dy) / height as f32;
            let ray = camera.ray(s, t);
            sum = sum + trace(ray.origin, ray.direction, 0, &[], scene);
        }
    }
    sum * (1.0 / (n * n) as f32)
}

// width, height: image size in pixels (the camera's aspect should be width / height).
// samples_per_side: n, for n x n jittered samples per pixel (1 = no anti-aliasing).
pub fn render(camera: &Camera, scene: &Scene, width: u32, height: u32, samples_per_side: u32) -> Film {
    let start = std::time::Instant::now();

    // Progress: threads count finished rows; whoever finishes a row that crosses
    // a new percent prints it, overwriting the line (\r = back to line start)
    let rows_done = AtomicU32::new(0);
    let last_percent = AtomicU32::new(0);

    // Each row is independent, so rayon renders rows in parallel on all CPU
    // cores (par_iter instead of a plain for loop); results come back in order.
    let rows: Vec<Vec<Color>> = (0..height)
        .into_par_iter()
        .map(|y| {
            let row: Vec<Color> = (0..width)
                .map(|x| pixel_color(camera, scene, x, y, width, height, samples_per_side))
                .collect();

            let done = rows_done.fetch_add(1, Ordering::Relaxed) + 1;
            let percent = done * 100 / height;
            if last_percent.fetch_max(percent, Ordering::Relaxed) < percent {
                print!("\r  {:3}%", percent);
                let _ = std::io::stdout().flush();
            }
            row
        })
        .collect();
    print!("\r"); // the timing line below overwrites the percentage

    let mut film = Film::new(width, height);
    for (y, row) in rows.into_iter().enumerate() {
        for (x, color) in row.into_iter().enumerate() {
            film.set_pixel(x as u32, y as u32, color);
        }
    }

    // Everything the handout's measurement needs except the triangle count and CPU
    let n = samples_per_side.max(1);
    println!(
        "  {}x{}, {} samples/pixel, {} threads: rendered in {:.2?}",
        width, height, n * n, rayon::current_num_threads(), start.elapsed()
    );
    film
}
