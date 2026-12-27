//! Neon Siege Breaker for Violet. No network, browser or companion required.
mod art;
mod hybrid;
mod reactor;
mod assembly;
mod arena;
mod engine;
mod session;
mod sound;
mod music;
mod view;

use std::{io,path::Path,time::{Duration,Instant},sync::mpsc::RecvTimeoutError};
use violet::{Screen,device::*};
use session::{Page,Session};

const FRAME:Duration=Duration::from_nanos(16_666_667);
const SAVE:Duration=Duration::from_secs(10);
const STEP:f64=1./120.;

#[cfg(not(feature="legacy-preview"))]
const SAVE_DIR:&str=concat!("/data/",env!("CARGO_PKG_NAME"));
#[cfg(feature="legacy-preview")]
const SAVE_DIR:&str="/data/breaker";

fn main()->io::Result<()> {
    let mut screen=Screen::open()?;
    let events=violet::events()?;
    let mut canvas=screen.canvas();
    let folder=Path::new(SAVE_DIR);
    let mut app=Session::load(folder);
    let mut view=view::Renderer::new();
    let mut audio=sound::Sound::new();
    let mut last=Instant::now();
    let mut saved=last;
    let mut clock=0.;
    let mut focused=true;
    let mut redraw=true;
    let mut next=last;
    loop {
        let was_running=matches!(app.page,Page::Play|Page::Countdown);
        let home=app.page==Page::Home;
        let launching=home || app.page==Page::NewGame;
        let idle=home && app.effects;
        let wait=if focused && redraw {Duration::ZERO} else if focused && (was_running || idle) {
            next.saturating_duration_since(Instant::now())
        } else {Duration::from_secs(60)};
        let first=match events.recv_timeout(wait.min(app.save_wait(Instant::now()))) {
            Ok(e)=>Some(e),
            Err(RecvTimeoutError::Timeout)=>None,
            Err(RecvTimeoutError::Disconnected)=>{app.blur();app.save(folder); break;}
        };
        for e in first.into_iter().chain(events.try_iter().take(128)) {
            if view.departure.is_some() && e.kind!=LIFECYCLE {continue;}
            match e.kind {
                LIFECYCLE=>match e.value {
                    FOCUS_LOST|LOW_MEMORY|QUIT=>{
                        view.departure=None;
                        app.blur();
                        audio.silence();
                        focused=false;
                        if e.low_memory() {view.trim();}
                        // Flush before the OS can suspend this process.
                        app.save(folder);
                        if e.value==QUIT {return Ok(());}
                    }
                    FOCUS_GAINED=>{violet::faceplate::look::refresh();focused=true;redraw=true;}
                    _=>{}
                },
                KEY_DOWN|KEY_UP if focused=>{
                    let before=app.page;
                    app.key(e.code,e.kind==KEY_DOWN,monotonic_us());
                    if app.page!=before {
                        redraw=true;
                        if app.page==Page::Paused {audio.silence();}
                    }
                }
                TOUCH_DOWN if focused=>{app.down(e.x,e.y);redraw|=app.page==Page::Settings;},
                TOUCH_MOVE if focused=>{app.drag(e.x,e.y);redraw|=app.page==Page::Settings;},
                TOUCH_UP if focused=>{
                    let before=app.page;
                    let sound=app.audio;
                    app.up(e.x,e.y,monotonic_us().max(1));
                    if before==Page::Play && app.page==Page::Paused || sound && !app.audio {
                        audio.silence();
                    }
                    if !matches!(before,Page::Play) || before!=app.page {redraw=true;}
                }
                _=>{}
            }
        }

        let now=Instant::now();
        if launching && focused && app.effects && matches!(app.page,Page::Play|Page::Countdown) {
            view.departure=Some(0.);
        }
        if !home && app.page==Page::Home {view.menu_time=0.;}
        let anim=focused && matches!(app.page,Page::Play|Page::Countdown);
        if !anim || !was_running {clock=0.;}
        if !focused || !(idle && app.page==Page::Home || anim && was_running) { last=now; }
        let idle_tick=focused && idle && app.page==Page::Home && !redraw && now>=next;
        if focused && app.page==Page::Home && app.effects && (redraw || now>=next) {
            view.menu_time+=now.duration_since(last).as_secs_f32().min(0.1);
            if view.menu_time>1200. {view.menu_time-=1197.;}
            last=now;
            next=now+view.idle_interval();
            redraw=true;
        }
        if app.reset_fx {view.effects=Default::default();app.reset_fx=false;}
        if anim && (now>=next || redraw) {
            let dt=now.duration_since(last).as_secs_f64().min(0.1);
            last=now;
            if let Some(age)=view.departure {
                let elapsed=age+dt as f32;
                view.departure=(elapsed<assembly::EXIT).then_some(elapsed);
            } else {
                clock+=dt;
            }
            while clock>=STEP {
                app.step();
                clock-=STEP;
            }
            if app.page==Page::Play {view.effects.tick(dt as f32,&app.game,app.effects);}
            redraw=true;
            next=if now>=next+FRAME || !was_running {now+FRAME} else {next+FRAME};
        }
        let playing=focused && app.page==Page::Play && view.departure.is_none();
        audio.set_levels(if app.active {app.game.wave}else{0},
            if playing && app.music {app.music_level}else{0},
            if focused && app.audio {app.sound_level}else{0});
        for fx in app.fx.drain(..) {
            view.effects.ingest(fx,app.effects,app.game.shield);
            audio.play(fx.event,app.audio,app.haptics);
        }
        if anim && now.duration_since(saved)>=SAVE {app.dirty=true;}
        if app.dirty {saved=now;}
        let notice=app.save_notice();
        app.poll_save(folder,now);
        redraw|=app.save_notice()!=notice;
        if focused && redraw {
            if idle_tick {
                if let Some(rect)=view.draw_frame(&mut canvas,&mut app) {
                    screen.show(&canvas,rect);
                } else {screen.show_all(&canvas);}
            } else {
                view.draw(&mut canvas,&mut app);
                screen.show_all(&canvas);
            }
            redraw=false;
        }
    }
    Ok(())
}

#[cfg(test)]
mod checks;
