use super::*;

fn run(game: &mut Game, ticks: usize) {
    for _ in 0..ticks { game.step(); }
}

fn incoming(x: f32, y: f32, speed: f32) -> Ball {
    Ball { x, y, vx: 0., vy: speed, inside: 0 }
}

#[test]
fn aimed_serve_preserves_speed_and_survives_save_without_affecting_live_balls() {
    for wave in [1, 7, 14, 500] {
        let mut g = Game::new(wave, 91);
        let default = (320.0_f32, -(740. + wave as f32 * 16.).min(960.));
        assert_eq!((g.balls[0].vx, g.balls[0].vy), default);
        let speed = default.0.hypot(default.1);
        for angle in [-90.0_f32, -30., 0., 34.5, 90.] {
            g.aim_serve(angle);
            assert!((g.serve_angle() - angle.clamp(-60., 60.)).abs() < 0.001);
            let b = g.balls[0];
            assert!(b.vy < 0. && (b.vx.hypot(b.vy) - speed).abs() < 0.001);
            if angle == 0. { assert_eq!(b.vx, 0.); }
        }
        g.target(110.);
        g.step();
        let x = g.paddle_x;
        g.hold_serve();
        g.aim_serve(-32.);
        g.aim_serve(f32::NAN);
        run(&mut g, 40);
        assert_eq!((g.paddle_x, g.balls[0].x), (x, x));
        g.target(3.);
        g.dock_at_target();
        let edge = LEFT + g.paddle_w / 2.;
        assert_eq!((g.paddle_x, g.balls[0].x), (edge, edge));
        assert!(g.ready && g.events.is_empty());
        let snapshot = g.encode();
        let mut restored = Game::decode(&snapshot).unwrap();
        assert_eq!(restored.encode(), snapshot);
        assert!((restored.serve_angle() + 32.).abs() < 0.001);
        restored.launch();
        restored.target(550.);
        let live = restored.encode();
        restored.aim_serve(30.);
        restored.hold_serve();
        restored.dock_at_target();
        restored.serve_path(|_, _, _| panic!("no guide after release"));
        assert_eq!(restored.encode(), live);
        assert_eq!(restored.events.len(), 1);
    }
}

#[test]
fn guide_matches_static_first_contact_and_banks_off_both_walls() {
    for angle in [-60., -45., -15., 0., 17., 45., 60.] {
        for slow in [0., 0.75, 7.] {
            let mut g = Game::new(1, 1);
            g.slow = slow;
            if slow > 0. { g.time_scale = 0.72; }
            for brick in &mut g.bricks {
                brick.kind = Kind::Basic;
                // Provide a clear vertical shot to the ceiling.
                if (brick.center().0 - 360.).abs() < 55. { brick.hp = 0; }
            }
            g.aim_serve(angle);
            let before = g.encode();
            let mut impact = None;
            let mut dots = 0;
            g.serve_path(|x, y, last| {
                assert!(impact.is_none() && (LEFT + R..=RIGHT - R).contains(&x));
                assert!((TOP + R..g.balls[0].y).contains(&y));
                if last {
                    impact = Some((x, y));
                } else {
                    dots += 1;
                    if angle == 0. {
                        assert_eq!(x, g.paddle_x);
                        assert!((g.balls[0].y - y - dots as f32 * 22.).abs() < 0.05);
                    }
                }
            });
            assert!(dots > 10 && dots < 90);
            assert_eq!(before, g.encode());
            assert!(g.events.is_empty());
            g.launch();
            let mut banks = 0;
            for _ in 0..480 {
                g.step();
                let b = g.balls[0];
                if b.y == TOP + R || g.destroyed != 0 { break; }
                if b.x == LEFT + R || b.x == RIGHT - R { banks += 1; }
            }
            let b = g.balls[0];
            assert_eq!(impact, Some((b.x, b.y)), "angle {angle}, slow {slow}");
            if angle == 0. { assert_eq!(b.y, TOP + R); }
            if angle.abs() == 60. { assert!(banks >= 2); }
        }
    }
}

#[test]
fn direct_serve_uses_clamped_target_regardless_of_tick_timing() {
    for ticks in [0, 1, 2, 8, 50] {
        for target in [-20., 600., 740.] {
            let mut g = Game::new(1, 8);
            g.target(target);
            run(&mut g, ticks);
            g.launch_at_target();
            let expected = target.clamp(LEFT + WIDTH / 2., RIGHT - WIDTH / 2.);
            assert!(!g.ready);
            assert_eq!((g.paddle_x, g.balls[0].x, g.events[0].x), (expected, expected, expected));
            g.target(360.);
            g.launch_at_target();
            assert_eq!((g.paddle_x, g.balls[0].x, g.events.len()), (expected, expected, 1));
        }
    }
}

