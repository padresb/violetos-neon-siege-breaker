//! Each visible control registers its own touch bounds, in screen pixels.
use violet::{faceplate,Canvas,Color,Fonts,Rect,mix};
use crate::{arena::{self,Effects},art::*,engine::Kind,session::{Action,Page,Session}};
use Action::*;
use Page::*;
use crate::assembly;
use std::time::Duration;

#[cfg(test)]
#[path="view_tests.rs"]
mod tests;

pub fn number(n:u32)->String {
    let s=n.to_string();
    let mut out=String::new();
    for (i,ch) in s.chars().enumerate() {
        if i>0 && (s.len()-i)%3==0 {out.push(',');}
        out.push(ch);
    }
    out
}

pub fn label(c:&mut Canvas,f:&Fonts,s:&str,x:i32,y:i32,sz:i32,col:Color) {
    f.medium(sz as f32).draw(c,s,x,y,col);
}
pub fn center(c:&mut Canvas,f:&Fonts,s:&str,x:i32,y:i32,sz:i32,col:Color) {
    f.medium(sz as f32).centered(c,s,x-360,x+360,y,col);
}

fn best_score(ui:&Session)->u32 {
    ui.stats.scores[0].max(if ui.active {ui.game.score}else{0})
}

// State drawn outside the animated wall. Only reuse pixels on the same canvas.
#[derive(PartialEq)]
struct HomeFrame {
    surface:usize, resume_wave:Option<u32>, best:u32, notice:Option<&'static str>,
}

pub struct Renderer {
    fonts:Fonts, lights:Glow, bg:Option<((bool,bool),Canvas)>, pub effects:Effects, pub menu_time:f32, pub departure:Option<f32>,
    idle:Option<HomeFrame>,
}

impl Renderer {
    pub fn new()->Self {
        Self {fonts:Fonts::faceplate(),lights:Glow::new(),bg:None,effects:Effects::default(),menu_time:0.,departure:None,idle:None}
    }
    pub fn trim(&mut self) { self.bg=None; self.idle=None; self.effects=Effects::default(); }

    pub fn idle_interval(&self)->Duration {
        // Once the wall locks, only the tiny instruments are moving.
        Duration::from_millis(if self.menu_time<assembly::SETTLED {40}else{80})
    }

    fn home_frame(&self,c:&Canvas,ui:&Session)->Option<HomeFrame> {
        (ui.page==Home && ui.effects && self.departure.is_none()).then(||HomeFrame {
            surface:c.px.as_ptr() as usize, resume_wave:ui.active.then_some(ui.game.wave),
            best:best_score(ui), notice:ui.save_notice(),
        })
    }

    /// Timer-driven updates on a persistent surface. None means present the full frame.
    pub fn draw_frame(&mut self,c:&mut Canvas,ui:&mut Session)->Option<Rect> {
        if self.idle.is_some() && self.idle==self.home_frame(c,ui) && !ui.buttons.is_empty() {
            if let Some((_,bg))=&self.bg {
                let wall=assembly::WALL;
                c.copy_rows(bg,wall.y0,wall.y1);
                assembly::draw(c,&self.lights,self.menu_time,None);
                return Some(wall);
            }
        }
        self.draw(c,ui);
        None
    }

    pub fn draw(&mut self,c:&mut Canvas,ui:&mut Session) {
        self.idle=self.home_frame(c,ui);
        let title=ui.page==Home || self.departure.is_some();
        let saved=title && ui.active && self.departure.is_none();
        let layout=(title,saved);
        if self.bg.as_ref().map(|(old,_)|*old)!=Some(layout) {
            let mut bg=self.bg.take().map(|p|p.1).unwrap_or_else(||Canvas::new(720,1600));
            if title {assembly::background(&mut bg,saved);} else {assembly::stars(&mut bg);}
            self.bg=Some((layout,bg));
        }
        c.copy_rows(&self.bg.as_ref().unwrap().1,0,1600);
        let f=&self.fonts;
        ui.buttons.clear();
        match ui.page {
            _ if title=>{
                assembly::draw(c,&self.lights,if ui.effects {self.menu_time}else{2.},self.departure);
                home(c,f,ui,self.departure.is_some());
                if self.departure.is_some() {ui.buttons.clear();}
            },
            Home=>unreachable!(),
            NewGame=>{
                center(c,f,"New game?",360,454,72,WHITE);
                center(c,f,&format!("Wave {}   ·   {} points",ui.game.wave,number(ui.game.score)),360,538,32,CYAN);
                center(c,f,"Starting over ends your saved run.",360,615,29,SOFT);
                row(c,f,ui,774,"Cancel",Open(Home),true);
                row(c,f,ui,915,"Start new game",Retry,false);
            },
            Play | Countdown | Paused | End | Confirm=>{
                self.effects.draw(c,f,&self.lights,ui);
                if matches!(ui.page,Play|Countdown) {
                    arena::buttons(ui);
                    if ui.page==Countdown {
                        c.round_rect_alpha(Rect::new(0,180,720,1240),0.,INK,0.52);
                        center(c,f,&ui.countdown.div_ceil(120).to_string(),360,790,140,WHITE);
                    }
                } else {overlay(c,f,ui);}
            }
            Guide(tab)=>guide(c,f,ui,tab),
            Settings=>settings(c,f,ui),
            Records=>records(c,f,ui),
        }
        if let Some(message)=ui.save_notice() {center(c,f,message,360,1532,23,GOLD);}
        faceplate::home_indicator(c);
    }
}

