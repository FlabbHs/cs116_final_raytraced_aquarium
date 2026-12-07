use glam::Vec2;
use crate::film::Color;

// An image texture: a grid of texels (texture pixels), row 0 = top of the image.
pub struct Texture {
    pub w: usize,
    pub h: usize,
    texels: Vec<Color>,
}

impl Texture {
    // Reads a .jpg or .png into a grid of Colors (each channel 0..1).
    pub fn load(path: &str) -> Result<Texture, String> {
        let img = image::open(path)
            .map_err(|e| format!("could not load {}: {}", path, e))?
            .to_rgb8();
        let (w, h) = (img.width() as usize, img.height() as usize);

        let mut texels = Vec::with_capacity(w * h);
        for pixel in img.pixels() {
            let [r, g, b] = pixel.0; // 0..255 each
            texels.push(Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0));
        }
        Ok(Texture { w, h, texels })
    }

    // Texel at column x, row y. REPEAT wrap: x = w wraps back to 0.
    pub fn texel(&self, x: i32, y: i32) -> Color {
        let x = x.rem_euclid(self.w as i32) as usize; // rem_euclid: never negative
        let y = y.rem_euclid(self.h as i32) as usize;
        self.texels[y * self.w + x]
    }

    // Nearest: scale (u, v) up to texel units and round down (L13 slide 13).
    pub fn sample_nearest(&self, uv: Vec2) -> Color {
        let x = (uv.x * self.w as f32).floor() as i32;
        let y = (uv.y * self.h as f32).floor() as i32;
        self.texel(x, y)
    }
}