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
mod cuboid;
mod viewer;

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
use polymesh::PolyMesh;
use texture::Texture;
use cylinder::Cylinder;
use cuboid::Cuboid;
use std::sync::Arc;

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


// Anti-aliasing: SAMPLES x SAMPLES jittered rays per pixel (4 -> 16 samples).
const SAMPLES: u32 = 4;

fn save(name: &str, camera: &Camera, scene: &Scene) {
    save_with_samples(name, camera, scene, SAMPLES);
}

// Same as save, with a chosen number of samples per side (1 = no anti-aliasing).
fn save_with_samples(name: &str, camera: &Camera, scene: &Scene, samples_per_side: u32) {
    save_at(name, camera, scene, WIDTH, HEIGHT, samples_per_side);
}

// Final images (the aquarium): 1920 x 1080, 16:9 like the 1080p video.
const HERO_WIDTH: u32 = 1920;
const HERO_HEIGHT: u32 = 1080;

// Renders at any size. The camera's aspect must be width / height.
fn save_at(name: &str, camera: &Camera, scene: &Scene, width: u32, height: u32, samples_per_side: u32) {
    println!("Rendering {}...", name);
    let film = render(camera, scene, width, height, samples_per_side);
    if let Err(e) = film.save(name) {
        eprintln!("failed to save {}: {}", name, e);
    }
}

fn next_random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32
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

// Tanks float this far above the surface they stand on. If the glass bottom and
// the floor were at exactly the same height, a ray would hit both at the same t
// and rounding would pick one or the other pixel by pixel ("z-fighting"), which
// showed up as noise in the tank's bottom. 
const SIT_GAP: f32 = 0.002;

// A sealed cylindrical tank standing on `base`: a solid glass cylinder with a
// water cylinder inside it, `wall` thinner on every side. The glass left over
// forms the side walls, the bottom, and a lid.
fn add_tank(scene: &mut Scene, base: Vec3, radius: f32, height: f32, wall: f32) {
    let base = base + Vec3::new(0.0, SIT_GAP, 0.0);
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
#[allow(dead_code)]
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
    // Anti-aliasing before/after: 1 ray per pixel vs 16 jittered rays per pixel
    save_with_samples("renders/mesh_tank_no_aa.png", &camera, &scene, 1);
    save("renders/mesh_tank.png", &camera, &scene);
}

// A closed box standing on its bottom face at `base` (the center of the bottom),
// `size` = (width along x, height along y, depth along z).
fn make_cuboid(base: Vec3, size: Vec3, material: Material) -> Object {
    Object::new(
        Box::new(Cuboid::new(size.x, size.y, size.z)),
        Transform::new(Vec3::ZERO, Vec3::ONE, base),
        material,
    )
}

// A sealed rectangular tank standing on `base`: a solid glass box with a water
// box inside it, `wall` thinner on every side. Same idea as add_tank: the glass
// left over forms the four walls, the bottom, and a lid.
fn add_box_tank(scene: &mut Scene, base: Vec3, size: Vec3, wall: f32) {
    add_box_tank_with(scene, base, size, wall, glass(1.5), water());
}

// add_box_tank with chosen glass and water materials (used for the no-refraction comparison).
fn add_box_tank_with(scene: &mut Scene, base: Vec3, size: Vec3, wall: f32, glass_mat: Material, water_mat: Material) {
    let base = base + Vec3::new(0.0, SIT_GAP, 0.0);
    scene.add(make_cuboid(base, size, glass_mat));
    scene.add(make_cuboid(base + Vec3::new(0.0, wall, 0.0), size - Vec3::splat(2.0 * wall), water_mat));
}

// Box tank test: Suzanne in a rectangular tank, viewed a little from the side
// so the front and side walls both show.
#[allow(dead_code)]
fn box_tank_test() {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    add_box_tank(&mut scene, Vec3::ZERO, Vec3::new(3.2, 2.2, 1.8), 0.06);
    scene.add(load_mesh_at(
        "assets/suzanne_smooth.obj",
        Transform::new(Vec3::ZERO, Vec3::splat(0.5), Vec3::new(0.0, 1.1, 0.0)),
        blinn_phong(Color::new(1.0, 0.55, 0.1), 32.0),
    ));

    scene.add(make_sphere(Vec3::new(-1.6, 0.5, -3.0), 0.5, blinn_phong(Color::red(), 32.0)));
    scene.add(make_sphere(Vec3::new(0.0, 0.5, -3.5), 0.5, blinn_phong(Color::green(), 32.0)));
    scene.add(make_sphere(Vec3::new(1.6, 0.5, -3.0), 0.5, blinn_phong(Color::blue(), 32.0)));

    scene.add_light(PointLight::new(Vec3::new(4.0, 6.0, 5.0), Color::white()));
    let camera = Camera::new(Vec3::new(2.5, 2.5, 6.5), Vec3::new(0.0, 1.0, 0.0), Vec3::Y, 45.0, aspect);
    save("renders/box_tank.png", &camera, &scene);
}

