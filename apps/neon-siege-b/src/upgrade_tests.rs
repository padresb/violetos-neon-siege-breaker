use super::*;

// Frozen Session::encode output from v1.0.0 (47660da), with synthetic
// records and settings. Wave 5, seed 418, 18 ticks after a 12° serve.
const PAUSED_V100: &[u8] = include_bytes!("fixtures/v1.0.0-paused.nsb");

#[test]
fn v100_run_resumes_steers_and_keeps_the_original_checkpoint() {
    let dir = std::env::temp_dir().join(format!("siege-upgrade-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("run"), PAUSED_V100).unwrap();

    let mut s = Session::load(&dir);
    assert_eq!(s.save_notice(), None);
    assert_eq!(s.page, Page::Paused);
    assert!(s.active && !s.game.ready && !s.dirty);
    assert_eq!((s.game.wave, s.game.score, s.game.paddle_x), (5, 12345, 226.));
    assert_eq!((s.stats.games, s.stats.bricks, s.stats.wave, s.stats.combo), (16, 500, 7, 18));
    assert_eq!(s.stats.scores, [51200, 30400, 24000, 15000, 8000]);
    assert!(!s.audio && s.music && !s.haptics && s.left && !s.effects);
    assert_eq!((s.sound_level, s.music_level), (60, 45));

    s.activate(Action::Resume, 1);
    assert_eq!(s.page, Page::Countdown);
    for _ in 0..360 { s.step(); }
    assert_eq!(s.page, Page::Play);
    assert!(s.encode() == PAUSED_V100);

    s.buttons.push((Rect::new(0, 180, 720, 1488), Action::Pad));
    s.down(226, 1360);
    s.drag(500, 1360);
    for _ in 0..15 { s.step(); }
    assert!((s.game.paddle_x - 500.).abs() < 1.);
    s.up(500, 1360, 1);
    s.blur();
    s.save(&dir);
    assert!(!s.error && !s.dirty);
    assert!(Session::load(&dir).encode() == s.encode());
    assert!(fs::read(dir.join("run.bak")).unwrap() == PAUSED_V100);
    fs::remove_dir_all(dir).unwrap();
}