#[test]
fn moving_overlap_ball_and_laser_hit_the_frontmost_brick() {
    let mut pair = Game::new(7, 1);
    pair.bricks.truncate(2);
    run(&mut pair, 771);
    assert!((pair.bricks[0].x - pair.bricks[1].x).abs() < 0.1);
    pair.launch();
    let k = pair.bricks[0];
    let x = k.center().0;
    let y = k.y + k.h;
    for (charging, front) in [(0u8, 1), (1, 0), (2, 1), (3, 1)] {
        let mut g = pair.clone();
        for slot in 0..2 {
            if charging & (1 << slot) != 0 {
                g.windups.push(Windup { slot, remaining: 16, vx: 0., vy: 310. });
            }
        }
        assert_eq!(g.brick_order(g.live_slots()).last(), Some(front));
        let mut b = incoming(x, y + R + 1., -720.);
        g.move_ball(&mut b);
        assert!(b.vy > 0.);
        assert_eq!((g.bricks[front].hp, g.bricks[1 - front].hp), (1, 2));
        g.lasers.push(Laser { x, y: y + 13. });
        g.fire_lasers();
        assert_eq!((g.bricks[front].hp, g.bricks[1 - front].hp), (0, 2));
        assert!(g.lasers.is_empty() && g.charge(front).is_none());
        assert_eq!(g.brick_order(g.live_slots()).last(), Some(1 - front));
    }
}

#[test]
fn row_lookup_matches_exhaustive_contacts_and_rejects_disordered_saves() {
    for wave in [1, 7, 8, 11, 26] {
        let mut g = Game::new(wave, 411);
        run(&mut g, 600);
        g.bricks[3].hp = 0;
        let mut g = Game::decode(&g.encode()).unwrap();
        for (w, h) in [(R, R), (2.5, 12.)] {
            for y in (222..730).step_by(3) {
                let y = y as f32;
                for x in (20..700).step_by(17) {
                    let x = x as f32;
                    let mut all = 0;
                    for (i, k) in g.bricks.iter().enumerate() {
                        if k.hp > 0 && x + w > k.x && x - w < k.x + k.w
                            && y + h > k.y && y - h < k.y + k.h {
                            all |= 1u128 << i;
                        }
                    }
                    assert_eq!(g.contacts(x, y, w, h), all);
                }
            }
        }
        g.bricks.reverse();
        assert!(Game::decode(&g.encode()).is_none());
    }
}

#[test]
fn serve_steering_clamps_and_paddle_controls_bounce() {
    let mut g = Game::new(1, 8);
    g.target(-200.);
    run(&mut g, 90);
    assert!((g.paddle_x - LEFT - WIDTH * 0.5).abs() < 0.01);
    assert_eq!(g.balls[0].x, g.paddle_x);
    assert!(g.ready && g.hazards.is_empty());
    g.launch();
    for offset in [-55., 0., 55.] {
        let mut b = incoming(g.paddle_x + offset, BAT - R - 1., 1599.);
        g.move_ball(&mut b);
        assert!(b.vy < -300. && (b.vx * offset > 0. || b.vx == 0.));
        assert!((b.vx.hypot(b.vy) - 1080.).abs() < 0.1);
    }
}

#[test]
fn health_score_combo_and_drive() {
    let mut g = Game::new(1, 0);
    g.bricks[0].kind = Kind::Armor;
    g.bricks[0].hp = 2;
    g.hit(0, 1, 35);
    assert_eq!(g.score, 35);
    assert_eq!(g.combo, 1);
    g.hit(0, 1, 35);
    assert_eq!(g.score, 475);
    assert_eq!(g.combo, 2);
    g.award(5000);
    assert_eq!(g.overdrive, 100.);
    assert_eq!(g.plasma, 10.);
    g.award(100);
    assert_eq!(g.score, 10_755);
    g.launch();
    run(&mut g, 340);
    assert!(g.overdrive_timer > 0. && g.overdrive < 100.);
}