// A school of fish: `count` copies of one mesh scattered in an ellipsoid around
// `center` (half-widths `spread`), all swimming roughly toward `heading` degrees
// (rotation around y), each with a slightly different angle and size.
// The mesh is loaded once and shared (instancing). Fish are kept at least
// `min_gap` apart so they don't overlap; change `seed` for a different layout.
fn add_school(
    scene: &mut Scene,
    path: &str,
    material: Material,
    count: usize,
    center: Vec3,
    spread: Vec3,
    heading: f32,
    min_gap: f32,
    seed: u32,
) {
    let mesh = Arc::new(PolyMesh::from_obj(path).unwrap_or_else(|e| panic!("{}", e)));
    let mut seed = seed;
    let mut rand = |lo: f32, hi: f32| lo + (hi - lo) * next_random(&mut seed);

    let mut placed: Vec<Vec3> = Vec::new();
    let mut attempts = 0;
    while placed.len() < count && attempts < count * 200 {
        attempts += 1;

        // Random point inside the ellipsoid (try again if it lands outside)
        let r = Vec3::new(rand(-1.0, 1.0), rand(-1.0, 1.0), rand(-1.0, 1.0));
        if r.length_squared() > 1.0 {
            continue;
        }
        let position = center + r * spread;
        if placed.iter().any(|&q| q.distance(position) < min_gap) {
            continue; // too close to a fish already placed
        }
        placed.push(position);

        let rotate = Vec3::new(
            rand(-8.0, 8.0),                    // nose a little up or down
            heading + rand(-20.0, 20.0),        // mostly the same direction as the school
            rand(-5.0, 5.0),                    // slight roll
        );
        let scale = Vec3::splat(rand(0.85, 1.15)); // some fish a bit bigger than others
        scene.add(Object::new(Box::new(mesh.clone()), Transform::new(rotate, scale, position), material.clone()));
    }
    if placed.len() < count {
        eprintln!("add_school: only fit {} of {} fish; try a bigger spread or smaller min_gap", placed.len(), count);
    }
}

// A material that takes its color from an image texture (the model's base color map).
fn textured(path: &str, specular: f32, shininess: f32) -> Material {
    let tex = Arc::new(Texture::load(path).unwrap_or_else(|e| panic!("{}", e)));
    Material {
        diffuse: Color::white(), // white, so the texture's colors show as they are
        specular: Color::new(specular, specular, specular),
        shininess,
        texture: Some(tex),
        ..lambert(Color::white())
    }
}

