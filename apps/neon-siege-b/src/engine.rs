//! Neon Siege Breaker. Simulation coordinates are portrait pixels. All inputs, RNG
//! and clocks live here so playback and save files are independent of rendering.
use std::f32::consts::PI;

#[path = "engine/wave.rs"]
mod wave;
pub use wave::wave_name;
#[path = "engine/save.rs"]
mod save;

const DT: f32 = 1. / 120.;
const LEFT: f32 = 20.;
const RIGHT: f32 = 700.;
const TOP: f32 = 180.;
const FLOOR: f32 = 1240.;
const BAT: f32 = 1170.;
const WIDTH: f32 = 122.;
const WINDUP_TICKS: u8 = 78; // 650 ms at 120 Hz
pub const R: f32 = 11.;
pub const MAX_SERVE_ANGLE: f32 = 60.;
pub(crate) const CELL_CODES: &[u8; 9] = b"WMSBP+LXC";

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Kind { Basic, Armor, Explosive, Pulse, Core }

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Event {
    Hit(Kind), Break(Kind), Paddle, Wall, Launch, Laser, Pickup(char),
    Lost, Wave, Drive, Finale, Shield, Volley,
}

#[derive(Debug, Copy, Clone)]
pub struct Fx {
    pub x: f32,
    pub y: f32,
    pub event: Event,
    pub points: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub hp: u32,
    pub max_hp: u32,
    pub kind: Kind,
    row: u32,
    base_x: f32,
    phase: f32,
    amp: f32,
    speed: f32,
    sweep: f32,
}

