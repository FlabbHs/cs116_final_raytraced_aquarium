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
mod polymesh;
mod texture;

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
use polymesh::PolyMesh;
use texture::Texture;
use std::sync::Arc;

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

// Square pyramid
fn make_pyramid(smooth: bool, transform: Transform, material: Material) -> Object {
    let vertices = vec![
        Vec3::new(-1.0, 0.0,  1.0), // 0
        Vec3::new( 1.0, 0.0,  1.0), // 1
        Vec3::new( 1.0, 0.0, -1.0), // 2
        Vec3::new(-1.0, 0.0, -1.0), // 3
        Vec3::new( 0.0, 1.5,  0.0), // 4 apex
    ];
    // One normal per flat face: (b - a) x (c - a) for a triangle of that face
    let normals = vec![
        Vec3::new( 0.0, -1.0,  0.0).normalize(), // 0 base
        Vec3::new( 0.0,  2.0,  3.0).normalize(), // 1 front
        Vec3::new( 3.0,  2.0,  0.0).normalize(), // 2 right
        Vec3::new( 0.0,  2.0, -3.0).normalize(), // 3 back
        Vec3::new(-3.0,  2.0,  0.0).normalize(), // 4 left
    ];
    let triangles = vec![
        [0, 3, 2], [0, 2, 1], // base
        [0, 1, 4],            // front
        [1, 2, 4],            // right
        [2, 3, 4],            // back
        [3, 0, 4],            // left
    ];
    // Every corner of a triangle uses its face's normal
    let tri_normals = vec![
        [0, 0, 0], [0, 0, 0],
        [1, 1, 1],
        [2, 2, 2],
        [3, 3, 3],
        [4, 4, 4],
    ];

    let mut mesh = PolyMesh::new(vertices, normals, triangles, tri_normals);
    if smooth {
        mesh.compute_vertex_normals();
    }
    Object::new(Box::new(mesh), transform, material)
}

// The ground: the y = 0 plane, with no rotation or translation.
fn make_ground(material: Material) -> Object {
    Object::new(
        Box::new(Plane::new()),
        Transform::new(Vec3::ZERO, Vec3::ONE, Vec3::ZERO),
        material,
    )
}

// Loads an .obj file as an object.
fn load_mesh(path: &str, material: Material) -> Object {
    let mesh = PolyMesh::from_obj(path).unwrap_or_else(|e| panic!("{}", e));
    Object::new(
        Box::new(mesh),
        Transform::new(Vec3::ZERO, Vec3::ONE, Vec3::ZERO),
        material,
    )
}

// Lambert: specular black, so the highlight term vanishes.
fn lambert(color: Color) -> Material {
    Material { diffuse: color, specular: Color::black(), shininess: 1.0, texture: None }
}

// Blinn-Phong: a white specular highlight with the given shininess.
fn blinn_phong(color: Color, shininess: f32) -> Material {
    Material { diffuse: color, specular: Color::white(), shininess, texture: None }
}

// Grey, low-gloss ground shared by every image.
fn ground_material() -> Material {
    Material {
        diffuse: Color::new(0.6, 0.6, 0.6),
        specular: Color::new(0.1, 0.1, 0.1),
        shininess: 8.0,
        texture: None,
    }
}


fn save(name: &str, camera: &Camera, scene: &Scene) {
    println!("Rendering {}...", name);
    let film = render(camera, scene);
    if let Err(e) = film.save(name) {
        eprintln!("failed to save {}: {}", name, e);
    }
}

fn next_random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}

fn add_stars(scene: &mut Scene, count: usize) {
    // 12 x white: the 8% ambient term alone gives 0.96, so stars stay
    // bright even in shadow or facing away from the light.
    let star = lambert(Color::white() * 12.0);
    let mut seed = 7;
    for _ in 0..count {
        let x = -50.0 + 100.0 * next_random(&mut seed);  // left..right
        let y = -25.0 + 50.0 * next_random(&mut seed);  // bottom..top
        let r = 0.02 + 0.05 * next_random(&mut seed);   // some stars bigger than others
        scene.add(make_sphere(Vec3::new(x, y, -30.0), r, star.clone()));
    }
}

fn main() {
    let aspect = WIDTH as f32 / HEIGHT as f32;

    {
        let earth_tex = Arc::new(Texture::load("assets/earth-map.jpg").unwrap_or_else(|e| panic!("{}", e)));
        let earth = Material {
            diffuse: Color::white(), // white, so the map's colors show as they are
            specular: Color::new(0.2, 0.2, 0.2),
            shininess: 32.0,
            texture: Some(earth_tex),
        };
        let mut scene = Scene::new();
        add_stars(&mut scene, 300);
        scene.add(make_sphere(Vec3::ZERO, 1.0, earth));
        scene.add_light(PointLight::new(Vec3::new(3.0, 2.0, 15.0), Color::white()));
        let camera = Camera::new(Vec3::new(2.0, 0.0, 4.0), Vec3::ZERO, Vec3::Y, 45.0, aspect);
        save("renders/earth_test.png", &camera, &scene);
    }
}