#[test]
fn volatile_chain_can_trigger_a_core_and_pulse_repels() {
    let mut g = Game::new(1, 5);
    // Column of three targets surrounded by empty grid.
    g.bricks.retain(|b| b.x == 45.);
    for b in &mut g.bricks { b.kind = Kind::Explosive; b.hp = 1; }
    g.bricks[2].kind = Kind::Core;
    g.hit(0, 1, 35);
    assert_eq!(g.destroyed, 3);
    assert_eq!(g.hazards.len(), 5);
    assert!(!g.pickups.is_empty());
    let vx = g.hazards[4].vx;
    g.bricks[0].kind = Kind::Pulse;
    g.bricks[0].hp = 1;
    g.hit(0, 1, 35);
    assert!(g.hazards[4].vx > vx);
}

#[test]
fn powerups_width_multi_rift_shield_life() {
    let mut g = Game::new(3, 9);
    g.launch();
    g.apply('W');
    assert_eq!(g.paddle_w, WIDTH + 48.);
    g.apply('M');
    assert_eq!(g.balls.len(), 3);
    g.apply('S');
    g.hazards.push(Hazard { x: 500., y: 600., vx: 0., vy: 240., life: 6. });
    g.step();
    assert!((g.hazards[0].y - 601.1).abs() < 0.01);
    g.apply('+');
    g.apply('B');
    g.hazards[0].x = g.paddle_x;
    g.hazards[0].y = BAT;
    g.step();
    assert!(g.shield && !g.ready);
    assert!(g.hazards.is_empty());
    g.balls.clear();
    g.step();
    assert!(!g.shield && g.ready);
    assert_eq!(g.lives, 7);
}

#[test]
fn plasma_passes_once_per_contact_without_repeated_damage() {
    let mut g = Game::new(1, 123);
    let mut b = incoming(80., 240., 720.);
    g.bricks[0].kind = Kind::Core;
    g.bricks[0].hp = 4;
    g.apply('P');
    for _ in 0..11 { g.move_ball(&mut b); }
    assert_eq!(g.bricks[0].hp, 2);
    assert!(b.vy > 0.);
}

#[test]
fn laser_fires_pairs_on_cooldown_and_hits_bricks() {
    let mut g = Game::new(1, 22);
    g.apply('L');
    g.launch();
    g.step();
    assert_eq!(g.lasers.len(), 2);
    run(&mut g, 22);
    assert_eq!(g.lasers.len(), 4);
    run(&mut g, 85);
    assert!(g.score > 0);
}

#[test]
fn blast_has_wider_reach_than_contact_and_suppresses_secondary_drops() {
    for (cell, expected) in [('X', 3), ('C', 2)] {
        let mut g = Game::new(1, 1);
        g.bricks.truncate(3);
        for (i, k) in g.bricks.iter_mut().enumerate() {
            k.x = 110.;
            k.y = 260. + i as f32 * 53.;
            k.kind = Kind::Core;
            k.hp = 4;
        }
        g.apply(cell);
        let mut b = incoming(140., 247., 700.);
        g.move_ball(&mut b);
        assert_eq!(g.destroyed, expected);
        assert_eq!(g.pickups.len(), 1);
        assert_eq!(g.hazards.len(), 5);
    }
}

#[test]
fn finale_boosts_once_and_next_wave_waits_for_launch() {
    let mut g = Game::new(11, 2);
    g.bricks.truncate(2);
    g.launch();
    let initial_speed = g.balls[0].vy;
    run(&mut g, 5);
    assert!(g.finale);
    assert_eq!(g.balls[0].vy, initial_speed * 1.30);
    for b in &mut g.bricks { b.hp = 0; }
    g.step();
    assert!(g.clear > 0.);
    assert!(Game::decode(&g.encode()).is_some());
    run(&mut g, 80);
    assert_eq!(g.wave, 12);
    assert!(g.ready && !g.finale && g.bricks.len() > 2);
}

#[test]
fn multiball_only_loses_life_on_final_miss_and_game_over_stops_play() {
    let mut g = Game::new(1, 77);
    g.launch();
    g.apply('M');
    g.balls[1].y = 1300.;
    g.step();
    assert_eq!(g.lives, 6);
    assert_eq!(g.balls.len(), 2);
    for _ in 0..6 {
        g.launch();
        g.balls.clear();
        g.step();
    }
    assert!(g.over && !g.ready);
    let end = g.encode();
    g.launch();
    run(&mut g, 120);
    assert_eq!(g.encode(), end);
    assert!(Game::decode(&end).unwrap().over);
}