// The aquarium: models exported from assets/Aquarium/aquarium_scene.blend.
// Every .obj was exported from the same Blender scene, so they already line up
// with each other. tank_ref.obj (not rendered) gave the tank's exact corners:
// x -1..1, y -1..1, z -2.349..2.349 -- 2 wide, 2 tall, 4.698 long along z.
// Everything is lifted by 1 so the tank's bottom sits on the floor at y = 0.
// refract = false gives the glass and water an index of refraction of 1.0 (the same
// as air): rays pass straight through without bending or reflecting, but the water
// still absorbs (tints). Used for the refraction before/after comparison.
fn build_aquarium(refract: bool) -> Scene {
    let mut scene = Scene::new();
    scene.add(make_ground(ground_material()));

    let lift = Vec3::new(0.0, 1.0 + SIT_GAP, 0.0);
    let placed = || Transform::new(Vec3::ZERO, Vec3::ONE, lift);

    // Glass + water box matching tank_ref.obj (add_box_tank adds SIT_GAP itself)
    let tank_size = Vec3::new(2.0, 2.0, 4.698);
    if refract {
        add_box_tank(&mut scene, Vec3::ZERO, tank_size, 0.02);
    } else {
        let flat_water = Material { ior: 1.0, ..water() };
        add_box_tank_with(&mut scene, Vec3::ZERO, tank_size, 0.02, glass(1.0), flat_water);
    }

    let tex = "assets/Aquarium/aquarium_tank/textures";
    scene.add(load_mesh_at("assets/dirt.obj", placed(), textured(&format!("{tex}/Dirt_Base_Color.png"), 0.05, 8.0)));
    scene.add(load_mesh_at("assets/root.obj", placed(), textured(&format!("{tex}/Root_Base_Color.png"), 0.1, 16.0)));
    scene.add(load_mesh_at("assets/plant1.obj", placed(), textured(&format!("{tex}/None_Base_Color.png"), 0.2, 32.0)));
    scene.add(load_mesh_at("assets/plant2.obj", placed(), textured(&format!("{tex}/None_Base_Color.png"), 0.2, 32.0)));
    // A school of neon tetras in the open water above the dirt, swimming along
    // the tank's length (the model points along z, so heading 0 = along the tank)
    let tetra = textured("assets/Aquarium/fish_model/tetra neon 2.png", 0.6, 64.0);
    add_school(
        &mut scene,
        "assets/tetra.obj",
        tetra,
        10,                          // how many fish
        Vec3::new(0.2, 1.25, 0.0),   // center of the school (world space)
        Vec3::new(0.55, 0.35, 1.6),  // half-size of the school: x (front-back), y (up-down), z (along tank)
        0.0,                         // heading in degrees around y
        0.32,                        // minimum distance between fish centers
        2024,                        // random seed: change for a different arrangement
    );

    // A light above the tank, like an aquarium lamp, and a dim fill from the front
    scene.add_light(PointLight::new(Vec3::new(0.5, 5.0, 0.0), Color::new(0.9, 0.9, 0.85)));
    scene.add_light(PointLight::new(Vec3::new(6.0, 3.0, 2.0), Color::new(0.3, 0.3, 0.3)));

    scene
}

// The hero camera: where it is and what it looks at. The interactive viewer
// starts here too (press C in the viewer to print a new pair to paste here).
const HERO_EYE: Vec3 = Vec3::new(4.5, 1.5, 1.2);
const HERO_TARGET: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn aquarium_scene() {
    let aspect = HERO_WIDTH as f32 / HERO_HEIGHT as f32;
    let scene = build_aquarium(true);

    // Looking at the long side of the tank (from +x)
    let camera = Camera::new(HERO_EYE, HERO_TARGET, Vec3::Y, 45.0, aspect);
    save_at("renders/aquarium.png", &camera, &scene, HERO_WIDTH, HERO_HEIGHT, SAMPLES);
}

// Opens the interactive viewer window on the aquarium, starting at the hero camera.
fn view_aquarium() {
    let scene = build_aquarium(true);
    let start = viewer::Orbit::looking_from(HERO_EYE, HERO_TARGET);
    let conf = macroquad::window::Conf {
        window_title: String::from("Ray traced aquarium"),
        window_width: viewer::VIEW_WIDTH as i32,
        window_height: viewer::VIEW_HEIGHT as i32,
        ..Default::default()
    };
    macroquad::Window::from_config(conf, viewer::run(scene, start));
}

// Before/after for refraction: the hero image with glass and water at IOR 1.0.
fn aquarium_no_refraction() {
    let aspect = HERO_WIDTH as f32 / HERO_HEIGHT as f32;
    let scene = build_aquarium(false);
    let camera = Camera::new(HERO_EYE, HERO_TARGET, Vec3::Y, 45.0, aspect);
    save_at("renders/aquarium_norefract.png", &camera, &scene, HERO_WIDTH, HERO_HEIGHT, SAMPLES);
}

fn main() {
    // cargo run --release -- --view        opens the interactive viewer
    // cargo run --release -- --norefract   renders the no-refraction comparison
    // cargo run --release                  renders the still images
    if std::env::args().any(|a| a == "--view") {
        view_aquarium();
        return;
    }
    if std::env::args().any(|a| a == "--norefract") {
        aquarium_no_refraction();
        return;
    }
    aquarium_scene();
    // box_tank_test();
    // mesh_tank_test();
    // glass_tank_test();
    // water_cylinder_test();
    // glass_sphere_test();
    // refraction_test();
}
