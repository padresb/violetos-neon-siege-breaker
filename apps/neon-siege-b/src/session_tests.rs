use super::*;
use crate::engine::Event;

const SEED: u64 = 418;

fn playing() -> Session {
    let mut s = Session::new();
    s.activate(Action::Start, SEED);
    draw_controls(&mut s);
    s
}

fn draw_controls(s:&mut Session) {
    s.buttons = vec![
        (Rect::new(0, 180, 720, 1488), Action::Pad),
        (Rect::new(608, 0, 720, 112), Action::Pause),
    ];
}

fn tap(s: &mut Session, x: i32, y: i32) {
    s.down(x, y);
    s.up(x, y, SEED);
}

fn advance(s: &mut Session, ticks: usize) {
    for _ in 0..ticks { s.step(); }
}

#[test]
fn in_flight_steering_is_relative_and_reverses_at_an_edge() {
    let mut s = playing();
    s.activate(Action::Pad, SEED);
    let origin = s.game.paddle_x;
    s.down(30, 900);
    advance(&mut s, 30);
    assert_eq!(s.game.paddle_x, origin);
    s.drag(130, 900);
    advance(&mut s, 40);
    assert!((s.game.paddle_x - (origin + 100.)).abs() < 0.1);
    assert_ne!(s.game.paddle_x, s.game.balls[0].x);
    s.drag(700, 900);
    advance(&mut s, 40);
    let edge = 700. - s.game.paddle_w / 2.;
    assert!((s.game.paddle_x - edge).abs() < 0.1);
    s.drag(680, 900);
    s.step();
    assert!(s.game.paddle_x < edge - 1.);
    s.up(680, 900, SEED);
    assert!(!s.game.ready);
    assert_eq!(s.fx.iter().filter(|fx| fx.event == Event::Launch).count(), 1);
}

#[test]
fn strip_taps_serve_once_and_outside_taps_are_ignored() {
    let mut s=playing();
    tap(&mut s, 250, 1510); // system gesture area
    assert!(s.game.ready);
    s.down(190, 1340);
    s.up(194, 1343, SEED);
    assert!(!s.game.ready);
    tap(&mut s, 260, 1350);
    assert_eq!(s.fx.iter().filter(|fx| fx.event == Event::Launch).count(), 1);
}

#[test]
fn blur_cancels_an_unfinished_tap_and_countdown_freezes_simulation() {
    let mut s = playing();
    s.dirty = false;
    s.down(250, 1300);
    s.blur();
    assert!(s.dirty);
    assert_eq!(s.page, Page::Paused);
    s.activate(Action::Resume, SEED);
    draw_controls(&mut s);
    s.up(250, 1300, SEED);
    assert_eq!(s.page, Page::Play);
    assert!(s.game.ready);
    tap(&mut s, 250, 1300);
    advance(&mut s, 15);
    tap(&mut s, 650, 55);
    assert_eq!(s.page, Page::Paused);
    let frozen = s.game.encode();
    advance(&mut s, 200);
    s.activate(Action::Resume, SEED);
    advance(&mut s, 100);
    assert_eq!(s.page, Page::Countdown);
    s.blur();
    assert_eq!(s.page, Page::Paused);
    s.activate(Action::Resume, SEED);
    advance(&mut s, 359);
    assert_eq!(s.page, Page::Countdown);
    assert_eq!(s.countdown, 1);
    s.step();
    assert_eq!(s.page, Page::Play);
    assert_eq!(s.game.encode(), frozen);
    s.step();
    assert_ne!(s.game.encode(), frozen);
}

