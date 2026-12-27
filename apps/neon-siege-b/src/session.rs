//! App navigation, relative thumb gestures and the local run journal.
use crate::engine::{Game,Fx,MAX_SERVE_ANGLE};
#[cfg(test)]
use std::fs;
use violet::Rect;
#[path="journal.rs"]
mod journal;
use journal::Journal;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Home, Play, Countdown, Paused, Confirm, NewGame, End, Settings, Records, Guide(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Open(Page), Back, Start, Resume, Restart, Retry, Pause,
    Audio, Music, SoundLevel, MusicLevel, Haptic, Hand, Effects, Pad,
}

const STRIP_TOP:i32=1240;
// Allow a little drift above the strip while sliding sideways.
const AIM_ENTRY:i32=STRIP_TOP-24;
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Aim {
    Idle,
    Keyboard,
    Drag { original:(f32,f32), cancel:bool, mouse_target:Option<f32> },
}

#[derive(Clone, Copy)]
struct Touch {
    action: Action, x:i32, y:i32, origin:f32, moved:bool,
}

#[derive(Default)]
pub struct Stats {
    pub games:u32, pub bricks:u32, pub wave:u32, pub combo:u32,
    pub scores:[u32;5],
}

pub struct Session {
    pub game: Game,
    pub page: Page,
    pub stats: Stats,
    pub audio: bool, pub music:bool, pub sound_level:u8, pub music_level:u8, pub haptics: bool, pub left: bool, pub effects: bool,
    pub active: bool,
    pub countdown: u32, pub error: bool,
    pub buttons: Vec<(Rect,Action)>,
    pub fx: Vec<Fx>, pub dirty: bool, pub reset_fx: bool,
    steering:i8, pub mouse:bool, mouse_stream:bool, pub aim:Aim,
    journal:Journal,
    parent: Page, touch: Option<Touch>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            game:Game::new(1,1), page:Page::Home, stats:Stats::default(),
            audio:true,music:true,sound_level:80,music_level:30,haptics:true,left:false,effects:true,
            active:false,countdown:0,error:false,buttons:vec![],fx:vec![],dirty:false,
            reset_fx:true,steering:0,mouse:false,mouse_stream:false,aim:Aim::Idle,journal:Journal::default(),parent:Page::Home,touch:None,
        }
    }

    // A batch can contain several taps before the next frame. Never reuse
    // the previous page's controls or release a touch onto a new page.
    fn change_page(&mut self,page:Page) {
        if self.page!=page {
            self.cancel_aim();
            self.buttons.clear();
            self.touch=None;
            self.page=page;
        }
    }

    pub fn play(&mut self, seed:u64) {
        self.cancel_aim();
        self.stats.games = self.stats.games.saturating_add(1);
        self.stats.wave = self.stats.wave.max(1);
        self.game = Game::new(1,seed);
        self.active = true;
        self.change_page(Page::Play);
        self.reset_fx = true;
        self.fx.clear();
        self.dirty = true;
    }

    fn record(&mut self) {
        if self.active {
            let scores = &mut self.stats.scores;
            scores[4] = scores[4].max(self.game.score);
            scores.sort_unstable_by(|a,b| b.cmp(a));
        }
        self.active = false;
        self.dirty = true;
    }

    pub fn step(&mut self) {
        if self.page == Page::Countdown {
            self.countdown = self.countdown.saturating_sub(1);
            if self.countdown==0 {self.change_page(Page::Play);}
            return;
        }
        if self.page!=Page::Play {return;}
        let before = self.game.destroyed;
        let wave = self.game.wave;
        let ready = self.game.ready;
        if self.steering!=0 {
            // Smooth held-key motion without relying on desktop key repeat.
            if ready {
                self.game.aim_serve(self.game.serve_angle()+self.steering as f32*0.5);
            } else {
                self.game.target(self.game.paddle_x+self.steering as f32*16.);
            }
        }
        // Mouse packets arrive in bursts. Update the angle on the same
        // 120 Hz clock as the arrows, with a short ease into the target.
        if let Aim::Drag{mouse_target:Some(target),cancel:false,..}=self.aim {
            let current=self.game.serve_angle();
            let delta=target-current;
            if delta.abs()>0.0001 {
                let next=if delta.abs()<0.02 {target}
                    else {current+(delta*0.24).clamp(-1.,1.)};
                self.game.aim_serve(next);
            }
        }
        self.game.step();
        self.fx.append(&mut self.game.events);
        self.stats.bricks = self.stats.bricks.saturating_add(self.game.destroyed.saturating_sub(before));
        self.stats.combo = self.stats.combo.max(self.game.best_combo);
        self.stats.wave = self.stats.wave.max(self.game.wave);
        if self.game.over {
            self.record();
            self.change_page(Page::End);
            self.steering=0;
            self.touch = None;
        }
        if self.game.wave != wave || (!ready && self.game.ready) {
            self.dirty = true;
            self.aim=Aim::Idle;
            self.steering=0;
            self.touch = None;
        }
    }

    pub fn blur(&mut self) {
        self.steering=0;
        if let Some(t)=self.touch.take() {
            // A lifecycle interruption can replace the final slider touch-up.
            if matches!(t.action,Action::MusicLevel|Action::SoundLevel) {self.dirty=true;}
        }
        if matches!(self.page,Page::Play|Page::Countdown) {
            self.change_page(Page::Paused);
            self.dirty=true;
        }
    }

    pub fn activate(&mut self,action:Action,seed:u64) {
        use Action::*;
        use Page::*;
        match action {
            Open(Home) => {
                if matches!(self.page,Play|Countdown) {self.dirty=true;}
                self.change_page(Home);
            }
            Open(page) => {
                if !matches!(self.page,Guide(_)) { self.parent=self.page; }
                self.change_page(page);
            }
            Back => self.change_page(self.parent),
            Start => if self.active {self.activate(Resume,seed)} else {self.play(seed)},
            Resume => {
                self.countdown = if self.game.ready {0} else {360};
                self.change_page(if self.countdown>0 {Countdown} else {Play});
            }
            Pause => self.blur(),
            Restart => self.change_page(Confirm),
            Retry => { self.record(); self.play(seed); }
            Music => self.music=!self.music,
            MusicLevel|SoundLevel => return,
            Audio => self.audio=!self.audio,
            Haptic => self.haptics=!self.haptics,
            Hand => self.left=!self.left,
            Effects => self.effects=!self.effects,
            Pad => {
                if self.game.ready {
                    self.aim=Aim::Idle;
                    self.steering=0;
                }
                self.game.launch();
                self.fx.append(&mut self.game.events);
                return;
            }
        }
        // Navigation and resume don't change the saved run.
        if matches!(action,Music|Audio|Haptic|Hand|Effects) {self.dirty=true;}
    }

    fn hit(&self,x:i32,y:i32)->Option<Action> {
        self.buttons.iter().rev().find(|(r,_)|r.contains(x,y)).map(|(_,a)|*a)
    }

    pub fn key(&mut self,code:u16,down:bool,seed:u64) {
        // Only the dedicated Mac Preview supplies non-HID position samples.
        // They move the bat without manufacturing presses on menus or buttons.
        if code==0x42d0 && down {self.mouse=true;return;}
        // The simulator coalesces ordinary touch moves heavily. Once the
        // fast stream starts, never replay an older move over a newer one.
        if (0x4400..0x46d0).contains(&code) || (0x4800..0x4ad0).contains(&code) {
            if down && self.mouse && self.page==Page::Play && self.touch.is_some_and(|t|t.action==Action::Pad && t.y<STRIP_TOP) {
                self.mouse_stream=true;
                let x=(code&0x3ff) as i32;
                if self.game.ready {
                    self.point_serve(x,if code<0x4800 {720} else {STRIP_TOP});
                } else {self.game.target(x as f32);}
            }
            return;
        }
        if (0x4000..0x42d0).contains(&code) {
            if down && matches!(self.page,Page::Play|Page::Countdown)
                && self.touch.is_none() && (self.game.ready || self.steering==0) {
                self.mouse=true;
                self.game.target((code-0x4000) as f32);
            }
            return;
        }
        match code {
            0x150|0x14f|0x104|0x107 if self.page==Page::Play && self.touch.is_none()=>{
                let dir=if matches!(code,0x150|0x104) {-1} else {1};
                if down {
                    self.steering=dir;
                    if self.game.ready {
                        if !self.mouse {self.game.hold_serve();}
                        self.aim=Aim::Keyboard;
                        self.game.aim_serve(self.game.serve_angle().round()+dir as f32);
                    } else {
                        self.game.target(self.game.paddle_x+dir as f32*16.);
                    }
                } else if dir==self.steering {self.steering=0;}
            }
            0x12c|0x128 if down && self.touch.is_none()=>match self.page {
                Page::Home=>self.activate(Action::Start,seed),
                Page::Paused=>self.activate(Action::Resume,seed),
                Page::Play=>self.activate(Action::Pad,seed),
                _=>{}
            },
            0x129 if down && matches!(self.page,Page::Play|Page::Countdown)=>self.blur(),
            _=>{}
        }
    }

    fn slider(&mut self,x:i32) {
        let level=((x-72).clamp(0,480)*100+240)/480;
        match self.touch.map(|t|t.action) {
            Some(Action::SoundLevel)=>self.sound_level=level as u8,
            Some(Action::MusicLevel)=>self.music_level=level as u8,
            _=>return,
        }
    }

    fn cancel_aim(&mut self) {
        // Restore the exact vector, including older checkpoint velocities.
        if let Aim::Drag{original,..}=self.aim {
            if self.game.ready {
                let ball=&mut self.game.balls[0];
                (ball.vx,ball.vy)=original;
            }
        }
        self.aim=Aim::Idle;
    }

    fn begin_aim(&mut self,x:i32,y:i32) {
        self.game.hold_serve();
        let b=self.game.balls[0];
        let mouse_target=if self.mouse && self.touch.is_some_and(|t|t.y<STRIP_TOP) {
            Some(self.game.serve_angle())
        } else {None};
        self.aim=Aim::Drag{original:(b.vx,b.vy),cancel:false,mouse_target};
        self.point_serve(x,y);
    }

    fn point_serve(&mut self,x:i32,y:i32) {
        if let Aim::Drag{cancel,original,mouse_target}=&mut self.aim {
            *cancel=!(180..STRIP_TOP).contains(&y) || !(0..720).contains(&x);
            if !*cancel {
                // A click fires the shown shot. A horizontal drag trims the
                // selected angle regardless of how near the ball it starts.
                if let (Some(target),Some(t))=(mouse_target,self.touch) {
                    let dx=x-t.x;
                    let travel=dx.signum()*(dx.abs()-3).max(0);
                    let start=original.0.atan2(-original.1).to_degrees();
                    *target=(start+travel as f32*0.24).clamp(-MAX_SERVE_ANGLE,MAX_SERVE_ANGLE);
                    return;
                }
                let b=self.game.balls[0];
                // A short minimum lever arm damps finger jitter near the ball.
                let angle=(x as f32-b.x).atan2((b.y-y as f32).max(48.));
                self.game.aim_serve(angle.to_degrees());
            }
        }
    }

    pub fn down(&mut self,x:i32,y:i32) {
        self.mouse_stream=false;
        if matches!(self.aim,Aim::Drag{..}) {self.cancel_aim();}
        let action=self.hit(x,y);
        self.touch=action.map(|action|Touch{action,x,y,origin:self.game.paddle_x,moved:false});
        self.slider(x);
        if action==Some(Action::Pad) {
            self.steering=0;
            if self.game.ready && y<STRIP_TOP {
                self.begin_aim(x,y);
            } else if y>=STRIP_TOP || self.mouse {
                // Show the paddle position again when switching from the keys.
                // The selected angle stays in the docked ball's velocity.
                self.aim=Aim::Idle;
                self.game.target(x as f32);
            }
        }
    }

    pub fn drag(&mut self,x:i32,y:i32) {
        if self.mouse_stream {return;}
        if matches!(self.aim,Aim::Drag{..}) {
            self.point_serve(x,y);
            return;
        }
        self.slider(x);
        if let Some(t)=&mut self.touch {
            let dx=x-t.x;
            t.moved |= dx.abs().max((y-t.y).abs())>8;
            if t.action==Action::Pad && self.page==Page::Play {
                if self.game.ready && t.y>=STRIP_TOP && y<STRIP_TOP {
                    if y<=AIM_ENTRY {
                        // Finish the last strip movement, even if the entire
                        // gesture arrived between ticks. Lock that launch point.
                        self.game.dock_at_target();
                        self.begin_aim(x,y);
                    }
                } else if t.y>=STRIP_TOP || self.mouse {
                    self.game.target(x as f32);
                } else {
                    // Direct steering above the strip would obscure the ball.
                    // Allow a relative gesture here, with no motion dead zone.
                    let limit=20.+self.game.paddle_w/2.;
                    let raw=t.origin+dx as f32;
                    let center=raw.clamp(limit,720.-limit);
                    t.origin+=center-raw;
                    self.game.target(center);
                }
            }
        }
    }

    pub fn up(&mut self,x:i32,y:i32,seed:u64) {
        self.mouse_stream=false;
        self.drag(x,y);
        if let Some(t)=self.touch.take() {
            if matches!(t.action,Action::MusicLevel|Action::SoundLevel) {self.dirty=true;return;}
            if let Aim::Drag{cancel,..}=self.aim {
                if cancel {self.cancel_aim();} else {self.activate(Action::Pad,seed);}
                return;
            }
            if t.action==Action::Pad && t.y>=STRIP_TOP && t.moved {
                self.game.dock_at_target();
                return;
            }
            if t.moved || self.hit(x,y)!=Some(t.action) {return;}
            if t.action==Action::Pad && t.y>=STRIP_TOP {
                self.aim=Aim::Idle;
                self.game.launch_at_target();
                self.fx.append(&mut self.game.events);
            } else {
                self.activate(t.action,seed);
            }
        }
    }

    // A single replacement commits both the scores and the simulation they describe.
    fn encode(&self)->Vec<u8> {
        let mut out=b"NSB2".to_vec();
        // NSB1 and NSB2 reserve a flag and a length for a second snapshot.
        for flag in [self.audio,self.haptics,self.left,self.effects,false] {
            out.push(flag as u8);
        }
        let s=&self.stats;
        for n in [s.games,s.bricks,s.wave,s.combo].iter().chain(s.scores.iter()) {out.extend(n.to_le_bytes());}
        let bytes=self.active.then(||self.game.encode()).unwrap_or_default();
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
        out.extend(0u32.to_le_bytes());
        out.extend([self.music as u8,self.sound_level,self.music_level]);
        out.extend(checksum(&out).to_le_bytes());
        out
    }

    fn checked_body(data:&[u8])->Option<&[u8]> {
        let (body,tail)=data.split_at(data.len().checked_sub(4)?);
        (checksum(body).to_le_bytes()==tail).then_some(body)
    }

    fn decode(data:&[u8])->Option<Self> {
        let body=Self::checked_body(data)?;
        let legacy=body.starts_with(b"NSB1");
        let mut b=body.strip_prefix(if legacy {b"NSB1"} else {b"NSB2"})?;
        let mut ui=Self::new();
        let mut has_extra=false;
        for flag in [&mut ui.audio,&mut ui.haptics,&mut ui.left,&mut ui.effects,&mut has_extra] {
            *flag=match b.first()? {0=>false,1=>true,_=>return None};
            b=&b[1..];
        }
        fn word(b:&mut &[u8])->Option<u32>{
            let n=u32::from_le_bytes(b.get(..4)?.try_into().ok()?);
            *b=&b[4..]; Some(n)
        }
        let s=&mut ui.stats;
        s.games=word(&mut b)?; s.bricks=word(&mut b)?; s.wave=word(&mut b)?; s.combo=word(&mut b)?;
        for n in &mut s.scores {*n=word(&mut b)?;}
        let len=word(&mut b)? as usize;
        if len>0 {
            ui.game=Game::decode(b.get(..len)?)?;
            ui.active=true;
            ui.page=Page::Paused;
        }
        b=b.get(len..)?;
        // Only the first slot belongs to this run. Validate older saves in
        // full so the journal still protects unknown or corrupt game data.
        let extra_len=word(&mut b)? as usize;
        if has_extra!=(extra_len>0) {return None;}
        if has_extra {Game::decode(b.get(..extra_len)?)?;}
        b=b.get(extra_len..)?;
        if legacy {ui.music=ui.audio;} else {
            let [music,sound_level,music_level]=*b else {return None};
            if music>1 || sound_level>100 || music_level>100 {return None;}
            ui.music=music==1;
            ui.sound_level=sound_level;
            ui.music_level=music_level;
            b=&[];
        }
        if !b.is_empty() {return None;}
        Some(ui)
    }

}

fn checksum(bytes:&[u8])->u32 {
    bytes.iter().fold(0x811c9dc5u32,|acc,&b|(acc ^ b as u32).wrapping_mul(0x01000193))
}

#[cfg(test)]
#[path="session_tests.rs"]
mod tests;
