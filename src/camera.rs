use glam::Vec3;

pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Ray { origin, direction }
    }
}

pub struct Camera {
    pub origin: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub w: Vec3,
    pub lower_left: Vec3,
    pub horizontal: Vec3,
    pub vertical: Vec3,
}

impl Camera {
    pub fn new(eye: Vec3, target: Vec3, up: Vec3, vfov_deg: f32, aspect: f32) -> Self {
        let theta = vfov_deg.to_radians();
        let h = (theta * 0.5).tan();
        let viewport_h = 2.0 * h;
        let viewport_w = aspect * viewport_h;

        let w = (eye - target).normalize();
        let u = up.cross(w).normalize();
        let v = w.cross(u);

        let horizontal = viewport_w * u;
        let vertical = viewport_h * v;
        let lower_left = eye - horizontal * 0.5 - vertical * 0.5 - w;

        Camera {
            origin: eye,
            u,
            v,
            w,
            lower_left,
            horizontal,
            vertical,
        }
    }

    pub fn ray(&self, s: f32, t: f32) -> Ray {
        let p = self.lower_left + s * self.horizontal + t * self.vertical;
        Ray::new(self.origin, p - self.origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_creation() {
        let cam = Camera::new(
            Vec3::new(-0.5, 3.0, 4.4),
            Vec3::new(0.0, 0.6, 0.0),
            Vec3::Y,
            60.0,
            16.0 / 9.0,
        );
        assert!((cam.origin.x - (-0.5)).abs() < 0.001);
    }

    #[test]
    fn test_rays_at_corners() {
        let cam = Camera::new(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::Y,
            45.0,
            1.0,
        );
        let ray_00 = cam.ray(0.0, 0.0);
        let ray_11 = cam.ray(1.0, 1.0);
        assert_ne!(ray_00.direction, ray_11.direction);
    }
}