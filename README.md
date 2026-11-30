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

## Course lecture connections and source-code map

This project extends the **second half of CS 116A**. The distinctions below matter: some lectures supply concepts and existing infrastructure, while the primary *new* project contribution is implicit-fractal distance estimation and ray marching. The supplied lecture files do **not** include a separate Sampling/Distributed Ray Tracing lecture, so the sampling connection is based on the final-project handout and the implementation, not a claim about an uploaded slide deck.

| Lecture / course topic | Connection to this project | Where to find it |
| --- | --- | --- |
| **Lecture 10: Refraction** | Extends the Whitted ray-tracing idea of casting rays at intersections; **replaces analytic ray/shape intersection with repeated distance-estimator steps**. The current fractals are opaque; **Snell refraction and Fresnel glass are not implemented**. | `src/ray.rs`, `src/shape.rs`, `src/fractal.rs` (`Fractal::hit`), `src/main.rs` (`shade`) |
| **Lecture 11: Meshes** | Contrasts triangle-based geometry with **implicit surfaces containing zero triangles**. Original mesh support remains in the codebase for comparison and reuse. | `src/polymesh.rs`, `src/obj.rs` (existing mesh support); `src/fractal.rs` (implicit alternative) |
| **Lecture 12: Rendering Meshes** | Reuses the `Shape::hit`/`HitRecord` interface and per-hit shading idea, but computes fractal normals using **finite differences of a distance field**, not interpolated triangle normals. | `src/shape.rs`, `src/hit.rs`, `src/material.rs`, `src/fractal.rs` (normal estimation), `src/main.rs` (`shade`) |
| **Lecture 13: Texture Mapping I** | Connects to the distinction between image textures and procedural functions; fractal distance fields are procedural *geometry*, not UV image textures. The original image-texture material support remains available. | `src/material.rs`, `src/sphere.rs`; fractal distance functions in `src/fractal.rs` |
| **Lecture 14: Texture Mapping II** | Connects to procedural 3D functions and geometric detail. Mandelbulb/Julia iterations and Menger folding generate geometry mathematically; no displacement map or orbit-trap color texture is claimed. | `src/fractal.rs` (`mandelbulb`, `menger`, `julia`) |
| **Lecture 15: Accelerating Ray Tracing I** | Shares the motivation of avoiding unnecessary intersection work. Fractal marching bounds travel by a distance estimate; the existing `PolyMesh` has a bounding-box rejection test. **No new BVH is implemented for the fractals.** | `src/fractal.rs` (march loop), `src/polymesh.rs` (`ray_may_hit`) |
| **Lecture 16: Accelerating Ray Tracing II** | Uses the lecture's **Rayon parallel-row** strategy so independent pixel samples run across CPU threads. This does not imply a SAH BVH. | `src/main.rs` (`render`, `rayon::prelude::*`) |
| **Sampling / Distributed Ray Tracing** (handout topic) | Stratified jittered **samples per pixel** for anti-aliasing; soft shadows via secondary distance-field ray marching; ambient occlusion from nearby distance-field probes. | `src/main.rs` (`render`, `shade`), `src/fractal.rs` (soft shadow and AO methods) |

### Technique implementation index

- **`src/fractal.rs` — primary new algorithm:** `mandelbulb`, `menger`, and `julia` distance estimators; `Fractal::hit` sphere tracing; numerical normals; soft-shadow and ambient-occlusion helpers; unit tests.
- **`src/main.rs` — rendering and experiments:** `parse`/`run` for CLI and output modes; `camera` for views/zoom; `render` for Rayon and multi-sample anti-aliasing; `shade` for lighting; `save` for PNGs and elapsed-time output.
- **`src/camera.rs` and `src/ray.rs`:** original camera rays and ray representation.
- **`src/shape.rs` and `src/hit.rs`:** shared shape interface and intersection records, allowing the implicit fractal to fit into the course architecture.
- **`src/film.rs`:** pixel buffer and PNG export.
- **`src/material.rs` and `src/scene.rs`:** existing materials, lights, and scene infrastructure; the new demo has its own fractal shading path in `main.rs`.
- **`src/sphere.rs`, `src/plane.rs`, `src/polymesh.rs`, `src/obj.rs`:** retained analytic and mesh-based shapes / OBJ loading from the existing ray tracer.
- **`src/render.rs`:** retained historical example, **not compiled** by the current `main.rs` because it targets an earlier sphere API.

**Not implemented:** a BVH/SAH accelerator for implicit fractals, actual glass/refraction, HDR environment-map lighting, and procedural orbit-trap coloring. Do not claim these as finished features in the poster or presentation.

## Measurements and required images

`--mode all` produces a hero candidate, three zoom frames, three fractal comparisons, same-camera before/after images, and an epsilon artifact/fix pair. The full-resolution rendered PNGs have been committed to the public GitHub repository's `outputs/` directory, as reported by the project author. The public repository root was checked and confirms that `outputs/` exists; individual image files were not independently enumerated. The source ZIP remains source-only.

### Measured Mandelbulb benchmark (Windows)

The following are **user-measured wall-clock execution times**, obtained using PowerShell `Measure-Command` around `cargo run --release`. These include process startup, rendering, and PNG saving; they are **not isolated renderer-only timings**.

| Parameter | Baseline | Higher-sample render |
| --- | --- | --- |
| Fractal | Mandelbulb | Mandelbulb |
| Resolution | 1280 × 960 | 1280 × 960 |
| Samples per pixel | 1 | 16 |
| Hit epsilon | 0.0003 | 0.0003 |
| Geometry | 0 triangles (implicit) | 0 triangles (implicit) |
| Wall-clock time | **1.8965299 s** | **20.647232 s** |