fn key(c:&mut Canvas,f:&Fonts,ui:&mut Session,r:Rect,text:&str,action:Action,primary:bool) {
    ui.buttons.push((r,action));
    let center_y=(r.y0+r.y1)/2;
    let center_x=(r.x0+r.x1)/2;
    let (edge,fill,ink)=if primary {(0xffa3fbff,CYAN,INK)}else{(0xff3b4b74,0xff121e3d,WHITE)};
    if primary {
        c.round_rect_alpha(r.inset(-10),32.,CYAN,0.08);
        c.round_rect_alpha(r.inset(-5),26.,CYAN,0.12);
    }
    c.round_rect(r,22.,edge);
    c.round_rect(r.inset(2),20.,fill);
    center(c,f,text,center_x,center_y+11,if primary {36}else{31},ink);
}

fn row(c:&mut Canvas,f:&Fonts,ui:&mut Session,y:i32,text:&str,action:Action,primary:bool) {
    key(c,f,ui,Rect::new(72,y-56,648,y+56),text,action,primary);
}

fn header(c:&mut Canvas,f:&Fonts,ui:&mut Session,title:&str) {
    ui.buttons.push((Rect::new(0,58,125,182),Back));
    faceplate::icon(c,"chevron-left",20.,46.,23.,CYAN);
    center(c,f,title,360,133,38,WHITE);
    line(c,42,182,678,182,2.,0xff283459);
}

fn home(c:&mut Canvas,f:&Fonts,ui:&mut Session,leaving:bool) {
    let best=best_score(ui);
    label(c,f,"BEST",48,127,23,CYAN);
    label(c,f,&number(best),126,128,29,WHITE);
    ui.buttons.push((Rect::new(592,54,717,179),Open(Guide(0))));
    c.circle(650.,115.,35.,0xff202632);
    c.circle(650.,99.,5.,WHITE);
    c.round_rect(Rect::new(646,110,654,134),4.,WHITE);
    let title=if leaving {"Launching...".into()} else if ui.active {format!("Resume wave {}",ui.game.wave)} else {"Start siege".into()};
    let split=ui.active && !leaving;
    if split {
        let r=assembly::NEW;
        ui.buttons.push((r,Open(NewGame)));
        center(c,f,"New game",(r.x0+r.x1)/2,(r.y0+r.y1)/2+11,31,WHITE);
    }
    for (rect,text,action) in [
        (if split {assembly::CONTINUE}else{assembly::START},title.as_str(),Start),
        (assembly::RECORDS,"Records",Open(Records)),
        (assembly::SETTINGS,"Settings",Open(Settings)),
    ] {
        ui.buttons.push((rect,action));
        let primary=action==Start;
        center(c,f,text,(rect.x0+rect.x1)/2,(rect.y0+rect.y1)/2+11,
            if primary && !split {36}else{31},if primary {INK}else{WHITE});
    }
    center(c,f,"Break the bricks. Dodge the bolts.",360,1462,26,SOFT);
}

