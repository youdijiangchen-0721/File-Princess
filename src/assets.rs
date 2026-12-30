use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tiny_skia::*;
pub fn dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    // Never embed a developer's checkout path in the shipped executable.
    let beside = exe.parent().unwrap().join("assets");
    if !beside.is_dir() {
        for dir in exe.ancestors().skip(1) {
            if dir.ends_with("target") {
                if let Some(root) = dir.parent() {
                    if root.join("Cargo.toml").is_file()
                        && root.join("src/builtin/sprites.json").is_file()
                    {
                        return root.join("assets");
                    }
                }
            }
        }
    }
    beside
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Spec {
    file: String,
    frame_width: u32,
    frame_height: u32,
    frame_count: u32,
    fps: f32,
    r#loop: bool,
    anchor: [f32; 2],
    pub carry_anchor: [f32; 2],
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Config {
    size: f32,
    actions: BTreeMap<String, Spec>,
}
pub struct Art {
    pub size: f32,
    map: BTreeMap<String, (Spec, Vec<Pixmap>)>,
}
pub fn dot(p: &mut PixmapMut, x: f32, y: f32, r: f32, c: [u8; 4]) {
    if let Some(path) = PathBuilder::from_circle(x, y, r) {
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
        p.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}
fn defaults() -> Config {
    serde_json::from_str(include_str!("builtin/sprites.json")).unwrap()
}
fn builtin(name: &str) -> &'static [u8] {
    match name {
        "carry" => include_bytes!("builtin/sprites/carry.png"),
        "drop" => include_bytes!("builtin/sprites/drop.png"),
        "tip" => include_bytes!("builtin/sprites/tip.png"),
        "scramble" => include_bytes!("builtin/sprites/scramble.png"),
        "circus" => include_bytes!("builtin/sprites/circus.png"),
        "axe" => include_bytes!("builtin/sprites/axe.png"),
        "empty_mask" => include_bytes!("builtin/sprites/empty_mask.png"),
        "glance" => include_bytes!("builtin/sprites/glance.png"),
        "jump" => include_bytes!("builtin/sprites/jump.png"),
        "open" => include_bytes!("builtin/sprites/open.png"),
        "pickup" => include_bytes!("builtin/sprites/pickup.png"),
        "run" => include_bytes!("builtin/sprites/run.png"),
        "slap_back" => include_bytes!("builtin/sprites/slap_back.png"),
        "throw" => include_bytes!("builtin/sprites/throw.png"),
        "tuck" => include_bytes!("builtin/sprites/tuck.png"),
        _ => unreachable!(),
    }
}
pub fn ico() -> std::io::Result<PathBuf> {
    let path = dir().join("pet-clear-v2.ico");
    fs::create_dir_all(dir())?;
    if !path.exists() {
        fs::write(&path, include_bytes!("builtin/pet-clear-v2.ico"))?;
    }
    Ok(path)
}
pub fn away_ico() -> std::io::Result<PathBuf> {
    let path = dir().join("away.ico");
    if !path.exists() {
        fs::write(&path, include_bytes!("builtin/away.ico"))?;
    }
    Ok(path)
}
pub fn export() -> std::io::Result<()> {
    ico()?;
    away_ico()?;
    let root = dir().join("sprites");
    fs::create_dir_all(&root)?;
    for (name, s) in defaults().actions {
        let path = root.join(s.file);
        if !path.exists() {
            fs::write(path, builtin(&name))?;
        }
    }
    let path = dir().join("sprites.json");
    if !path.exists() {
        fs::write(path, include_bytes!("builtin/sprites.json"))?;
    }
    Ok(())
}
pub fn bgra(mut p: Pixmap) -> Pixmap {
    for b in p.data_mut().chunks_exact_mut(4) {
        b.swap(0, 2)
    }
    p
}
fn valid_sprite_file(file: &str) -> bool {
    // Custom sheets live directly in assets/sprites; reject traversal,
    // absolute paths and non-PNG names from sprites.json (#19).
    let path = Path::new(file);
    !file.contains(['/', '\\', ':'])
        && path.file_name().is_some_and(|n| n == file)
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
}
fn sheet(root: &Path, s: &Spec) -> Option<Vec<Pixmap>> {
    if !(1..=256).contains(&s.frame_count)
        || s.fps <= 0.
        || !s.fps.is_finite()
        || s.frame_width == 0
        || s.frame_height == 0
        || s.frame_width > 4096
        || s.frame_height > 4096
        || !valid_sprite_file(&s.file)
    {
        return None;
    }
    let file = root.join("sprites").join(&s.file);
    // Bound decode work before reading the file (#19).
    if fs::metadata(&file).ok()?.len() > 64 * 1024 * 1024 {
        return None;
    }
    let p = Pixmap::load_png(&file).ok().or_else(|| {
        // Indexed PNGs exported by some sprite editors need palette expansion.
        let rgba = image::open(&file).ok()?.into_rgba8();
        let mut p = Pixmap::new(rgba.width(), rgba.height())?;
        for (dst, src) in p.data_mut().chunks_exact_mut(4).zip(rgba.pixels()) {
            for i in 0..3 {
                dst[i] = (src[i] as u16 * src[3] as u16 / 255) as u8;
            }
            dst[3] = src[3];
        }
        Some(p)
    })?;
    split(p, s)
}
fn split(p: Pixmap, s: &Spec) -> Option<Vec<Pixmap>> {
    if p.width() != s.frame_width.checked_mul(s.frame_count)? || p.height() != s.frame_height {
        return None;
    }
    (0..s.frame_count)
        .map(|i| {
            p.clone_rect(IntRect::from_xywh(
                (i * s.frame_width) as i32,
                0,
                s.frame_width,
                s.frame_height,
            )?)
        })
        .collect()
}
impl Art {
    pub fn load(root: &Path) -> Self {
        let cfg: Config = fs::read(root.join("sprites.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_else(defaults);
        let mut map = BTreeMap::new();
        for (name, s) in defaults().actions {
            let (spec, frames) = cfg
                .actions
                .get(&name)
                .and_then(|v| sheet(root, v).map(|p| (v.clone(), p)))
                .unwrap_or_else(|| {
                    let frames = split(Pixmap::decode_png(builtin(&name)).unwrap(), &s).unwrap();
                    (s, frames)
                });
            map.insert(name, (spec, frames.into_iter().map(bgra).collect()));
        }
        Self {
            size: cfg.size,
            map,
        }
    }
    pub fn get(&self, name: &str, t: f32) -> (&Pixmap, [f32; 2], [f32; 2]) {
        let (s, p) = &self.map[name];
        let i = (t * s.fps) as usize;
        let norm = |[x, y]: [f32; 2]| [x / s.frame_width as f32, y / s.frame_height as f32];
        (
            &p[if s.r#loop {
                i % p.len()
            } else {
                i.min(p.len() - 1)
            }],
            norm(s.anchor),
            norm(s.carry_anchor),
        )
    }
}
#[test]
fn sprite_file_must_be_plain_png_name() {
    assert!(valid_sprite_file("run.png"));
    assert!(valid_sprite_file("Run.PNG"));
    for bad in [
        "../run.png",
        "..\\run.png",
        "sub/run.png",
        "C:\\run.png",
        "/run.png",
        "run.jpg",
        "run",
        "",
        ".png",
    ] {
        assert!(!valid_sprite_file(bad), "{bad}");
    }
}

#[test]
fn fallback() {
    let a = Art::load(Path::new("__absent"));
    assert_eq!(a.map["run"].1.len(), 16);
    let c: Config = serde_json::from_str(&serde_json::to_string(&defaults()).unwrap()).unwrap();
    assert_eq!(c.actions["jump"].frame_width, 192);
}

#[test]
fn exported_config() {
    let root = dir();
    if !root.join("sprites.json").exists() {
        return;
    }
    let cfg: Config =
        serde_json::from_slice(&fs::read(root.join("sprites.json")).unwrap()).unwrap();
    for (name, spec) in cfg.actions {
        assert_eq!(
            sheet(&root, &spec)
                .unwrap_or_else(|| panic!("{name}"))
                .len(),
            spec.frame_count as usize
        );
    }
}

#[test]
fn stable_builtin_poses() {
    // Only the shipped artwork is constrained. Custom sheets may animate expressions.
    for (action, start, end, rows) in [
        ("jump", 10, 13, 192),
        ("drop", 7, 17, 100),
        ("drop", 13, 17, 192),
        ("run", 0, 16, 102),
        ("carry", 0, 10, 124),
    ] {
        let spec = &defaults().actions[action];
        let frames = split(Pixmap::decode_png(builtin(action)).unwrap(), spec).unwrap();
        let limit = rows * spec.frame_width as usize * 4;
        for i in start + 1..end {
            assert!(
                frames[i].data()[..limit] == frames[start].data()[..limit],
                "unstable pose in {action} frame {i}"
            );
        }
    }
}

#[test]
fn window_rails_match_in_every_cel() {
    let art = Art::load(Path::new("__builtin_window__"));
    let base = art.get("empty_mask", 0.).0;
    assert!(
        base.pixels()
            .iter()
            .enumerate()
            .all(|(i, p)| !(6..186).contains(&(i % 192))
                || !(6..186).contains(&(i / 192))
                || p.alpha() == 0)
    );
    for name in ["open", "slap_back"] {
        for (n, cel) in art.map[name].1.iter().enumerate() {
            for (i, p) in cel.pixels().iter().enumerate() {
                let x = i % 192;
                let y = i / 192;
                if !(6..186).contains(&x) || !(6..186).contains(&y) {
                    assert_eq!(p.alpha(), 0, "{name} {n} {x} {y}");
                }
            }
        }
    }
    let first = art.get("open", 0.).0;
    assert!(first.data() == art.get("slap_back", 2.39).0.data());
    let face = |t| art.get("slap_back", t).0.data();
    assert!(face(0.45) == face(1.12));
    for (a, b) in [(1.12, 1.3), (1.3, 1.56), (1.56, 1.9)] {
        assert!(face(a) != face(b));
    }
    assert_eq!(first.pixels()[12 * 192 + 12].alpha(), 0);
    let ico = image::load_from_memory(include_bytes!("builtin/pet-clear-v2.ico"))
        .unwrap()
        .into_rgba8();
    assert!(
        first
            .data()
            .chunks_exact(4)
            .zip(ico.pixels())
            .all(|(b, c)| b[3] == c[3]
                && (0..3).all(|k| b[k].abs_diff((c[2 - k] as u16 * c[3] as u16 / 255) as u8) <= 1))
    );
}
#[test]
fn tip_stays_on_sill_then_disappears() {
    let art = Art::load(Path::new("__builtin_tip__"));
    let frames = &art.map["tip"].1;
    let visible = |i: usize, y: usize| {
        frames[i].pixels()[y * 192..(y + 1) * 192]
            .iter()
            .any(|p| p.alpha() > 80)
    };
    for i in 0..45 {
        assert!((124..=131).any(|y| visible(i, y)), "floating frame {i}");
    }
    assert!(frames[47].pixels().iter().all(|p| p.alpha() == 0));
}
#[test]
fn profile_crawl_keeps_original_reach_and_plant() {
    let a = Art::load(Path::new("__builtin_profile__"));
    let stride = &a.map["scramble"].1[..6];
    let reference = &a.map["circus"].1;
    assert!(stride[1].data() == reference[9].data());
    assert!(stride[2].data() == reference[10].data());
    assert!(stride[4].data() != stride[1].data());
    assert!(stride[5].data() != stride[2].data());
}
