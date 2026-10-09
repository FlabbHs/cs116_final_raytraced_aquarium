mod camera;
mod film;
mod light;
mod material;
mod plane;
mod render;
mod scene;
mod shape;
mod sphere;

use camera::Camera;
use film::Color;
use glam::Vec3;
use light::PointLight;
use material::Material;
use plane::Plane;
use render::{render, WIDTH, HEIGHT};
use scene::Scene;
use shape::{Object, Transform};
use sphere::Sphere;

// A sphere of the given radius centered at `center`, with the given material.
fn make_sphere(center: Vec3, radius: f32, material: Material) -> Object {
    Object::new(
        Box::new(Sphere::new(radius)),
        Transform::new(Vec3::ZERO, Vec3::ONE, center), // rotate, scale, translate
        material,
    )
}

// The ground: the y = 0 plane, with no rotation or translation.
fn make_ground(material: Material) -> Object {
    Object::new(
        Box::new(Plane::new()),
        Transform::new(Vec3::ZERO, Vec3::ONE, Vec3::ZERO),
        material,
    )
}

// Lambert: specular black, so the highlight term vanishes.
fn lambert(color: Color) -> Material {
    Material { diffuse: color, specular: Color::black(), shininess: 1.0 }
}

// Blinn-Phong: a white specular highlight with the given shininess.
fn blinn_phong(color: Color, shininess: f32) -> Material {
    Material { diffuse: color, specular: Color::white(), shininess }
}

// Grey, low-gloss ground shared by every image.
fn ground_material() -> Material {
    Material {
        diffuse: Color::new(0.6, 0.6, 0.6),
        specular: Color::new(0.1, 0.1, 0.1),
        shininess: 8.0,
    }
}

// Four spheres on the ground. Each sphere's center is at y = radius so it
// rests on the plane. `mats` gives the material for each of the four spheres.
fn four_sphere_scene(lights: Vec<PointLight>, mats: [Material; 4]) -> Scene {
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));
    scene.add(make_sphere(Vec3::new(-3.0, 1.0, -1.0), 1.0, mats[0]));
    scene.add(make_sphere(Vec3::new(-1.0, 0.7, 0.5), 0.7, mats[1]));
    scene.add(make_sphere(Vec3::new(1.2, 1.2, -2.0), 1.2, mats[2]));
    scene.add(make_sphere(Vec3::new(3.2, 0.5, 0.0), 0.5, mats[3]));
    for light in lights {
        scene.add_light(light);
    }
    scene
}

fn save(name: &str, camera: &Camera, scene: &Scene) {
    println!("Rendering {}...", name);
    let film = render(camera, scene);
    if let Err(e) = film.save(name) {
        eprintln!("failed to save {}: {}", name, e);
    }
}

fn main() {
    let aspect = WIDTH as f32 / HEIGHT as f32;

    // Image 1: pure Lambert shading (no specular term), two lights.
    // A warm key light from the upper left and a cool fill from the right.
    {
        let scene = four_sphere_scene(
            vec![
                PointLight::new(Vec3::new(-4.0, 6.0, 3.0), Color::new(1.0, 0.85, 0.7) * 1.0),
                PointLight::new(Vec3::new(5.0, 3.0, 4.0), Color::new(0.4, 0.5, 0.9) * 0.6),
            ],
            [
                lambert(Color::new(0.85, 0.2, 0.2)),
                lambert(Color::new(0.2, 0.7, 0.3)),
                lambert(Color::new(0.2, 0.4, 0.9)),
                lambert(Color::new(0.9, 0.8, 0.2)),
            ],
        );
        let camera = Camera::new(
            Vec3::new(0.0, 3.5, 9.0),
            Vec3::new(0.0, 0.5, -1.0),
            Vec3::Y,
            45.0,
            aspect,
        );
        save("image1.png", &camera, &scene);
    }

    // Image 2: Blinn-Phong shading with specular highlights, two colored lights
    // placed on opposite sides so the highlights and shadows fall in different places.
    {
        let scene = four_sphere_scene(
            vec![
                PointLight::new(Vec3::new(-6.0, 5.0, 5.0), Color::white() * 0.9),
                PointLight::new(Vec3::new(6.0, 2.5, -2.0), Color::new(1.0, 0.4, 0.3) * 0.7),
            ],
            [
                blinn_phong(Color::new(0.8, 0.8, 0.9), 32.0),
                blinn_phong(Color::new(0.3, 0.6, 0.9), 64.0),
                blinn_phong(Color::new(0.9, 0.5, 0.2), 16.0),
                blinn_phong(Color::new(0.5, 0.9, 0.5), 96.0),
            ],
        );
        let camera = Camera::new(
            Vec3::new(-7.0, 3.0, 6.0),
            Vec3::new(0.0, 0.5, -1.0),
            Vec3::Y,
            45.0,
            aspect,
        );
        save("image2.png", &camera, &scene);
    }

    // Image 3: mixed. Two spheres Lambert, two Blinn-Phong, from a high angle.
    {
        let scene = four_sphere_scene(
            vec![
                PointLight::new(Vec3::new(3.0, 8.0, 4.0), Color::new(1.0, 0.95, 0.9) * 0.9),
                PointLight::new(Vec3::new(-5.0, 4.0, -3.0), Color::new(0.6, 0.7, 1.0) * 0.7),
            ],
            [
                lambert(Color::new(0.7, 0.3, 0.7)),
                blinn_phong(Color::new(0.2, 0.8, 0.8), 48.0),
                lambert(Color::new(0.9, 0.6, 0.2)),
                blinn_phong(Color::new(0.8, 0.2, 0.3), 24.0),
            ],
        );
        let camera = Camera::new(
            Vec3::new(2.0, 6.0, 7.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::Y,
            45.0,
            aspect,
        );
        save("image3.png", &camera, &scene);
    }

    // Image 4: four spheres of the same color, each with a different shininess
    // (Blinn-Phong power). Low to high, left to right, so the highlight
    // tightens from a broad sheen to a small hard spot.
    {
        let color = Color::new(0.7, 0.1, 0.1);
        let mut scene = Scene::new();
        scene.add(make_ground(ground_material()));
        let shininess = [4.0, 16.0, 64.0, 256.0];
        for (i, p) in shininess.iter().enumerate() {
            let x = -4.5 + i as f32 * 3.0;
            scene.add(make_sphere(Vec3::new(x, 1.0, -1.0), 1.0, blinn_phong(color, *p)));
        }
        scene.add_light(PointLight::new(Vec3::new(0.0, 7.0, 6.0), Color::white() * 0.9));
        scene.add_light(PointLight::new(Vec3::new(-4.0, 3.0, 3.0), Color::new(0.8, 0.8, 1.0) * 0.5));
        let camera = Camera::new(
            Vec3::new(0.0, 3.0, 9.0),
            Vec3::new(0.0, 0.8, -1.0),
            Vec3::Y,
            45.0,
            aspect,
        );
        save("image4.png", &camera, &scene);
    }
}