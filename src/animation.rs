mod circus;
const THROW_GAP: f32 = 0.105;
use crate::{
    assets::{Art, dot},
    desktop::{Item, Point},
};
use std::collections::VecDeque;
use tiny_skia::*;
// Each file removes 20% of the speed remaining above the minimum.
// The asymptote keeps even very large batches moving.
fn load_factor(files: usize) -> f32 {
    const FLOOR: f32 = 0.20;
    FLOOR + (1. - FLOOR) * 0.80_f32.powf(files as f32)
}
fn label_opacity(count: usize, lift: f32, flight: f32) -> f32 {
    // Labels stay attached until throwing a single item or joining a stack.
    if count == 1 {
        (1. - 2. * flight).max(0.)
    } else {
        (1. - lift * 1.4).max(0.)
    }
}
// Reserve enough headroom for the corners when adjacent icons tilt differently.
const LAYER_STEP: f32 = 1.10;
#[derive(Clone, Copy)]
struct Layer {
    center: Point,
    tilt: f32,
}
impl Layer {
    fn base(hand: Point, h: f32) -> Self {
        Self {
            center: [hand[0], hand[1] - 0.5 * h],
            tilt: 0.,
        }
    }
    fn above(self, h: f32, i: usize, motion: Inertia, width: f32) -> Self {
        // The upper layers respond later and travel further. A small fixed
        // placement offset keeps the resting stack from looking ruler-straight.
        let height = 1. - (-0.30 * i as f32).exp();
        let placement = [0., -0.026, 0.012, 0.032, -0.009, -0.016, 0.022][i % 7];
        let lean =
            height * (motion.lower.angle * (1. - height) + motion.upper.angle * height + placement);
        let room = if lean < 0. {
            self.center[0]
        } else {
            width - self.center[0]
        };
        let tilt = lean * ((room / h - 0.9) / 1.4).clamp(0., 1.);
        // Project both rotated squares on their shared separating axis.
        let mid = (self.tilt + tilt) * 0.5;
        let delta = (self.tilt - tilt).abs() * 0.5;
        let length = h * (delta.cos() + delta.sin() + 0.015);
        Self {
            center: [
                self.center[0] + mid.sin() * length,
                self.center[1] - mid.cos() * length,
            ],
            tilt,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Spring {
    angle: f32,
    angular_speed: f32,
}
impl Spring {
    fn advance(&mut self, dt: f32, delta_v: f32, frequency: f32) {
        // Damped response to a real velocity change. No periodic drive.
        self.angular_speed -= 0.0071 * delta_v;
        self.angular_speed -=
            (frequency * frequency * self.angle + 1.22 * frequency * self.angular_speed) * dt;
        self.angle = (self.angle + self.angular_speed * dt).clamp(-0.24, 0.24);
    }
}
#[derive(Clone, Copy, Default)]
struct Inertia {
    lower: Spring,
    upper: Spring,
    velocity: f32,
}
impl Inertia {
    fn advance(&mut self, dt: f32, velocity: f32) {
        let delta = velocity - self.velocity;
        self.velocity = velocity;
        self.lower.advance(dt, delta, 16.);
        self.upper.advance(dt, delta, 8.);
    }
}
// One clock for leg poses, vertical lift and the impulse at ground contact.
// Sample variations at contact only; never introduce frame-to-frame noise.
#[derive(Default)]
struct Gait {
    steps: f32,
    cadence: f32,
    seed: u32,
}
impl Gait {
    fn variation(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 8388608. - 1.
    }
    fn advance(&mut self, loaded_dt: f32, dir: f32, motion: &mut Inertia) {
        let old = self.steps as u32;
        self.steps += loaded_dt * 8. * (1. + self.cadence);
        let foot = self.steps as u32;
        if foot != old {
            self.cadence = 0.085 * self.variation();
            let side = if foot % 2 == 0 { 1. } else { -1. };
            let kick = dir * (side * 1.78 + 0.86 * self.variation());
            motion.lower.angular_speed += kick * 0.46;
            motion.upper.angular_speed += kick;
        }
    }
}
// Distance fraction and normalized velocity share the same short acceleration ramps.
fn travel(u: f32, duration: f32) -> (f32, f32) {
    let ramp = (0.115 / duration).min(0.28);
    let peak = 1. / (1. - ramp);
    let edge = u.min(1. - u);
    if edge < ramp {
        let speed = peak * edge / ramp;
        let d = 0.5 * edge * speed;
        (if u < 0.5 { d } else { 1. - d }, speed)
    } else {
        ((u - 0.5 * ramp) * peak, peak)
    }
}
fn dist(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn route(mut p: Point, files: &mut [Item]) {
    for i in 0..files.len().min(5) {
        let j = (i..files.len())
            .min_by(|&a, &b| dist(p, files[a].pos()).total_cmp(&dist(p, files[b].pos())))
            .unwrap();
        files.swap(i, j);
        p = files[i].pos();
    }
}
fn arc(a: Point, b: Point, t: f32, h: f32) -> Point {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t - 4. * h * t * (1. - t),
    ]
}
fn takeoff_size(window: f32, body: f32, u: f32) -> f32 {
    let f = (u / 0.6).clamp(0., 1.);
    window + (body - window) * f * f * (3. - 2. * f)
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum State {
    Idle,
    Prepare,
    OpenWindow,
    Brace,
    Land,
    AxeDrop,
    TuckAway,
    Glance,
    JumpOut,
    Run,
    Pickup,
    Suck,
    CarryToBin,
    ThrowIntoBin,
    RunOffScreen,
    Pause,
    SlapRestore,
    EasterEgg,
}
use State::*;
#[derive(Default)]
pub struct Job {
    pub home: Item,
    pub bin: Point,
    pub files: Vec<Item>,
    pub width: f32,
    pub height: f32,
    pub size: f32,
}
pub struct Player {
    pub state: State,
    queue: VecDeque<Job>,
    job: Job,
    t: f32,
    d: f32,
    n: usize,
    from: Point,
    to: Point,
    dir: f32,
    inertia: Inertia,
    gait: Gait,
}
impl Default for Player {
    fn default() -> Self {
        Self {
            state: Idle,
            queue: Default::default(),
            job: Default::default(),
            t: 0.,
            d: 0.,
            n: 0,
            from: [0.; 2],
            to: [0.; 2],
            dir: 1.,
            inertia: Inertia::default(),
            gait: Gait::default(),
        }
    }
}
impl Player {
    pub fn home_path(&self) -> &str {
        &self.job.home.path
    }
    pub fn push(&mut self, j: Job) {
        self.queue.push_back(j);
        if self.state == Idle {
            self.start();
        }
    }
    fn start(&mut self) {
        if let Some(mut job) = self.queue.pop_front() {
            self.to = job.home.pos();
            self.n = 0;
            self.inertia = Inertia::default();
            self.gait = Gait {
                seed: self.gait.seed.wrapping_add(7349),
                ..Gait::default()
            };
            self.dir = 1.;
            route(self.to, &mut job.files);
            self.job = job;
            self.hold(Prepare, 0.12)
        } else {
            self.state = Idle;
        }
    }
    fn hold(&mut self, s: State, d: f32) {
        self.state = s;
        self.d = d;
        self.from = self.to;
    }
    fn pace(&self, state: State) -> f32 {
        match state {
            Run | CarryToBin => load_factor(self.n),
            _ => 1.,
        }
    }
    fn go(&mut self, s: State, p: Point) {
        // Limit the unloaded travel time first so long and short legs slow equally.
        let baseline = (dist(self.to, p) / 1100.).clamp(0.15, 1.35);
        self.hold(s, baseline / self.pace(s));
        if p[0] != self.from[0] {
            self.dir = (p[0] - self.from[0]).signum();
        }
        self.to = p;
    }
    fn carried_size(&self) -> f32 {
        let z = self.job.size;
        let available = (self.job.height - z * 0.65).max(z * 0.42);
        (z * 0.42).min(available / (self.job.files.len().max(1) as f32 * LAYER_STEP))
    }
    fn carrying_y(&self, y: f32, count: usize) -> f32 {
        let z = self.job.size;
        let clearance = (count as f32 * self.carried_size() * LAYER_STEP + z * 0.04).max(z * 0.5);
        y.max(clearance)
            .min((self.job.height - z * 0.5).max(clearance))
    }
    fn collect(&mut self) {
        let [x, y] = self.job.files[self.n].pos();
        let z = self.job.size;
        let count = if self.n == 4 {
            self.job.files.len()
        } else {
            self.n + 1
        };
        let margin = (z * 0.95).min(self.job.width * 0.5);
        self.go(
            Run,
            [
                x.clamp(margin, self.job.width - margin),
                self.carrying_y(y, count),
            ],
        );
    }
    fn bin(&mut self) {
        let [x, y] = self.job.bin;
        self.go(
            CarryToBin,
            [
                x + if x < self.job.width / 2. {
                    self.job.size * 1.25
                } else {
                    -self.job.size * 1.25
                },
                self.carrying_y(y, self.n),
            ],
        );
    }
    // The 40 fps sheet has sill poses 0..9, free flight 10..12 and landing 13..19.
    // Show frame 10 inside the window for 90 ms before starting the trajectory.
    fn jump_pose_time(&self, u: f32) -> Option<f32> {
        let frame = match self.state {
            Brace => ((self.t - 0.06).max(0.) * 40.).min(10.),
            JumpOut => 10. + 2.99 * u,
            Land => 13. + 6.99 * u,
            _ => return None,
        };
        Some(frame / 40.)
    }
    fn next(&mut self) {
        let z = self.job.size;
        match self.state {
            Idle => (),
            Prepare => self.hold(OpenWindow, 0.625),
            OpenWindow => self.hold(Brace, 0.40),
            Brace => {
                let [x, y] = self.to;
                self.go(
                    JumpOut,
                    [
                        x + if x < self.job.width / 2. {
                            1.55 * z
                        } else {
                            -1.55 * z
                        },
                        (y + z * 0.65)
                            .max(
                                z * if self.job.files.is_empty() {
                                    2.06
                                } else {
                                    0.65
                                },
                            )
                            .min((self.job.height - z * 0.6).max(z)),
                    ],
                );
                self.d = 0.38
            }
            JumpOut => self.hold(Land, 0.16),
            Land if self.job.files.is_empty() => self.hold(EasterEgg, circus::DURATION),
            Land => self.hold(AxeDrop, 17. / 22.5),
            AxeDrop => self.hold(TuckAway, 6. / 7.5),
            TuckAway => self.hold(Glance, 0.4),
            Glance => self.collect(),
            Run => self.hold(Pickup, 0.25),
            Pickup => {
                self.n += 1;
                if self.n == self.job.files.len() {
                    self.bin()
                } else if self.n == 5 {
                    self.hold(Suck, 0.48 + 0.09 * (self.job.files.len() - 6).min(9) as f32)
                } else {
                    self.collect()
                }
            }
            Suck => {
                self.n = self.job.files.len();
                self.bin()
            }
            CarryToBin => {
                self.dir = (self.job.bin[0] - self.to[0]).signum();
                self.hold(ThrowIntoBin, 0.62 + (self.n - 1) as f32 * THROW_GAP)
            }
            ThrowIntoBin => {
                self.n = 0;
                self.go(
                    RunOffScreen,
                    [
                        if self.to[0] < self.job.width / 2. {
                            -z
                        } else {
                            self.job.width + z
                        },
                        self.to[1],
                    ],
                )
            }
            RunOffScreen => self.hold(Pause, 0.21),
            Pause => self.hold(SlapRestore, 2.4),
            SlapRestore | EasterEgg => self.start(),
        }
    }
    pub fn tick(&mut self, dt: f32) {
        let mut remaining = dt;
        while remaining > 0. && self.state != Idle {
            let step = remaining.min(self.d - self.t).min(1. / 240.);
            self.t += step;
            remaining -= step;
            if self.n > 0 {
                let velocity = if matches!(self.state, Run | CarryToBin) {
                    let rate = travel(self.t / self.d, self.d).1;
                    if self.from != self.to {
                        self.gait.advance(
                            step * rate * load_factor(self.n),
                            self.dir,
                            &mut self.inertia,
                        );
                    }
                    rate * (self.to[0] - self.from[0]) / self.d
                } else {
                    0.
                };
                self.inertia.advance(step, velocity.clamp(-750., 750.));
            }
            if self.t >= self.d {
                self.t = 0.;
                self.next();
            }
        }
    }
    pub fn draw(&self, p: &mut PixmapMut, art: &Art) {
        let j = &self.job;
        let z = j.size;
        let h = j.home.pos();
        let b = j.bin;
        let t = self.t;
        let mut u = t / self.d;
        if self.n > 0 && matches!(self.state, Run | CarryToBin) {
            u = travel(u, self.d).0;
        }
        let r = j.home.icon;
        let w = (r.right - r.left) as f32;
        let height = j.home.size();
        let (mask, _, _) = art.get("empty_mask", 0.);
        // LVIR_ICON can contain horizontal padding. All stages share one square.
        let side = w.min(height);
        let edge = match self.state {
            Prepare => 0.,
            OpenWindow => u,
            SlapRestore => ((self.d - t) / 0.25).clamp(0., 1.),
            EasterEgg => ((t - 7.7) / 0.5).clamp(0., 1.) * ((self.d - t) / 0.35).clamp(0., 1.),
            Brace => 1.,
            JumpOut => 1. - u,
            Pause => u,
            _ => 0.,
        };
        if edge > 0. {
            blit(p, mask, h, [side; 2], 0., edge, [0.5; 2]);
        }
        if self.state == EasterEgg {
            circus::draw(p, art, self.to, h, z, side, self.dir, t);
            return;
        }
        if matches!(self.state, SlapRestore | Prepare | OpenWindow) {
            let slap_now = self.state == SlapRestore;
            let action = if slap_now { "slap_back" } else { "open" };
            let (face, anchor, _) = art.get(action, if self.state == Prepare { 0. } else { t });
            // The contact animation is confined to the inner pane in the sprite.
            blit(p, face, h, [side; 2], 0., 1., anchor);
            if slap_now {
                impact_rays(p, h, side, t);
            }
            if slap_now {
                return;
            }
        }
        if self.state == Pause {
            return;
        }
        let mut pos = arc(
            self.from,
            self.to,
            u,
            if self.state == JumpOut {
                (z * 0.78).min((h[1] - z * 0.27).max(0.))
            } else {
                0.
            },
        );
        if self.state == JumpOut {
            pos[1] = pos[1].max((takeoff_size(w.min(height), z, u)) * 0.5);
        }
        let action = match self.state {
            Brace | JumpOut | Land => "jump",
            AxeDrop => "drop",
            TuckAway => "tuck",
            Glance => "glance",
            Pickup => "pickup",
            ThrowIntoBin => "throw",
            CarryToBin | Suck => "carry",
            Run if self.n > 0 => "carry",
            _ => "run",
        };
        let stride_time = if self.n > 0 && matches!(self.state, Run | CarryToBin) {
            self.gait.steps * 0.125
        } else {
            t
        };
        let pose_time = self.jump_pose_time(u).unwrap_or(stride_time);
        let (pet, anchor, [dx, dy]) = art.get(action, pose_time);
        // Footfall lift follows the step cycle, without bending the torso.
        if matches!(self.state, Run | CarryToBin | RunOffScreen) {
            let period = if self.n == 0 { 5. / 12. } else { 0.25 };
            let step = (stride_time / period * 2.).fract();
            pos[1] -= z * 0.022 * 4. * step * (1. - step);
        }
        let intro = matches!(
            self.state,
            Brace | JumpOut | Land | AxeDrop | TuckAway | Glance
        );
        // Uncollected desktop items belong behind the moving stack.
        let active = match self.state {
            Pickup => self.n + 1,
            Suck | ThrowIntoBin => j.files.len(),
            RunOffScreen => 0,
            _ => self.n,
        };
        if self.state != RunOffScreen {
            for file in j.files.iter().skip(active) {
                if let Some(label) = &file.caption {
                    p.draw_pixmap(
                        file.label.left - crate::overlay::PAD,
                        file.label.top - crate::overlay::PAD,
                        label.as_ref().as_ref(),
                        &Default::default(),
                        Transform::identity(),
                        None,
                    );
                }
                if let Some(icon) = &file.image {
                    blit(p, icon, file.pos(), [file.size(); 2], 0., 1., [0.5; 2]);
                } else {
                    let [x, y] = file.pos();
                    dot(p, x, y, file.size() / 2., [255, 213, 103, 255]);
                }
            }
        }
        if !intro && !matches!(self.state, Prepare | OpenWindow) {
            blit(p, pet, pos, [self.dir * z, z], 0., 1., anchor);
        }
        let icon_size = self.carried_size();
        let hand = [
            pos[0] + self.dir * (dx.abs() * z + 0.42 * icon_size),
            pos[1] + dy * z + 0.18 * z,
        ];
        let mut layer = Layer::base(hand, icon_size);
        for (i, file) in j.files.iter().take(active).enumerate() {
            if i > 0 {
                layer = layer.above(icon_size, i, self.inertia, j.width);
            }
            let stack = layer.center;
            let mut q = file.pos();
            let mut size = file.size();
            let mut angle = layer.tilt;
            let mut lift = 0.;
            let mut flight = 0.;
            if i < self.n {
                lift = 1.;
                q = stack;
                size = icon_size;
                if self.state == ThrowIntoBin {
                    let a = ((t - 0.09 - (self.n - 1 - i) as f32 * THROW_GAP) / 0.36).max(0.);
                    if a >= 1. {
                        if a < 1.55 {
                            for k in 0..7 {
                                let m = k as f32 * 0.897;
                                let d = z * (a - 1.);
                                dot(
                                    p,
                                    b[0] + m.cos() * d,
                                    b[1] + m.sin() * d,
                                    5. * (1.55 - a),
                                    [96, 220, 255, 255],
                                );
                            }
                        }
                        continue;
                    }
                    flight = a;
                    // Clear the remaining icons horizontally before descending.
                    q = arc(
                        stack,
                        b,
                        a,
                        (z * 1.1).min((stack[1] - icon_size * 0.5).max(0.) * 0.65),
                    );
                    q[0] = stack[0] + (b[0] - stack[0]) * (1. - (1. - a).powi(4));
                    if b[1] > stack[1] {
                        q[1] -= (b[1] - stack[1]) * a * (1. - a);
                    }
                    size *= 1. - a;
                    angle += a * std::f32::consts::TAU;
                }
            } else if self.state == Suck || (self.state == Pickup && i == self.n) {
                lift = if self.state == Suck {
                    let delay = (self.d - 0.48) * (i - self.n) as f32
                        / (j.files.len() - self.n - 1).max(1) as f32;
                    ((t - delay) / 0.48).clamp(0., 1.)
                } else {
                    u
                };
                let f = lift * lift;
                angle *= f;
                q = arc(
                    q,
                    stack,
                    f,
                    z * 0.46 + (file.pos()[1] - stack[1]).max(0.) * 0.40,
                );
                size += (icon_size - size) * f;
                if lift > 0.8 {
                    q[1] = q[1].min(stack[1] - (size - icon_size).max(0.) / 2.);
                }
            }
            if let Some(label) = &file.caption {
                let opacity = label_opacity(j.files.len(), lift, flight);
                if opacity > 0. {
                    let r = file.label;
                    let x = r.left as f32 + (q[0] - file.pos()[0]);
                    let y = r.top as f32 + (q[1] - file.pos()[1]) + (size - file.size()) * 0.5;
                    let pad = crate::overlay::PAD as f32;
                    blit(
                        p,
                        label,
                        [x.round() - pad, y.round() - pad],
                        [label.width() as f32, label.height() as f32],
                        0.,
                        opacity,
                        [0., 0.],
                    );
                }
            }
            if let Some(icon) = &file.image {
                blit(p, icon, q, [size, size], angle, 1., [0.5; 2]);
            } else {
                dot(p, q[0], q[1], size / 2., [255, 213, 103, 255]);
            }
        }
        // Keep the hands and axe visible even when the landing overlaps a file.
        if intro {
            let jump = self.state == JumpOut;
            let scale = if self.state == Brace {
                w.min(height)
            } else if jump {
                takeoff_size(w.min(height), z, u)
            } else {
                z
            };
            // Silhouette changes are drawn in the cels. Keep the transform rigid.
            blit(p, pet, pos, [scale; 2], 0., 1., anchor);
            let spark = match self.state {
                AxeDrop => Some((t - 2. / 4.5, 0.33, 0.43)),
                TuckAway => Some((t - 5. / 7.5, 0.19, 0.31)),
                _ => None,
            };
            if let Some((elapsed, x, y)) = spark {
                let f = elapsed / 0.23;
                if (0.0..1.0).contains(&f) {
                    for i in 0..6 {
                        let angle = i as f32 * std::f32::consts::TAU / 6.;
                        let radius = 0.05 + 0.17 * f;
                        dot(
                            p,
                            pos[0] + z * (x + radius * angle.cos()),
                            pos[1] + z * (y + radius * angle.sin()),
                            z * 0.028 * (1. - f),
                            [85, 215, 255, 255],
                        );
                    }
                }
            }
        }
    }
}
// A brief burst outside the stationary frame marks the exact contact frame.
fn impact_rays(p: &mut PixmapMut, center: Point, side: f32, t: f32) {
    let age = (t - 5. / 30.) / 0.17;
    if !(0.0..1.).contains(&age) {
        return;
    }
    let fade = 1. - age * age;
    for sign in [-1., 1.] {
        for (k, y) in [-0.72_f32, -0.28, 0.19].into_iter().enumerate() {
            let x = sign * side;
            let start = 0.52 + 0.21 * age;
            let length = [0.18, 0.26, 0.13][k] * fade;
            let width = side * 0.036 * fade;
            let px = center[0] + x * start;
            let py = center[1] + side * (0.11 + start * y);
            let mut ray = PathBuilder::new();
            ray.move_to(px, py);
            ray.line_to(px + length * x * 0.7, py + y * length * side * 0.7 - width);
            ray.line_to(px + length * x, py + y * length * side);
            ray.line_to(px + length * x * 0.7, py + y * length * side * 0.7 + width);
            ray.close();
            let mut ink = Paint::default();
            ink.set_color_rgba8(
                if k == 1 { 105 } else { 244 },
                227,
                255,
                (fade * 255.) as u8,
            );
            if let Some(path) = ray.finish() {
                p.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
            }
        }
    }
}
fn blit(
    dst: &mut PixmapMut,
    p: &Pixmap,
    [x, y]: Point,
    [w, h]: Point,
    angle: f32,
    opacity: f32,
    [ax, ay]: Point,
) {
    let ts = Transform::from_translate(-ax * p.width() as f32, -ay * p.height() as f32)
        .post_scale(w / p.width() as f32, h / p.height() as f32)
        .post_rotate(angle.to_degrees())
        .post_translate(x, y);
    dst.draw_pixmap(
        0,
        0,
        p.as_ref(),
        &PixmapPaint {
            opacity,
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        ts,
        None,
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeline() {
        for n in 0..=7 {
            let mut p = Player::default();
            p.push(Job {
                files: vec![Item::default(); n],
                size: 64.,
                width: 1000.,
                ..Default::default()
            });
            p.push(Job::default());
            let mut seen = vec![];
            for _ in 0..4500 {
                if p.state == Idle {
                    break;
                }
                if seen.last() != Some(&p.state) {
                    seen.push(p.state)
                }
                p.tick(0.01)
            }
            assert_eq!(p.state, Idle);
            assert_eq!(seen.last(), Some(&EasterEgg));
            if n > 0 {
                assert!(seen.starts_with(&[
                    Prepare, OpenWindow, Brace, JumpOut, Land, AxeDrop, TuckAway, Glance, Run
                ]));
            }
            assert_eq!(seen.contains(&Suck), n > 5);
            assert_eq!(seen.iter().filter(|&&s| s == Pickup).count(), n.min(5));
            assert_eq!(seen.contains(&SlapRestore), n > 0);
        }
    }
    #[test]
    fn jump_pose_precedes_departure() {
        let mut player = Player::default();
        player.push(Job {
            home: crate::fake(100., 120., 64.),
            files: vec![Item::default()],
            width: 900.,
            height: 600.,
            size: 96.,
            ..Default::default()
        });
        player.tick(0.12 + 0.625 + 0.32);
        assert_eq!(player.state, Brace);
        assert_eq!(player.from, [100., 120.]);
        assert_eq!(player.to, player.from);
        assert_eq!(player.jump_pose_time(player.t / player.d), Some(0.25));
        player.tick(0.085);
        assert_eq!(player.state, JumpOut);
        assert_ne!(player.from, player.to);
        while player.state == JumpOut {
            let frame = (player.jump_pose_time(player.t / player.d).unwrap() * 40.) as usize;
            assert!((10..=12).contains(&frame));
            player.tick(0.005);
        }
        assert_eq!(player.state, Land);
        assert_eq!(player.from, player.to);
    }
    #[test]
    fn exponential_pace() {
        assert_eq!(load_factor(0), 1.);
        for n in 0..20 {
            let a = load_factor(n);
            let b = load_factor(n + 1);
            assert!(a > b && b > 0.2);
            assert!(((a - 0.2) * 0.8 - (b - 0.2)).abs() < 1e-6);
        }
        assert_eq!(load_factor(usize::MAX), 0.2);
        for distance in [40., 1100., 3600.] {
            let baseline = (distance / 1100_f32).clamp(0.15, 1.35);
            for n in 0..=7 {
                for state in [Run, CarryToBin] {
                    let mut p = Player {
                        n,
                        ..Default::default()
                    };
                    p.go(state, [distance, 0.]);
                    assert!((p.d * load_factor(n) - baseline).abs() < 1e-5);
                }
            }
        }
    }
    #[test]
    fn seven_files_count_absorbed_load_and_release() {
        let mut p = Player::default();
        p.push(Job {
            files: vec![Item::default(); 7],
            size: 80.,
            width: 1920.,
            height: 1080.,
            bin: [1200., 500.],
            ..Default::default()
        });
        let mut loads = vec![];
        let mut previous = Idle;
        for _ in 0..2400 {
            if p.state != previous && matches!(p.state, Run | CarryToBin | RunOffScreen) {
                loads.push((p.n, p.pace(p.state)));
            }
            previous = p.state;
            p.tick(1. / 60.);
            if p.state == Idle {
                break;
            }
        }
        assert_eq!(loads, [0, 1, 2, 3, 4, 7, 0].map(|n| (n, load_factor(n))));
        assert_eq!(p.state, Idle);
    }
    #[test]
    fn desktop_label_lifetime() {
        for n in [1, 7] {
            assert_eq!(label_opacity(n, 0., 0.), 1.);
        }
        assert_eq!(label_opacity(1, 1., 0.), 1.);
        assert_eq!(label_opacity(1, 1., 0.5), 0.);
        assert!(label_opacity(7, 0.25, 0.) > label_opacity(7, 0.5, 0.));
        assert_eq!(label_opacity(7, 1., 0.), 0.);
    }
    #[test]
    fn icons_stack_without_intersections() {
        for count in [1, 2, 5, 7, 20, 100] {
            let p = Player {
                job: Job {
                    height: 768.,
                    width: 1366.,
                    files: vec![Item::default(); count],
                    size: 96.,
                    ..Default::default()
                },
                ..Default::default()
            };
            let h = p.carried_size();
            for frame in 0..240 {
                let hand = [650., p.carrying_y(10., count)];
                let mut layer = Layer::base(hand, h);
                for i in 1..count {
                    let next = layer.above(
                        h,
                        i,
                        Inertia {
                            lower: Spring {
                                angle: 0.24 * (frame as f32 * 0.06).sin(),
                                ..Default::default()
                            },
                            upper: Spring {
                                angle: 0.24 * (frame as f32 * 0.06).cos(),
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                        1366.,
                    );
                    let mid = (layer.tilt + next.tilt) * 0.5;
                    let extent = |a: f32| h * 0.5 * ((a - mid).cos().abs() + (a - mid).sin().abs());
                    let projection = (next.center[0] - layer.center[0]) * mid.sin()
                        + (layer.center[1] - next.center[1]) * mid.cos();
                    assert!(projection >= extent(next.tilt) + extent(layer.tilt));
                    assert!(next.center[1] >= h * 0.5 * (next.tilt.cos() + next.tilt.sin().abs()));
                    layer = next;
                }
            }
        }
    }
    #[test]
    fn sway_grows_toward_top() {
        let mut peaks = [0f32; 7];
        let mut motion = Inertia::default();
        for f in 0..360 {
            motion.advance(1. / 240., if f < 180 { 420. } else { 0. });
            let mut layer = Layer::base([500., 650.], 40.);
            for (i, peak) in peaks.iter_mut().enumerate().skip(1) {
                layer = layer.above(40., i, motion, 1000.);
                *peak = peak.max((layer.center[0] - 500.).abs());
            }
        }
        assert!(peaks.windows(2).all(|w| w[1] > w[0]));
        assert!(peaks[6] > 12. && peaks[6] < 30. && peaks[1] < 4.);
    }
    #[test]
    fn load_settles_and_reacts_to_braking() {
        let mut motion = Inertia::default();
        for _ in 0..36 {
            motion.advance(1. / 240., 400.);
        }
        assert!(motion.upper.angle < -0.08);
        for _ in 0..480 {
            motion.advance(1. / 240., 400.);
        }
        assert!(motion.upper.angle.abs() < 0.001);
        for _ in 0..36 {
            motion.advance(1. / 240., 0.);
        }
        assert!(motion.upper.angle > 0.08);
        for _ in 0..480 {
            motion.advance(1. / 240., 0.);
        }
        assert!(motion.upper.angle.abs() < 0.001);
    }
    #[test]
    fn steps_drive_uneven_sway_at_constant_speed() {
        let mut gait = Gait::default();
        let mut motion = Inertia::default();
        let mut peaks = vec![];
        let mut peak = 0f32;
        for _ in 0..960 {
            let old = gait.steps as u32;
            gait.advance(load_factor(7) / 240., 1., &mut motion);
            if gait.steps as u32 != old {
                if old > 0 {
                    peaks.push(peak);
                }
                peak = 0.;
            }
            motion.advance(1. / 240., 0.);
            peak = peak.max(motion.upper.angle.abs());
        }
        assert!(peaks.len() >= 9);
        let min = peaks.iter().copied().fold(f32::MAX, f32::min);
        let max = peaks.iter().copied().fold(0., f32::max);
        assert!(min > 0.02 && max < 0.22 && max - min > 0.025, "{peaks:?}");
        for _ in 0..480 {
            motion.advance(1. / 240., 0.);
        }
        assert!(motion.upper.angle.abs() < 0.001);
    }
    #[test]
    fn geometry() {
        let mut a = [Item::default(), Item::default()];
        a[0].icon.left = 22;
        route([0.; 2], &mut a);
        assert_eq!(a[0].icon.left, 0);
        assert_eq!(arc([0.; 2], [2., 0.], 0.5, 4.), [1., -4.]);

        for i in 0..100 {
            let t = i as f32 / 100.;

            assert!(takeoff_size(48., 96., t) <= takeoff_size(48., 96., t + 0.01));
        }
    }
}
