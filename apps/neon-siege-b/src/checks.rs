use super::*;
use violet::Canvas;
use crate::session::Action;

fn tap(ui:&mut Session,x:i32,y:i32) {
    ui.down(x,y);
    ui.up(x,y,598);
}

#[test]
fn new_game_requires_confirmation() {
    let mut ui=Session::new();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    ui.play(91);
    ui.game.score=8465;
    let saved=ui.game.encode();
    ui.activate(Action::Open(Page::Home),0);
    for (page,x,y) in [(Page::Home,532,1070),(Page::NewGame,360,774),
                       (Page::Home,229,1070)] {
        assert_eq!(ui.page,page);
        v.draw(&mut c,&mut ui);
        tap(&mut ui,x,y);
        assert_eq!(ui.game.encode(),saved);
    }
    assert_eq!(ui.page,Page::Play);
    ui.activate(Action::Open(Page::Home),0);
    v.draw(&mut c,&mut ui);
    tap(&mut ui,532,1070);
    v.draw(&mut c,&mut ui);
    tap(&mut ui,360,915);
    // Input can be batched. The previous confirmation must no longer fire.
    tap(&mut ui,360,915);
    assert!(ui.game.ready);
    assert_eq!(ui.page,Page::Play);
    assert_eq!((ui.game.wave,ui.game.score,ui.stats.games,ui.stats.scores[0]),(1,0,2,8465));
}

#[test]
fn rendered_navigation() {
    let mut ui=Session::new();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    for (page,x,y) in [
        (Page::Home,650,115),(Page::Guide(0),280,266),(Page::Guide(1),440,266),
        (Page::Guide(2),600,266),(Page::Guide(3),50,115),
        (Page::Home,202,1189),(Page::Records,60,115),(Page::Home,360,1329),
        (Page::Settings,619,317),(Page::Settings,60,115),(Page::Home,360,1050),
        (Page::Play,350,1390),(Page::Play,658,109),(Page::Paused,360,966),
        (Page::Guide(0),55,112),(Page::Paused,360,835),(Page::Confirm,360,831),
    ] {
        assert_eq!(ui.page,page);
        v.draw(&mut c,&mut ui);
        assert!(ui.buttons.iter().all(|(r,_)|r.y1<=1488));
        tap(&mut ui,x,y);
    }
    assert!(!ui.audio);
    assert_eq!(ui.page,Page::Play);
    assert_eq!(ui.stats.games,2);
    assert!(ui.game.ready);
}

#[test]
#[ignore="Generate full-resolution local artwork checks"]
fn gallery() {
    let out=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../checks");
    std::fs::create_dir_all(&out).unwrap();
    let mut ui=Session::new();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    v.menu_time=2.;
    let mut capture=|ui:&mut Session,name:&str| {
        v.draw(&mut c,ui);
        let pixels:Vec<u8>=c.px.iter().flat_map(|p|p.to_le_bytes()).collect();
        std::fs::write(out.join(format!("{}.bgra",name)),pixels).unwrap();
    };
    capture(&mut ui,"home");
    ui.activate(Action::Start,7291);
    capture(&mut ui,"start");
    ui.down(198,686);
    capture(&mut ui,"aim-left");
    ui.drag(640,913);
    for _ in 0..20 { ui.step(); }
    assert!(ui.game.serve_angle()>49.);
    capture(&mut ui,"aim-bank");
    ui.drag(500,1310);
    capture(&mut ui,"aim-cancel");
    ui.up(500,1310,0);
    ui.game=engine::Game::new(11,442);
    ui.game.launch();
    for _ in 0..90 {ui.step();}
    capture(&mut ui,"bloom");
    for (kind,x,y) in [('W',148.,710.),('S',402.,828.),('X',241.,1014.)] {
        ui.game.pickups.push(engine::Pickup{x,y,kind});
    }
    capture(&mut ui,"reactor-field");
    for (name,page) in [("help",Page::Guide(0)),("bricks",Page::Guide(1)),("reactor-guide",Page::Guide(2)),("about",Page::Guide(3)),
        ("saved-menu",Page::Home),("new-game",Page::NewGame),("paused",Page::Paused),("records",Page::Records),("settings",Page::Settings)] {
        ui.page=page;
        capture(&mut ui,name);
    }
}

#[test]
fn trajectory_remains_visible_without_effects_and_clears_on_cancel() {
    let mut ui=Session::new();
    ui.effects=false;
    ui.play(34);
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    v.draw(&mut c,&mut ui);
    let original=c.px.to_vec();
    ui.down(120,862);
    ui.drag(600,911);
    v.draw(&mut c,&mut ui);
    let mut points=0;
    ui.game.serve_path(|x,y,impact|{
        if !impact && y>680. && y<936. {
            let pixel=c.px[y as usize*720+x as usize];
            assert!(pixel==art::CYAN || pixel==art::WHITE);
            points+=1;
        }
    });
    assert!(points>8);
    ui.up(575,1360,0);
    v.draw(&mut c,&mut ui);
    assert!(ui.game.ready && c.px[..]==original);
}

