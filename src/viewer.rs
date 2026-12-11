// Interactive viewer: fly an orbit camera around a scene while it is ray traced.
//
// macroquad only provides the window, the mouse/keyboard input, and showing a
// finished image on screen. All the rendering is still our own ray tracer
// (render::trace), running on a background thread so the window never freezes.
//
// Progressive rendering: a full-quality frame takes far too long to redraw while
// the camera moves, so the background thread renders in passes:
//   1. tiny previews (1/8, 1/4, 1/2 resolution, one ray per pixel) that appear
//      almost at once and follow the mouse;
//   2. full resolution, then more jittered rays per pixel averaged in, one pass
//      at a time, so the image keeps sharpening while the camera is still.
// Moving the camera bumps a "generation" counter; the render thread notices,
// abandons the pass it is on, and starts again from step 1.

use crate::camera::Camera;
use crate::film::Color;
use crate::render::{next_random, pixel_seed, trace};
use crate::scene::Scene;
use glam::Vec3;
use macroquad::prelude::{
    clear_background, draw_rectangle, draw_text, draw_texture_ex, get_char_pressed, is_key_pressed,
    is_mouse_button_down, mouse_position, mouse_wheel, next_frame, screen_height, screen_width,
    vec2, Color as MqColor, DrawTextureParams, FilterMode, KeyCode, MouseButton, Texture2D, BLACK,
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Size of the image the ray tracer renders (stretched to fill the window).
pub const VIEW_WIDTH: u32 = 1280;
pub const VIEW_HEIGHT: u32 = 720;

// Vertical field of view, the same as the still renders use.
const FOV_DEGREES: f32 = 45.0;

// Preview resolutions while moving: 1/8, then 1/4, then 1/2 of full size.
const PREVIEW_SCALES: [u32; 3] = [8, 4, 2];

// Stop adding rays per pixel after this many (the image no longer visibly improves).
const MAX_SAMPLES: u32 = 64;

// ---------------------------------------------------------------------------
// The orbit camera (the same math as the rocket exercise's OrbitCamera)
// ---------------------------------------------------------------------------

// The camera sits on a sphere around `target`: yaw turns it around the vertical
// (y) axis, pitch raises it, distance is the sphere's radius.
#[derive(Clone, Copy)]
pub struct Orbit {
    pub yaw: f32,      // radians around y; 0 = looking from +z
    pub pitch: f32,    // radians above the horizon
    pub distance: f32, // from the target to the eye
    pub target: Vec3,  // the point the camera looks at and orbits around
}

impl Orbit {
    // The orbit that puts the eye at `eye` looking at `target`.
    pub fn looking_from(eye: Vec3, target: Vec3) -> Orbit {
        let back = eye - target; // from the target toward the eye
        let distance = back.length();
        Orbit {
            yaw: back.x.atan2(back.z),
            pitch: (back.y / distance).asin(),
            distance,
            target,
        }
    }

    // Unit vector from the target toward the eye.
    fn back(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, cy * cp)
    }

    pub fn eye(&self) -> Vec3 {
        self.target + self.back() * self.distance
    }

    // The camera's right and up directions (the u and v of the Camera lecture),
    // used for panning.
    fn right_and_up(&self) -> (Vec3, Vec3) {
        let back = self.back();
        let right = Vec3::Y.cross(back).normalize();
        (right, back.cross(right))
    }

    fn camera(&self, aspect: f32) -> Camera {
        Camera::new(self.eye(), self.target, Vec3::Y, FOV_DEGREES, aspect)
    }
}

// ---------------------------------------------------------------------------
// Shared state between the window (main thread) and the render thread
// ---------------------------------------------------------------------------

// A finished pass, ready to show.
struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,    // 4 bytes per pixel, rows top to bottom
    label: String,    // e.g. "preview 1/8" or "16 samples/pixel"
    pixels: Vec<Color>, // full-resolution passes only: the colors, for saving a PNG
}

struct Shared {
    orbit: Mutex<Orbit>,        // where the window wants the camera
    generation: AtomicU64,      // bumped every time the camera moves
    latest: Mutex<Option<Frame>>, // newest pass not yet shown
}

// ---------------------------------------------------------------------------
// The render thread
// ---------------------------------------------------------------------------

// Clamp to 0..1 and convert to 8-bit RGBA, the same conversion Film::save uses.
fn to_rgba(colors: &[Color]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(colors.len() * 4);
    for c in colors {
        rgba.push((c.r.clamp(0.0, 1.0) * 255.0) as u8);
        rgba.push((c.g.clamp(0.0, 1.0) * 255.0) as u8);
        rgba.push((c.b.clamp(0.0, 1.0) * 255.0) as u8);
        rgba.push(255);
    }
    rgba
}

