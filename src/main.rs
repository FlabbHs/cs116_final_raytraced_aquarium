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
mod optics;
mod cylinder;
mod bvh;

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
use cylinder::Cylinder;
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
    Material { diffuse: color, specular: Color::black(), shininess: 1.0, texture: None, mirror: 0.0, transparency: 0.0, ior: 1.0, absorption: Color::black() }
}

// Blinn-Phong: a white specular highlight with the given shininess.
fn blinn_phong(color: Color, shininess: f32) -> Material {
    Material { diffuse: color, specular: Color::white(), shininess, texture: None, mirror: 0.0, transparency: 0.0, ior: 1.0, absorption: Color::black() }
}

// Grey, low-gloss ground shared by every image.
fn ground_material() -> Material {
    Material {
        diffuse: Color::new(0.6, 0.6, 0.6),
        specular: Color::new(0.1, 0.1, 0.1),
        shininess: 8.0,
        texture: None,
        mirror: 0.0,
        transparency: 0.0,
        ior: 1.0,
        absorption: Color::black(),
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

// Clear glass: almost no diffuse color of its own, a sharp highlight, and k_t = 1.
fn glass(ior: f32) -> Material {
    Material {
        diffuse: Color::black(),
        specular: Color::white(),
        shininess: 200.0,
        texture: None,
        mirror: 0.0,
        transparency: 1.0,
        ior,
        absorption: Color::black(),
    }
}

// Water: refracts like water and absorbs red fastest, then green, then blue,
// so the more water light passes through, the more blue-green it turns.
fn water() -> Material {
    Material { absorption: Color::new(0.45, 0.09, 0.05), ..glass(1.33) }
}

// A perfect-ish mirror: dark base color plus k_m of the reflected color.
fn mirror(km: f32) -> Material {
    Material { mirror: km, ..blinn_phong(Color::new(0.05, 0.05, 0.05), 100.0) }
}

// Steps 1-3 test: a glass sphere and a water sphere in front of colored
// spheres, plus a mirror sphere, so reflection and refraction are both visible.
#[allow(dead_code)]
fn refraction_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    scene.add(make_sphere(Vec3::new(-1.1, 1.0, 0.0), 1.0, glass(1.5)));
    scene.add(make_sphere(Vec3::new(1.1, 1.0, 0.0), 1.0, glass(1.33)));
    scene.add(make_sphere(Vec3::new(0.0, 0.8, -3.0), 0.8, mirror(0.9)));

    // Colored balls behind the glass to show the bending
    scene.add(make_sphere(Vec3::new(-2.2, 0.5, -2.5), 0.5, blinn_phong(Color::red(), 32.0)));
    scene.add(make_sphere(Vec3::new(-1.0, 0.5, -4.0), 0.5, blinn_phong(Color::yellow(), 32.0)));
    scene.add(make_sphere(Vec3::new(1.4, 0.5, -2.2), 0.5, blinn_phong(Color::green(), 32.0)));
    scene.add(make_sphere(Vec3::new(2.6, 0.5, -3.5), 0.5, blinn_phong(Color::blue(), 32.0)));

    scene.add_light(PointLight::new(Vec3::new(4.0, 6.0, 5.0), Color::white()));
    let camera = Camera::new(Vec3::new(0.0, 2.0, 6.0), Vec3::new(0.0, 0.8, -1.0), Vec3::Y, 45.0, aspect);
    save("renders/refraction_test.png", &camera, &scene);
}

// A single glass sphere on the ground, with three colored balls behind it
// so you can see the glass bend (and flip) what's behind it.
#[allow(dead_code)]
fn glass_sphere_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    scene.add(make_sphere(Vec3::new(0.0, 1.0, 0.0), 1.0, glass(1.5)));

    scene.add(make_sphere(Vec3::new(-1.2, 0.5, -3.0), 0.5, blinn_phong(Color::red(), 10.0)));
    scene.add(make_sphere(Vec3::new(0.0, 0.5, -3.5), 0.5, blinn_phong(Color::green(), 10.0)));
    scene.add(make_sphere(Vec3::new(1.2, 0.5, -3.0), 0.5, blinn_phong(Color::blue(), 10.0)));

    scene.add_light(PointLight::new(Vec3::new(4.0, 6.0, 5.0), Color::white()));
    let camera = Camera::new(Vec3::new(0.0, 1.5, 5.0), Vec3::new(0.0, 0.9, 0.0), Vec3::Y, 45.0, aspect);
    save("renders/glass_sphere.png", &camera, &scene);
}

// A closed cylinder standing on its bottom cap at `base`.
fn make_cylinder(base: Vec3, radius: f32, height: f32, material: Material) -> Object {
    Object::new(
        Box::new(Cylinder::new(radius, height)),
        Transform::new(Vec3::ZERO, Vec3::ONE, base),
        material,
    )
}