#[test]
fn render_late_waves_and_effects() {
    let mut ui=Session::new();
    ui.play(84);
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    let mut hits=0;
    for wave in 7..=12 {
        ui.game=engine::Game::new(wave,wave as u64);
        ui.game.laser=12.;
        ui.game.plasma=8.;
        ui.game.shield=true;
        ui.game.lives=8;
        ui.left=wave%2==0;
        ui.activate(Action::Pad,87);
        for frame in 0..96 {
            ui.step();
            ui.step();
            for fx in ui.fx.drain(..) {
                if fx.points>0 {hits+=1;}
                v.effects.ingest(fx,true,ui.game.shield);
            }
            v.effects.tick(1./60.,&ui.game,true);
            if frame%6==0 {
                v.draw(&mut c,&mut ui);
                let x=if ui.left {52}else{650};
                assert!(ui.buttons.iter().any(|(r,a)|*a==Action::Pause && r.contains(x,90)));
            }
        }
    }
    assert!(hits>=12);
}

#[test]
fn damage_variants_are_distinct_and_progressive() {
    use crate::art::*;
    use engine::Kind;
    let mut seen=std::collections::HashSet::new();
    for i in 0..8 {
        for damage in 1..=3 {
            let mut c=Canvas::new(80,54);
            brick(&mut c,5,5,70,44,Kind::Armor,1,4);
            fracture(&mut c,5,5,70,44,i,damage,GOLD);
            assert!(seen.insert(c.px.to_vec()));
        }
    }
}

#[test]
fn assembly_animates_without_advancing_a_run() {
    let mut ui=Session::new();
    ui.play(91);
    ui.activate(Action::Pad,0);
    ui.blur();
    ui.activate(Action::Open(Page::Home),0);
    let before=ui.game.encode();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    let mut frame=|t,ui:&mut Session| {
        v.menu_time=t;
        v.draw(&mut c,ui);
        c.px[450*720..986*720].to_vec()
    };
    let normal=frame(0.,&mut ui);
    let assembled=frame(2.5,&mut ui);
    let idle=frame(5.2,&mut ui);
    assert_ne!(normal,assembled);
    assert_ne!(assembled,idle);
    ui.effects=false;
    assert_eq!(frame(1.,&mut ui),frame(4.6,&mut ui));
    assert_eq!(before,ui.game.encode());
}

#[test]
fn every_housing_has_a_live_instrument() {
    use crate::{hybrid::*,engine::Kind::*};
    let mut skins=std::collections::HashSet::new();
    for kind in [Basic,Armor,Explosive,Pulse,Core] {
        let mut c=Canvas::new(50,44);
        let r=c.bounds();
        draw(&mut c,r,kind,1,1,Motion::default());
        let initial=c.px.to_vec();
        // Compare the metal alone, excluding the animated face.
        assert!(skins.insert(initial[..7*50].to_vec()));
        draw(&mut c,r,kind,1,1,Motion{time:0.53,look:1.,..Motion::default()});
        assert_ne!(initial,&*c.px,"{kind:?}");
    }
}

#[test]
fn warning_visible_even_without_extra_effects() {
    let mut ui=Session::new();
    ui.play(35);
    ui.effects=false;
    ui.game.launch();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    let mut frames=std::collections::HashSet::new();
    for i in 0..=81 {
        if i>0 {ui.step();}
        v.effects.tick(1./120.,&ui.game,false);
        if ![0,3,27,80,81].contains(&i) {continue;}
        let b=&ui.game.bricks[22];
        assert_eq!(b.kind,engine::Kind::Armor);
        assert_eq!(ui.game.charge(22).is_some(),(3..81).contains(&i));
        assert_eq!(ui.game.hazards.len(),if i==81 {1}else{0});
        let x=(b.x+b.w/2.) as usize;
        let y=(b.y+b.h) as usize;
        v.draw(&mut c,&mut ui);
        let pixels:Vec<_>=(y-16..y).flat_map(|j| &c.px[j*720+x-22..j*720+x+22]).copied().collect();
        assert!(frames.insert(pixels),"tick {i}");
    }
}

#[test]
#[ignore="Animation verification frames"]
fn sequence() {
    let out=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../checks");
    std::fs::create_dir_all(&out).unwrap();
    let mut ui=Session::new();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    let mut capture=|v:&mut view::Renderer,ui:&mut Session,name:&str| {
        v.draw(&mut c,ui);
        let px:Vec<u8>=c.px.iter().flat_map(|p|p.to_le_bytes()).collect();
        std::fs::write(out.join(format!("{name}.bgra")),px).unwrap();
    };
    for (t,name) in [(0.42,"assembly-enter"),(1.45,"assembly-wall"),(3.0,"assembly-exit")] {
        v.menu_time=t;
        v.departure=(t==3.).then_some(0.23);
        capture(&mut v,&mut ui,name);
    }
    v.departure=None;
    ui.play(35);
    ui.game.launch();
    for tick in 1..=108 {
        ui.step();
        v.effects.tick(1./120.,&ui.game,true);
        if [3,26,78,97].contains(&tick) {
            capture(&mut v,&mut ui,&format!("warning-{tick}"));
        }
    }
}

