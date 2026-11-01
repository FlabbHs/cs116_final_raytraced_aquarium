mod camera;
mod film;
mod light;
mod material;
mod plane;
mod render;
mod scene;
mod shape;
mod sphere;
mod triangle;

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
use triangle::Triangle;

// A sphere of the given radius centered at `center`, with the given material.
fn make_sphere(center: Vec3, radius: f32, material: Material) -> Object {
    Object::new(
        Box::new(Sphere::new(radius)),
        Transform::new(Vec3::ZERO, Vec3::ONE, center), // rotate, scale, translate
        material,
    )
}

// A single triangle with corners a, b, c, placed with the given transform.
fn make_triangle(a: Vec3, b: Vec3, c: Vec3, transform: Transform, material: Material) -> Object {
    Object::new(Box::new(Triangle::new(a, b, c)), transform, material)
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

    {
        let mut scene = Scene::new();
        scene.add(make_ground(ground_material()));
        let (a, b, c) = (Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0));
        scene.add(make_triangle(a, b, c,
            Transform::new(Vec3::ZERO, Vec3::ONE, Vec3::new(-1.3, 0.0, -1.0)),
            lambert(Color::new(0.9, 0.3, 0.3))));
        scene.add(make_triangle(a, b, c,
            Transform::new(Vec3::new(0.0, 180.0, 0.0), Vec3::ONE, Vec3::new(1.3, 0.0, -1.0)),
            lambert(Color::new(0.3, 0.5, 0.9))));
        scene.add_light(PointLight::new(Vec3::new(2.0, 4.0, 4.0), Color::white()));
        let camera = Camera::new(Vec3::new(0.0, 1.2, 4.0), Vec3::new(0.0, 0.8, -1.0), Vec3::Y, 45.0, aspect);
        save("triangle_test.png", &camera, &scene);        
    }

}