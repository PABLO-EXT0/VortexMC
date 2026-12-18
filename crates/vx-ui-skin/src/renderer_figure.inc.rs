const HEAD: Spring = Spring {
    k: 144.0,
    c: 24.0,
    m: 1.0,
};
const BODY: Spring = Spring {
    k: 49.0,
    c: 14.0,
    m: 1.0,
};

const HEAD_TURN: f64 = 0.7;

fn soft(x: f64) -> f64 {
    (x * 1.4) / (0.4 + x.abs())
}

/// Where the figure looks, from the cursor (`cx`, `cy`), the figure's box `rect` (left, top, width, height) and the window.
pub fn look_target(cx: f64, cy: f64, rect: (f64, f64, f64, f64), win: (f64, f64)) -> (f64, f64) {
    let ex = rect.0 + rect.2 / 2.0;
    let ey = rect.1 + rect.3 * 0.2; // eye line: the head is the top fifth of the figure
    let rx_ = ex.max(win.0 - ex).max(1.0);
    let ry_ = ey.max(win.1 - ey).max(1.0);
    let nx = ((cx - ex) / rx_).clamp(-1.0, 1.0);
    let ny = ((cy - ey) / ry_).clamp(-1.0, 1.0);
    (soft(nx) * MAX_YAW, soft(ny) * MAX_PITCH)
}

#[derive(Clone, Copy, Default)]
pub struct Look {
    pub yaw: SpringState,
    pub pitch: SpringState,
    pub body: SpringState,
    pub tyaw: f64,
    pub tpitch: f64,
}

pub fn step_look(s: &mut Look, dt: f64) {
    step_spring(&mut s.yaw, s.tyaw, dt, HEAD);
    step_spring(&mut s.pitch, s.tpitch, dt, HEAD);
    step_spring(&mut s.body, s.tyaw * BODY_SHARE, dt, BODY);
}

pub fn look_settled(s: &Look) -> bool {
    [
        (s.yaw, s.tyaw),
        (s.pitch, s.tpitch),
        (s.body, s.tyaw * BODY_SHARE),
    ]
    .iter()
    .all(|(v, to)| (v.x - to).abs() < REST && v.v.abs() < REST)
}

// ---- gestures.js --------------------------------------------------------------------------------------------------

pub const WAVE_MS: f64 = 1600.0;
/// 0 at the ends of the wave, 1 in the middle: the arm goes up, swings, comes down.
pub fn wave_envelope(t: f64) -> f64 {
    (t.min(1.0 - t) * 5.0).min(1.0)
}

/// What a press and release on the figure mean: a clean click (under 6 px, under 320 ms) waits 240 ms for a second one.
pub const CLICK_PX: f64 = 6.0;
pub const CLICK_MS: f64 = 320.0;
pub const DOUBLE_MS: f64 = 240.0;
pub fn is_clean_click(dx: f64, dy: f64, held_ms: f64) -> bool {
    dx.hypot(dy) < CLICK_PX && held_ms < CLICK_MS
}

// ---- skin_model.js ------------------------------------------------------------------------------------------------

const FAST_MS: f64 = 1000.0 / 60.0;
/// The walk goes on at this pace for as long as the figure is on screen.
const IDLE_MS: f64 = 1000.0 / 30.0;
/// How early the 16 ms timer may take a frame: without it two ticks (32 ms) miss the 33 ms pace and the walk judders.
const EARLY_MS: f64 = 3.0;
const BUSY_FOR_MS: f64 = 3000.0;
const PITCH: f64 = -0.14;
const SLOW_MS: f64 = 14.0;
const FAST_ENOUGH_MS: f64 = 5.0;
const SAMPLE: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    High,
    Normal,
    Low,
}
const TIERS: [Tier; 3] = [Tier::High, Tier::Normal, Tier::Low];

