//! Versioned little-endian checkpoint. Omit transient sound/visual events.
//! Fixed widths on both Mac and Violet, explicit lists rather than serializing
//! Rust memory, and bounded allocations even when a write was interrupted.
use super::*;

const MAGIC: &[u8; 4] = b"NSB2";

trait Wire: Sized {
    fn write(&self, bytes: &mut Vec<u8>);
    fn read(bytes: &mut &[u8]) -> Option<Self>;
}

macro_rules! number {
    ($ty:ty) => {
        impl Wire for $ty {
            fn write(&self, out: &mut Vec<u8>) {
                out.extend(self.to_le_bytes());
            }
            fn read(input: &mut &[u8]) -> Option<Self> {
                let (bytes, tail) = input.split_at_checked(size_of::<Self>())?;
                *input = tail;
                Some(Self::from_le_bytes(bytes.try_into().ok()?))
            }
        }
    };
}
number!(u8);
number!(u32);
number!(u64);
number!(u128);

impl Wire for f32 {
    fn write(&self, out: &mut Vec<u8>) { self.to_bits().write(out); }
    fn read(input: &mut &[u8]) -> Option<Self> {
        let value = Self::from_bits(u32::read(input)?);
        (value.is_finite() && value.abs() <= 100_000_000.).then_some(value)
    }
}

impl Wire for bool {
    fn write(&self, out: &mut Vec<u8>) { (*self as u8).write(out); }
    fn read(input: &mut &[u8]) -> Option<Self> {
        match u8::read(input)? { 0 => Some(false), 1 => Some(true), _ => None }
    }
}

impl Wire for char {
    fn write(&self, out: &mut Vec<u8>) { (*self as u8).write(out); }
    fn read(input: &mut &[u8]) -> Option<Self> {
        let kind = u8::read(input)?;
        CELL_CODES.contains(&kind).then_some(kind as char)
    }
}

impl Wire for Kind {
    fn write(&self, out: &mut Vec<u8>) { (*self as u8).write(out); }
    fn read(input: &mut &[u8]) -> Option<Self> {
        use Kind::*;
        [Basic, Armor, Explosive, Pulse, Core].get(u8::read(input)? as usize).copied()
    }
}

impl Wire for Rng {
    fn write(&self, out: &mut Vec<u8>) { self.0.write(out); }
    fn read(input: &mut &[u8]) -> Option<Self> { Some(Rng(u64::read(input)?)) }
}

impl<T: Wire> Wire for Vec<T> {
    fn write(&self, out: &mut Vec<u8>) {
        (self.len() as u32).write(out);
        for v in self { v.write(out); }
    }
    fn read(input: &mut &[u8]) -> Option<Self> {
        let n = u32::read(input)?;
        if n > 512 { return None; }
        (0..n).map(|_| T::read(input)).collect()
    }
}

macro_rules! fields {
    ($ty:ident, $($field:ident),+ $(; $skip:ident)*) => {
        impl Wire for $ty {
            fn write(&self, out: &mut Vec<u8>) { $(self.$field.write(out);)+ }
            fn read(input: &mut &[u8]) -> Option<Self> {
                Some(Self {
                    $($field: Wire::read(input)?,)+
                    $($skip: Default::default(),)*
                })
            }
        }
    };
}

fields!(Brick, x, y, w, h, hp, max_hp, kind, row, base_x, phase, amp, speed, sweep);
fields!(Ball, x, y, vx, vy, inside);
fields!(Hazard, x, y, vx, vy, life);
fields!(Windup, slot, remaining, vx, vy);
fields!(Laser, x, y);
fields!(Pickup, x, y, kind);
fields!(Game, wave, lives, combo, score, destroyed, best_combo, ready, over,
    finale, shield, time, overdrive, overdrive_timer, laser, plasma, slow, blast,
    contact, paddle_x, paddle_w, clear, bricks, balls, lasers, hazards, pickups,
    rng, goal, combo_timer, shield_timer, cooldown, time_scale, hit_stop; events; windups);

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2166136261, |v, &b| (v ^ b as u32).wrapping_mul(16777619))
}

#[test]
fn restore_legacy_run_without_windups() {
    let mut game = Game::new(5, 18);
    game.launch();
    game.score = 6035;
    let mut legacy = b"NSB1".to_vec();
    game.write(&mut legacy);
    checksum(&legacy).write(&mut legacy);
    let restored = Game::decode(&legacy).unwrap();
    assert!(restored.windups.is_empty());
    assert_eq!(restored.encode(), game.encode());
}

impl Game {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        self.write(&mut out);
        self.windups.write(&mut out);
        checksum(&out).write(&mut out);
        out
    }

    pub fn decode(input: &[u8]) -> Option<Self> {
        let (bytes, tail) = input.split_at_checked(input.len().checked_sub(4)?)?;
        if checksum(bytes).to_le_bytes() != tail { return None; }
        // NSB1 stored the same simulation body without the pending shots.
        let (mut body, current) = match bytes.strip_prefix(MAGIC) {
            Some(body) => (body, true),
            None => (bytes.strip_prefix(b"NSB1")?, false),
        };
        let mut g = Self::read(&mut body)?;
        if current { g.windups = Vec::read(&mut body)?; }
        if !body.is_empty() || g.wave == 0 || g.combo == 0 || g.best_combo < g.combo
            || g.over != (g.lives == 0) || g.clear < 0.
            || g.balls.is_empty() != (g.over || g.clear > 0.)
            || (g.ready && g.balls.len() != 1)
            || !(WIDTH..=WIDTH * 1.75).contains(&g.paddle_w)
            || !(LEFT..=RIGHT).contains(&g.paddle_x)
            || !(LEFT..=RIGHT).contains(&g.goal)
            || !(0.0..=100.0).contains(&g.overdrive)
            || g.bricks.is_empty() || g.bricks.len() > 77
            // Contact lookup relies on row order, including destroyed slots.
            || !g.bricks.windows(2).all(|pair| pair[0].y <= pair[1].y)
            || g.bricks.iter().any(|k| k.row >= 7 || k.hp > k.max_hp ||
                k.w < 40. || k.w > 90. || k.h != 44. || k.y < TOP || k.y > 650. ||
                k.x < LEFT - 1. || k.x + k.w > RIGHT + 1.)
        { return None; }
        if !g.windups.is_empty() && (g.ready || g.over || g.clear > 0.) { return None; }
        let mut occupied = 0u128;
        for shot in &g.windups {
            if !g.bricks.get(shot.slot as usize)?.launcher()
                || !(1..=WINDUP_TICKS).contains(&shot.remaining)
                || shot.vx.abs() > 45. || !(300.0..=390.).contains(&shot.vy)
                || occupied & (1 << shot.slot) != 0
            { return None; }
            occupied |= 1 << shot.slot;
        }
        Some(g)
    }
}