#[test]
fn checkpoint_is_exact_for_active_wave_and_rejects_corruption() {
    let mut g = Game::new(10, 122);
    g.launch();
    g.apply('M');
    g.apply('L');
    g.apply('S');
    g.target(250.);
    run(&mut g, 84);
    let bytes = g.encode();
    let mut copy = Game::decode(&bytes).unwrap();
    assert!(copy.events.is_empty());
    assert_eq!(copy.encode(), bytes);
    for i in 0..600 {
        let target = 320. + (i as f32 * 0.04).sin() * 225.;
        for game in [&mut g, &mut copy] {
            game.target(target);
            if game.ready { game.launch(); }
            game.step();
        }
    }
    assert_eq!(g.encode(), copy.encode());
    for end in [0, 1, 4, 9, 120, bytes.len() - 1] {
        assert!(Game::decode(&bytes[..end]).is_none());
    }
    let mut bad = bytes;
    bad[233] ^= 0x80;
    assert!(Game::decode(&bad).is_none());
}

#[test]
fn seeded_runs_stay_bounded() {
    for seed in 0..32 {
        let mut g = Game::new(1 + (seed % 14) as u32, seed);
        for tick in 0..4800 {
            if g.over { break; }
            if g.ready { g.launch(); }
            if let Some(b) = g.balls.first() {
                g.target(b.x + (tick as f32 * 0.01).cos() * 45.);
            }
            g.step();
            assert!(g.balls.iter().all(|b| {
                (LEFT + R..=RIGHT - R).contains(&b.x) && (TOP + R..=FLOOR + R).contains(&b.y)
            }));
            g.events.clear();
            if tick % 97 == 0 { assert!(Game::decode(&g.encode()).is_some()); }
        }
    }
}

/// Explicit release-mode soak. Each run starts in a different seeded arena,
/// reuses a simple tracking controller and ends after game over or 90 seconds.
#[test]
#[ignore = "extended simulation"]
fn soak_2048_games() {
    let (mut total, mut clears, mut losses, mut destroyed) = (0, 0, 0, 0);
    for seed in 0..2048 {
        let wave = 1 + seed as u32 % 14;
        let mut g = Game::new(wave, seed);
        for tick in 0..10_800 {
            if g.over { losses += 1; break; }
            if g.ready { g.launch(); }
            if let Some(b) = g.balls.first() {
                if tick % 5 == 0 {
                    g.target(b.x + (tick as f32 * 0.021).sin() * 43.);
                }
            }
            g.step();
            total += 1;
            assert!(g.balls.iter().all(|b| {
                (LEFT + R..=RIGHT - R).contains(&b.x) && (TOP + R..=FLOOR + R).contains(&b.y)
                && b.vx.is_finite() && b.vy.is_finite()
            }));
            g.events.clear();
            if tick % 499 == 0 {
                g = Game::decode(&g.encode()).expect("checkpoint must survive a roundtrip");
            }
        }
        destroyed += g.destroyed;
        clears += g.wave - wave;
    }
    eprintln!("{total} simulated ticks, {clears} wave clears, {losses} losses, {destroyed} bricks destroyed");
    assert!(clears > 0 && losses > 0 && destroyed > 20_000);
}

#[test]
fn hazard_rate_tracks_web_60hz_and_caps_in_endless_waves() {
    // Sample the firing decision without dropping lives or changing formation.
    // Core volleys are separate; this is only for armor and pulse launchers.
    for (wave, rate) in [(1, 0.09), (7, 0.63), (11, 0.99), (20, 1.8), (200, 2.5)] {
        let mut g = Game::new(wave, 88);
        let mut count = 0;
        for _ in 0..(120 * 4000) {
            assert!(!g.advance_hazards());
            for h in g.hazards.drain(..) {
                assert!((300.0..=390.0).contains(&h.vy));
                assert!(h.vx.abs() <= 45.);
                assert!((BAT - h.y) / (h.vy * 0.55) < h.life);
                count += 1;
            }
            g.events.clear();
        }
        let observed = count as f32 / 4000.;
        assert!((observed - rate).abs() < rate * 0.2, "wave {wave}, rate {observed}");
    }
}

fn warning(kind: Kind) -> Game {
    // One eligible shooter among static targets. Wait for the real RNG to arm it.
    let mut g = Game::new(20, 83);
    for b in &mut g.bricks { b.kind = Kind::Basic; }
    g.bricks[1].kind = kind;
    g.launch();
    g.events.clear();
    for _ in 0..1200 {
        g.advance_weapons();
        if g.charge(1).is_some() { break; }
    }
    assert_eq!(g.charge(1), Some(0.));
    g
}