/// Rendered pixels per logical pixel by tier: every pixel is drawn on the CPU, so this is the cost knob.
pub fn render_scale(dpr: f64, tier: Tier) -> f64 {
    let d = if dpr > 0.0 { dpr } else { 1.0 };
    match tier {
        Tier::Low => d.min(1.0),
        Tier::Normal => d.min(1.5),
        Tier::High => d.clamp(1.25, 2.0),
    }
}

/// The rim colour of an accent (`#rrggbb`), white when it is none.
pub fn rim_of(accent: &str) -> [f64; 3] {
    let h = accent.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return [1.0, 1.0, 1.0];
    }
    let n = u32::from_str_radix(h, 16).unwrap_or(0xffffff);
    [
        (n >> 16 & 255) as f64 / 255.0,
        (n >> 8 & 255) as f64 / 255.0,
        (n & 255) as f64 / 255.0,
    ]
}

fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// One frame to draw away from the figure: its pose, a copy of its model (tens of KB) and its pixel buffer.
pub struct Job {
    buf: Buffer,
    faces: Vec<Face>,
    skin: Texture,
    cape: Option<Texture>,
    slim: bool,
    pose: Pose,
}

impl Job {
    pub fn draw(mut self) -> Buffer {
        draw_frame(
            &mut self.buf,
            &self.faces,
            &self.skin,
            self.cape.as_ref(),
            self.slim,
            &self.pose,
        );
        self.buf
    }
}

/// Body yaw and zoom of the Home hero (the visible side face is on the viewer's left).
pub const HERO_YAW: f64 = 0.9;
pub const HERO_ZOOM: f64 = 0.82;
const HERO_HEAD: f64 = -0.7;

pub struct Figure {
    /// A `Job` holds the pixel buffer.
    out: bool,
    skin: Texture,
    cape: Option<Texture>,
    slim: bool,
    faces: Vec<Face>,
    css_w: f64,
    css_h: f64,
    dpr: f64,
    pub tier: Tier,
    fit: f64,
    lift_px: f64,
    rim: [f64; 3],
    yaw: f64,
    spin: f64,
    tilt: f64,
    phase: f64,
    want: (f64, f64),
    /// Rest pose: the head keeps this turn ahead of the torso (the idle target follows the torso instead of facing the viewer).
    rest_turn: Option<f64>,
    /// True while the cursor drives the head (look_at with a non-zero target); the rest turn then stays out of the way.
    cursor_look: bool,
    look: Look,
    wave: f64,
    /// Share of the walk cycle in 0..=1: 0 is the idle sway, 1 the stride shown while the pointer is over the figure.
    walk: f64,
    /// Target of `walk` (set by `set_walking`).
    walking: bool,
    held: bool,
    pose_amount: f64,
    buf: Buffer,
    active: bool,
    /// Reduced motion and Lite: nothing moves by itself, a frame is drawn only after a change (`dirty`).
    still: bool,
    dirty: bool,
    busy_until: f64,
    last: f64,
    stepped: f64,
    drag: Option<(f64, f64, f64)>,
    cost_sum: f64,
    cost_n: u32,
    pub painted: bool,
    /// Bake a soft elliptical contact shadow under the feet into the picture (the Home hero).
    shadow: bool,
    /// Static outward roll of both arms (radians), the Home hero's flared pose; 0 elsewhere.
    splay: f64,
}