fn overlay(c:&mut Canvas,f:&Fonts,ui:&mut Session) {
    c.round_rect_alpha(c.bounds(),0.,0xff03081c,0.86);
    let end=ui.page==End;
    let confirm=ui.page==Confirm;
    let msg=if confirm {"Restart?"} else if end {"Game over"} else {"Paused"};
    center(c,f,&format!("SIEGE    /    WAVE {:02}",ui.game.wave),360,340,26,CYAN);
    center(c,f,msg,360,454,78,WHITE);
    let detail=if confirm {"This ends the current run.".into()}
        else {
            let unit=if ui.game.destroyed==1 {"brick"}else{"bricks"};
            format!("{} points    ·    {} {unit}",number(ui.game.score),number(ui.game.destroyed))
        };
    center(c,f,&detail,360,538,30,SOFT);
    if confirm {
        row(c,f,ui,692,"Keep playing",Resume,true);
        row(c,f,ui,830,"Restart",Retry,false);
    } else if end {
        row(c,f,ui,692,"Play again",Retry,true);
        row(c,f,ui,830,"Main menu",Open(Home),false);
    } else {
        row(c,f,ui,692,"Resume",Resume,true);
        row(c,f,ui,830,"Restart",Restart,false);
        row(c,f,ui,968,"How to play",Open(Guide(0)),false);
        row(c,f,ui,1106,"Settings",Open(Settings),false);
        row(c,f,ui,1244,"Main menu",Open(Home),false);
        if !ui.error {center(c,f,"Your run is saved on this phone.",360,1384,24,SOFT);}
    }
}

fn settings(c:&mut Canvas,f:&Fonts,ui:&mut Session) {
    header(c,f,ui,"Settings");
    for (y,title,action,on,slider,hint) in [
        (276,"Sound effects",Audio,ui.audio,Some((SoundLevel,ui.sound_level)),""),
        (496,"Music",Music,ui.music,Some((MusicLevel,ui.music_level)),""),
        (722,"Haptics",Haptic,ui.haptics,None,"Feedback on the phone"),
        (881,"Left-handed",Hand,ui.left,None,"Move pause to the left"),
        (1040,"Extra effects",Effects,ui.effects,None,"Trails, particles and screen shake")
    ] {
        ui.buttons.push((Rect::new(32,y-56,688,y+48),action));
        label(c,f,title,54,y+12,35,WHITE);
        c.round_rect(Rect::new(548,y-30,660,y+30),30.,if on {CYAN}else{0xff424d6c});
        c.circle(if on {630.}else{578.},y as f32,23.,if on {INK}else{WHITE});
        if let Some((level,volume))=slider {
            let track=y+96;
            let knob=72+(volume as i32*480+50)/100;
            let ink=if on {CYAN}else{SOFT};
            ui.buttons.push((Rect::new(32,track-46,580,track+48),level));
            c.round_rect(Rect::new(72,track-6,552,track+6),6.,0xff394562);
            if knob>72 {c.round_rect(Rect::new(72,track-6,knob,track+6),6.,ink);}
            c.circle(knob as f32,track as f32,19.,ink);
            center(c,f,&format!("{}%",volume),626,track+10,27,ink);
            line(c,54,y+157,666,y+157,2.,0xff293658);
        } else {
            label(c,f,hint,54,y+62,25,SOFT);
            line(c,54,y+100,666,y+100,2.,0xff293658);
        }
    }
}

fn records(c:&mut Canvas,f:&Fonts,ui:&mut Session) {
    header(c,f,ui,"Records");
    let stats=&ui.stats;
    label(c,f,"FINISHED RUNS",60,288,24,CYAN);
    for (i,&score) in stats.scores.iter().enumerate() {
        let y=390+i as i32*113;
        label(c,f,&format!("0{}",i+1),60,y,31,SOFT);
        let points=if score==0 {"—".into()}else{number(score)};
        let font=f.medium(44.);
        font.draw(c,&points,657-font.width(&points),y,if i==0 {GOLD}else{WHITE});
        line(c,60,y+36,660,y+36,2.,0xff303a60);
    }
    for (i,(name,n)) in [("Highest wave",stats.wave),("Best combo",stats.combo),
        ("Bricks broken",stats.bricks),("Runs started",stats.games)].iter().enumerate() {
        let x=60+318*(i as i32%2); let y=990+169*(i as i32/2);
        label(c,f,name,x,y,27,SOFT);
        label(c,f,&number(*n),x,y+68,46,WHITE);
    }
}