#[test]
fn independent_audio_controls() {
    let mut ui=Session::new();
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    ui.activate(Action::Open(Page::Settings),0);
    v.draw(&mut c,&mut ui);
    tap(&mut ui,604,276);
    assert!(!ui.audio && ui.music);
    ui.down(72,372);
    ui.drag(312,380);
    assert_eq!(ui.sound_level,50);
    ui.up(432,420,1);
    tap(&mut ui,192,592);
    tap(&mut ui,604,496);
    assert!(!ui.music);
    tap(&mut ui,604,276);
    assert!(ui.audio && !ui.music);
    assert_eq!((ui.sound_level,ui.music_level),(75,25));
    ui.down(552,592);
    ui.up(700,640,1);
    assert_eq!(ui.music_level,100);
    tap(&mut ui,50,372);
    assert_eq!(ui.sound_level,0);
}

#[test]
fn all_builds_use_the_store_package_and_save_location() {
    let repo="violetos-neon-siege-breaker";
    let name=repo.strip_prefix("violetos-").unwrap();
    let id=&name[..12];
    assert_eq!(env!("CARGO_PKG_NAME"),id);
    assert_eq!(Path::new(env!("CARGO_MANIFEST_DIR")).file_name().unwrap(),id);
    assert_eq!(include_str!("../app.txt").trim(),"Neon Siege Breaker");
    assert_eq!(include_str!("../manifest.txt").trim(),"caps: audio-out");
    assert_eq!(SAVE_DIR,format!("/data/{id}"));
}


#[test]
fn full_guide_tracks_the_paddle_and_held_drag_before_release() {
    let mut ui=Session::new();
    ui.play(42);
    ui.effects=false;
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    let mut frame=|ui:&mut Session| {
        v.draw(&mut c,ui);
        assert!(ui.game.ready && ui.fx.is_empty());
        let mut tip=None;
        let mut dots=0;
        ui.game.serve_path(|x,y,impact|{
            let px=c.px[y as usize*720+x as usize];
            if impact {
                assert_eq!(px,art::CYAN);
                tip=Some((x as i32,y as i32));
            } else if y>680. && y<900. {
                assert!(px==art::CYAN || px==art::WHITE);
                dots+=1;
            }
        });
        assert!(dots>=8);
        tip.unwrap()
    };
    let at_rest=frame(&mut ui);
    ui.down(360,1360);
    ui.drag(440,1360);
    for _ in 0..12 {ui.step();}
    assert_ne!(at_rest,frame(&mut ui));
    let mut tips=std::collections::BTreeSet::new();
    for x in (120..=600).step_by(24) {
        ui.drag(x,710);
        ui.step();
        ui.step();
        tips.insert(frame(&mut ui));
    }
    assert!(tips.len()>16);
    ui.up(600,710,0);
    assert!(!ui.game.ready);
}

#[test]
fn quick_sweeps_launch_along_the_rendered_guide_without_settling() {
    let mut c=Canvas::new(720,1600);
    let mut v=view::Renderer::new();
    // Wave 1 is stationary. Sweep for 100 ms at 60 Hz, then lift on the
    // very last frame. The last two cases reverse before another physics tick.
    for x in (384i32..=684).step_by(12).chain([192,276]) {
        let mut ui=Session::new();
        ui.play(42);
        v.draw(&mut c,&mut ui);
        ui.down(360,901);
        for frame in 1..=6 {
            ui.drag(360+(x-360).abs()*frame/6,901);
            ui.step();
            ui.step();
        }
        if x<360 {ui.drag(x,901);}
        v.draw(&mut c,&mut ui);
        let shown=ui.game.balls[0];
        let expected=(x as f32-shown.x).atan2(shown.y-901.).to_degrees();
        assert!((ui.game.serve_angle()-expected).abs()<0.001,"stale guide at x={x}");
        let mut tip=None;
        ui.game.serve_path(|px,py,impact| {
            if impact {tip=Some((px,py));}
        });
        let (px,py)=tip.expect("missing impact marker");
        assert_eq!(c.px[py as usize*720+px as usize],art::CYAN,"marker at x={x}");

        ui.up(x,901,42);
        let shot=ui.game.balls[0];
        assert!(!ui.game.ready);
        assert_eq!((shot.vx,shot.vy),(shown.vx,shown.vy),"launch at x={x}");
        for _ in 0..480 {
            ui.step();
            if ui.game.score>0 {break;}
        }
        assert!(ui.game.score>0,"no brick hit at x={x}");
        let hit=ui.game.balls[0];
        assert_eq!((hit.x,hit.y),(px,py),"first contact at x={x}");
    }
}