impl Figure {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width: f64,
        height: f64,
        dpr: f64,
        skin: Texture,
        slim: bool,
        accent: &str,
        cape: Option<Texture>,
        start_yaw: f64,
        zoom: f64,
        lift: f64,
    ) -> Self {
        let faces = build_faces(&skin, slim, cape.as_ref());
        let mut f = Self {
            out: false,
            skin,
            cape,
            slim,
            faces,
            css_w: width,
            css_h: height,
            dpr,
            tier: Tier::Normal,
            fit: (zoom * 1.06).clamp(0.5, 0.95), // above ~0.95 the head and feet leave the bitmap and are cut flat
            lift_px: -lift,
            rim: rim_of(accent),
            yaw: start_yaw,
            spin: 0.0,
            tilt: PITCH,
            phase: 0.0,
            want: (0.0, 0.0),
            rest_turn: None,
            cursor_look: false,
            look: Look::default(),
            wave: 0.0,
            walk: 0.0,
            walking: false,
            held: false,
            pose_amount: 0.0,
            buf: Buffer::default(),
            active: true,
            still: false,
            dirty: true,
            busy_until: 0.0,
            last: 0.0,
            stepped: 0.0,
            drag: None,
            cost_sum: 0.0,
            cost_n: 0,
            painted: false,
            shadow: false,
            splay: 0.0,
        };
        f.resize_buffer();
        f
    }

    fn resize_buffer(&mut self) {
        if self.out {
            return; // sized when the frame comes back
        }
        let r = render_scale(self.dpr, self.tier);
        self.buf.size(
            ((self.css_w * r).round() as usize).max(2),
            ((self.css_h * r).round() as usize).max(2),
        );
    }

    /// The window's scale factor changed (another monitor, the UI scale): true when the picture must be drawn again.
    pub fn set_dpr(&mut self, dpr: f64) -> bool {
        if (dpr - self.dpr).abs() < 1e-4 {
            return false;
        }
        self.dpr = dpr;
        self.resize_buffer();
        true
    }

    pub fn size(&self) -> (usize, usize) {
        (self.buf.w, self.buf.h)
    }

    /// Bytes held by the pixel buffers: what closing the viewer gives back.
    pub fn buffer_bytes(&self) -> usize {
        self.buf.bytes()
    }

    fn pose(&self, now: f64) -> Pose {
        let sw = self.phase.sin() * crate::motion::swing_amp(self.walk);
        let p = self.pose_amount;
        // breathing is a still-frame no-op: a reduced-motion figure keeps the pose the player set
        let breath = if self.still { 0.0 } else { crate::motion::breath(now) };
        let mut bones: [Option<M3>; 7] = [None; 7];
        // the head turns at most ~40 degrees off the torso: a wider turn reads as a detached head
        bones[Bone::Head as usize] = Some(mul(
            &ry((self.look.yaw.x - self.look.body.x).clamp(-HEAD_TURN, HEAD_TURN)),
            &rx(-self.look.pitch.x + 0.01 * breath),
        ));
        let mut arm_r = mul(&rz(0.09 + self.splay + 0.18 * p), &rx(sw));
        bones[Bone::ArmL as usize] =
            Some(mul(&rz(-0.09 - self.splay - 0.5 * p), &rx(-sw * (1.0 - p) + 0.2 * p)));
        bones[Bone::LegR as usize] = Some(rx(-sw));
        bones[Bone::LegL as usize] = Some(rx(sw));
        bones[Bone::Cape as usize] = Some(rx(-(0.12 + sw.abs() * 0.12)));
        if self.wave > 0.0 {
            let t = (now - self.wave) / WAVE_MS;
            if t < 1.0 {
                // the arm goes up, waves twice (motion::wave_swing), and comes down into the idle pose
                let e = wave_envelope(t);
                arm_r = mul(
                    &rz((0.09 + self.splay + 0.18 * p) * (1.0 - e)
                        + (std::f64::consts::PI * 0.86 + crate::motion::wave_swing(t)) * e),
                    &rx(sw * (1.0 - e)),
                );
            }
        }
        bones[Bone::ArmR as usize] = Some(arm_r);
        let _ = IDENT;
        // lift is in skin pixels (+ down); a breath is BREATH_PX output pixels, which is 32 / (fit * h) skin pixels
        let px_per_skin = self.fit * self.buf.h.max(1) as f64 / 32.0;
        let bob = crate::motion::breath_px(now) * (1.0 - self.still as u8 as f64) / px_per_skin;
        Pose {
            yaw: self.yaw + self.look.body.x,
            pitch: self.tilt,
            bones,
            fit: self.fit,
            lift: self.lift_px + bob,
            rim: self.rim,
        }
    }

    /// Draw the current pose now; returns the RGBA bytes and their size.
    pub fn render(&mut self, now: f64) -> (&[u8], usize, usize) {
        let pose = self.pose(now);
        draw_frame(
            &mut self.buf,
            &self.faces,
            &self.skin,
            self.cape.as_ref(),
            self.slim,
            &pose,
        );
        if self.shadow {
            bake_shadow(&mut self.buf);
        }
        self.painted = true;
        (&self.buf.px, self.buf.w, self.buf.h)
    }

    /// Fix the head's turn (radians, + = toward the viewer when the body is turned left) and nod, without springs.
    pub fn set_head(&mut self, yaw: f64, pitch: f64) {
        self.look.yaw.x = yaw;
        self.look.pitch.x = pitch;
    }

    /// Draw a soft ground shadow under the feet of every frame made by `render`.
    /// The Home hero pose: head facing the viewer over a turned body, arms flared, a wider hat brim.
    /// Build the figure with `HERO_YAW` and `HERO_ZOOM`.
    pub fn set_hero_pose(&mut self) {
        self.set_head(HERO_HEAD, 0.0);
        self.set_splay(0.26);
        self.set_hat_grow(1.35);
    }

    /// Flare both arms out from the body by `radians` (the Home hero pose); the default is 0.
    pub fn set_splay(&mut self, radians: f64) {
        self.splay = radians;
    }

    /// Grow the hat layer by `grow` skin pixels (default 1.0) so a brim reads wider than the head.
    pub fn set_hat_grow(&mut self, grow: f64) {
        self.faces = build_faces_with(&self.skin, self.slim, self.cape.as_ref(), grow);
    }

    pub fn set_shadow(&mut self, on: bool) {
        self.shadow = on;
    }

    /// A frame is being drawn elsewhere (`job`).
    pub fn drawing(&self) -> bool {
        self.out
    }

    /// The current pose as a frame to draw on another thread; the buffer is away until `give_back`.
    pub fn job(&mut self, now: f64) -> Job {
        let pose = self.pose(now);
        self.out = true;
        self.painted = true;
        Job {
            buf: std::mem::take(&mut self.buf),
            faces: self.faces.clone(),
            skin: self.skin.clone(),
            cape: self.cape.clone(),
            slim: self.slim,
            pose,
        }
    }

    /// The buffer of a drawn `job`. False when this figure has none out (it replaced the one that asked): drop the frame.
    pub fn give_back(&mut self, buf: Buffer) -> bool {
        if !self.out {
            return false;
        }
        self.out = false;
        self.buf = buf;
        true
    }

    /// Something is still moving (a drag, the inertia after it, the head following the pointer, a wave, the pose change).
    fn in_motion(&self) -> bool {
        self.drag.is_some()
            || self.spin.abs() > 1e-5
            || !look_settled(&self.look)
            || self.wave > 0.0
            || (if self.held { 1.0 } else { 0.0 } - self.pose_amount).abs() > 0.01
    }

    pub fn set_still(&mut self, on: bool) {
        self.still = on;
        self.dirty = true;
    }

    /// A still figure with nothing new to show: the owner can stop its timer until the next change.
    pub fn asleep(&self) -> bool {
        self.still && !self.dirty
    }

    pub fn wants_frame(&self, now: f64) -> bool {
        let quick = self.still || now < self.busy_until || self.in_motion();
        self.active
            && !self.asleep()
            && now - self.last >= (if quick { FAST_MS } else { IDLE_MS }) - EARLY_MS
    }

    /// One animation frame at `now` (ms). Returns false when it is too early or the viewer is paused.
    pub fn tick(&mut self, now: f64) -> bool {
        if !self.wants_frame(now) {
            return false;
        }
        let dt = (now - if self.last == 0.0 { now } else { self.last }).min(50.0);
        self.last = now;
        if self.still {
            // only what the player did is shown: no stride, no inertia, no easing
            self.dirty = false;
            self.spin = 0.0;
            self.pose_amount = if self.held { 1.0 } else { 0.0 };
            return true;
        }
        self.walk += ((if self.walking { 1.0 } else { 0.0 }) - self.walk) * (dt * 0.004).min(1.0);
        self.phase += dt * crate::motion::swing_rate(self.walk);
        if self.drag.is_none() && self.spin.abs() > 1e-5 {
            self.yaw += self.spin * dt;
            self.spin *= 0.994f64.powf(dt);
        }
        if let (Some(turn), false) = (self.rest_turn, self.cursor_look) {
            self.want.0 = self.yaw + turn;
        }
        self.look.tyaw = wrap(self.want.0 - self.yaw).clamp(-1.4, 1.4);
        self.look.tpitch = self.want.1;
        step_look(&mut self.look, ((now - self.stepped) / 1000.0).min(0.1));
        self.stepped = now;
        self.pose_amount +=
            ((if self.held { 1.0 } else { 0.0 }) - self.pose_amount) * (dt * 0.01).min(1.0);
        if self.wave > 0.0 && (now - self.wave) / WAVE_MS >= 1.0 {
            self.wave = 0.0;
        }
        true
    }

    /// Feed the cost (ms) of the frame just drawn: slow frames step the resolution down, fast ones back up.
    pub fn measure(&mut self, ms: f64) {
        self.cost_sum += ms;
        self.cost_n += 1;
        if self.cost_n < SAMPLE {
            return;
        }
        let avg = self.cost_sum / self.cost_n as f64;
        self.cost_sum = 0.0;
        self.cost_n = 0;
        let i = TIERS.iter().position(|t| *t == self.tier).unwrap_or(1);
        let next = if avg > SLOW_MS && i < 2 {
            TIERS[i + 1]
        } else if avg < FAST_ENOUGH_MS && i > 0 && self.tier != Tier::Low {
            TIERS[i - 1]
        } else {
            self.tier
        };
        if next != self.tier {
            self.tier = next;
            self.resize_buffer();
        }
    }

    pub fn wake(&mut self, now: f64, ms: f64) {
        self.dirty = true;
        self.busy_until = self.busy_until.max(now + ms);
    }
    pub fn wake_default(&mut self, now: f64) {
        self.wake(now, BUSY_FOR_MS)
    }

    /// Makes the idle target a head turned `turn` radians off the torso's heading, wherever the figure is dragged.
    pub fn set_rest_turn(&mut self, turn: f64) {
        self.rest_turn = Some(turn);
        self.look.yaw.x = turn;
        self.look.body.x = turn * BODY_SHARE;
    }

    pub fn look_at(&mut self, now: f64, yaw: f64, pitch: f64) {
        if self.still {
            return;
        }
        self.want = (yaw, pitch);
        self.cursor_look = yaw != 0.0 || pitch != 0.0;
        if !look_settled(&self.look) || yaw != 0.0 || pitch != 0.0 {
            self.wake_default(now);
        }
    }
    /// The pointer is over the figure (true) or has left it (false): the walk cycle eases in or back to the idle sway.
    pub fn set_walking(&mut self, now: f64, on: bool) {
        if self.still || self.walking == on {
            return;
        }
        self.walking = on;
        self.wake(now, 600.0);
    }
    pub fn walk(&self) -> f64 {
        self.walk
    }
    pub fn do_wave(&mut self, now: f64) {
        if self.still {
            return;
        }
        self.wave = now;
        self.wake(now, 2400.0);
    }
    pub fn toggle_pose(&mut self, now: f64) {
        self.held = !self.held;
        self.wake(now, 1600.0);
    }
    pub fn turn(&mut self, now: f64, radians: f64) {
        self.yaw += radians;
        self.spin = 0.0;
        self.wake_default(now);
    }
    pub fn yaw(&self) -> f64 {
        self.yaw
    }
    pub fn tilt(&self) -> f64 {
        self.tilt
    }

    /// Drag to turn (and tilt a little); the turn keeps going and slows down after you let go.
    pub fn drag_start(&mut self, now: f64, x: f64, y: f64) {
        self.drag = Some((x, y, now));
        self.spin = 0.0;
        self.wake_default(now);
    }
    pub fn drag_move(&mut self, now: f64, x: f64, y: f64) {
        let Some((x0, y0, t0)) = self.drag else {
            return;
        };
        let dx = x - x0;
        self.yaw += dx * 0.012;
        self.tilt = (self.tilt - (y - y0) * 0.004).clamp(-0.45, 0.2);
        self.spin = (dx * 0.012) / (now - t0).max(8.0);
        self.drag = Some((x, y, now));
        self.wake_default(now);
    }
    pub fn drag_end(&mut self, now: f64) {
        if let Some((_, _, t0)) = self.drag.take() {
            if now - t0 > 80.0 {
                self.spin = 0.0;
            }
            self.wake_default(now);
        }
    }

    pub fn set_cape(&mut self, now: f64, cape: Option<Texture>) {
        self.cape = cape;
        self.faces = build_faces(&self.skin, self.slim, self.cape.as_ref());
        self.wake(now, 600.0);
    }
    pub fn resize(&mut self, now: f64, w: f64, h: f64) {
        if w < 2.0 || h < 2.0 {
            return;
        }
        self.css_w = w;
        self.css_h = h;
        self.resize_buffer();
        self.wake(now, 600.0);
    }
    /// Paused while hidden; on return it draws at once and walks on.
    pub fn set_active(&mut self, now: f64, on: bool) {
        self.active = on;
        if on {
            self.last = 0.0;
            self.wake_default(now);
        } else {
            self.drag = None;
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }
    /// The viewer closed: the buffers go back to the allocator.
    pub fn dispose(&mut self) {
        self.active = false;
        self.out = false;
        self.buf.free();
        self.faces = Vec::new();
    }
}

