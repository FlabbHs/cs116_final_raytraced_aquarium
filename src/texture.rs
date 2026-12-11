use glam::Vec2;
use crate::film::Color;

// An image texture: a grid of texels (texture pixels), row 0 = top of the image.
pub struct Texture {
    pub w: usize,
    pub h: usize,
    texels: Vec<Color>,
    alphas: Vec<f32>,      // opacity per texel: 1 = solid, 0 = fully see-through
    pub has_alpha: bool,   // true if any texel is see-through (so cutouts are needed)
}

impl Texture {
    // Reads a .jpg or .png into a grid of Colors (each channel 0..1).
    pub fn load(path: &str) -> Result<Texture, String> {
        let img = image::open(path)
            .map_err(|e| format!("could not load {}: {}", path, e))?
            .to_rgba8(); // images without transparency get alpha = 255 everywhere
        let (w, h) = (img.width() as usize, img.height() as usize);

        let mut texels = Vec::with_capacity(w * h);
        let mut alphas = Vec::with_capacity(w * h);
        for pixel in img.pixels() {
            let [r, g, b, a] = pixel.0; // 0..255 each
            texels.push(Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0));
            alphas.push(a as f32 / 255.0);
        }
        let has_alpha = alphas.iter().any(|&a| a < 1.0);
        Ok(Texture { w, h, texels, alphas, has_alpha })
    }

    // Texel at column x, row y. REPEAT wrap: x = w wraps back to 0.
    pub fn texel(&self, x: i32, y: i32) -> Color {
        let x = x.rem_euclid(self.w as i32) as usize; // rem_euclid: never negative
        let y = y.rem_euclid(self.h as i32) as usize;
        self.texels[y * self.w + x]
    }

    #[allow(dead_code)] // kept for nearest-vs-bilinear comparisons
    // Nearest: scale (u, v) up to texel units and round down (L13 slide 13).
    pub fn sample_nearest(&self, uv: Vec2) -> Color {
        let x = (uv.x * self.w as f32).floor() as i32;
        let y = (uv.y * self.h as f32).floor() as i32;
        self.texel(x, y)
    }

    // Opacity at column x, row y (same REPEAT wrap as texel)
    fn alpha_at(&self, x: i32, y: i32) -> f32 {
        let x = x.rem_euclid(self.w as i32) as usize;
        let y = y.rem_euclid(self.h as i32) as usize;
        self.alphas[y * self.w + x]
    }

    // Bilinear-filtered opacity at (u, v): same blend as sample_bilinear, on alpha.
    // Blending before thresholding gives smooth cutout edges instead of texel stairs.
    pub fn alpha_bilinear(&self, uv: Vec2) -> f32 {
        let x = uv.x * self.w as f32 - 0.5;
        let y = uv.y * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);

        let top = self.alpha_at(x0, y0) * (1.0 - fx) + self.alpha_at(x0 + 1, y0) * fx;
        let bottom = self.alpha_at(x0, y0 + 1) * (1.0 - fx) + self.alpha_at(x0 + 1, y0 + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    // Bilinear: blend the 4 texels around (u, v), weighted by how close each one is.
    // Texel centers sit at half-integers, hence the - 0.5.
    pub fn sample_bilinear(&self, uv: Vec2) -> Color {
        let x = uv.x * self.w as f32 - 0.5;
        let y = uv.y * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0); // 0..1: how far past the left/top texel
        let (x0, y0) = (x0 as i32, y0 as i32);

        let top = self.texel(x0, y0) * (1.0 - fx) + self.texel(x0 + 1, y0) * fx;
        let bottom = self.texel(x0, y0 + 1) * (1.0 - fx) + self.texel(x0 + 1, y0 + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2x1 texture: black on the left, white on the right
    fn two_texels() -> Texture {
        Texture { w: 2, h: 1, texels: vec![Color::black(), Color::white()], alphas: vec![0.0, 1.0], has_alpha: true }
    }

    #[test]
    fn bilinear_matches_texel_at_centers_and_blends_between() {
        let t = two_texels();
        assert!((t.sample_bilinear(Vec2::new(0.25, 0.5)).r - 0.0).abs() < 1e-5); // left center
        assert!((t.sample_bilinear(Vec2::new(0.75, 0.5)).r - 1.0).abs() < 1e-5); // right center
        assert!((t.sample_bilinear(Vec2::new(0.5, 0.5)).r - 0.5).abs() < 1e-5);  // halfway
    }

    #[test]
    fn alpha_is_filtered_the_same_way() {
        let t = two_texels(); // left texel see-through, right one solid
        assert!(t.alpha_bilinear(Vec2::new(0.25, 0.5)) < 1e-5);
        assert!((t.alpha_bilinear(Vec2::new(0.75, 0.5)) - 1.0).abs() < 1e-5);
        assert!((t.alpha_bilinear(Vec2::new(0.5, 0.5)) - 0.5).abs() < 1e-5);
    }
}