fn guide(c:&mut Canvas,f:&Fonts,ui:&mut Session,tab:u8) {
    header(c,f,ui,"How to play");
    let mut x=42;
    for (i,(name,width)) in [("Play",120),("Bricks",136),("Reactor Cells",210),("About",134)].into_iter().enumerate() {
        let r=Rect::new(x,211,x+width,315);
        ui.buttons.push((r,Open(Guide(i as u8))));
        c.round_rect(r,18.,if i==tab as usize {CYAN}else{0xff1a2748});
        center(c,f,name,x+width/2,273,26,if i==tab as usize {INK}else{WHITE});
        x+=width+12;
    }
    if tab==0 {
        for (i,(title,a,b)) in [
            if ui.mouse {("Position and fire","Move the pointer to steer the paddle.","Click or press Space to fire.")}
            else {("Aim your serve","Drag up from the strip or aim in the arena.","Release to fire. Drag down to cancel.")},
            if ui.mouse {("Adjust the angle","Use arrow keys or drag sideways to aim.","Release to fire. Drag down to cancel.")}
            else {("Move the paddle","Slide on the strip before or after launch.","Once in play, drag in the arena to steer.")},
            ("Aim the rebound","Catch the ball near an edge to send it","sideways. Clear every brick to advance."),
            ("Reactor Cells","Catch Reactor Cells with the paddle.","Dodge red bolts to avoid losing a life."),
            ("Build a combo","Break bricks in quick succession to fill","Overdrive for piercing shots and 1.4× points."),
            ("Siege Finale","The last two bricks flash red.","Balls in play speed up by 30%."),
            ("Take a break","Tap pause to change settings or restart.","Switching apps pauses and saves your run.")
        ].iter().enumerate() {
            let y=389+i as i32*148;
            label(c,f,title,52,y,34,CYAN);
            label(c,f,a,52,y+48,27,WHITE);
            label(c,f,b,52,y+86,27,WHITE);
        }
    } else if tab==1 {
        for (i,(k,name,hint,score)) in [
            (Kind::Basic,"Standard","One hit in the early waves.",100),
            (Kind::Armor,"Armored","Weapon ports open before firing.",220),
            (Kind::Explosive,"Volatile","Damages nearby bricks.",180),
            (Kind::Pulse,"Pulse","Fires bolts. Repels them when broken.",150),
            (Kind::Core,"Dread Core","Releases five bolts when broken.",1200),
        ].iter().enumerate() {
            let y=438+i as i32*182;
            brick(c,54,y-20,78,49,*k,1,1);
            label(c,f,name,164,y,34,tone(*k));
            label(c,f,hint,164,y+48,26,WHITE);
            let s=number(*score);
            let face=f.medium(27.);
            face.draw(c,&s,662-face.width(&s),y,SOFT);
        }
        center(c,f,"Bricks gain strength every four waves.",360,1365,27,SOFT);
        center(c,f,"White marks show hits left, up to six.",360,1413,27,SOFT);
    } else if tab==3 {
        center(c,f,"Neon Siege Breaker",360,467,48,WHITE);
        center(c,f,"Created by Bret Padres",360,529,31,SOFT);
        center(c,f,concat!("Version ",env!("CARGO_PKG_VERSION")),360,576,24,CYAN);
        line(c,90,622,630,622,2.,0xff26374c);
        center(c,f,"What should I change next?",360,705,37,CYAN);
        center(c,f,"Share an idea or report a bug on GitHub.",360,772,28,WHITE);
        // The installed SDK does not expose a browser handoff. Encode
        // the public feedback link offline and leave a four-module margin.
        use qrcodegen::{QrCode,QrCodeEcc};
        static QR:std::sync::OnceLock<QrCode>=std::sync::OnceLock::new();
        let qr=QR.get_or_init(||QrCode::encode_text(
            concat!(env!("CARGO_PKG_REPOSITORY"),"/issues/new"),QrCodeEcc::Medium
        ).expect("fixed feedback URL fits a QR code"));
        let n=qr.size();
        let scale=420/(n+8);
        let half=(n+8)*scale/2;
        c.fill(Rect::new(360-half,1050-half,360+half,1050+half),0xffffffff);
        for y in 0..n {
            for x in 0..n {
                if qr.get_module(x,y) {
                    let x=360-half+(x+4)*scale;
                    let y=1050-half+(y+4)*scale;
                    c.fill(Rect::new(x,y,x+scale,y+scale),0xff000000);
                }
            }
        }
        center(c,f,"github.com/padresb/",360,1316,28,CYAN);
        center(c,f,"violetos-neon-siege-breaker/issues",360,1354,28,CYAN);
        center(c,f,"GitHub issues are public.",360,1402,25,SOFT);
    } else {
        for (i,ch) in crate::engine::CELL_CODES.iter().map(|&code|code as char).enumerate() {
            let (col,title,hint)=cell_info(ch);
            let y=401+i as i32*122;
            crate::reactor::draw(c,f,ch,90,y+6,None);
            label(c,f,title,155,y,31,col);
            label(c,f,hint,155,y+40,25,WHITE);
            line(c,155,y+68,662,y+68,1.5,mix(INK,SOFT,0.18));
        }
    }
}
