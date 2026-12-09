use glam::Vec3;
use crate::film::Color;

// Mirror direction d about the normal n:  r = d - 2(d · n) n
pub fn reflect(d: Vec3, n: Vec3) -> Vec3 {
    d - 2.0 * d.dot(n) * n
}

// Snell's law: n1 sin(theta_i) = n2 sin(theta_t), with eta = n1 / n2.
// d: unit incoming direction, n: unit normal facing the incoming ray (d · n < 0).
// Returns the unit refracted direction, or None on total internal reflection.
pub fn refract(d: Vec3, n: Vec3, eta: f32) -> Option<Vec3> {
    let cos_i = -d.dot(n);
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
    if sin2_t > 1.0 {
        return None; // total internal reflection
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    Some((eta * d + (eta * cos_i - cos_t) * n).normalize())
}

// Cosine that Schlick's formula needs: the angle on the less dense side
// (the side with the smaller index of refraction).
// Going into a denser material (n1 <= n2): angle between the incoming ray and the normal.
// Going into a less dense one: angle between the transmitted ray and the normal.
pub fn fresnel_cos(d: Vec3, t: Vec3, n_f: Vec3, into_denser: bool) -> f32 {
    if into_denser { -d.dot(n_f) } else { -t.dot(n_f) }
}

// Schlick's approximation of the Fresnel reflectance R (fraction reflected)
// at a boundary between materials with indices n1 and n2.
// R0 = ((n1 - n2) / (n1 + n2))^2 is the reflectance looking straight on.
// With air on one side (n1 = 1) this is the usual ((ior - 1) / (ior + 1))^2.
pub fn schlick(cos: f32, n1: f32, n2: f32) -> f32 {
    let r0 = ((n1 - n2) / (n1 + n2)).powi(2);
    r0 + (1.0 - r0) * (1.0 - cos.clamp(0.0, 1.0)).powi(5)
}

// Beer-Lambert law: the fraction of light left after traveling `distance`
// through a material with absorption coefficient sigma, per color channel:
//     T = exp(-sigma * distance)
pub fn beer_lambert(sigma: Color, distance: f32) -> Color {
    Color::new(
        (-sigma.r * distance).exp(),
        (-sigma.g * distance).exp(),
        (-sigma.b * distance).exp(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn reflect_bounces_off_floor() {
        let d = Vec3::new(1.0, -1.0, 0.0).normalize();
        let r = reflect(d, Vec3::Y);
        assert!(close(r, Vec3::new(1.0, 1.0, 0.0).normalize()));
    }

    #[test]
    fn refract_straight_on_does_not_bend() {
        let t = refract(-Vec3::Y, Vec3::Y, 1.0 / 1.5).unwrap();
        assert!(close(t, -Vec3::Y));
    }

    #[test]
    fn refract_obeys_snells_law() {
        let d = Vec3::new(1.0, -1.0, 0.0).normalize(); // 45 degrees
        let eta = 1.0 / 1.33;
        let t = refract(d, Vec3::Y, eta).unwrap();
        let sin_i = d.x;
        let sin_t = t.x;
        assert!((sin_i * eta - sin_t).abs() < 1e-5);
    }

    #[test]
    fn total_internal_reflection_from_inside_glass() {
        // Leaving glass at a grazing angle: past the ~42 degree critical angle
        let d = Vec3::new(0.9, -0.1, 0.0).normalize();
        assert!(refract(d, Vec3::Y, 1.5).is_none());
    }

    #[test]
    fn beer_lambert_absorbs_more_with_distance() {
        let sigma = Color::new(0.5, 0.1, 0.0);
        let near = beer_lambert(sigma, 1.0);
        let far = beer_lambert(sigma, 4.0);
        assert!(far.r < near.r && far.g < near.g); // deeper = darker
        assert!(far.r < far.g);                     // red fades first
        assert!((far.b - 1.0).abs() < 1e-6);        // sigma 0 = no absorption
        assert!((beer_lambert(sigma, 0.0).r - 1.0).abs() < 1e-6);
    }

    #[test]
    fn schlick_limits() {
        assert!((schlick(1.0, 1.0, 1.5) - 0.04).abs() < 1e-5); // straight on: 4% for glass
        assert!((schlick(0.0, 1.0, 1.5) - 1.0).abs() < 1e-5);  // grazing: everything reflects
    }

    #[test]
    fn glass_water_boundary_reflects_much_less_than_air_glass() {
        // Glass and water have similar indices, so very little reflects between them
        let air_glass = schlick(1.0, 1.0, 1.5);
        let glass_water = schlick(1.0, 1.5, 1.33);
        assert!(glass_water < air_glass / 10.0);
    }
}
