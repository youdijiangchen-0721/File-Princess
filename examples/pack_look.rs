mod palette;
use image::{
    RgbaImage as Pic,
    imageops::{FilterType, overlay, replace, resize},
};
const S: u32 = 192;
fn load(path: &str) -> Pic {
    image::open(format!("art-source/{path}.png"))
        .unwrap()
        .into_rgba8()
}
fn sheet(name: &str, n: u32, draw: impl Fn(u32) -> Pic) {
    let mut pic = Pic::new(S * n, S);
    for i in 0..n {
        replace(&mut pic, &draw(i), (i * S) as i64, 0);
    }
    pic.save(format!("assets/sprites/{name}.png")).unwrap()
}
fn main() {
    for name in [
        "jump", "drop", "tuck", "glance", "run", "pickup", "carry", "throw",
    ] {
        let mut p = load(&format!("poses/{name}"));
        palette::grade(&mut p);
        p.save(format!("assets/sprites/{name}.png")).unwrap();
    }
    let base = Pic::new(S, S);
    base.save("assets/away.ico").unwrap();
    let mut close = load("cover");
    palette::grade(&mut close);
    let mut opened = load("open");
    palette::grade(&mut opened);
    let mut full = base.clone();
    // Keep the hair, but replace the old blue backdrop and all four rails.
    for (x, y, c) in opened.enumerate_pixels() {
        let [r, g, b, _] = c.0;
        if x >= 6 && x < 186 && y >= 6 && y < 186 && !(r < 31 && g < 42 && b > r + 18) {
            full[(x, y)] = *c;
        }
    }
    let pane = |i: u32, zoom: f32| {
        let mut p = if i < 6 {
            let mut p = base.clone();
            let n = (182. * zoom).round() as u32;
            let off = (192 - n as i64) / 2;
            overlay(
                &mut p,
                &resize(&close, n, n, FilterType::Lanczos3),
                off,
                off + 1,
            );
            p
        } else {
            full.clone()
        };
        let edge = 186. - 9. * i as f32;
        for (x, y, c) in p.enumerate_pixels_mut() {
            if !(6..186).contains(&x) || !(6..186).contains(&y) {
                *c = base[(x, y)];
                continue;
            }
            let d = edge - x as f32;
            if i > 0 && i < 20 && d.abs() <= 2. {
                *c = image::Rgba([206, 234, 255, 150]);
                continue;
            }
            // Glass catches light near its edge, without tinting skin and hair.
            if c[3] > 0 && d > 0. && i > 0 && i < 20 {
                let stripe = x + y + 9 * i;
                let light = match stripe {
                    31..=42 => 0.36,
                    51..=55 => 0.24,
                    338..=348 => 0.18,
                    _ => 0.,
                };
                for j in 0..3 {
                    c[j] = (c[j] as f32 * (1. - light) + [177., 225., 255.][j] * light) as u8;
                }
            }
        }
        p
    };
    // Only the active window needs a visible edge. Leave the desktop icon unframed.
    let mut rails = base.clone();
    for (x, y, c) in rails.enumerate_pixels_mut() {
        let edge = x.min(y).min(191 - x).min(191 - y);
        if (2..=4).contains(&edge) {
            *c = image::Rgba([208, 235, 255, 155]);
        }
    }
    rails.save("assets/sprites/empty_mask.png").unwrap();
    let cover = pane(0, 1.);
    cover.save("assets/pet.ico").unwrap();
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let mut icons = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 192] {
        let mut icon = cover.clone();
        if size != S {
            for c in icon.pixels_mut() {
                for k in 0..3 {
                    c[k] = ((c[k] as u16 * c[3] as u16 + 127) / 255) as u8;
                }
            }
            icon = resize(&icon, size, size, FilterType::Lanczos3);
            for c in icon.pixels_mut() {
                for k in 0..3 {
                    c[k] = (c[k] as u16 * 255 / c[3].max(1) as u16).min(255) as u8;
                }
            }
        }
        icons.push(
            IcoFrame::as_png(icon.as_raw(), size, size, image::ExtendedColorType::Rgba8).unwrap(),
        );
    }
    IcoEncoder::new(std::fs::File::create("assets/pet-clear-v2.ico").unwrap())
        .encode_images(&icons)
        .unwrap();
    sheet("open", 21, |i| pane(i, 1.));
    pack_circus();
    let mut impact = load("impact");
    palette::grade(&mut impact);
    let cell = impact.height();
    assert_eq!(impact.width(), cell * 3);
    let mut poses: Vec<_> = (0..3)
        .map(|i| image::imageops::crop_imm(&impact, i * cell, 0, cell, cell).to_image())
        .collect();
    let mut wake = load("wake");
    palette::grade(&mut wake);
    for i in 0..3 {
        let w = wake.width() / 3;
        poses.push(image::imageops::crop_imm(&wake, i * w, 0, w, wake.height()).to_image());
    }
    // 30 fps. The two rails and the glass highlights stay in screen space.
    sheet("slap_back", 72, |i| {
        if i >= 66 {
            return pane(0, 1.);
        }
        let (pose, size, dx, dy) = match i {
            0..=4 => (0, [76u32, 84, 98, 119, 151][i as usize], 0, 0),
            5 => (1, 208, 2, -3),
            6 => (1, 201, -2, 2),
            7 => (1, 196, 1, 0),
            8..=34 => (1, 194, 0, (i as i64 - 8).min(3)),
            35..=41 => (3, 194, 0, 3),
            42..=50 => (4, 194, 0, 3),
            _ => (5, 194, 0, 3),
        };
        let mut p = base.clone();
        let x = (192 - size as i64) / 2 + dx;
        let y = if i < 5 {
            190 - size as i64 + ([52, 36, 19, 7, 0][i as usize])
        } else {
            dy - 2
        };
        overlay(
            &mut p,
            &resize(&poses[pose], size, size, FilterType::Lanczos3),
            x,
            y,
        );
        for (x, y, c) in p.enumerate_pixels_mut() {
            if !(6..186).contains(&x) || !(6..186).contains(&y) {
                *c = base[(x, y)];
                continue;
            }
            let stripe = x + y;
            let reflection = match stripe {
                31..=42 => 0.36,
                51..=55 => 0.24,
                338..=348 => 0.18,
                _ => 0.,
            };
            let sweep = if (5..=10).contains(&i) {
                let d = (stripe as f32 - 65. * (i - 5) as f32).abs();
                (1. - d / 34.).max(0.) * 0.48
            } else {
                0.
            };
            let flash = match i {
                5 => 0.35,
                6 => 0.11,
                _ => 0.,
            };
            for k in 0..3 {
                let v = c[k] as f32 * (1. - reflection) + [177., 225., 255.][k] * reflection;
                c[k] = (v + (255. - v) * (flash + sweep)) as u8;
            }
        }
        p
    });
}
fn pack_circus() {
    let mut cells = Vec::new();
    for (name, width, feet) in [
        ("tricks", 174, [228, 228, 227, 224, 224, 225]),
        ("fall", 184, [211, 205, 203, 194, 194, 218]),
        ("climb", 188, [205, 206, 194, 203, 220, 209]),
        ("between", 178, [234, 231, 234, 215, 197, 201]),
        ("passing", 182, [194, 192, 0, 0, 0, 0]),
        ("side", 182, [191, 191, 0, 0, 0, 0]),
        ("grip", 192, [216; 6]),
        ("tip", 192, [216; 6]),
    ] {
        let mut src = load(name);
        palette::grade(&mut src);
        let pair = matches!(name, "side" | "passing");
        let (w, h) = if pair {
            (src.width() / 2, src.height())
        } else {
            (src.width() / 3, src.height() / 2)
        };
        for (i, floor) in feet.into_iter().enumerate() {
            if floor == 0 {
                break;
            }
            let mut tile = image::imageops::crop_imm(
                &src,
                i as u32 % 3 * w,
                if name == "climb" && i == 4 {
                    h - 36
                } else {
                    i as u32 / 3 * h
                },
                w,
                h,
            )
            .to_image();
            for c in tile.pixels_mut() {
                for j in 0..3 {
                    c[j] = ((c[j] as u16 * c[3] as u16 + 127) / 255) as u8;
                }
            }
            let mut frame = resize(&tile, width, width, FilterType::Lanczos3);
            for c in frame.pixels_mut() {
                for j in 0..3 {
                    c[j] = (c[j] as u16 * 255 / c[3].max(1) as u16).min(255) as u8;
                }
            }
            let mut pic = Pic::new(S, S);
            replace(
                &mut pic,
                &frame,
                (192 - width as i64) / 2,
                173 - (floor * width as i64 + 120) / 240,
            );
            cells.push(pic);
        }
    }
    sheet("circus", 24, |i| cells[i as usize].clone());
    // Each hand passes underneath the chin, reaches, then lands. The two
    // original profile drawings in fall.png are also circus cels 9 and 10.
    let stride = [24, 9, 10, 25, 26, 27];
    sheet("scramble", 12, |i| {
        cells[if i < 6 {
            stride[i as usize]
        } else {
            28 + i as usize - 6
        }]
        .clone()
    });
    pack_tip(&cells);
    // The last drop pose has the whole prop lying flat below the boots.
    let mut axe = load("poses/drop");
    palette::grade(&mut axe);
    let mut prop = Pic::new(S, S);
    for y in 151..192 {
        for x in 0..192 {
            if x >= 136 || (x >= 119 && y >= 159) || y >= 166 {
                prop[(x, y - 75)] = axe[(axe.width() - 192 + x, y)];
            }
        }
    }
    prop.save("assets/sprites/axe.png").unwrap();
}
// The foreground leg stays outside while the head passes behind the sill.
// Coordinates are relative to the same 130 px contact row in every frame.
fn pack_tip(cells: &[Pic]) {
    sheet("tip", 48, |i| {
        let mut pic = Pic::new(S, S);
        let (pose, x, y, behind) = match i as i64 {
            0..=15 => (16, 4, 2, 0),
            16..=19 => (34, 0, -2, 0),
            20..=23 => (35, -1, -2, 0),
            24..=27 => (36, 0, -2, 0),
            j @ 28..=32 => (37, 0, 4 + 3 * (j - 28), 92 + 10 * (j - 28)),
            j @ 33..=37 => (38, -2, 25 + 5 * (j - 33), 192),
            j => (39, -2, 52 + 6 * (j - 38) + (j - 38) * (j - 38) / 3, 192),
        };
        overlay(&mut pic, &cells[pose], x, y);
        for (x, y, c) in pic.enumerate_pixels_mut() {
            if y >= 127 && x < behind as u32 {
                *c = image::Rgba([0; 4]);
            }
        }
        pic
    })
}
