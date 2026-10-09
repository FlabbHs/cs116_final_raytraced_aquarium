use crate::camera::Camera;
use crate::film::{Film, Color};
use crate::material::shade_pixel;
use crate::scene::Scene;

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 768;

pub fn render(camera: &Camera, scene: &Scene) -> Film {
    let background_color = Color::new(0.05, 0.05, 0.08);

    let mut film = Film::new(WIDTH, HEIGHT);

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let s = (x as f32 + 0.5) / WIDTH as f32;
            let t = 1.0 - (y as f32 + 0.5) / HEIGHT as f32;

            let ray = camera.ray(s, t);
            let view_dir = -ray.direction;

            let pixel_color = match scene.closest_hit(ray.origin, ray.direction, 0.001, f32::INFINITY) {
                Some(hit) => shade_pixel(&hit, view_dir, scene),
                None => background_color,
            };

            film.set_pixel(x, y, pixel_color);
        }
    }

    film
}