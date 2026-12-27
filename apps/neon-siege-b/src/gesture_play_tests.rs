use super::{Page, Session};
use crate::{arena, engine::Event, view::Renderer};
use violet::Canvas;

const SEED: u64 = 418;
const STRIP_Y: i32 = 1340;

fn serve(s: &mut Session) {
    // Position on the strip, slide up to aim, then sweep left while held.
    s.down(360, STRIP_Y);
    s.drag(480, STRIP_Y);
    for _ in 0..16 { s.step(); }
    assert!((s.game.paddle_x - 480.).abs() < 1.);
    s.drag(480, 820);
    s.drag(350, 820);
    for _ in 0..12 { s.step(); }
    assert!(s.game.ready && s.game.serve_angle() < -10.);
    s.up(350, 820, SEED);
    assert!(!s.game.ready && s.game.balls[0].vx < 0.);
}

#[test]
fn touch_only_run_clears_two_waves() {
    let mut s = Session::new();
    Renderer::new().draw(&mut Canvas::new(720, 1600), &mut s);
    s.down(360, 1070);
    s.up(360, 1070, SEED);
    assert_eq!(s.page, Page::Play);
    arena::buttons(&mut s);

    let mut returns = 0;
    let mut clears = 0;
    let mut finger = 480;
    let mut next_sample = 0;
    let mut gaps = [2, 5, 3, 6, 4].into_iter().cycle();
    // Bound the run to five minutes of play. The finger only updates every
    // 17–50 ms, with the simulation advancing between samples.
    for tick in 0..120 * 300 {
        if s.game.ready {
            if s.game.wave == 3 { break; }
            serve(&mut s);
            finger = 480;
            s.down(finger, STRIP_Y);
        }
        if tick >= next_sample {
            if let Some(ball) = s.game.balls.first() {
                // Lead by 25 ms and vary the contact point to redirect returns.
                let bias = (tick as f32 * 0.021).sin() * 22.;
                finger = (ball.x + ball.vx * 0.025 + bias).round().clamp(0., 719.) as i32;
                s.drag(finger, STRIP_Y);
            }
            next_sample = tick + gaps.next().unwrap();
        }
        s.step();
        assert_eq!(s.page, Page::Play);
        for fx in s.fx.drain(..) {
            match fx.event {
                Event::Paddle => returns += 1,
                Event::Wave => clears += 1,
                _ => {}
            }
        }
        if s.game.ready {
            // Lifting the tracking finger after a clear or lost life must
            // leave the next ball docked until a fresh gesture.
            s.up(finger, STRIP_Y, SEED);
            assert!(s.game.ready);
        }
    }
    assert_eq!(clears, 2, "{returns} returns, {} bricks", s.stats.bricks);
    assert_eq!(s.game.wave, 3);
    assert!(s.game.ready && returns > 0);
}