#[test]
fn weapons_telegraph_then_fire_from_current_position_after_restore() {
    for kind in [Kind::Armor, Kind::Pulse] {
        let mut g = warning(kind);
        for tick in 0..78 {
            assert_eq!(g.charge(1), Some(tick as f32 / 77.));
            assert_eq!(g.charge(0), None);
            assert!(g.hazards.is_empty() && g.events.is_empty());
            if tick == 34 {
                let bytes = g.encode();
                g = Game::decode(&bytes).unwrap();
                assert_eq!(g.encode(), bytes);
            }
            g.bricks[1].x += 0.25;
            g.advance_weapons();
        }
        let k = g.bricks[1];
        assert_eq!(g.hazards.len(), 1);
        let h = g.hazards[0];
        assert_eq!((h.x, h.y), (k.center().0, k.y + k.h));
        assert_eq!(g.events.len(), 1);
        assert_eq!(g.events[0].event, Event::Volley);
    }
}

#[test]
fn pending_fire_cancels_on_destruction_miss_or_wave_clear() {
    let g = warning(Kind::Armor);
    let mut destroyed = g.clone();
    destroyed.hit(1, u32::MAX, 35);
    assert_eq!(destroyed.charge(1), None);
    for _ in 0..90 { destroyed.advance_weapons(); }
    assert!(destroyed.hazards.is_empty());

    let mut missed = g.clone();
    missed.balls.clear();
    missed.step();
    assert!(missed.ready && missed.windups.is_empty());

    let mut cleared = g;
    for k in &mut cleared.bricks { k.hp = 0; }
    cleared.step();
    assert!(cleared.clear > 0. && cleared.windups.is_empty());
}

#[test]
fn reject_bad_pending_fire() {
    let g = warning(Kind::Pulse);
    for (slot, remaining) in [(255, 58), (0, 58), (1, 0), (1, 79)] {
        let mut bad = g.clone();
        bad.windups[0].slot = slot;
        bad.windups[0].remaining = remaining;
        assert!(Game::decode(&bad.encode()).is_none());
    }
    let mut duplicate = g;
    duplicate.windups.push(duplicate.windups[0]);
    assert!(Game::decode(&duplicate.encode()).is_none());
}

#[test]
fn early_and_endless_runs_resume_mid_flight() {
    for wave in [1, 5, 7, 8, 9, 10, 11, 12, 28, 60, 500, u32::MAX] {
        let mut g = Game::new(wave, 434);
        for t in 0..3600 {
            let live = g.ready;
            if live { g.launch(); }
            if let Some(b) = g.balls.first() {
                g.target(b.x + (t as f32 * 0.05).sin() * 45.);
            }
            g.step();
            for b in &g.balls {
                // Maximum overdrive bounce with a one-time 30% finale kick.
                assert!(b.vx.hypot(b.vy) <= 1599.01);
                assert!(b.vy.abs() > 200.);
            }
            if t % 10 == 0 || live || g.over || g.clear > 0. || !g.events.is_empty() {
                let data = g.encode();
                let copy = Game::decode(&data).expect("natural game state must deserialize");
                assert_eq!(copy.encode(), data);
                g = copy;
            }
            if g.over { break; }
        }
    }
}

#[test]
fn rows_move_before_launch_without_starting_the_hazard_clock() {
    let mut g = Game::new(9, 194);
    let bricks = g.bricks.clone();
    run(&mut g, 360);
    assert!(g.bricks.iter().zip(bricks).any(|(b, before)| b.x != before.x));
    assert!(g.ready && g.hazards.is_empty() && g.score == 0);
}

#[test]
fn reactor_cell_art_does_not_enlarge_the_catch_area() {
    for &code in CELL_CODES {
        for side in [-1.,1.] {
            for gap in [17.9,18.,18.1] {
                let mut g=Game::new(1,91);
                g.launch();
                let x=g.paddle_x+side*(g.paddle_w/2.+gap);
                g.pickups.push(Pickup{x,y:BAT,kind:code as char});
                g.step();
                assert_eq!(g.pickups.is_empty(),gap<=18.);
                if let Some(p)=g.pickups.first() {
                    assert_eq!(p.y,BAT+210.*DT);
                }
            }
        }
    }
}
