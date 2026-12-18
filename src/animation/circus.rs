use super::*;
use std::f32::consts::{PI, TAU};

const LOOK_BACK: f32 = 9.69;
const CLOSE: f32 = LOOK_BACK + 48. / 40.;
pub(super) const DURATION: f32 = CLOSE + 0.46;
const SLIP: f32 = 3.15;
const BONK: f32 = 4.26;
fn ramp(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0., 1.)
}
fn ease(t: f32, a: f32, b: f32) -> f32 {
    let u = ramp(t, a, b);
    u * u * (3. - 2. * u)
}

// Local units relative to the standing pose. Reflect the entire act for a
// right-hand desktop icon, including the hand, the shaft and the return path.
fn prop(t: f32) -> (Point, f32, f32) {
    let release = [0.252, -0.177];
    let contact = [-0.26, -0.445];
    if t < SLIP {
        let a = ease(t, 0.98, 1.13);
        let b = ease(t, 1.99, 2.12);
        let u = ramp(t, 1., SLIP);
        let grip = arc([0., 0.132], [0.12, 0.12], a, 0.);
        let finger = arc(grip, [0.273, -0.016], ease(t, 1.17, 1.32), 0.);
        let q = arc(
            arc(finger, [0.262, -0.113], b, 0.),
            release,
            ease(t, 2.26, 2.36),
            0.,
        );
        (q, -TAU * (3. * u + 10. * u * u), 1.)
    } else if t < BONK {
        let u = ramp(t, SLIP, BONK);
        (
            arc(release, contact, u, 1.19),
            -TAU * (2. * u + 2. * (1. - (1. - u).powi(5))),
            1.,
        )
    } else {
        let u = ramp(t, BONK, BONK + 0.66);
        let mut q = arc(contact, [0.88, 0.32], u, 0.47);
        q[1] -= 0.06 * (PI * ramp(t, BONK + 0.66, BONK + 0.9)).sin();
        (q, -TAU * u, 1. - ease(t, 5.38, 5.83))
    }
}

fn star(p: &mut PixmapMut, [x, y]: Point, r: f32, a: f32) {
    if r < 0.3 {
        return;
    }
    for (k, color) in [
        (1.18, [48, 123, 238]),
        (1., [72, 226, 255]),
        (0.54, [203, 255, 255]),
    ] {
        let mut path = PathBuilder::new();
        for j in 0..10 {
            let v = a + PI * 0.2 * j as f32;
            let d = r * k * if j % 2 == 0 { 1. } else { 0.48 };
            let (px, py) = (x + d * v.cos(), y + d * v.sin());
            if j == 0 {
                path.move_to(px, py)
            } else {
                path.line_to(px, py)
            }
        }
        path.close();
        let mut ink = Paint::default();
        ink.set_color_rgba8(color[0], color[1], color[2], 255);
        if let Some(path) = path.finish() {
            p.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
        }
    }
}