impl Brick {
    fn center(self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    fn launcher(self) -> bool {
        self.hp > 0 && matches!(self.kind, Kind::Armor | Kind::Pulse)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    // Each ball deals damage once per entry. Piercing through armored
    // bricks would otherwise deal damage on every overlapping physics tick.
    inside: u128,
}

impl Ball {
    // Keep side-wall clamping identical in the guide and the simulation.
    fn travel(&mut self, dt: f32) -> bool {
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.x < LEFT + R || self.x > RIGHT - R {
            self.x = self.x.clamp(LEFT + R, RIGHT - R);
            self.vx = -self.vx;
            return true;
        }
        false
    }

    fn bounce_off(&mut self, k: Brick) {
        let l = self.x + R - k.x;
        let r = k.x + k.w - self.x + R;
        let t = self.y + R - k.y;
        let d = k.y + k.h - self.y + R;
        let depth = l.min(r).min(t).min(d);
        if depth == l { self.vx = -self.vx.abs(); self.x -= l; }
        else if depth == r { self.vx = self.vx.abs(); self.x += r; }
        else if depth == t { self.vy = -self.vy.abs(); self.y -= t; }
        else { self.vy = self.vy.abs(); self.y += d; }
        self.x = self.x.clamp(LEFT + R, RIGHT - R);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Laser {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Hazard {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

// Slots stay fixed throughout a wave, including while rows move.
#[derive(Clone, Copy, Debug)]
struct Windup {
    slot: u8,
    remaining: u8,
    vx: f32,
    vy: f32,
}

// Each of the at most 77 brick slots has a bit, just as in Ball::inside.
// Drawing and hits traverse the same layers in opposite directions.
struct Slots(u128);

impl Iterator for Slots {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        if self.0 == 0 { return None; }
        let slot = self.0.trailing_zeros() as usize;
        self.0 &= self.0 - 1;
        Some(slot)
    }
}

impl DoubleEndedIterator for Slots {
    fn next_back(&mut self) -> Option<usize> {
        if self.0 == 0 { return None; }
        let slot = (u128::BITS - 1 - self.0.leading_zeros()) as usize;
        self.0 &= !(1u128 << slot);
        Some(slot)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub x: f32,
    pub y: f32,
    pub kind: char,
}

#[derive(Clone, Debug)]
struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f32 {
        // SplitMix64. Use 24 bits for exact f32 output in [0, 1).
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub wave: u32,
    pub lives: u32,
    pub combo: u32,
    pub score: u32,
    pub destroyed: u32,
    pub best_combo: u32,
    pub ready: bool,
    pub over: bool,
    pub finale: bool,
    pub shield: bool,
    pub time: f32,
    pub overdrive: f32,
    pub overdrive_timer: f32,
    pub laser: f32,
    pub plasma: f32,
    pub slow: f32,
    pub blast: f32,
    pub contact: f32,
    pub paddle_x: f32,
    pub paddle_w: f32,
    pub clear: f32,
    pub bricks: Vec<Brick>,
    pub balls: Vec<Ball>,
    pub lasers: Vec<Laser>,
    pub hazards: Vec<Hazard>,
    windups: Vec<Windup>,
    pub pickups: Vec<Pickup>,
    pub events: Vec<Fx>,
    rng: Rng,
    goal: f32,
    combo_timer: f32,
    shield_timer: f32,
    cooldown: f32,
    time_scale: f32,
    hit_stop: f32,
}

fn decay(t: &mut f32) { *t = (*t - DT).max(0.); }

fn advance_scale(scale: &mut f32, slow: f32) {
    let target = if slow > 0. { 0.72 } else { 1. };
    *scale += (target - *scale) * 4. * DT;
}

impl Game {
    pub fn new(wave: u32, seed: u64) -> Self {
        let wave = wave.max(1);
        let mut rng = Rng(seed);
        let bricks = wave::make(wave, &mut rng);
        let mut game = Self {
            wave, lives: 6, combo: 1, score: 0, destroyed: 0, best_combo: 1,
            ready: true, over: false, finale: false, shield: false,
            time: 0., overdrive: 0., overdrive_timer: 0., laser: 0., plasma: 0.,
            slow: 0., blast: 0., contact: 0., paddle_x: 360., paddle_w: WIDTH,
            clear: 0., bricks, balls: Vec::new(), lasers: Vec::new(),
            hazards: Vec::new(), windups: Vec::new(), pickups: Vec::new(), events: Vec::new(),
            rng, goal: 360., combo_timer: 0., shield_timer: 0., cooldown: 0.,
            time_scale: 1., hit_stop: 0.,
        };
        game.serve();
        game
    }

    fn emit(&mut self, x: f32, y: f32, event: Event) {
        self.events.push(Fx { x, y, event, points:0 });
    }

    fn default_serve(&self) -> (f32, f32) {
        (320., -(740. + self.wave as f32 * 16.).min(960.))
    }

    fn serve(&mut self) {
        let (vx, vy) = self.default_serve();
        self.ready = true;
        self.balls.clear();
        self.balls.push(Ball {
            x: self.paddle_x, y: BAT - R - 8., vx, vy, inside: 0,
        });
    }

    /// Pin the visible launch origin when the player starts aiming.
    pub fn hold_serve(&mut self) {
        if self.ready { self.goal = self.paddle_x; }
    }

    /// Degrees from vertical, positive to the right. The docked velocity
    /// already lives in the save file and is the sole source of aim state.
    pub fn serve_angle(&self) -> f32 {
        if !self.ready { return 0.; }
        let b = self.balls[0];
        b.vx.atan2(-b.vy).to_degrees()
    }

    pub fn aim_serve(&mut self, degrees: f32) {
        if !self.ready || !degrees.is_finite() { return; }
        // Always rotate the wave's original speed, avoiding cumulative drift.
        let (vx, vy) = self.default_serve();
        let speed = vx.hypot(vy);
        let angle = degrees.clamp(-MAX_SERVE_ANGLE, MAX_SERVE_ANGLE).to_radians();
        let (sin, cos) = angle.sin_cos();
        self.balls[0].vx = speed * sin;
        self.balls[0].vy = -speed * cos;
    }

    /// Draw up to the first contact against the formation as it stands now.
    /// Only the ball and its speed modifiers advance, never the game or RNG.
    pub fn serve_path(&self, mut visit: impl FnMut(f32, f32, bool)) {
        if !self.ready { return; }
        const SPACING: f32 = 22.;
        let mut b = self.balls[0];
        let speed = b.vx.hypot(b.vy);
        let (mut scale, mut slow, mut plasma) = (self.time_scale, self.slow, self.plasma);
        let mut gap = SPACING;
        // Even at 60 degrees under Slow, the ceiling is under 4 seconds away.
        for _ in 0..480 {
            decay(&mut slow);
            decay(&mut plasma);
            advance_scale(&mut scale, slow);
            let dt = DT * scale;
            let (x, y) = (b.x, b.y);
            b.travel(dt);
            if b.y < TOP + R {
                visit(b.x, TOP + R, true);
                return;
            }
            let contacts = self.contacts(b.x, b.y, R, R);
            if contacts != 0 {
                if plasma == 0. {
                    if let Some(i) = self.brick_order(contacts).next_back() {
                        b.bounce_off(self.bricks[i]);
                    }
                }
                visit(b.x, b.y, true);
                return;
            }
            // Sub-tick interpolation keeps dot spacing independent of angle.
            let distance = speed * dt;
            if distance >= gap {
                let f = gap / distance;
                visit(x + f * (b.x - x), y + f * (b.y - y), false);
                gap += SPACING;
            }
            gap -= distance;
        }
    }

    pub fn launch(&mut self) {
        if self.ready && !self.over && self.clear == 0. {
            self.ready = false;
            self.emit(self.paddle_x, BAT, Event::Launch);
        }
    }

    /// A strip gesture can begin and end between ticks. Finish positioning
    /// the docked ball and paddle together without snapping during play.
    pub fn dock_at_target(&mut self) {
        if self.ready && !self.over && self.clear == 0. {
            self.target(self.goal);
            self.paddle_x = self.goal;
            self.balls[0].x = self.goal;
        }
    }

    pub fn launch_at_target(&mut self) {
        self.dock_at_target();
        self.launch();
    }

    /// The strip places a docked ball directly. During play the paddle
    /// continues to move on physics ticks, including during hit stop.
    pub fn track_strip(&mut self, center: f32) {
        self.target(center);
        if self.ready { self.dock_at_target(); }
    }

    // Relative swipes and short taps may arrive together before a single
    // physics tick. Accumulate from the last request, not the easing paddle.
    pub fn paddle_target(&self) -> f32 { self.goal }

    pub fn target(&mut self, center: f32) {
        let half = self.paddle_w / 2.;
        if center.is_finite() {
            self.goal = center.clamp(LEFT + half, RIGHT - half);
        }
    }

    pub fn step(&mut self) {
        if self.over { return; }
        self.time += DT;
        // Cover nearly 98% of a move in one 60 Hz frame (two ticks).
        // Finish subpixel corrections so the paddle never creeps at rest.
        let dx = self.goal - self.paddle_x;
        self.paddle_x = if dx.abs() < 1. { self.goal } else { self.paddle_x + dx * 0.85 };
        if self.ready {
            // Let the player time a launch against moving rows. Hazards and
            // timed cell effects only advance while a ball is in play.
            wave::advance(&mut self.bricks, DT);
            self.balls[0].x = self.paddle_x;
            return;
        }
        if self.hit_stop > 0. {
            decay(&mut self.hit_stop);
            return;
        }
        if self.clear > 0. {
            decay(&mut self.clear);
            if self.clear == 0. {
                self.wave = self.wave.saturating_add(1);
                self.bricks = wave::make(self.wave, &mut self.rng);
                self.finale = false;
                self.serve();
            }
            return;
        }

        for t in [&mut self.shield_timer, &mut self.laser, &mut self.plasma,
                  &mut self.slow, &mut self.blast, &mut self.contact,
                  &mut self.cooldown, &mut self.combo_timer] {
            decay(t);
        }
        self.shield = self.shield_timer > 0.;
        if self.combo_timer == 0. { self.combo = 1; }
        if self.overdrive_timer > 0. {
            decay(&mut self.overdrive_timer);
            self.overdrive = self.overdrive_timer * 10.;
        }
        advance_scale(&mut self.time_scale, self.slow);
        wave::advance(&mut self.bricks, DT);
        for i in 0..self.balls.len() {
            let mut ball = self.balls[i];
            self.move_ball(&mut ball);
            self.balls[i] = ball;
        }
        self.balls.retain(|b| b.y - R <= FLOOR);
        self.fire_lasers();
        let remaining = self.bricks.iter().filter(|b| b.hp != 0).count();
        if remaining == 0 {
            self.clear = 0.65;
            self.paddle_w = (self.paddle_w * 0.96).max(WIDTH);
            self.lasers.clear();
            self.hazards.clear();
            self.windups.clear();
            self.pickups.clear();
            self.balls.clear();
            self.emit(360., 690., Event::Wave);
            return;
        }
        if remaining <= 2 && !self.finale {
            self.finale = true;
            for b in &mut self.balls {
                b.vx *= 1.3;
                b.vy *= 1.3;
            }
            self.emit(360., 690., Event::Finale);
        }
        if self.balls.is_empty() || self.advance_hazards() {
            self.lose_life();
            return;
        }
        for i in (0..self.pickups.len()).rev() {
            self.pickups[i].y += 210. * DT;
            let p = self.pickups[i];
            if self.caught(p.x, p.y, 18.) {
                self.apply(p.kind);
                self.pickups.swap_remove(i);
            } else if p.y > FLOOR {
                self.pickups.swap_remove(i);
            }
        }
    }

    pub fn live_slots(&self) -> u128 {
        let mut mask = 0;
        for (i, k) in self.bricks.iter().enumerate() {
            if k.hp > 0 { mask |= 1u128 << i; }
        }
        mask
    }

    /// Back to front. A charging port always shows above a passing housing.
    pub fn brick_order(&self, mask: u128) -> impl DoubleEndedIterator<Item = usize> {
        let mut charging = 0;
        for w in &self.windups { charging |= 1u128 << w.slot; }
        Slots(mask & !charging).chain(Slots(mask & charging))
    }

    // Waves are built top to bottom. Bricks move only horizontally and keep
    // their slots when destroyed, so only the projectile's rows need testing.
    fn contacts(&self, x: f32, y: f32, half_w: f32, half_h: f32) -> u128 {
        let top = y - half_h;
        let bottom = y + half_h;
        if self.bricks.last().is_none_or(|k| top >= k.y + k.h) { return 0; }
        let first = self.bricks.partition_point(|k| k.y + k.h <= top);
        let mut mask = 0;
        for (i, k) in self.bricks.iter().enumerate().skip(first) {
            if k.y >= bottom { break; }
            if k.hp > 0 && x + half_w > k.x && x - half_w < k.x + k.w {
                mask |= 1u128 << i;
            }
        }
        mask
    }

    fn move_ball(&mut self, b: &mut Ball) {
        let dt = DT * self.time_scale;
        let old_y = b.y;
        if b.travel(dt) {
            self.emit(b.x, b.y, Event::Wall);
        }
        if b.y < TOP + R {
            b.y = TOP + R;
            b.vy = b.vy.abs();
            self.emit(b.x, b.y, Event::Wall);
        }
        if b.vy > 0. && old_y + R <= BAT && b.y + R >= BAT
            && (b.x - self.paddle_x).abs() <= self.paddle_w * 0.5 + R * 0.6 {
            let offset = ((b.x - self.paddle_x) * 2. / self.paddle_w).clamp(-1., 1.);
            let angle = offset * (0.35 * PI);
            let cap = if self.overdrive_timer > 0. { 1230. } else { 1080. };
            let speed = (b.vx.hypot(b.vy) + 18.).clamp(550., cap);
            b.vx = angle.sin() * speed;
            b.vy = -angle.cos() * speed;
            b.y = BAT - R - 1.;
            self.emit(b.x, BAT, Event::Paddle);
        }

        let contacts = self.contacts(b.x, b.y, R, R);
        let entered = contacts & !b.inside;
        b.inside = contacts;
        if entered == 0 { return; }
        for i in self.brick_order(entered).rev() {
            let k = self.bricks[i];
            // An earlier piercing hit can destroy another contact in a chain.
            if k.hp == 0 { continue; }
            let pierce = self.plasma > 0.;
            if !pierce { b.bounce_off(k); }
            let blast = self.blast > 0.;
            let contact = self.contact > 0.;
            let damage = if blast || contact { k.hp } else if pierce { 2 } else { 1 };
            self.hit(i, damage, 35);
            if blast || contact {
                let (x, y) = k.center();
                for j in 0..self.bricks.len() {
                    let other = self.bricks[j];
                    if other.hp == 0 { continue; }
                    let (a, c) = other.center();
                    if (blast && (x - a).hypot(y - c) < 112.) ||
                       (contact && (x - a).abs() <= k.w + 10. && (y - c).abs() <= k.h + 10.) {
                        self.destroy(j, false);
                    }
                }
            }
            if !pierce { break; }
        }
    }

    fn award(&mut self, points: u32) -> u32 {
        let boost = if self.overdrive_timer > 0. { 1.4 } else { 1. };
        let total = (points as f32 * self.combo as f32 * boost).round() as u32;
        self.score = self.score.saturating_add(total);
        self.overdrive = (self.overdrive + total as f32 * 0.01).min(100.);
        if self.overdrive >= 100. && self.overdrive_timer == 0. {
            self.overdrive_timer = 10.;
            self.plasma = self.plasma.max(10.);
            self.emit(360., 690., Event::Drive);
        }
        total
    }

    fn hit(&mut self, i: usize, damage: u32, chip_points: u32) {
        let k = self.bricks[i];
        if k.hp <= damage {
            self.destroy(i, true);
        } else {
            self.bricks[i].hp -= damage;
            let points=if chip_points > 0 {self.award(chip_points)}else{0};
            let (x, y) = k.center();
            self.events.push(Fx{x,y,event:Event::Hit(k.kind),points});
        }
    }

    fn destroy(&mut self, i: usize, effects: bool) {
        let k = self.bricks[i];
        self.bricks[i].hp = 0; // Mark before recursion. A volatile chain cannot hit twice.
        self.windups.retain(|w| w.slot as usize != i);
        let (x, y) = k.center();
        self.destroyed = self.destroyed.saturating_add(1);
        self.combo = self.combo.saturating_add(1);
        self.combo_timer = 2.8;
        self.best_combo = self.best_combo.max(self.combo);
        let points=self.award(match k.kind {
            Kind::Basic => 100, Kind::Armor => 220, Kind::Explosive => 180,
            Kind::Pulse => 150, Kind::Core => 1200,
        });
        self.events.push(Fx{x,y,event:Event::Break(k.kind),points});
        if !effects { return; }
        match k.kind {
            Kind::Explosive => {
                self.hit_stop = self.hit_stop.max(0.05);
                for j in 0..self.bricks.len() {
                    let other = self.bricks[j];
                    if other.hp == 0 { continue; }
                    let (a, c) = other.center();
                    if (x - a).hypot(y - c) < 96. { self.hit(j, 1, 0); }
                }
            }
            Kind::Pulse => {
                for h in &mut self.hazards {
                    let dx = h.x - x;
                    let dy = h.y - y;
                    let distance = dx.hypot(dy).max(60.);
                    h.vx += dx / distance * 220.;
                    h.vy += dy / distance * 180.;
                }
            }
            Kind::Core => {
                self.hit_stop = 0.09;
                for n in -2..=2 {
                    let offset = n as f32;
                    self.hazards.push(Hazard {
                        x: x + offset * 10., y, vx: offset * 40.,
                        vy: 240. + offset.abs() * 18., life: 7.,
                    });
                }
                self.emit(x, y, Event::Volley);
            }
            _ => {}
        }
        if self.rng.unit() < 0.18 || k.kind == Kind::Core {
            let kind = CELL_CODES[(self.rng.unit() * CELL_CODES.len() as f32) as usize] as char;
            self.pickups.push(Pickup { x, y, kind });
        }
    }

    fn apply(&mut self, kind: char) {
        self.emit(self.paddle_x, BAT, Event::Pickup(kind));
        match kind {
            'W' => {
                self.paddle_w = (self.paddle_w + 48.).min(WIDTH * 1.75);
                self.target(self.goal);
                let half = self.paddle_w / 2.;
                self.paddle_x = self.paddle_x.clamp(LEFT + half, RIGHT - half);
            }
            'M' => {
                let b = self.balls[0];
                let speed = (b.vx.hypot(b.vy) + 40.).min(1120.);
                for sign in [-1., 1.] {
                    let theta = sign * (0.1 + 0.45 * self.rng.unit());
                    self.balls.push(Ball {
                        vx: speed * theta.sin(), vy: -speed * theta.cos(), ..b
                    });
                }
            }
            'S' => self.slow = 7.,
            'B' => { self.shield = true; self.shield_timer = 12.; }
            'P' => self.plasma = self.plasma.max(8.),
            '+' => self.lives = self.lives.saturating_add(1),
            'L' => self.laser = 12.,
            'X' => self.blast = 10.,
            'C' => self.contact = 10.,
            _ => unreachable!(),
        }
    }

    fn fire_lasers(&mut self) {
        if self.laser > 0. && self.cooldown == 0. {
            for sign in [-1., 1.] {
                let x = self.paddle_x + sign * self.paddle_w * 0.28;
                self.lasers.push(Laser { x, y: BAT - 10. });
            }
            self.cooldown = 0.18;
            self.emit(self.paddle_x, BAT, Event::Laser);
        }
        for i in (0..self.lasers.len()).rev() {
            self.lasers[i].y -= 1160. * DT;
            let l = self.lasers[i];
            let contacts = self.contacts(l.x, l.y, 2.5, 12.);
            if let Some(j) = self.brick_order(contacts).next_back() {
                self.hit(j, 1, 25);
                self.lasers.swap_remove(i);
            } else if l.y < TOP {
                self.lasers.swap_remove(i);
            }
        }
    }

    fn caught(&self, x: f32, y: f32, radius: f32) -> bool {
        let dx = ((x - self.paddle_x).abs() - self.paddle_w / 2.).max(0.);
        let dy = (y - y.clamp(BAT, BAT + 20.)).abs();
        dx * dx + dy * dy <= radius * radius
    }

    /// Fraction of the pre-fire warning, from closed (0) to fully open (1).
    pub fn charge(&self, slot: usize) -> Option<f32> {
        let w = self.windups.iter().find(|w| w.slot as usize == slot)?;
        Some((WINDUP_TICKS - w.remaining) as f32 / (WINDUP_TICKS - 1) as f32)
    }

    fn advance_weapons(&mut self) {
        for i in (0..self.windups.len()).rev() {
            self.windups[i].remaining -= 1;
            if self.windups[i].remaining > 0 { continue; }
            let shot = self.windups.swap_remove(i);
            let k = self.bricks[shot.slot as usize];
            let x = k.x + k.w * 0.5;
            let y = k.y + k.h;
            self.hazards.push(Hazard { x, y, vx: shot.vx, vy: shot.vy, life: 6. });
            self.emit(x, y, Event::Volley);
        }
        // Browser spawn chance at 60 Hz, converted to rate per second.
        if self.rng.unit() < DT * (0.09 * self.wave as f32).min(2.5) {
            let roll = self.rng.unit();
            let mut launchers = self.bricks.iter().enumerate()
                .filter(|(i, b)| b.launcher() && self.charge(*i).is_none());
            let n = (roll * launchers.clone().count() as f32) as usize;
            if let Some((slot, _)) = launchers.nth(n) {
                self.windups.push(Windup {
                    slot: slot as u8, remaining: WINDUP_TICKS,
                    vx: (self.rng.unit() - 0.5) * 90.,
                    vy: 300. + self.rng.unit() * 90.,
                });
            }
        }
    }

    fn advance_hazards(&mut self) -> bool {
        self.advance_weapons();
        let dt = if self.slow > 0. { DT * 0.55 } else { DT };
        for i in (0..self.hazards.len()).rev() {
            let h = &mut self.hazards[i];
            h.x += h.vx * dt;
            h.y += h.vy * dt;
            h.life -= DT;
            let h = *h;
            if self.caught(h.x, h.y, 9.) {
                if !self.shield { return true; }
                // The web shield blocks all incoming fire during its window.
                // Missing the last ball instead uses up the shield and re-serves.
                self.hazards.swap_remove(i);
                self.emit(h.x, h.y, Event::Shield);
                continue;
            }
            if h.life <= 0. || h.y > FLOOR || h.x < 0. || h.x > 720. || h.y < TOP {
                self.hazards.swap_remove(i);
            }
        }
        false
    }

    fn lose_life(&mut self) {
        self.hazards.clear();
        self.windups.clear();
        self.lasers.clear();
        if self.shield {
            self.shield_timer = 0.;
            self.shield = false;
            self.emit(self.paddle_x, BAT, Event::Shield);
        } else {
            self.lives -= 1;
            self.combo = 1;
            self.combo_timer = 0.;
            self.overdrive = (self.overdrive - 35.).max(0.);
            self.emit(self.paddle_x, BAT, Event::Lost);
        }
        if self.lives == 0 {
            self.over = true;
            self.balls.clear();
        } else {
            self.serve();
        }
    }
}

#[cfg(test)]
#[path = "engine/tests.rs"]
mod tests;
