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
        scene.add(load_mesh("assets/backdrop.obj", lambert(Color::white())));
        scene.add(load_mesh("assets/table.obj",    lambert(Color::new(0.757, 0.604, 0.420))));
        scene.add(load_mesh("assets/vase.obj",     blinn_phong(Color::yellow(), 64.0)));

        scene.add_light(PointLight::new(Vec3::new(3.0, 2.0, 2.0), Color::white()));
        scene.add_light(PointLight::new(Vec3::new(-3.0, 2.0, 2.0), Color::yellow()));

        let camera = Camera::new(Vec3::new(13.0, 7.0, 11.0), Vec3::new(0.0, 0.7, 0.0), Vec3::Y, 45.0, aspect);
        save("renders/vase_scene_far_view.png", &camera, &scene);

        let camera = Camera::new(Vec3::new(-4.6, 4.0, 0.17), Vec3::new(0.0, 0.7, 0.0), Vec3::Y, 45.0, aspect);
        save("renders/vase_scene_top_left_view.png", &camera, &scene);

        let camera = Camera::new(Vec3::new(-10.0, 0.4, 0.6), Vec3::new(0.0, 0.7, 0.0), Vec3::Y, 45.0, aspect);
        save("renders/vase_scene_under_view.png", &camera, &scene);
    }
}