// Midpoints of the curled fingers in the packed 192 px cels.
const HANDS: [Point; 6] = [
    [63., 30.],
    [44., 47.],
    [37., 58.],
    [77., 95.],
    [68., 121.],
    [64., 132.],
];
fn pinned(sill: Point, dir: f32, size: f32, i: usize) -> Point {
    let [x, y] = HANDS[i];
    [
        sill[0] + dir * (96. - x) * size / 192.,
        sill[1] + (96. - y) * size / 192.,
    ]
}
fn scramble(
    p: &mut PixmapMut,
    art: &Art,
    down: Point,
    home: Point,
    z: f32,
    side: f32,
    dir: f32,
    t: f32,
) {
    // Always tip over the lower rail. Near the screen edge start with
    // elbows bent instead of hanging the body below the desktop.
    let rail = home[1] + side * 0.485;
    let clearance = (p.height() as f32 - rail) / z;
    let first = if clearance < 0.36 {
        4
    } else if clearance < 0.55 {
        3
    } else if clearance < 0.76 {
        2
    } else {
        0
    };
    let sill = [home[0] - dir * side * 0.07, rail];
    let hanging = pinned(sill, dir, z, first);
    let foot = [
        hanging[0] + dir * z * 0.06,
        hanging[1].min(p.height() as f32 - z * 0.42),
    ];
    let mut show = |name: &str, cel: usize, center: Point, scale: f32| {
        blit(
            p,
            art.get(name, cel as f32).0,
            center,
            [scale * dir, scale],
            0.,
            1.,
            [0.5; 2],
        );
    };

    if t >= LOOK_BACK {
        // Keep the rail at a fixed pixel in the cels, with no airborne path.
        let (pose, anchor, _) = art.get("tip", t - LOOK_BACK);
        let size = z + (side - z) * ease(LOOK_BACK, 8.7, 9.85);
        blit(p, pose, sill, [size * dir, size], 0., 1., anchor);
        return;
    }
    if t < 8.26 {
        // Three complete strides. Each hand lifts, reaches, then takes weight.
        let frame = ramp(t, 6.58, 8.26) * 18.;
        let cel = frame as usize % 6;
        let step = frame / 3.;
        let u = (step.floor() + ease(step.fract(), 0.1, 0.95)) / 6.;
        let center = arc(down, foot, u, 0.);
        show("scramble", cel, center, z);
    } else if t < 8.38 {
        show("circus", 12, foot, z);
    } else if t < 8.48 {
        show("circus", 13, arc(foot, hanging, ease(t, 8.38, 8.48), 0.), z);
    } else {
        let i = [8.74, 8.95, 9.18, 9.44]
            .iter()
            .filter(|&&end| t >= end)
            .count()
            .max(first);
        let size = z + (side - z) * ease(t, 8.7, 9.85);
        // Keep the fingers locked even as perspective changes during the pull-up.
        show("scramble", 6 + i, pinned(sill, dir, size, i), size);
    }
}

#[test]
fn fingers_touch_rail_on_both_sides() {
    let sill = [150., 300.];
    for dir in [-1., 1.] {
        for size in [32., 64., 96., 182.] {
            for (i, [x, y]) in HANDS.into_iter().enumerate() {
                let center = pinned(sill, dir, size, i);
                let finger = [
                    center[0] + dir * (x - 96.) * size / 192.,
                    center[1] + (y - 96.) * size / 192.,
                ];
                assert!(dist(finger, sill) < 0.001);
            }
        }
    }
}

