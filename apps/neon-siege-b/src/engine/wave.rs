//! Portrait formations. Fixed set pieces encode the web game's layout and type
//! rules together. Dots leave a hole, '?' rolls the ordinary brick table.
use super::{Brick, Kind, Rng, LEFT, RIGHT};
use std::f32::consts::TAU;

const MARGIN: f32 = 45.0;
const GAP: f32 = 8.0;
const HEIGHT: f32 = 44.0;
const ROWS: usize = 7;

struct Profile {
    name: &'static str,
    grid: &'static [&'static [u8]],
    sweep_rows: u8,
    drift_chance: f32,
    drift_amplitude: f32,
    drift_speed: f32,
    sweep_speed: f32,
    rate: f32,
}

fn profile(wave: u32) -> Profile {
    match wave {
        7 => Profile {
            name: "Vortex Gate",
            grid: &[
                b"AAAAAAAAAAA",
                b"A....P....A",
                b"A...P.P...A",
                b"A..X?C?X..A",
                b"A...P.P...A",
                b"AAAAAAAAAAA",
            ],
            sweep_rows: 0b0101010,
            drift_chance: 0.62, drift_amplitude: 1.08, drift_speed: 0.96,
            sweep_speed: 1.08, rate: 1.08,
        },
        8 => Profile {
            name: "Mirror Bastion",
            grid: &[
                b"..AAAPAAA..",
                b".X?XPAPX?X.",
                b"A?X?P.P?X?A",
                b"AX?XXCXX?XA",
                b"A?X?P.P?X?A",
                b".X?XPAPX?X.",
                b"..AAAPAAA..",
            ],
            sweep_rows: 0b1010101,
            drift_chance: 0.70, drift_amplitude: 1.10, drift_speed: 1.02,
            sweep_speed: 1.12, rate: 1.14,
        },
        9 => Profile {
            name: "Skybridge",
            grid: &[
                b".A.?PPP?A.",
                b".AAAAPAAA.",
                b".A.?PPP?A.",
                b"PXPXPCPXPX",
                b".A.?PPP?A.",
                b"..AAAPAAA.",
                b"...?PPP?..",
            ],
            sweep_rows: 0b1111111,
            drift_chance: 0.76, drift_amplitude: 1.16, drift_speed: 1.05,
            sweep_speed: 1.18, rate: 1.18,
        },
        10 => Profile {
            name: "Shatter Crown",
            grid: &[
                b"AAA..A..AAA",
                b"AA?.?X?.?AA",
                b"...?XXX?...",
                b"..PXXCXXP..",
                b"...?XXX?...",
                b"AA?.?X?.?AA",
                b"AAA..A..AAA",
            ],
            sweep_rows: 0b0101010,
            drift_chance: 0.68, drift_amplitude: 1.20, drift_speed: 1.06,
            sweep_speed: 1.24, rate: 1.24,
        },
        11 => Profile {
            name: "Bloom Engine",
            grid: &[
                b"..A..B..A..",
                b"...A?P?A...",
                b"...?XBX?...",
                b"BPBPBCBPBPB",
                b"...?XBX?...",
                b"...A?P?A...",
                b"..A..B..A..",
            ],
            sweep_rows: 0b0101010,
            drift_chance: 0.85, drift_amplitude: 1.28, drift_speed: 1.10,
            sweep_speed: 1.30, rate: 1.32,
        },
        _ => Profile {
            name: match wave % 3 {
                1 => "Waves",
                2 => "Spire",
                _ => "Orbit",
            },
            grid: &[],
            sweep_rows: if wave == 3 || wave >= 5 { 0b0101010 } else { 0 },
            drift_chance: 0.55, drift_amplitude: 1.0, drift_speed: 1.0,
            // Limit extreme endless-wave speeds so motion remains readable.
            sweep_speed: 1.0, rate: (1.0 + wave.saturating_sub(6) as f32 * 0.14).min(8.0),
        },
    }
}

pub fn wave_name(wave: u32) -> &'static str {
    profile(wave).name
}