#[test]
fn preferences_guide_and_run_survive_atomic_save_and_reopen() {
    let root = std::env::temp_dir().join(format!("breaker-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let fresh = Session::load(&root);
    assert!(!fresh.error && !fresh.active);
    let mut s = playing();
    s.save(&root);
    assert!(!s.error && !s.dirty);
    tap(&mut s, 100, 1340);
    advance(&mut s, 18);
    s.blur();
    s.activate(Action::Open(Page::Guide(0)), SEED);
    s.activate(Action::Open(Page::Guide(1)), SEED);
    s.activate(Action::Back, SEED);
    assert_eq!(s.page, Page::Paused);
    s.activate(Action::Open(Page::Settings), SEED);
    for setting in [Action::Audio, Action::Haptic, Action::Hand, Action::Effects] {
        s.activate(setting, SEED);
    }
    s.activate(Action::Back, SEED);
    assert_eq!(s.page, Page::Paused);
    s.save(&root);
    assert!(!s.error && !s.dirty);
    assert!(!root.join("run.tmp").exists());
    // An interrupted replacement must not supersede the last committed save.
    fs::write(root.join("run.tmp"), b"NSB1").unwrap();
    let mut loaded = Session::load(&root);
    assert!(!loaded.error && loaded.active);
    assert_eq!(loaded.page, Page::Paused);
    assert!(!loaded.audio && !loaded.haptics && loaded.left && !loaded.effects);
    assert_eq!(s.encode(), loaded.encode());
    loaded.activate(Action::Resume, SEED);
    s.activate(Action::Resume, SEED);
    advance(&mut loaded, 500);
    advance(&mut s, 500);
    assert_eq!(s.encode(), loaded.encode());
    fs::write(root.join("run"), b"NSB1").unwrap();
    let recovered = Session::load(&root);
    assert!(recovered.active && !recovered.error);
    assert!(recovered.save_notice().is_some());
    assert_eq!(recovered.encode(),fs::read(root.join("run.bak")).unwrap());
    fs::remove_file(root.join("run.bak")).unwrap();
    let damaged = Session::load(&root);
    assert!(damaged.error && !damaged.active);
    assert_eq!(damaged.page, Page::Home);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resume_from_home_preserves_score_and_wave_clear_continues_the_run() {
    let mut s = playing();
    tap(&mut s, 360, 1320);
    advance(&mut s, 18);
    s.game.score = 5200;
    s.blur();
    s.activate(Action::Open(Page::Home), SEED);
    let saved = s.encode();
    s.activate(Action::Start, SEED + 1);
    assert_eq!(s.page, Page::Countdown);
    advance(&mut s, 360);
    assert_eq!(s.encode(), saved);
    for brick in &mut s.game.bricks { brick.hp = 0; }
    advance(&mut s, 90);
    assert_eq!(s.page, Page::Play);
    assert!(s.active && s.game.ready);
    assert_eq!(s.game.score, 5200);
    assert_eq!((s.game.wave, s.stats.wave, s.stats.games), (2, 2, 1));
    assert_eq!(s.stats.scores, [0; 5]);
}

#[test]
fn last_ball_records_once_and_retries_keep_the_top_five() {
    let mut s = playing();
    for (i, score) in [400, 200, 1200, 300, 100, 700, 800].into_iter().enumerate() {
        if i != 0 { s.activate(Action::Retry, SEED + i as u64); }
        s.activate(Action::Pad, SEED);
        s.game.score = score;
        s.game.lives = 1;
        s.game.balls[0].y = 1300.;
        s.game.balls[0].vy = 720.;
        s.step();
        assert_eq!(s.page, Page::End);
        assert!(!s.active && s.dirty);
        let saved = s.encode();
        advance(&mut s, 30);
        assert_eq!(s.encode(), saved);
    }
    let loaded = Session::decode(&s.encode()).unwrap();
    assert_eq!(loaded.stats.scores, [1200, 800, 700, 400, 300]);
    assert_eq!(loaded.stats.games, 7);
    assert_eq!(loaded.page, Page::Home);
    assert!(!loaded.active);
}

#[test]
fn reject_truncation_corruption_and_inconsistent_snapshot_lengths() {
    let bytes = playing().encode();
    for len in [0, 1, 3, 4, 8, 9, 45, 49, bytes.len() / 2, bytes.len() - 4, bytes.len() - 1] {
        assert!(Session::decode(&bytes[..len]).is_none(), "accepted {len} bytes");
    }
    let mut flipped = bytes.clone();
    flipped[49] ^= 1;
    assert!(Session::decode(&flipped).is_none());
    // Recompute the checksum to exercise structural validation independently.
    let mut body = bytes[..bytes.len() - 4].to_vec();
    body[45..49].copy_from_slice(&u32::MAX.to_le_bytes());
    body.extend(checksum(&body).to_le_bytes());
    assert!(Session::decode(&body).is_none());
    let mut invalid = Session::new().encode();
    invalid.truncate(invalid.len() - 4);
    invalid[8] = 1; // legacy slot flag set without a corresponding snapshot
    invalid.extend(checksum(&invalid).to_le_bytes());
    assert!(Session::decode(&invalid).is_none());
}

#[test]
fn strip_positions_before_launch_and_hover_tracks_before_and_after_launch() {
    let mut ui=playing();
    ui.down(129,1360);
    advance(&mut ui,4);
    assert!((ui.game.paddle_x-129.).abs()<15.);
    ui.drag(134,1360); // even a sub-threshold gesture moves immediately
    advance(&mut ui,8);
    assert!((ui.game.paddle_x-134.).abs()<1.);
    ui.up(508,1360,0);
    advance(&mut ui,12);
    assert!((ui.game.paddle_x-508.).abs()<1. && ui.game.ready);
    ui.key(0x4000+110,true,0);
    advance(&mut ui,10);
    assert!((ui.game.paddle_x-110.).abs()<1.);
    assert_eq!(ui.game.paddle_x,ui.game.balls[0].x);
    assert!(ui.game.ready && ui.mouse && ui.fx.is_empty());
    ui.key(0x12c,true,0);
    assert!(!ui.game.ready);
    for x in (94..625).chain((94..625).rev()) {
        // Keep an active ball in the arena throughout a long pointer sweep.
        ui.game.balls[0].y=1000.;
        ui.game.hazards.clear();
        ui.key(0x4000+x,true,0);
        advance(&mut ui,2);
        if x==94 {advance(&mut ui,10);}
        assert!((ui.game.paddle_x-x as f32).abs()<1.);
    }
    assert!(!ui.game.ready && ui.mouse);
    ui.key(0x14f,true,0);
    advance(&mut ui,30);
    ui.key(0x14f,false,0);
    advance(&mut ui,20);
    let stop=ui.game.paddle_x;
    assert!((stop-342.).abs()<1.);
    advance(&mut ui,30);
    assert!((ui.game.paddle_x-stop).abs()<0.1);
    assert!(!ui.game.ready);
    ui.key(0x129,true,0);
    assert_eq!(ui.page,Page::Paused);
    let paused=ui.game.encode();
    ui.key(0x4000+650,true,0);
    advance(&mut ui,30);
    assert_eq!(ui.game.encode(),paused);
}

#[test]
fn audio_levels_persist_and_old_saves_keep_their_run() {
    let mut s=playing();
    s.music_level=17;
    s.sound_level=93;
    s.audio=false;
    let mut bytes=s.encode();
    let loaded=Session::decode(&bytes).unwrap();
    assert_eq!((loaded.audio,loaded.music,loaded.sound_level,loaded.music_level),(false,true,93,17));
    bytes.truncate(bytes.len()-7);
    bytes[3]=b'1';
    bytes.extend(checksum(&bytes).to_le_bytes());
    let old=Session::decode(&bytes).unwrap();
    assert_eq!(old.game.encode(),s.game.encode());
    assert!(!old.audio && !old.music);
}

#[test]
fn direct_serve_starts_at_the_clamped_target_regardless_of_tick_count() {
    for x in [1,120,600,719] {
        for ticks in [0,1,2,4,8,20] {
            let mut s=playing();
            let edge=20.+s.game.paddle_w/2.;
            let expected=(x as f32).clamp(edge,720.-edge);
            s.down(x,1360);
            advance(&mut s,ticks);
            s.up(x,1360,SEED);
            assert!(!s.game.ready);
            assert_eq!((s.game.paddle_x,s.game.balls[0].x),(expected,expected));
            let before=s.game.encode();
            tap(&mut s,360,1360);
            assert_eq!(s.game.paddle_x,expected);
            assert_ne!(s.game.encode(),before); // steering changed, no mid-flight teleport
            assert_eq!(s.fx.iter().filter(|f|f.event==Event::Launch).count(),1);
        }
    }
    let mut s=playing();
    tap(&mut s,601,870); // arena tap still serves from the existing paddle
    assert_eq!(s.game.balls[0].x,360.);
}

fn scratch(name:&str)->std::path::PathBuf {
    let root=std::env::temp_dir().join(format!("siege-{name}-{}-{}",
        std::process::id(),std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();
    root
}

#[test]
fn browsing_without_changes_never_creates_a_save() {
    let root=scratch("browse");
    let mut s=Session::load(&root);
    for action in [Action::Open(Page::Guide(0)), Action::Open(Page::Guide(1)),
                   Action::Open(Page::Guide(3)), Action::Back, Action::Open(Page::Records),
                   Action::Back, Action::Open(Page::Settings), Action::Back] {
        s.activate(action,SEED);
        assert!(!s.dirty);
        s.save(&root);
    }
    s.blur();
    s.save(&root);
    assert_eq!(fs::read_dir(&root).unwrap().count(),0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn no_overwrite_when_loading_unknown_or_unreadable_data() {
    let root=scratch("protect");
    let mut future=playing().encode();
    future.truncate(future.len()-4);
    future[3]=b'3';
    future.extend(checksum(&future).to_le_bytes());
    let prior=playing().encode();
    let mut future_game=prior[..prior.len()-4].to_vec();
    // A newer embedded game can still use the current outer session version.
    assert_eq!(&future_game[49..53],b"NSB2");
    future_game[52]=b'3';
    future_game.extend(checksum(&future_game).to_le_bytes());
    for original in [b"NSB2 truncated".to_vec(),future,future_game] {
        fs::write(root.join("run"),&original).unwrap();
        // Even a valid older backup must not silently downgrade a newer version.
        if original[3]==b'3' {fs::write(root.join("run.bak"),&prior).unwrap();}
        let mut s=Session::load(&root);
        assert!(s.error && !s.active);
        let notice=s.save_notice().unwrap();
        for action in [Action::Open(Page::Guide(0)),Action::Back,Action::Audio,Action::Start] {
            s.activate(action,SEED);
            s.save(&root);
        }
        s.blur();
        s.save(&root);
        assert_eq!(s.save_notice(),Some(notice));
        assert_eq!(fs::read(root.join("run")).unwrap(),original);
    }
    assert_eq!(fs::read(root.join("run.bak")).unwrap(),prior);
    fs::remove_file(root.join("run")).unwrap();
    fs::create_dir(root.join("run")).unwrap(); // force read error, not a missing file
    let mut s=Session::load(&root);
    assert!(s.error);
    s.activate(Action::Start,SEED);
    s.save(&root);
    assert!(root.join("run").is_dir() && !root.join("run.tmp").exists());
    assert_eq!(fs::read(root.join("run.bak")).unwrap(),prior);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn backup_retains_last_good_checkpoint_through_recovery_and_shutdown() {
    let root=scratch("recovery");
    let mut s=playing();
    s.game.score=800;
    let first=s.encode();
    s.poll_save(&root,std::time::Instant::now());
    // A change during an outstanding write must be committed on exit.
    s.game.score=2000;
    s.blur();
    s.save(&root);
    assert_eq!(fs::read(root.join("run.bak")).unwrap(),first);
    assert_eq!(fs::read(root.join("run")).unwrap(),s.encode());
    // Re-saving identical data must not rotate away the previous checkpoint.
    s.dirty=true;
    s.save(&root);
    assert_eq!(fs::read(root.join("run.bak")).unwrap(),first);
    fs::write(root.join("run"),b"NSB2 damaged").unwrap();
    let mut recovered=Session::load(&root);
    assert_eq!(recovered.game.score,800);
    assert!(recovered.save_notice().is_some() && !recovered.error);
    recovered.activate(Action::Music,SEED);
    recovered.save(&root);
    assert_eq!(recovered.save_notice(),None);
    assert_eq!(fs::read(root.join("run.bak")).unwrap(),first);
    assert_eq!(Session::load(&root).encode(),recovered.encode());
    fs::remove_file(root.join("run")).unwrap();
    assert_eq!(Session::load(&root).encode(),first);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn storage_failures_back_off_then_retry_the_latest_state() {
    use std::time::{Instant,Duration};
    let root=scratch("retry");
    let mut s=playing();
    s.save(&root);
    let prior=s.encode();
    fs::create_dir(root.join("run.tmp")).unwrap();
    s.activate(Action::Audio,SEED);
    let now=Instant::now();
    s.save(&root);
    assert!(s.error && s.dirty);
    assert_eq!(fs::read(root.join("run")).unwrap(),prior);
    let retry=s.save_wait(now);
    assert!(retry>=Duration::from_secs(1));
    fs::remove_dir(root.join("run.tmp")).unwrap();
    s.game.score=1234;
    s.poll_save(&root,now);
    assert!(s.dirty && s.error);
    s.poll_save(&root,now+retry);
    assert!(!s.dirty);
    s.save(&root);
    assert!(!s.error && !s.dirty);
    assert_eq!(Session::load(&root).encode(),s.encode());
    assert_eq!(fs::read(root.join("run.bak")).unwrap(),prior);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn focus_loss_during_slider_drag_saves_the_visible_level() {
    let root=scratch("slider-blur");
    let mut s=Session::new();
    s.activate(Action::Open(Page::Settings),SEED);
    s.buttons.push((Rect::new(0,500,620,620),Action::MusicLevel));
    s.down(72,550);
    s.drag(312,550);
    assert_eq!(s.music_level,50);
    assert!(!s.dirty);
    s.blur();
    s.save(&root);
    assert_eq!(Session::load(&root).music_level,50);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn drag_aim_locks_the_origin_and_launches_once_at_release_coordinates() {
    let mut s=playing();
    // Complete a strip drag and begin aiming in the same event batch.
    s.down(180,1380);
    s.drag(350,1350);
    s.up(420,1320,SEED);
    assert_eq!((s.game.paddle_x,s.game.balls[0].x),(420.,420.));
    assert!(s.game.ready);
    s.down(220,951);
    assert!((s.game.serve_angle()+45.).abs()<0.001);
    s.drag(420,390);
    assert_eq!(s.game.serve_angle(),0.);
    s.drag(690,1100);
    assert!((s.game.serve_angle()-60.).abs()<0.001);
    s.key(0x4000+40,true,0);
    s.key(0x14f,true,0);
    s.key(0x12c,true,0);
    advance(&mut s,250);
    assert_eq!((s.game.paddle_x,s.game.balls[0].x),(420.,420.));
    assert!(s.game.ready && s.fx.is_empty() && s.game.hazards.is_empty());
    s.up(120,851,SEED);
    s.up(120,851,SEED);
    let b=s.game.balls[0];
    assert!(!s.game.ready && s.aim==Aim::Idle);
    assert!(b.vx<0. && (b.vx-b.vy).abs()<0.001);
    assert_eq!(s.fx.iter().filter(|fx|fx.event==Event::Launch).count(),1);
    s.step();
    assert!(s.game.balls[0].x<420.);
}

#[test]
fn canceled_or_interrupted_aim_never_fires_or_repositions_the_paddle() {
    let mut s=playing();
    let before=s.game.encode();
    for (x,y) in [(630,1350),(100,1240),(230,1510),(650,110),(-1,840)] {
        s.down(150,860);
        s.drag(x,y);
        assert!(matches!(s.aim,Aim::Drag{cancel:true,..}));
        s.up(x,y,SEED);
        assert_eq!(s.game.encode(),before);
        assert!(s.fx.is_empty() && s.aim==Aim::Idle);
    }
    s.down(600,880);
    s.blur();
    assert_eq!(s.game.encode(),before);
    s.activate(Action::Resume,SEED);
    draw_controls(&mut s);
    s.up(600,880,SEED);
    assert!(s.game.ready && s.fx.is_empty());
    s.down(590,990);
    s.drag(500,1340);
    s.drag(280,800);
    s.up(280,800,SEED);
    assert!(!s.game.ready && s.game.balls[0].vx<0.);
}

#[test]
fn keyboard_adjustment_holds_direction_until_space_then_returns_to_steering() {
    let mut s=playing();
    s.key(0x150,true,0);
    advance(&mut s,220);
    s.key(0x150,false,0);
    assert_eq!(s.aim,Aim::Keyboard);
    assert_eq!(s.game.paddle_x,360.);
    assert!((s.game.serve_angle()+60.).abs()<0.001);
    s.key(0x14f,true,0);
    s.key(0x14f,false,0);
    advance(&mut s,50);
    assert!((s.game.serve_angle()+59.).abs()<0.001);
    s.down(360,1340);
    s.up(285,1340,SEED);
    assert_eq!(s.aim,Aim::Idle);
    assert_eq!(s.game.paddle_x,285.);
    assert!((s.game.serve_angle()+59.).abs()<0.001);
    s.key(0x12c,true,0);
    assert!(!s.game.ready && s.game.balls[0].vx<0.);
    s.key(0x14f,true,0);
    advance(&mut s,4);
    assert!(s.game.paddle_x>285.);
}

#[test]
fn taps_point_at_targets_and_each_new_serve_can_be_aimed() {
    let mut s=playing();
    tap(&mut s,110,901);
    let b=s.game.balls[0];
    assert!((b.vx-b.vy).abs()<0.001 && b.vx<0.);
    s.game.balls[0].y=1300.;
    s.game.balls[0].vy=600.;
    s.step();
    assert!(s.game.ready);
    tap(&mut s,610,901);
    let b=s.game.balls[0];
    assert!((b.vx+b.vy).abs()<0.001 && b.vx>0.);
}

#[test]
fn older_two_slot_saves_restore_only_the_primary_run_and_keep_records() {
    let extra=Game::new(7,SEED+1).encode();
    for version in [b'1',b'2'] {
        for active in [false,true] {
            let mut s=if active {playing()} else {Session::new()};
            s.stats.scores[0]=4200;
            s.audio=false;
            if version==b'1' {s.music=false;} else {s.music_level=17;}
            if active {
                s.game.score=2100;
                s.game.aim_serve(-34.);
            }
            let expected=s.encode();
            let body=Session::checked_body(&expected).unwrap();
            // Replace the empty second length and append the version's audio fields.
            let mut old=body[..body.len()-7].to_vec();
            old[3]=version;
            old[8]=1;
            old.extend((extra.len() as u32).to_le_bytes());
            old.extend_from_slice(&extra);
            if version==b'2' {old.extend_from_slice(&body[body.len()-3..]);}
            old.extend(checksum(&old).to_le_bytes());

            let root=scratch("two-slot");
            fs::write(root.join("run"),&old).unwrap();
            let mut loaded=Session::load(&root);
            assert!(!loaded.error && !loaded.dirty);
            assert_eq!(loaded.active,active);
            assert_eq!(loaded.page,if active {Page::Paused} else {Page::Home});
            assert_eq!(loaded.encode(),expected);
            loaded.activate(Action::Haptic,SEED);
            loaded.save(&root);
            assert_eq!(fs::read(root.join("run.bak")).unwrap(),old);
            assert_eq!(Session::load(&root).encode(),loaded.encode());
            fs::remove_dir_all(root).unwrap();
        }
    }
}

#[test]
fn slide_then_aim_in_one_gesture_locks_the_last_strip_position() {
    let mut s=playing();
    s.down(200,1360);
    s.drag(460,1330);
    s.drag(450,1230);
    assert_eq!(s.aim,Aim::Idle);
    s.drag(410,1100);
    assert!(matches!(s.aim,Aim::Drag{cancel:false,..}));
    for x in (160..=640).step_by(8) {
        s.drag(x,851);
        advance(&mut s,2);
        assert_eq!((s.game.paddle_x,s.game.balls[0].x),(460.,460.));
        assert!(s.game.ready);
        let expected=((x-460) as f32).atan2(300.).to_degrees();
        assert!((s.game.serve_angle()-expected).abs()<0.01);
    }
    s.drag(600,1350);
    s.up(610,1340,SEED);
    assert!(s.game.ready && s.fx.is_empty());
    assert_eq!(s.game.paddle_x,460.);
    // Fast drags may only deliver the release point after touch down.
    s.down(400,1360);
    s.up(100,851,SEED);
    let b=s.game.balls[0];
    assert_eq!(b.x,400.);
    assert!(!s.game.ready && b.vx<0. && (b.vx-b.vy).abs()<0.01);
    assert_eq!(s.fx.iter().filter(|e|e.event==Event::Launch).count(),1);
    s.down(300,1360);
    s.drag(610,740);
    advance(&mut s,12);
    assert_eq!(s.aim,Aim::Idle);
    assert!((s.game.paddle_x-610.).abs()<1.);
}

#[test]
fn mouse_and_keyboard_can_position_and_aim_simultaneously() {
    for click in [true,false] {
        let mut s=playing();
        s.key(0x42d0,true,0);
        s.key(0x150,true,0);
        for x in (180..=540).step_by(6) {
            s.key(0x4000+x,true,0);
            advance(&mut s,2);
            assert_eq!(s.game.balls[0].x,s.game.paddle_x);
        }
        s.key(0x150,false,0);
        advance(&mut s,15);
        let b=s.game.balls[0];
        assert!((b.x-540.).abs()<0.01 && b.vx<0.);
        if click {
            s.down(540,1149);
            s.key(0x4400+542,true,0);
            advance(&mut s,12);
            s.up(542,1130,SEED);
        } else {s.key(0x12c,true,SEED);}
        let shot=s.game.balls[0];
        assert!(!s.game.ready);
        assert_eq!((b.x,b.vx,b.vy),(shot.x,shot.vx,shot.vy));
        assert_eq!(s.fx.iter().filter(|e|e.event==Event::Launch).count(),1);
    }
}

#[test]
fn mouse_sweeps_are_smooth_even_near_ball_and_ignore_old_touch_moves() {
    let mut s=playing();
    s.key(0x4000+360,true,0);
    s.down(360,1151);
    let mut last=s.game.serve_angle();
    let start=last;
    for x in (110..360).rev().chain(110..=360) {
        s.key(0x4400+x,true,0);
        s.drag(719,1300); // delayed phone sample must not cancel
        s.key(0x4000+90,true,0);
        s.step();
        let angle=s.game.serve_angle();
        assert!((angle-last).abs()<=1.001 && s.game.ready);
        assert_eq!(s.game.paddle_x,360.);
        if x==110 {assert!(angle < -34.);}
        last=angle;
    }
    advance(&mut s,32);
    assert!((start-s.game.serve_angle()).abs()<0.001);
    s.key(0x4400+700,true,0);
    advance(&mut s,8);
    let shown=s.game.balls[0];
    s.up(700,918,SEED);
    let shot=s.game.balls[0];
    assert!(!s.game.ready);
    assert_eq!((shown.vx,shown.vy),(shot.vx,shot.vy));
    s.key(0x4400+100,true,0);
    advance(&mut s,6);
    assert_eq!(s.game.paddle_x,360.);
}

#[test]
fn preview_cancel_and_focus_loss_restore_original_angle() {
    let mut s=playing();
    s.key(0x42d0,true,0);
    for interrupt in [false,true] {
        let initial=s.game.serve_angle();
        s.down(360,900);
        s.key(0x4400+20,true,0);
        advance(&mut s,50);
        assert!(s.game.serve_angle()<0.);
        s.key(0x4800+20,true,0);
        assert!(matches!(s.aim,Aim::Drag{cancel:true,..}));
        if interrupt {s.blur();}
        s.up(20,1300,SEED);
        assert_eq!(s.game.serve_angle(),initial);
        assert!(s.game.ready && s.fx.is_empty());
    }
}

#[test]
fn pointer_matches_held_arrow_speed_under_irregular_input() {
    // 250 arena pixels per second maps to the same 60 degrees/s as an arrow.
    for period in [1,2,3,4] {
        let mut s=playing();
        s.key(0x42d0,true,0);
        s.down(360,1150);
        let start=s.game.serve_angle();
        let mut previous=start;
        let mut updates=0;
        for tick in 1..=120 {
            if tick%period==0 {
                let x=360-(tick*250/120);
                s.key(0x4400+x,true,0);
            }
            s.step();
            if tick%2==0 {
                let a=s.game.serve_angle();
                assert!(a<=previous+0.001 && previous-a<2.01);
                if previous-a>0.1 {updates+=1;}
                previous=a;
            }
        }
        assert!(updates>=57 && (start-previous-60.).abs()<4.);
        advance(&mut s,30);
        assert!((s.game.serve_angle()-(start-247.*0.24)).abs()<0.01);
    }
}