// One pass over a width x height image, one ray per pixel. `pass` = None shoots
// through pixel centers (previews); Some(k) jitters each ray randomly inside its
// pixel, with different random numbers for every pass k (anti-aliasing builds up
// as passes are averaged). Returns None if the camera moved partway through.
fn render_pass(
    scene: &Scene,
    camera: &Camera,
    width: u32,
    height: u32,
    pass: Option<u32>,
    shared: &Shared,
    generation: u64,
) -> Option<Vec<Color>> {
    let rows: Vec<Option<Vec<Color>>> = (0..height)
        .into_par_iter()
        .map(|y| {
            if shared.generation.load(Ordering::Relaxed) != generation {
                return None; // camera moved: give up on this pass quickly
            }
            let row = (0..width)
                .map(|x| {
                    let (dx, dy) = match pass {
                        None => (0.5, 0.5),
                        Some(k) => {
                            let mut seed = pixel_seed(x, y) ^ k.wrapping_mul(0x9E37_79B9);
                            next_random(&mut seed); // stir the seed once
                            (next_random(&mut seed), next_random(&mut seed))
                        }
                    };
                    let s = (x as f32 + dx) / width as f32;
                    let t = 1.0 - (y as f32 + dy) / height as f32;
                    let ray = camera.ray(s, t);
                    trace(ray.origin, ray.direction, 0, &[], scene)
                })
                .collect();
            Some(row)
        })
        .collect();

    let mut pixels = Vec::with_capacity((width * height) as usize);
    for row in rows {
        pixels.extend(row?); // any abandoned row means the whole pass is abandoned
    }
    Some(pixels)
}

fn publish(shared: &Shared, frame: Frame) {
    *shared.latest.lock().unwrap() = Some(frame);
}