fn procedural(wave: u32, row: usize, col: usize, rows: usize, cols: usize) -> u8 {
    let x = col as f32 - (cols - 1) as f32 * 0.5;
    let y = row as f32 - (rows - 1) as f32 * 0.5;
    let active = match wave % 3 {
        1 => row < 2 || (row + col) % 2 == 0,
        2 => x.abs() <= row as f32 * 0.75 + 1.0,
        _ => row == 0 || (x * x + y * y).sqrt().round() as usize % 2 == 0,
    };
    if !active { b'.' }
    else if wave % 3 == 0 && row == 1 && col == cols / 2 { b'C' }
    else { b'?' }
}

pub fn make(wave: u32, rng: &mut Rng) -> Vec<Brick> {
    use Kind::*;
    let p = profile(wave);
    let (rows, cols) = if p.grid.is_empty() {
        (4 + (wave / 2).min(3) as usize, 7 + wave.min(4) as usize)
    } else {
        (p.grid.len(), p.grid[0].len())
    };
    let w = (720.0 - MARGIN * 2.0 + GAP) / cols as f32 - GAP;
    let mut bricks = Vec::with_capacity(rows * cols);
    let drift = wave == 2 || wave >= 5;
    let sentinels = wave == 4 || wave >= 6;
    let hp_bonus = wave.saturating_sub(1) / 4;
    // Scale horizontal velocities and displacements to the narrower playfield.
    let scale = (RIGHT - LEFT) / (1280.0 - 2.0 * 76.0 * 0.45);
    for row in 0..rows {
        let row_velocity = if p.sweep_rows & (1 << row) != 0 {
            let v = (52.0 + rng.unit() * 68.0) * p.rate * p.sweep_speed * scale;
            if rng.unit() > 0.5 { v } else { -v }
        } else { 0.0 };
        for col in 0..cols {
            let cell = if p.grid.is_empty() {
                procedural(wave, row, col, rows, cols)
            } else { p.grid[row][col] };
            let kind = match cell {
                b'.' => continue,
                b'B' => Basic,
                b'A' => Armor,
                b'X' => Explosive,
                b'P' => Pulse,
                b'C' => Core,
                _ => {
                    let roll = rng.unit();
                    if roll > 0.90 { Pulse }
                    else if roll > 0.79 { Explosive }
                    else if roll > 0.64 || row == 0 { Armor }
                    else { Basic }
                }
            };
            let hp = match kind {
                Basic => 1 + hp_bonus,
                Armor => 2 + hp_bonus.saturating_sub(1),
                Core => 4 + hp_bonus.saturating_sub(1),
                _ => 1 + hp_bonus.saturating_sub(1),
            };
            let x = MARGIN + col as f32 * (w + GAP);
            let mut brick = Brick {
                x, y: 260.0 + row as f32 * (HEIGHT + 9.0), w, h: HEIGHT,
                hp, max_hp: hp, kind, row: row as u32, base_x: x,
                phase: 0.0, amp: 0.0, speed: 0.0, sweep: 0.0,
            };
            if sentinels && kind == Armor {
                brick.phase = rng.unit() * TAU;
                brick.speed = (0.42 + rng.unit() * 0.28) * p.rate * p.drift_speed;
                brick.amp = (62.0 + rng.unit() * 58.0) * scale;
            } else if row_velocity != 0.0 {
                brick.sweep = row_velocity;
            } else if drift && matches!(kind, Basic | Pulse) && rng.unit() < p.drift_chance {
                brick.phase = rng.unit() * TAU;
                brick.speed = (0.5 + rng.unit() * 0.9) * p.rate * p.drift_speed;
                brick.amp = (26.0 + rng.unit() * 54.0) * p.drift_amplitude * scale;
            }
            bricks.push(brick);
        }
    }
    bricks
}

