# CS 116A Final Project: 3D Fractals with Ray Marching

A CPU ray marcher implemented in Rust **on top of the supplied course ray-tracer codebase**. The original `camera.rs`, `ray.rs`, `film.rs`, `scene.rs`, `shape.rs`, `sphere.rs`, `plane.rs`, `polymesh.rs`, `obj.rs`, and `material.rs` are retained in `src/`. `fractal.rs` adds an implicit `Shape` implementation; `main.rs` implements the new rendering workflow. The earlier `render.rs` is retained for reference but not compiled because it targets an older Sphere API.

## Build and run

Install the Rust toolchain (rustup), then from this directory:

```sh
cargo build --release
cargo test
cargo run --release -- --mode all --width 640 --height 480 --spp 4
```

For a fast preview:

```sh
cargo run --release -- --fractal mandelbulb --width 320 --height 240 --spp 1
```

For a high-quality hero render:

```sh
cargo run --release -- --fractal mandelbulb --width 1280 --height 960 --spp 16 --epsilon 0.0003
```

All generated PNGs are written into `outputs/`. CPU fractal rendering may take several minutes for high resolution and many samples.

## Demonstration modes

- `--mode single`: selected fractal/view (`--fractal mandelbulb|menger|julia`, `--view 0|1|2`).
- `--mode gallery`: one frame each of Mandelbulb, Menger sponge, and quaternion Julia set.
- `--mode zoom`: three Mandelbulb camera distances/orientations.
- `--mode comparisons`: same-camera before/after (anti-aliasing + soft shadows + AO) and large-epsilon artifact/fix.
- `--mode all`: all of the above.
- `--shadows off`, `--ao off`, `--spp 1`, `--epsilon 0.02`: toggle features and demonstrate tradeoffs.

## Technical explanation

A ray is `p(t) = origin + t * direction`. The shape's distance estimate `d(p)` controls each sphere-tracing step, `t += 0.75 * d(p)`, until `d(p) < epsilon * (1 + 0.08t)` or the step/distance budget is exhausted. The reduced step multiplier mitigates distance-estimator overstepping. Mandelbulb uses power-8 spherical iteration with a derivative distance estimate. The Julia variant iterates a 4D quaternion with a 3D slice. The Menger variant uses repeated spatial folds/cross removal. These are approximate distance fields, not exact intersections.

Normals are central finite differences of the field; lighting uses diffuse and Blinn-Phong specular terms. Soft shadows march a secondary ray and accumulate a penumbra estimate. AO samples the field along the normal. Stratified jittered pixel samples provide anti-aliasing. Rayon parallelizes independent image rows. The `image` crate writes PNG files. All distance evaluation, marching, shading, and sampling logic is in project code.

## Code map and lectures

- `src/fractal.rs`: three fractal distance estimators, sphere tracing, finite-difference normals, soft shadows, AO, and `Shape` integration.
- `src/main.rs`: sampling/distributed ray tracing, lighting, camera views, command-line interface, timing, PNG comparisons.
- `src/camera.rs`, `src/ray.rs`, `src/film.rs`, `src/shape.rs`: course ray-tracer infrastructure.
- Second-half topics: **sampling/distributed ray tracing**, **procedural texture-like distance fields**, and implicit surface tracing. An environment map/metallic reflection extension is not implemented.

## Measurements and required images

`--mode all` produces a hero candidate, three zoom frames, three fractal comparisons, same-camera before/after images, and an epsilon artifact/fix pair. Record actual elapsed times from the console along with CPU model, logical thread count, resolution, samples/pixel and epsilon. Fractals use **zero triangles**. Render times must be measured on the submission machine, not invented.

## Academic starting references (verify against original publications)

1. Hart, Sandin and Kauffman, *Ray Tracing Deterministic 3-D Fractals*, SIGGRAPH, 1989. Motivates escape-time fractal ray rendering.
2. Hart, *Sphere Tracing: A Geometric Method for the Antialiased Ray Tracing of Implicit Surfaces*, The Visual Computer 12(10), 1996. Basis of distance-bounded marching and epsilon discussion.
3. Norton, *Generation and Display of Geometric Fractals in 3-D*, SIGGRAPH, 1982. Background for three-dimensional fractal geometry.
4. Mandelbrot, *The Fractal Geometry of Nature*, W. H. Freeman, 1982. Mathematical context for fractal self-similarity.

## Submission tasks still requiring student work

- Generate and inspect **full-resolution** images and explain the chosen artifact/fix.
- Create a poster **using the instructor-provided template**, including images, math, measurements and citations.
- Record and upload the narrated **five-minute 1080p MP4** and add its URL here.
- Prepare the **three-minute in-class presentation**, explain the code, and add a real Git commit history.
- Add any required asset credits and check citations. No external images, meshes, or HDR maps are required by this version.

The handout requires the student to understand and explain all submitted code; review the implementation and make it your own before submission.
