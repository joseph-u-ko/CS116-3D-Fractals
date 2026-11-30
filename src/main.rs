mod ray;
mod film;
mod camera;
mod hit;
mod material;
mod shape;
mod sphere;
mod plane;
mod polymesh;
mod obj;
mod scene;
mod fractal;

use std::{env, error::Error, fs, path::PathBuf, time::Instant};
use glam::Vec3;
use rayon::prelude::*;
use camera::Camera;
use film::Film;
use fractal::{Fractal, Kind, MarchSettings};
use material::Material;
use ray::Ray;
use shape::Shape;

#[derive(Clone)]
struct Options {
    kind: Kind, width: u32, height: u32, spp: u32, view: u32,
    epsilon: f32, shadows: bool, ao: bool, output: PathBuf, mode: String,
}
impl Default for Options {
    fn default() -> Self { Self { kind: Kind::Mandelbulb, width: 640, height: 480, spp: 4, view: 0, epsilon: 0.0007, shadows: true, ao: true, output: PathBuf::from("outputs"), mode: "single".into() } }
}
fn help() {
    println!("CS116A fractal ray marcher\n  --fractal mandelbulb|menger|julia\n  --width N --height N --spp N --view 0|1|2\n  --epsilon FLOAT --shadows on|off --ao on|off\n  --mode single|gallery|zoom|comparisons|all\n  --output DIRECTORY\n\nExamples:\n  cargo run --release -- --mode all --width 640 --height 480 --spp 4\n  cargo run --release -- --fractal julia --view 1 --spp 8");
}
fn parse() -> Result<Options, String> {
    let mut o = Options::default();
    let mut it = env::args().skip(1);
    while let Some(flag) = it.next() {
        if flag == "--help" || flag == "-h" { help(); std::process::exit(0); }
        let val = it.next().ok_or_else(|| format!("missing value for {flag}"))?;
        match flag.as_str() {
            "--fractal" => o.kind = Kind::parse(&val).ok_or("unknown fractal")?,
            "--width" => o.width = val.parse().map_err(|_| "invalid width")?,
            "--height" => o.height = val.parse().map_err(|_| "invalid height")?,
            "--spp" => o.spp = val.parse().map_err(|_| "invalid spp")?,
            "--view" => o.view = val.parse().map_err(|_| "invalid view")?,
            "--epsilon" => o.epsilon = val.parse().map_err(|_| "invalid epsilon")?,
            "--shadows" => o.shadows = switch(&val)?,
            "--ao" => o.ao = switch(&val)?,
            "--mode" => o.mode = val,
            "--output" => o.output = PathBuf::from(val),
            _ => return Err(format!("unknown option: {flag}")),
        }
    }
    if o.width == 0 || o.height == 0 || o.spp == 0 || o.spp > 256 || o.view > 2 || !o.epsilon.is_finite() || !(0.00001..=0.05).contains(&o.epsilon) { return Err("invalid image settings".into()); }
    if !["single", "gallery", "zoom", "comparisons", "all"].contains(&o.mode.as_str()) { return Err("invalid mode".into()); }
    Ok(o)
}
fn switch(v: &str) -> Result<bool, String> { match v { "on" => Ok(true), "off" => Ok(false), _ => Err("expected on or off".into()) } }
fn hash(mut x: u32) -> f32 { x ^= x >> 16; x = x.wrapping_mul(0x7feb352d); x ^= x >> 15; x = x.wrapping_mul(0x846ca68b); x ^= x >> 16; x as f32 / u32::MAX as f32 }
fn background(dir: Vec3) -> Vec3 {
    let t = (dir.y * 0.5 + 0.5).clamp(0.0, 1.0);
    Vec3::new(0.035, 0.046, 0.074).lerp(Vec3::new(0.16, 0.19, 0.24), t)
}
fn shade(fractal: &Fractal, ray: &Ray, shadows: bool, ao: bool) -> Vec3 {
    let Some(hit) = fractal.hit(ray, 0.0, 18.0) else { return background(ray.get_d()); };
    let p = hit.point;
    let n = hit.normal;
    let view = -ray.get_d();
    let base = hit.material.diffuse;
    let occ = if ao { fractal.ambient_occlusion(p, n) } else { 1.0 };
    let mut color = base * (0.12 * occ);
    for (position, intensity) in [
        (Vec3::new(-4.0, 6.0, 5.0), Vec3::new(1.05, 0.93, 0.84)),
        (Vec3::new(4.0, 1.0, -3.0), Vec3::new(0.32, 0.45, 0.70)),
    ] {
        let to_light = position - p;
        let length = to_light.length();
        let l = to_light / length;
        let visibility = if shadows { fractal.soft_shadow(p, n, l, length) } else { 1.0 };
        let diffuse = n.dot(l).max(0.0);
        let half = (l + view).normalize_or_zero();
        let specular = n.dot(half).max(0.0).powf(hit.material.shininess);
        color += (base * diffuse + hit.material.specular * specular) * intensity * visibility * occ;
    }
    // Simple filmic compression + gamma to keep bright surfaces from clipping.
    let color = color / (Vec3::ONE + color);
    color.max(Vec3::ZERO).powf(1.0 / 2.2)
}
fn camera(kind: Kind, view: u32, aspect: f32) -> Camera {
    let radius = match (kind, view) { (_, 0) => 3.8, (_, 1) => 2.85, (_, _) => 2.25 };
    let angle: f32 = match view { 0 => 0.35, 1 => 0.75, _ => 1.10 };
    let eye = Vec3::new(radius * angle.sin(), radius * 0.24, radius * angle.cos());
    Camera::new(eye, Vec3::ZERO, Vec3::Y, 42.0, aspect)
}
fn render(o: &Options) -> Film {
    let mat = match o.kind {
        Kind::Mandelbulb => Material::new(Vec3::new(0.84, 0.76, 0.68), Vec3::splat(0.22), 44.0),
        Kind::Menger => Material::new(Vec3::new(0.68, 0.79, 0.91), Vec3::splat(0.18), 42.0),
        Kind::Julia => Material::new(Vec3::new(0.86, 0.64, 0.80), Vec3::splat(0.24), 55.0),
    };
    let fractal = Fractal::new(o.kind, mat, MarchSettings { epsilon: o.epsilon, ..MarchSettings::default() });
    let cam = camera(o.kind, o.view, o.width as f32 / o.height as f32);
    let mut film = Film::new(o.width, o.height);
    let rows: Vec<Vec<Vec3>> = (0..o.height).into_par_iter().map(|y| {
        (0..o.width).map(|x| {
            let mut sum = Vec3::ZERO;
            for sample in 0..o.spp {
                // Stratified jitter reduces high-frequency edge aliasing.
                let grid = (o.spp as f32).sqrt().ceil() as u32;
                let sx = sample % grid;
                let sy = sample / grid;
                let seed = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ sample.wrapping_mul(83492791);
                let jx = (sx as f32 + hash(seed)) / grid as f32;
                let jy = (sy as f32 + hash(seed ^ 0x9e3779b9)) / grid as f32;
                let ray = cam.get_ray((x as f32 + jx) / o.width as f32, 1.0 - (y as f32 + jy) / o.height as f32);
                sum += shade(&fractal, &ray, o.shadows, o.ao);
            }
            sum / o.spp as f32
        }).collect()
    }).collect();
    for (y, row) in rows.iter().enumerate() { for (x, &pixel) in row.iter().enumerate() { film.set_pixel(x as u32, y as u32, pixel); } }
    film
}
fn save(o: &Options, name: &str) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let film = render(o);
    let path = o.output.join(format!("{name}.png"));
    film.save_png(&path)?;
    println!("{} | {}x{} | {} spp | {:?} | {:.2}s", path.display(), o.width, o.height, o.spp, o.kind, start.elapsed().as_secs_f32());
    Ok(())
}
fn run() -> Result<(), Box<dyn Error>> {
    let o = parse()?;
    fs::create_dir_all(&o.output)?;
    if ["single", "all"].contains(&o.mode.as_str()) { save(&o, &format!("{}_view{}", o.kind.name(), o.view))?; }
    if ["gallery", "all"].contains(&o.mode.as_str()) {
        for kind in [Kind::Mandelbulb, Kind::Menger, Kind::Julia] { let mut c = o.clone(); c.kind = kind; c.view = 0; save(&c, &format!("gallery_{}", kind.name()))?; }
    }
    if ["zoom", "all"].contains(&o.mode.as_str()) {
        for view in 0..3 { let mut c = o.clone(); c.kind = Kind::Mandelbulb; c.view = view; save(&c, &format!("zoom_{view}"))?; }
    }
    if ["comparisons", "all"].contains(&o.mode.as_str()) {
        let mut c = o.clone(); c.kind = Kind::Mandelbulb; c.view = 0;
        c.spp = 1; c.shadows = false; c.ao = false; save(&c, "before_no_aa_no_shadows")?;
        c.spp = o.spp.max(4); c.shadows = true; c.ao = true; save(&c, "after_aa_soft_shadows_ao")?;
        c.spp = 1; c.epsilon = 0.02; save(&c, "artifact_large_epsilon")?;
        c.spp = o.spp.max(4); c.epsilon = o.epsilon; save(&c, "fixed_epsilon")?;
    }
    Ok(())
}
fn main() { if let Err(e) = run() { eprintln!("error: {e}"); std::process::exit(1); } }