// Step 5 test: a column of water (no glass wall yet) with a ball inside it
// and colored balls behind it.
#[allow(dead_code)]
fn water_cylinder_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    scene.add(make_cylinder(Vec3::ZERO, 1.2, 3.0, water()));
    scene.add(make_sphere(Vec3::new(0.0, 1.0, 0.0), 0.4, blinn_phong(Color::yellow(), 32.0)));

    scene.add(make_sphere(Vec3::new(-1.6, 0.5, -3.0), 0.5, blinn_phong(Color::red(), 32.0)));
    scene.add(make_sphere(Vec3::new(0.0, 0.5, -3.5), 0.5, blinn_phong(Color::green(), 32.0)));
    scene.add(make_sphere(Vec3::new(1.6, 0.5, -3.0), 0.5, blinn_phong(Color::blue(), 32.0)));

    scene.add_light(PointLight::new(Vec3::new(4.0, 6.0, 5.0), Color::white()));
    let camera = Camera::new(Vec3::new(0.0, 2.5, 7.0), Vec3::new(0.0, 1.3, 0.0), Vec3::Y, 45.0, aspect);
    save("renders/beer_lambert_water_cylinder.png", &camera, &scene);
}

// A sealed cylindrical tank standing on `base`: a solid glass cylinder with a
// water cylinder inside it, `wall` thinner on every side. The glass left over
// forms the side walls, the bottom, and a lid.
fn add_tank(scene: &mut Scene, base: Vec3, radius: f32, height: f32, wall: f32) {
    scene.add(make_cylinder(base, radius, height, glass(1.5)));
    scene.add(make_cylinder(base + Vec3::new(0.0, wall, 0.0), radius - wall, height - 2.0 * wall, water()));
}

// Glass wall test: the water column from before, now inside a glass tank.
#[allow(dead_code)]
fn glass_tank_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    add_tank(&mut scene, Vec3::ZERO, 1.2, 3.0, 0.08);
    scene.add(make_sphere(Vec3::new(0.0, 1.0, 0.0), 0.4, blinn_phong(Color::yellow(), 32.0)));

    scene.add(make_sphere(Vec3::new(-1.6, 0.5, -3.0), 0.5, blinn_phong(Color::red(), 32.0)));
    scene.add(make_sphere(Vec3::new(0.0, 0.5, -3.5), 0.5, blinn_phong(Color::green(), 32.0)));
    scene.add(make_sphere(Vec3::new(1.6, 0.5, -3.0), 0.5, blinn_phong(Color::blue(), 32.0)));

    scene.add_light(PointLight::new(Vec3::new(4.0, 6.0, 5.0), Color::white()));
    let camera = Camera::new(Vec3::new(0.0, 2.5, 7.0), Vec3::new(0.0, 1.3, 0.0), Vec3::Y, 45.0, aspect);
    save("renders/glass_tank.png", &camera, &scene);
}

// Loads an .obj file and places it with the given transform.
fn load_mesh_at(path: &str, transform: Transform, material: Material) -> Object {
    let mesh = PolyMesh::from_obj(path).unwrap_or_else(|e| panic!("{}", e));
    Object::new(Box::new(mesh), transform, material)
}

// Speed benchmark: a mesh (Suzanne, ~1900 triangles) inside the glass tank,
// a stand-in for a fish. Every ray that reaches her has been through
// several refractions first, so this is the expensive case.
fn mesh_tank_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    add_tank(&mut scene, Vec3::ZERO, 1.2, 3.0, 0.08);
    scene.add(load_mesh_at(
        "assets/suzanne_smooth.obj",
        Transform::new(Vec3::ZERO, Vec3::splat(0.5), Vec3::new(0.0, 1.3, 0.0)),
        blinn_phong(Color::new(1.0, 0.55, 0.1), 32.0),
    ));

    scene.add(make_sphere(Vec3::new(-1.6, 0.5, -3.0), 0.5, blinn_phong(Color::red(), 32.0)));
    scene.add(make_sphere(Vec3::new(0.0, 0.5, -3.5), 0.5, blinn_phong(Color::green(), 32.0)));
    scene.add(make_sphere(Vec3::new(1.6, 0.5, -3.0), 0.5, blinn_phong(Color::blue(), 32.0)));

    scene.add_light(PointLight::new(Vec3::new(4.0, 6.0, 5.0), Color::white()));
    let camera = Camera::new(Vec3::new(0.0, 2.5, 7.0), Vec3::new(0.0, 1.3, 0.0), Vec3::Y, 45.0, aspect);
    save("renders/mesh_tank.png", &camera, &scene);
}

fn main() {
    mesh_tank_test();
    // glass_tank_test();
    // water_cylinder_test();
    // glass_sphere_test();
    // refraction_test();
    // earth_test(); // Stage 4 render
}

#[allow(dead_code)]
fn earth_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;

    {
        let earth_tex = Arc::new(Texture::load("assets/earth-map.jpg").unwrap_or_else(|e| panic!("{}", e)));
        let earth = Material {
            diffuse: Color::white(), // white, so the map's colors show as they are
            specular: Color::new(0.2, 0.2, 0.2),
            shininess: 32.0,
            texture: Some(earth_tex),
            mirror: 0.0,
            transparency: 0.0,
            ior: 1.0,
            absorption: Color::black(),
        };
        let mut scene = Scene::new();
        add_stars(&mut scene, 300);
        scene.add(make_sphere(Vec3::ZERO, 1.0, earth));
        scene.add_light(PointLight::new(Vec3::new(3.0, 2.0, 15.0), Color::white()));
        let camera = Camera::new(Vec3::new(2.0, 0.0, 4.0), Vec3::ZERO, Vec3::Y, 45.0, aspect);
        save("renders/earth_test.png", &camera, &scene);
    }
}