use image::{ImageBuffer, Rgb};
use std::ops::{Add, Mul};

#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        Color { r, g, b }
    }

    pub fn black() -> Self {
        Color::new(0.0, 0.0, 0.0)
    }

    pub fn white() -> Self {
        Color::new(1.0, 1.0, 1.0)
    }

    pub fn red() -> Self {
        Color::new(1.0, 0.0, 0.0)
    }

    pub fn yellow() -> Self {
        Color::new(1.0, 1.0, 0.0)
    }

    pub fn green() -> Self {
        Color::new(0.0, 1.0, 0.0)
    }

    pub fn blue() -> Self {
        Color::new(0.0, 0.0, 1.0)
    }
}

// Component-wise color arithmetic, needed by the shading code.
impl Add for Color {
    type Output = Color;
    fn add(self, o: Color) -> Color {
        Color::new(self.r + o.r, self.g + o.g, self.b + o.b)
    }
}

impl Mul<Color> for Color {
    type Output = Color;
    fn mul(self, o: Color) -> Color {
        Color::new(self.r * o.r, self.g * o.g, self.b * o.b)
    }
}

impl Mul<f32> for Color {
    type Output = Color;
    fn mul(self, s: f32) -> Color {
        Color::new(self.r * s, self.g * s, self.b * s)
    }
}

pub struct Film {
    pub width: u32,
    pub height: u32,
    pixels: Vec<Color>,
}

impl Film {
    pub fn new(width: u32, height: u32) -> Self {
        let num_pixels = (width * height) as usize;
        let pixels = vec![Color::black(); num_pixels];
        Film { width, height, pixels }
    }

    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height as f32
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: Color) {
        let index = (y * self.width + x) as usize;
        if index < self.pixels.len() {
            self.pixels[index] = color;
        }
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Color {
        let index = (y * self.width + x) as usize;
        if index < self.pixels.len() {
            self.pixels[index]
        } else {
            Color::black()
        }
    }

    pub fn save(&self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(self.width, self.height);

        for y in 0..self.height {
            for x in 0..self.width {
                let color = self.get_pixel(x, y);
                // Clamp to [0,1] and convert to 8-bit per channel
                let r = (color.r.clamp(0.0, 1.0) * 255.0) as u8;
                let g = (color.g.clamp(0.0, 1.0) * 255.0) as u8;
                let b = (color.b.clamp(0.0, 1.0) * 255.0) as u8;
                img.put_pixel(x, y, Rgb([r, g, b]));
            }
        }

        img.save(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_film_creation() {
        let film = Film::new(100, 100);
        assert_eq!(film.width, 100);
        assert_eq!(film.height, 100);
    }

    #[test]
    fn test_set_and_get_pixel() {
        let mut film = Film::new(10, 10);
        film.set_pixel(5, 5, Color::red());
        let retrieved = film.get_pixel(5, 5);
        assert_eq!(retrieved.r, 1.0);
        assert_eq!(retrieved.g, 0.0);
        assert_eq!(retrieved.b, 0.0);
    }
}