/// Fold the surviving sweep members of each row into one travel interval.
/// When an outer brick dies the remainder can slide into its empty space.
pub fn advance(bricks: &mut [Brick], dt: f32) {
    let mut rows = [(RIGHT, LEFT, 0.0, 0.0); ROWS];
    for b in bricks.iter_mut() {
        if b.hp == 0 { continue; }
        if b.amp > 0.0 {
            b.phase = (b.phase + dt * b.speed) % TAU;
            b.x = (b.base_x + b.amp * b.phase.sin()).clamp(LEFT, RIGHT - b.w);
        } else if b.sweep != 0.0 {
            let (lo, hi, offset, v) = &mut rows[b.row as usize];
            *lo = lo.min(b.base_x);
            *hi = hi.max(b.base_x + b.w);
            *offset = b.x - b.base_x;
            *v = b.sweep;
        }
    }
    for (lo, hi, offset, v) in &mut rows {
        *offset += *v * dt;
        if *lo + *offset < LEFT {
            *offset = LEFT - *lo;
            *v = v.abs();
        } else if *hi + *offset > RIGHT {
            *offset = RIGHT - *hi;
            *v = -v.abs();
        }
    }
    for b in bricks {
        if b.hp != 0 && b.sweep != 0.0 {
            let (_, _, offset, v) = rows[b.row as usize];
            b.x = b.base_x + offset;
            b.sweep = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_matches_original_through_procedural_return() {
        let counts = [24, 27, 26, 44, 36, 44, 40, 63, 51, 49, 37, 44, 50, 47];
        for (index, count) in counts.into_iter().enumerate() {
            let wave = index as u32 + 1;
            let bricks = make(wave, &mut Rng(123));
            assert_eq!(bricks.len(), count, "wave {wave}");
            if (7..=11).contains(&wave) {
                assert_eq!(bricks.iter().filter(|b| b.kind == Kind::Core).count(), 1);
            }
            for b in bricks {
                let base = match b.kind { Kind::Core => 4, Kind::Armor => 2, _ => 1 };
                let offset = if b.kind == Kind::Basic { 0 } else { 1 };
                assert_eq!(b.hp, base + ((wave - 1) / 4).saturating_sub(offset));
                assert_eq!(b.max_hp, b.hp);
            }
        }
        assert_eq!(wave_name(7), "Vortex Gate");
        assert_eq!(wave_name(11), "Bloom Engine");
        assert_eq!(wave_name(12), "Orbit");
    }

    #[test]
    fn movement_progression_matches_first_six_waves() {
        for wave in 1..=6 {
            let mut rng = Rng(173);
            let mut drift = false;
            let mut sweep = false;
            let mut sentinel = false;
            for _ in 0..8 {
                for brick in make(wave, &mut rng) {
                    if brick.sweep != 0.0 {
                        assert_eq!(brick.row % 2, 1);
                        sweep = true;
                    }
                    if brick.amp > 0.0 {
                        assert_eq!(brick.sweep, 0.0);
                        match brick.kind {
                            Kind::Armor => sentinel = true,
                            Kind::Basic | Kind::Pulse => drift = true,
                            _ => panic!("unsupported drifting brick"),
                        }
                    }
                }
            }
            assert_eq!(drift, wave == 2 || wave >= 5);
            assert_eq!(sweep, wave == 3 || wave >= 5);
            assert_eq!(sentinel, wave == 4 || wave >= 6);
        }
    }

    #[test]
    fn walls_preserve_row_spacing_when_outer_bricks_disappear() {
        for wave in [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 1000] {
            let mut bricks = make(wave, &mut Rng(25));
            for frame in 0..1200 {
                if frame % 120 == 119 {
                    if let Some(b) = bricks.iter_mut().find(|b| b.hp != 0 && b.sweep != 0.0) {
                        b.hp = 0;
                    }
                }
                advance(&mut bricks, 1.0 / 120.0);
                let mut offsets = [None::<f32>; ROWS];
                for b in bricks.iter().filter(|b| b.hp != 0) {
                    assert!(b.x >= LEFT - 0.001 && b.x + b.w <= RIGHT + 0.001);
                    if b.sweep != 0.0 {
                        let offset = b.x - b.base_x;
                        let reference = offsets[b.row as usize].get_or_insert(offset);
                        assert!((*reference - offset).abs() < 0.001);
                    }
                }
            }
        }
    }
}