/// A soft elliptical shadow under the feet, blended under the figure: dark in the middle, fading to nothing at the edge.
fn bake_shadow(b: &mut Buffer) {
    let (w, h) = (b.w, b.h);
    let Some(last) = (0..h).rev().find(|&y| (0..w).any(|x| b.px[(y * w + x) * 4 + 3] > 0)) else {
        return;
    };
    let from = last.saturating_sub(6);
    let (mut lo, mut hi) = (w, 0);
    for y in from..=last {
        for x in 0..w {
            if b.px[(y * w + x) * 4 + 3] > 0 {
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
    }
    if lo >= hi {
        return;
    }
    let cx = (lo + hi) as f64 / 2.0 + 0.5;
    let rx = (hi - lo) as f64 * 0.5 * 1.35 + 6.0;
    let ry = (rx * 0.2).max(3.0);
    let cy = last as f64 - ry * 0.25;
    for y in 0..h {
        let dy = (y as f64 + 0.5 - cy) / ry;
        if dy.abs() >= 1.0 {
            continue;
        }
        for x in 0..w {
            let dx = (x as f64 + 0.5 - cx) / rx;
            let d = dx * dx + dy * dy;
            if d >= 1.0 {
                continue;
            }
            let a = (1.0 - d).powf(1.2) * 0.75;
            let o = (y * w + x) * 4;
            // under the figure: only fills what is still empty (partly empty edge pixels are topped up)
            let have = b.px[o + 3] as f64 / 255.0;
            let add = a * (1.0 - have);
            if add > 0.0 {
                let total = have + add;
                for c in 0..3 {
                    b.px[o + c] = (b.px[o + c] as f64 * have / total) as u8;
                }
                b.px[o + 3] = (total * 255.0).round() as u8;
            }
        }
    }
}
