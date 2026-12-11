# Ray Traced Aquarium: Refraction of Glass and Water

**CS 116A Intro to Computer Graphics Final Project**
Sunny Doan

A glass aquarium full of water, plants and a school of neon tetras, rendered by my own
Rust ray tracer (built up over the semester). The project is about light passing through
glass and water: **refraction** (Snell's law, total internal reflection), **Fresnel
reflection** (Schlick's approximation), **nested media** (glass touching water), and
**Beer-Lambert absorption**, which tints the water blue-green the deeper you look into it.
The scene uses **textured meshes** exported from Blender, rendered with a **BVH**,
**multithreading** and **jittered supersampling**, and can be explored in an
**interactive viewer** with progressive rendering.

![Hero image: the aquarium](renders/aquarium.png)

---

## Build and run

Requires [Rust](https://www.rust-lang.org/tools/install).
Everything else (models, textures) is in this repository.

```sh
git clone https://github.com/FlabbHs/cs116_final_raytraced_aquarium.git
cd cs116_final_raytraced_aquarium

cargo run --release                   # renders the hero image -> renders/aquarium.png
cargo run --release -- --norefract    # renders the no-refraction comparison -> renders/aquarium_norefract.png
cargo run --release -- --view         # opens the interactive viewer
cargo test                            # runs the unit tests
```

Always build with `--release`: the debug build is many times slower. The first build
downloads the crates and takes a minute or two. Each render prints its progress, then its
resolution, samples per pixel, thread count and time.

### Interactive viewer (`--view`)

| Control    | Action                                                                                                    |
| ---------- | --------------------------------------------------------------------------------------------------------- |
| Left-drag  | orbit around the tank                                                                                     |
| Right-drag | pan                                                                                                       |
| Scroll     | zoom                                                                                                      |
| R          | reset to the hero camera                                                                                  |
| C          | print the current camera as a line of Rust (paste into `HERO_EYE` / `HERO_TARGET` in `src/main.rs`) |
| S          | save the current view to `renders/view_N.png`                                                           |
| Esc        | quit                                                                                                      |

While the camera moves, the viewer shows quick low-resolution previews (1/8, 1/4, 1/2
resolution); when it stops, it refines at full resolution, averaging in one more jittered
ray per pixel each pass (up to 64).

## Topics this project builds on

| Lecture                                        | What is implemented                                                                                                             | Files                                                                                              |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| **Refraction**                           | Recursive ray tracing; reflection `r = d − 2(d·n)n`; refraction by Snell's law; total internal reflection                   | `src/optics.rs` (`reflect`, `refract`), `src/render.rs` (`trace`)                        |
| **Refraction (Fresnel)**                 | Schlick's approximation between any two indices, using the cosine on the less dense side                                        | `src/optics.rs` (`schlick`, `fresnel_cos`)                                                   |
| **Refraction (extended)**                | Nested media: each ray carries the list of transparent objects it is inside, so glass→water uses n₁/n₂ = 1.5/1.33            | `src/render.rs` (`Medium`, the `media` list in `trace`)                                    |
| **Refraction (extended)**                | Beer-Lambert absorption `T = e^(−σd)` per color channel, for camera rays and shadow rays                                    | `src/optics.rs` (`beer_lambert`), `src/render.rs`, `src/scene.rs` (`light_transmission`) |
| **Meshes, Mesh Rendering**               | OBJ loading (positions, normals, texture coordinates, polygon fan triangulation), smooth normals, ray–triangle intersection    | `src/polymesh.rs`, `src/triangle.rs`                                                           |
| **Texture Mapping**                      | Barycentric texture coordinates, bilinear filtering, alpha cutout with stochastic transparency (the fins)                       | `src/texture.rs`, `src/polymesh.rs`, `src/shape.rs` (`Object::hit`)                        |
| **Sampling and Distributed Ray Tracing** | Jittered (stratified) supersampling: 4×4 random rays per pixel                                                                 | `src/render.rs` (`pixel_color`)                                                                |
| **BVH**                                  | Bounding volume hierarchy over each mesh's triangles (median split on the longest axis), slab test, checked against brute force | `src/bvh.rs`                                                                                     |
| Performance                                    | Multithreading (rayon), instancing (one shared tetra mesh, many transforms), progressive interactive viewer                     | `src/render.rs`, `src/main.rs` (`add_school`), `src/viewer.rs`                             |

Other files: `src/cuboid.rs` (box tank, slab method) and `src/cylinder.rs` (cylinder tank)
are closed shapes whose normals always point outward, which is how `trace` tells entering
from exiting. `src/material.rs` is Blinn-Phong shading with shadow rays. `src/main.rs`
holds the scenes; the aquarium is `build_aquarium()`.

---

## Images

All images are full resolution in `renders/`.

### Hero image

`renders/aquarium.png`: 1920×1080, 16 samples/pixel. Rebuild: `cargo run --release`.

### Before and after: refraction (same camera)

| Without refraction (glass and water at IOR 1.0) | With refraction (glass 1.5, water 1.33) |
| ----------------------------------------------- | --------------------------------------- |
| ![](renders/aquarium_norefract.png)             | ![](renders/aquarium.png)               |

Rebuild: `cargo run --release -- --norefract` and `cargo run --release`.

### Bugs and their fixes

**1. Z-fighting under the tank.** The glass box's bottom face and the floor plane were both
at y = 0, so a ray inside the glass hit both at the same distance and rounding picked one
or the other, pixel by pixel: speckle noise across the tank's bottom.
**Fix:** lift the tank `SIT_GAP = 0.002` (too small to see) so the two surfaces never coincide.

| Bug                                           | Fixed                     |
| --------------------------------------------- | ------------------------- |
| ![](renders/bug_box_tank_floor_zfighting.png) | ![](renders/box_tank.png) |

**2. Black fringe around the fins.** The tetra's texture uses transparency (alpha) to cut
out the fin shapes, but the loader discarded alpha, so the see-through areas rendered as the
image's black background. **Fix:** keep alpha; in `Object::hit`, treat a texel's opacity as
the probability that the ray is blocked, and otherwise keep searching farther along the ray
(stochastic transparency). Averaging the 16 jittered samples per pixel turns this into soft,
translucent fins. The same test runs for shadow rays.

| Bug                                      | Fixed                                 |
| ---------------------------------------- | ------------------------------------- |
| ![](renders/bug_tetra_fins_no_alpha.png) | ![](renders/bug_tetra_fins_fixed.png) |

### Rebuilding the test images

The test scenes are functions in `src/main.rs`. To rebuild one, uncomment its call in
`main()` and run `cargo run --release`:

| Function                | Images                                     |
| ----------------------- | ------------------------------------------ |
| `glass_sphere_test`   | `glass_sphere.png`                       |
| `refraction_test`     | `refraction_test.png`                    |
| `water_cylinder_test` | `beer_lambert_water_cylinder.png`        |
| `glass_tank_test`     | `glass_tank.png`                         |
| `mesh_tank_test`      | `mesh_tank_no_aa.png`, `mesh_tank.png` |
| `box_tank_test`       | `box_tank.png`                           |

---

## Measurement: BVH and multithreading

Scene: `mesh_tank_test` (Suzanne, **967 triangles**, inside a glass cylinder tank with
water, plus three spheres and a ground plane). Every ray that reaches the mesh has been
refracted several times first.

| Version                                | Render time                       |
| -------------------------------------- | --------------------------------- |
| Brute force (every triangle), 1 thread | 46.2 s                            |
| BVH, 1 thread                          | 2.04 s                            |
| BVH, 12 threads                        | **0.38 s** (≈120× faster) |

**Conditions:** 1024×768, 1 sample per pixel, release build; AMD Ryzen 5 7600X3D (6 cores /
12 threads), 16 GB RAM, Windows 11, rustc 1.99. Measured once each, 2026-12-08.

The BVH's correctness is checked by the unit test `bvh_matches_linear_search_on_tetra`,
which compares the BVH against brute force on 2,000 random rays.

**The aquarium:** about 12,000 triangles (10 tetras × 1,010, plants 1,550, dirt 236, root
158), 1920×1080, 16 samples/pixel, 12 threads: 28 to 65 s, depending on what else the
computer was running. In a back-to-back test, replacing a heap allocation in BVH traversal
with a fixed-size stack cut this render from 122 s to 57 s.

---

## Academic references

1. **Turner Whitted. "An improved illumination model for shaded display."**
   *Communications of the ACM* 23(6), 343–349, 1980. DOI: [10.1145/358876.358882](https://doi.org/10.1145/358876.358882)
2. **Christophe Schlick. "An inexpensive BRDF model for physically-based rendering."**
   *Computer Graphics Forum* 13(3), 233–246, 1994. DOI: [10.1111/1467-8659.1330233](https://doi.org/10.1111/1467-8659.1330233)
3. **Steve Marschner and Peter Shirley. *Fundamentals of Computer Graphics*, 4th edition.**
   CRC Press, 2016. ISBN 978-1-4822-2939-4.

---

## Assets and credits

| Asset                                                 | Creator                                                            | Files                                                                                                             |
| ----------------------------------------------------- | ------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------- |
| Neon tetra model and texture                          | [AeroPlankton3D on Sketchfab](https://sketchfab.com/AeroPlankton3D) | `assets/Aquarium/fish_model/`, exported as `assets/tetra.obj`                                                 |
| Aquarium tank model (dirt, root, plants) and textures | [lennartburgold on Sketchfab](https://sketchfab.com/lennartburgold) | `assets/Aquarium/aquarium_tank/`, exported as `assets/dirt.obj`, `root.obj`, `plant1.obj`, `plant2.obj` |
| Suzanne (test scenes)                                 | Blender Foundation                                                 | `assets/suzanne*.obj`                                                                                           |

I imported the models into Blender (`assets/Aquarium/aquarium_scene.blend`), posed and
scaled the tetra, deleted the asset's own glass and water (the tank is built from the ray
tracer's own glass and water boxes), and exported each part as an OBJ.
`assets/tank_ref.obj` is the asset's tank volume, used only to size the glass box; it is
not rendered. Only the base color textures are used.

Crates: [glam](https://crates.io/crates/glam) (vector math), [image](https://crates.io/crates/image)
(PNG/JPG reading and writing), [rayon](https://crates.io/crates/rayon) (threads),
[macroquad](https://crates.io/crates/macroquad) (the viewer's window and input only; all
rendering is this project's code).