// Runs forever: render the current camera in ever better passes; start over
// whenever the camera moves.
fn render_loop(scene: Arc<Scene>, shared: Arc<Shared>) {
    let aspect = VIEW_WIDTH as f32 / VIEW_HEIGHT as f32;
    loop {
        let generation = shared.generation.load(Ordering::Relaxed);
        let camera = shared.orbit.lock().unwrap().camera(aspect);
        let moved = || shared.generation.load(Ordering::Relaxed) != generation;

        // 1. Quick low-resolution previews
        for scale in PREVIEW_SCALES {
            let (w, h) = (VIEW_WIDTH / scale, VIEW_HEIGHT / scale);
            if let Some(pixels) = render_pass(&scene, &camera, w, h, None, &shared, generation) {
                publish(&shared, Frame {
                    width: w,
                    height: h,
                    rgba: to_rgba(&pixels),
                    label: format!("preview 1/{}", scale),
                    pixels: Vec::new(),
                });
            }
            if moved() {
                break;
            }
        }

        // 2. Full resolution, averaging in one more jittered ray per pixel each pass
        let mut sum = vec![Color::black(); (VIEW_WIDTH * VIEW_HEIGHT) as usize];
        let mut samples = 0;
        while !moved() && samples < MAX_SAMPLES {
            let start = Instant::now();
            let Some(pass) = render_pass(&scene, &camera, VIEW_WIDTH, VIEW_HEIGHT, Some(samples), &shared, generation)
            else {
                break;
            };
            samples += 1;
            for (total, c) in sum.iter_mut().zip(&pass) {
                *total = *total + *c;
            }
            let average: Vec<Color> = sum.iter().map(|&c| c * (1.0 / samples as f32)).collect();
            publish(&shared, Frame {
                width: VIEW_WIDTH,
                height: VIEW_HEIGHT,
                rgba: to_rgba(&average),
                label: format!("{} samples/pixel ({:.1}s per pass)", samples, start.elapsed().as_secs_f32()),
                pixels: average,
            });
        }

        // 3. Done (or abandoned): wait for the camera to move
        while !moved() {
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

// ---------------------------------------------------------------------------
// The window
// ---------------------------------------------------------------------------

// Prints the current camera as a line of Rust you can paste into a scene function.
fn print_camera(orbit: &Orbit) {
    let e = orbit.eye();
    let t = orbit.target;
    println!(
        "let camera = Camera::new(Vec3::new({:.3}, {:.3}, {:.3}), Vec3::new({:.3}, {:.3}, {:.3}), Vec3::Y, {:.1}, aspect);",
        e.x, e.y, e.z, t.x, t.y, t.z, FOV_DEGREES
    );
}

pub async fn run(scene: Scene, start: Orbit) {
    let shared = Arc::new(Shared {
        orbit: Mutex::new(start),
        generation: AtomicU64::new(0),
        latest: Mutex::new(None),
    });
    {
        let (scene, shared) = (Arc::new(scene), shared.clone());
        std::thread::spawn(move || render_loop(scene, shared));
    }

    let mut orbit = start;
    let mut texture: Option<Texture2D> = None;
    let mut label = String::from("starting...");
    let mut last_full: Vec<Color> = Vec::new(); // newest full-resolution image, for saving
    let mut saved = 0;
    let mut message = String::new();
    let mut last_mouse = mouse_position();

    loop {
        // ---- input ------------------------------------------------------
        let mouse = mouse_position();
        let (dx, dy) = (mouse.0 - last_mouse.0, mouse.1 - last_mouse.1);
        last_mouse = mouse;
        let mut changed = false;

        if is_mouse_button_down(MouseButton::Left) && (dx != 0.0 || dy != 0.0) {
            // Drag: orbit around the target
            orbit.yaw -= dx * 0.008;
            orbit.pitch = (orbit.pitch + dy * 0.006).clamp(-1.2, 1.4);
            changed = true;
        }
        if is_mouse_button_down(MouseButton::Right) && (dx != 0.0 || dy != 0.0) {
            // Right-drag: pan (slide the target and the eye sideways and up/down)
            let (right, up) = orbit.right_and_up();
            let speed = orbit.distance * 0.0015;
            orbit.target += (-dx * right + dy * up) * speed;
            changed = true;
        }
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            // Scroll: zoom in and out (move closer / farther from the target)
            orbit.distance = (orbit.distance * if wheel > 0.0 { 0.9 } else { 1.0 / 0.9 }).clamp(0.3, 50.0);
            changed = true;
        }
        if is_key_pressed(KeyCode::R) {
            orbit = start; // back to the starting view
            changed = true;
        }
        if is_key_pressed(KeyCode::C) {
            print_camera(&orbit);
            message = String::from("camera printed in the terminal");
        }
        if is_key_pressed(KeyCode::S) {
            if last_full.is_empty() {
                message = String::from("wait for a full-resolution pass before saving");
            } else {
                saved += 1;
                let name = format!("renders/view_{}.png", saved);
                let mut film = crate::film::Film::new(VIEW_WIDTH, VIEW_HEIGHT);
                for (i, c) in last_full.iter().enumerate() {
                    film.set_pixel(i as u32 % VIEW_WIDTH, i as u32 / VIEW_WIDTH, *c);
                }
                message = match film.save(&name) {
                    Ok(()) => format!("saved {}", name),
                    Err(e) => format!("could not save {}: {}", name, e),
                };
            }
        }
        while get_char_pressed().is_some() {} // drain typed characters
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        if changed {
            *shared.orbit.lock().unwrap() = orbit;
            shared.generation.fetch_add(1, Ordering::Relaxed);
            last_full.clear(); // the old image no longer matches the camera
            message.clear();
        }

        // ---- show the newest finished pass --------------------------------
        if let Some(frame) = shared.latest.lock().unwrap().take() {
            let tex = Texture2D::from_rgba8(frame.width as u16, frame.height as u16, &frame.rgba);
            // Previews are blocky on purpose (nearest), full passes smooth (linear)
            tex.set_filter(if frame.width < VIEW_WIDTH { FilterMode::Nearest } else { FilterMode::Linear });
            texture = Some(tex);
            label = frame.label;
            if !frame.pixels.is_empty() {
                last_full = frame.pixels;
            }
        }

        clear_background(BLACK);
        if let Some(tex) = &texture {
            // Fit the 16:9 image in the window without stretching it
            let scale = (screen_width() / VIEW_WIDTH as f32).min(screen_height() / VIEW_HEIGHT as f32);
            let (w, h) = (VIEW_WIDTH as f32 * scale, VIEW_HEIGHT as f32 * scale);
            draw_texture_ex(tex, (screen_width() - w) / 2.0, (screen_height() - h) / 2.0, macroquad::prelude::WHITE,
                DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        }

        // ---- text overlay --------------------------------------------------
        let e = orbit.eye();
        let lines = [
            label.clone(),
            format!("eye ({:.2}, {:.2}, {:.2})  target ({:.2}, {:.2}, {:.2})",
                e.x, e.y, e.z, orbit.target.x, orbit.target.y, orbit.target.z),
            String::from("drag: orbit   right-drag: pan   scroll: zoom   R: reset   C: print camera   S: save PNG   Esc: quit"),
            message.clone(),
        ];
        draw_rectangle(0.0, 0.0, screen_width(), 88.0, MqColor::new(0.0, 0.0, 0.0, 0.55));
        for (i, line) in lines.iter().enumerate() {
            draw_text(line, 12.0, 22.0 + 20.0 * i as f32, 20.0, macroquad::prelude::WHITE);
        }

        next_frame().await;
    }
    std::process::exit(0); // also stops the render thread
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_starts_exactly_at_the_given_camera() {
        let eye = Vec3::new(4.5, 1.5, 1.2);
        let target = Vec3::new(0.0, 1.0, 0.0);
        let orbit = Orbit::looking_from(eye, target);
        assert!((orbit.eye() - eye).length() < 1e-4, "eye = {:?}", orbit.eye());
    }

    #[test]
    fn pan_directions_are_perpendicular_to_the_view() {
        let orbit = Orbit::looking_from(Vec3::new(3.0, 2.0, 4.0), Vec3::ZERO);
        let (right, up) = orbit.right_and_up();
        assert!(right.dot(orbit.back()).abs() < 1e-5);
        assert!(up.dot(orbit.back()).abs() < 1e-5);
        assert!(up.y > 0.0); // "up" on screen points up in the world
    }
}
