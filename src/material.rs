use glam::Vec3;
use crate::film::Color;
use crate::scene::Scene;
use crate::shape::Hit;

// Constant ambient term as a fraction of the diffuse color. Keeps shadowed
// regions from going pure black so the geometry stays readable.
const AMBIENT: f32 = 0.08;

// Offset (along the surface normal) for shadow rays, to avoid a surface
// shadowing itself because of floating-point error ("shadow acne").
const SHADOW_BIAS: f32 = 1e-3;

#[derive(Clone, Copy)]
pub struct Material {
    pub diffuse: Color,   // k_d: how strongly the surface scatters light
    pub specular: Color,  // k_s: strength of the highlight (black = pure Lambert)
    pub shininess: f32,   // p: Phong power; higher = tighter, sharper highlight
}

// Blinn-Phong shading of the point described by `hit`.
//   view_dir: unit vector from the surface point toward the eye/camera
//
//   color = ambient + sum over lights of  I * (k_d * max(n·l, 0)
//                                              + k_s * max(n·h, 0)^p)
//
// where l is the direction to the light and h = normalize(l + v) is the
// half-vector. With k_s = 0 this reduces to Lambert shading.
// Lights blocked by another object (hard shadows) contribute nothing.
pub fn shade_pixel(hit: &Hit, view_dir: Vec3, scene: &Scene) -> Color {
    let mat = hit.material;
    let n = hit.n.normalize();
    let v = view_dir.normalize();

    let mut color = mat.diffuse * AMBIENT;

    for light in &scene.lights {
        let to_light = light.position - hit.p;
        let dist = to_light.length();
        let l = to_light / dist;

        let n_dot_l = n.dot(l);
        if n_dot_l <= 0.0 {
            continue; // light is behind the surface
        }

        // Hard shadow: start the ray slightly off the surface and stop at the light
        let shadow_origin = hit.p + n * SHADOW_BIAS;
        if scene.is_occluded(shadow_origin, l, dist) {
            continue;
        }

        let h = (l + v).normalize();
        let n_dot_h = n.dot(h).max(0.0);

        let diffuse = mat.diffuse * n_dot_l;
        let specular = mat.specular * n_dot_h.powf(mat.shininess);

        color = color + light.intensity * (diffuse + specular);
    }

    color
}