**Hardware:** AMD Ryzen 7 7730U with Radeon Graphics; **16 logical processors**. The actual Rayon worker-thread count was **not independently verified**.

The 16-SPP run took **10.89×** the elapsed time of the 1-SPP run. This comparison measures the cost of increasing sample count; it does **not** isolate soft-shadow or ambient-occlusion costs. These are single reported runs, not a repeated statistical benchmark.

Reproduce with Windows PowerShell:

```powershell
cargo build --release
Measure-Command {
    cargo run --release -- --fractal mandelbulb --width 1280 --height 960 --spp 1 --epsilon 0.0003
}
Measure-Command {
    cargo run --release -- --fractal mandelbulb --width 1280 --height 960 --spp 16 --epsilon 0.0003
}
```

Record `TotalSeconds`. For a more robust comparison, repeat each command at least three times and report the median. Keep other rendering settings unchanged.

**Poster:** An updated 36 × 24-inch poster PDF and editable PowerPoint with these measurements have been prepared separately (`CS116A_Fractals_Poster_Measured.pdf` and `.pptx`). Add them to the repository before submission; the official instructor template has not been verified.

## Academic references selected for poster and presentation

1. Hart, Sandin and Kauffman, *Ray Tracing Deterministic 3-D Fractals*, SIGGRAPH, 1989. Motivates escape-time fractal ray rendering.
2. Hart, *Sphere Tracing: A Geometric Method for the Antialiased Ray Tracing of Implicit Surfaces*, The Visual Computer 12(10), 1996. Basis of distance-bounded marching and epsilon discussion.
3. Norton, *Generation and Display of Geometric Fractals in 3-D*, SIGGRAPH, 1982. Background for three-dimensional fractal geometry.
4. Mandelbrot, *The Fractal Geometry of Nature*, W. H. Freeman, 1982. Mathematical context for fractal self-similarity.

These four scholarly publications/books are the selected academic grounding for the poster and presentation. Explain how each informed the project (fractal rendering, sphere tracing, 3D fractal geometry, and self-similarity). The original texts have not been independently read or bibliographically cross-checked in this update; confirm publication details before final submission.

## Submission checklist and remaining tasks

Status below distinguishes **author-reported completion**, **publicly visible repository structure**, and **files bundled in this source ZIP**. The handout requires the repository itself to contain the deliverables; a file existing locally or in ChatGPT is not the same as committing it to GitHub.

- [x] **Rust demo source + README:** this source package contains `Cargo.toml`, the original ray-tracer modules, `src/fractal.rs`, `src/main.rs`, and build/run instructions.
- [x] **Verify build and tests:** the project author reports that `cargo build --release` and `cargo test` succeeded on their local computer. This confirms the reported local build/test run, not an independently reproduced fresh clone.
- [x] **Identify second-half lectures and implementation files:** see **Course lecture connections and source-code map** above.
- [x] **Produce fractal renders and comparison images:** Mandelbulb, Menger, Julia, zoom sequence, anti-aliasing/shadow/AO before-and-after, and epsilon artifact/fix were shared during project development.
- [x] **Commit full-resolution PNG files into `outputs/` on GitHub:** the author confirms the images are committed at https://github.com/joseph-u-ko/CS116-3D-Fractals. The public repository shows an `outputs/` folder; individual PNG contents were not independently inspected. The source ZIP does not include those PNGs.
- [x] **Create and update a draft poster:** the 36 x 24-inch SJSU-inspired PDF and editable PPTX now include measured Mandelbulb timings and hardware details; they were prepared separately and are not bundled here.
- [ ] **Finalize poster in instructor's official template if required and commit poster PDF/source:** the draft is **not confirmed to use the official instructor template**. The measured-time placeholders have been filled; confirm that the poster cites at least three scholarly references and adapt it to the official template if supplied.
- [x] **Measure baseline and 16-SPP Mandelbulb performance:** actual wall-clock times, CPU, logical processor count, resolution, epsilon, and zero-triangle geometry are documented above.
- [ ] **Optional benchmark refinement:** verify Rayon worker count, repeat timing runs, and separately benchmark soft shadows/AO if claiming their individual costs.
- [x] **Select scholarly references for poster and presentation:** retain Hart, Sandin & Kauffman (1989), Hart (1996), Norton (1982), and Mandelbrot (1982) as the academic publications/books to cite. Before submitting, personally check the original publication details and be prepared to explain their relevance.
- [ ] **Record narrated 5-minute 1080p MP4:** upload to Canvas, then replace **VIDEO_URL_TODO** below with the link; commit/link any video source assets as required.
- [ ] **Prepare 3-minute live presentation:** explain sphere tracing, Mandelbulb distance estimation, normal estimation, sampling, and a specific line of Rust code.
- [ ] **Complete GitHub repository and provenance:** commit all source, images, poster source/PDF, and needed assets; add third-party asset credits if applicable; build a meaningful history of your own work. If working in a pair, state who built what.

**Video:** VIDEO_URL_TODO

### Reproducibility notes for final submission

Use `cargo run --release -- --mode all --width 1280 --height 960 --spp 16 --epsilon 0.0003` to regenerate the gallery, comparisons, and zoom frames. Rendering time depends on hardware. Inspect all outputs for self-shadow acne, missed fine features, and excessive noise before submission. The measured-time table and exact PowerShell commands appear above; repeat runs if a median benchmark is needed.

The course handout explicitly requires students to understand and explain every submitted line of code. Review and test the implementation before submitting it as your own work.