pub(super) fn draw(
    p: &mut PixmapMut,
    art: &Art,
    base: Point,
    home: Point,
    z: f32,
    side: f32,
    dir: f32,
    t: f32,
) {
    let at = |x: f32, y: f32| [base[0] + x * z * dir, base[1] + y * z];
    let paint = |p: &mut PixmapMut, name: &str, time: f32, pos: Point, size: f32, angle: f32| {
        let flip = if name == "open" { 1. } else { dir };
        blit(
            p,
            art.get(name, time).0,
            pos,
            [size * flip, size],
            angle * dir,
            1.,
            [0.5; 2],
        );
    };
    if t < 0.81 {
        // Reverse the complete dress and hands drawings until the axe clears the hem.
        let i = if t < 0.26 {
            5.
        } else if t < 0.49 {
            4.
        } else {
            3.
        };
        paint(p, "tuck", (i + 0.1) / 7.5, base, z, 0.);
        return;
    }
    if t >= CLOSE {
        paint(
            p,
            "open",
            0.62 * (1. - ramp(t, CLOSE, CLOSE + 0.33)),
            home,
            side,
            0.,
        );
        return;
    }
    let mut pos = base;
    let mut angle = 0.;
    let size = z;
    let i = if t < 1.04 {
        0
    } else if t < 1.29 {
        18
    } else if t < 2.04 {
        1
    } else if t < 2.31 {
        19
    } else if t < SLIP {
        2
    } else if t < 3.37 {
        3
    } else if t < 3.64 {
        20
    } else if t < BONK {
        4
    } else if t < 4.57 {
        pos[1] += 0.044 * z * (PI * ramp(t, BONK, 4.46)).sin();
        5
    } else if t < 5.21 {
        let u = ramp(t, 4.57, 4.82);
        pos[1] -= z * 0.072 * 4. * u * (1. - u);
        angle = 0.085 * ((t - 4.57) * 14.).sin();
        6
    } else if t < 5.69 {
        pos[0] -= dir * z * 0.16 * ease(t, 5.21, 5.69);
        if t < 5.36 {
            21
        } else if t < 5.5 {
            22
        } else {
            23
        }
    } else {
        let down = at(-0.16, 0.);
        if t < 6.23 {
            pos = down;
            7
        } else if t < 6.58 {
            pos = down;
            8
        } else {
            scramble(p, art, down, home, z, side, dir, t);
            return;
        }
    };
    paint(p, "circus", i as f32, pos, size, angle);
    if t < 5.83 {
        let ([x, y], a, opacity) = prop(t);
        // Integrate past angles over a short shutter interval. Keep the grip
        // stationary so the blur follows the blade rather than the whole arm.
        let blur = ease(t, 1.14, 2.55) * (1. - ease(t, SLIP, SLIP + 0.24));
        if blur > 0. {
            let samples = (32. * blur).ceil() as usize;
            let axe = art.get("axe", 0.).0;
            for j in (1..=samples).rev() {
                let f = j as f32 / samples as f32;
                let past = prop(t - 0.031 * f).1;
                let alpha = blur * (1. - 0.88 * f) * 4.6 / samples as f32;
                blit(p, axe, at(x, y), [dir * z, z], dir * past, alpha, [0.5; 2]);
            }
        }
        // A tapered glint follows the outer gold rim as the spin accelerates.
        let glow = ease(t, 1.25, 2.45) * (1. - ease(t, SLIP, SLIP + 0.2));
        if glow > 0. {
            for j in 0..112 {
                let f = j as f32 / 112.;
                let theta = a + 0.18 + f * (0.6 + blur * 1.85);
                let [px, py] = at(x + 0.398 * theta.cos(), y + 0.398 * theta.sin());
                dot(
                    p,
                    px,
                    py,
                    z * (0.011 - 0.006 * f),
                    [92, 220, 255, (glow * (1. - f) * 93.) as u8],
                );
            }
        }
        blit(
            p,
            art.get("axe", 0.).0,
            at(x, y),
            [dir * z, z],
            dir * a,
            opacity * (1. - 0.53 * blur),
            [0.5; 2],
        );
    }
    let age = t - BONK;
    if (0.0..0.28).contains(&age) {
        let u = age / 0.28;
        for k in 0..7 {
            let a = PI * (1. + k as f32 / 6.);
            let r = 0.1 + u * 0.47;
            star(
                p,
                at(r * a.cos(), -0.35 + r * a.sin()),
                z * (1. - u) * 0.095,
                a + u,
            );
        }
    }
    if (0.05..2.16).contains(&age) {
        let fall = ease(t, 5.20, 5.72);
        let fade = ease(age, 0.05, 0.23) * (1. - ease(age, 1.72, 2.16));
        for k in 0..4 {
            let a = age * 5.6 + k as f32 * TAU / 4.;
            let x = 0.34 * a.cos() - 0.38 * fall;
            let y = -0.43 + 0.33 * fall + 0.09 * a.sin();
            star(p, at(x, y), z * fade * (0.061 + 0.014 * a.sin()), a * 1.6);
        }
    }
}

#[test]
fn axe_meets_crown_before_rebounding() {
    for t in [SLIP, BONK] {
        let a = prop(t - 0.0001);
        let b = prop(t);
        assert!(dist(a.0, b.0) < 0.002);
        assert!((a.1.cos() - b.1.cos()).abs() < 0.001);
    }
    assert!(prop(BONK - 0.1).0[1] < prop(BONK).0[1]);
    assert!(prop(BONK + 0.1).0[1] < prop(BONK).0[1]);
}
