//! Only presentation state lives here. Particle counts and frame rate never affect collisions.
use crate::hybrid::{self,Motion};
use violet::{Canvas, Rect, Fonts, Color, mix, faceplate};
use crate::{art::*,engine::{Event,Game,Fx,Kind,R,wave_name,MAX_SERVE_ANGLE},session::{Session,Action,Page,Aim},view::{label,center,number}};

struct Spark { x:f32,y:f32,vx:f32,vy:f32,life:f32,col:Color }

#[derive(Default)]
pub struct Effects {
    shutters:Vec<f32>,
    scores:Vec<(i32,i32,String,f32)>,
    sparks:Vec<Spark>, seed:u32, shake:f32,
    note:Option<(String,Color,f32)>, trails:Vec<(f32,f32,f32)>,
}

impl Effects {
    pub fn ingest(&mut self,fx:Fx,full:bool,shield:bool) {
        if full && fx.points>0 && self.scores.len()<12 {
            self.scores.push((fx.x as i32,fx.y as i32,format!("+{}",fx.points),0.));
        }
        use Event::*;
        let (col,n,shake)=match fx.event {
            Break(k)=> (tone(k),if k==Kind::Core || k==Kind::Explosive {30}else{13},if matches!(k,Kind::Explosive|Kind::Core){5.}else{1.}),
            Hit(k)=>(tone(k),6,0.),
            Paddle | Launch=>(CYAN,10,0.),
            Wall=>(CYAN,5,0.),
            Pickup(ch)=>{
                let (col,name,_)=cell_info(ch);
                self.note=Some((name.to_uppercase(),col,1.6));
                (col,26,0.)
            },
            Lost|Shield=>{
                let (msg,color)=if fx.event==Lost {("LIFE LOST",RED)} else if shield {("BOLT BLOCKED",CYAN)} else {("SHIELD USED",CYAN)};
                self.note=Some((msg.into(),color,1.6));
                self.trails.clear();
                (color,40,5.)
            },
            Drive=>{
                self.note=Some(("OVERDRIVE".into(),GOLD,1.6));
                (GOLD,34,3.)
            },
            Wave=>{self.note=None; (CYAN,60,3.)}
            Finale=>{self.note=Some(("SIEGE FINALE".into(),PINK,1.8)); (PINK,24,3.)}
            _=>return,
        };
        if !full {return;}
        self.shake=self.shake.max(shake);
        for _ in 0..n.min(180usize.saturating_sub(self.sparks.len())) {
            let angle=rand(&mut self.seed,628) as f32/100.;
            let speed=90.+rand(&mut self.seed,280) as f32;
            self.sparks.push(Spark{x:fx.x,y:fx.y,vx:speed*angle.cos(),vy:speed*angle.sin(),
                life:0.2+rand(&mut self.seed,22) as f32/100.,col});
        }
    }

    pub fn tick(&mut self,dt:f32,g:&Game,full:bool) {
        // Cosmetic return stroke after firing. Windup itself always comes
        // from the simulation, including immediately on loading a saved run.
        self.shutters.resize(g.bricks.len(),0.);
        for (i,open) in self.shutters.iter_mut().enumerate() {
            *open=if g.ready || g.bricks[i].hp==0 {0.}
                else if let Some(p)=g.charge(i) {(p*1.8).min(1.)}
                else {(*open-dt/0.15).max(0.)};
        }
        if let Some((_,_,t))=&mut self.note {
            *t-=dt; if *t<=0. {self.note=None;}
        }
        self.scores.retain_mut(|(_,_,_,age)|{*age+=dt; *age<0.62});
        self.shake=(self.shake-45.*dt).max(0.);
        self.sparks.retain_mut(|s|{
            s.x+=s.vx*dt; s.y+=s.vy*dt; s.vy+=620.*dt; s.life-=dt; s.life>0.
        });
        self.trails.retain_mut(|(_,_,age)|{*age+=dt; *age<0.16});
        if !g.ready && full && self.trails.len()<240 {
            self.trails.extend(g.balls.iter().take(16).map(|b|(b.x,b.y,0.)));
        }
    }

    pub fn draw(&self,c:&mut Canvas,f:&Fonts,glow:&Glow,ui:&Session) {
        let g=&ui.game;
        let drive=g.overdrive_timer>0.;
        let edge=if drive {GOLD} else if g.finale {PINK} else {CYAN};
        // Score rail below the camera cutout.
        let left=if ui.left {112}else{32};
        let pause=if ui.left {61}else{659};
        label(c,f,"SCORE",left,96,20,SOFT);
        let score=number(g.score);
        let sz=if score.len()>10 {22} else if score.len()>8 {26} else {32};
        label(c,f,&score,left,131,sz,WHITE);
        center(c,f,&format!("WAVE {:02}",g.wave),354,96,24,CYAN);
        center(c,f,&format!("×{} COMBO",g.combo),354,129,23,WHITE);
        let life=if ui.left {551}else{488};
        if g.lives<=6 {for j in 0..g.lives as i32 {
            let x=life+j%3*34;
            let y=95+j/3*24;
            c.triangle([[x as f32,y as f32-11.],[x as f32-13.,y as f32+8.],[x as f32+13.,y as f32+8.]],PINK);
            c.triangle([[x as f32,y as f32],[x as f32-8.,y as f32+8.],[x as f32+8.,y as f32+8.]],INK);
        }
        } else {
            center(c,f,"LIVES",life+37,96,20,SOFT);
            center(c,f,&g.lives.to_string(),life+37,131,30,PINK);
        }
        faceplate::icon(c,"pause",(pause-20) as f32/2.,43.,20.,WHITE);
        label(c,f,"OVERDRIVE",31,165,20,if drive {GOLD} else {SOFT});
        c.round_rect(Rect::new(164,151,689,163),6.,0xff262f52);
        let w=(525.*g.overdrive/100.).round() as i32;
        if w>0 { c.round_rect(Rect::new(164,151,164+w,163),5.,edge); }
        c.set_clip(Rect::new(0,180,720,1240));
        for x in [17,703] {
            line(c,x,180,x,1240,2.,mix(INK,edge,if drive {0.8}else{0.37}));
            for y in [180,1174] { line(c,x,y,x,y+65,4.,edge); }
            for y in (284..1170).step_by(72) {
                line(c,x-4,y,x+4,y,2.,mix(INK,edge,0.56));
            }
        }
        if ui.effects {
            for j in 0..40 {
                let x=28+j*211%660;
                let y=180+(g.time*(12.+(j%5) as f32*7.)+j as f32*57.) as i32%1060;
                c.circle(x as f32,y as f32,1.3,0xff6588b2);
            }
        }
        let live=g.live_slots();
        let remaining=live.count_ones();
        let caption=if remaining==1 {"LAST BRICK".into()} else {format!("{} BRICKS",remaining)};
        let caption=if g.ready && ui.aim==Aim::Idle {
            let tip=match g.wave {
                1=>"Catch Reactor Cells. Dodge red bolts.",
                2=>"Watch for drifting bricks.",
                3=>"Time your shot as the rows slide.",
                4=>"Armored bricks swing like pendulums.",
                5=>"Watch the rows and drifting bricks.",
                6=>"All three movement patterns are active.",
                7..=11=>wave_name(g.wave),
                _=>"Aim for the gaps in the formation.",
            };
            format!("{caption}   ·   {tip}")
        } else {caption};
        center(c,f,&caption,360,225,24,SOFT);
        let shift=if ui.effects {(self.shake*(g.time*140.).sin()) as i32} else {0};
        for slot in g.brick_order(live) {
            let b=&g.bricks[slot];
            let col=tone(b.kind);
            let x=b.x.round() as i32+shift;
            let w=b.w.round() as i32;
            let y=b.y as i32;
            let rect=Rect::new(x,y,x+w,y+b.h as i32);
            let target=if b.kind==Kind::Armor {g.paddle_x} else {
                g.balls.iter().min_by_key(|ball| {
                    ((ball.x-b.x-b.w*0.5).powi(2)+(ball.y-b.y).powi(2)) as i32
                }).map_or(g.paddle_x,|ball|ball.x)
            };
            let charge=g.charge(slot);
            let motion=Motion{
                time:if ui.effects {g.time}else{0.},slot:if ui.effects {slot}else{0},charge,
                look:if ui.effects {(target-b.x-b.w*0.5)/190.}else{0.},
                alarm:if g.finale {0.34+0.25*(g.time*10.).sin()}else{0.}
            };
            hybrid::draw(c,rect,b.kind,b.hp,b.max_hp,motion);
            if b.hp<b.max_hp {
                // Slots survive motion, destruction of neighbors and save restoration.
                let pattern=(slot+g.wave as usize*3)%8;
                fracture(c,x,b.y as i32,w,b.h as i32,pattern,b.max_hp-b.hp,col);
            }
            let open=self.shutters.get(slot).copied().unwrap_or(0.);
            if charge.is_some() || open>0. { hybrid::port(c,rect,charge,open); }
        }
        if ui.effects {
            for (x,y,points,age) in &self.scores {
                let y=y-(*age*95.) as i32;
                let x=(*x).clamp(50,670);
                center(c,f,points,x,y+2,22,INK);
                center(c,f,points,x,y,22,mix(WHITE,INK,*age*1.4));
            }
            for s in &self.sparks {
                let x=s.x as i32; let y=s.y as i32;
                line(c,x,y,x+(s.vx*0.025) as i32,y+(s.vy*0.025) as i32,2.5,mix(INK,s.col,s.life*4.));
            }
        }
        for bolt in &g.lasers {
            let (x,y)=(bolt.x as i32,bolt.y as i32);
            glow.at(c,x,y,1,PINK);
            line(c,x,y-12,x,y+12,6.,PINK);
            line(c,x,y-10,x,y+10,2.,WHITE);
        }
        for h in &g.hazards {
            let (x,y)=(h.x as i32,h.y as i32);
            glow.at(c,x,y,2,RED);
            line(c,x,y-24,x,y,6.,RED);
            c.circle(h.x,h.y,9.,RED);
            c.circle(h.x,h.y,5.,WHITE);
        }
        for p in &g.pickups {
            let col=cell_info(p.kind).0;
            let (x,y)=(p.x as i32,p.y as i32);
            glow.at(c,x,y,2,col);
            crate::reactor::draw(c,f,p.kind,x,y,Some(if ui.effects {g.time} else {0.}));
        }
        let ball=if g.plasma>0. {GOLD} else if g.blast>0. {PINK} else if g.contact>0. {PURPLE} else {CYAN};
        if ui.effects {
            for &(x,y,age) in &self.trails {
                let fade=1.-age/0.16;
                c.circle(x,y,R*fade,mix(0xff1b244b,ball,fade*0.84));
            }
        }
        for b in &g.balls {
            glow.at(c,b.x as i32,b.y as i32,2,ball);
            c.circle(b.x,b.y,R+1.,ball);
            c.circle(b.x,b.y,R-2.,WHITE);
        }
        paddle(c,glow,g.paddle_x as i32,1180,g.paddle_w as i32,g.shield,g.laser>0.);
        let aiming=g.ready && ui.aim!=Aim::Idle;
        let cancel=matches!(ui.aim,Aim::Drag{cancel:true,..});
        if g.clear>0. {center(c,f,"Wave clear",360,800,59,CYAN);}
        if g.ready {
            // Keep the full path visible from docking until launch, even
            // when the simulator batches pointer events into a single frame.
            g.serve_path(|x,y,impact| {
                if cancel {
                    c.circle(x,y,3.,0xff465575);
                } else if impact {
                    // A hollow marker leaves the first target readable.
                    glow.at(c,x as i32,y as i32,1,CYAN);
                    c.circle(x,y,R+3.,INK);
                    c.circle(x,y,R+1.,WHITE);
                    c.circle(x,y,R-2.,INK);
                    c.circle(x,y,4.,CYAN);
                } else {
                    c.circle(x,y,4.,CYAN);
                    c.circle(x,y,2.,WHITE);
                }
            });
        }
        c.reset_clip();
        // The lower surface belongs to the thumb. It never obscures a collision.
        let pad=Rect::new(20,1250,700,1480);
        c.round_rect(pad,28.,0xff22345b);
        c.round_rect(pad.inset(2),26.,0xff0d1936);
        if aiming {
            aim_strip(c,f,ui,cancel);
            return;
        }
        let (msg,col)=if let Some((text,col,_))=&self.note {(text.as_str(),*col)}
            else if g.ready && ui.mouse {("Move to position · Click to fire",WHITE)}
            else if g.ready {("Drag up to aim · Release to fire",WHITE)}
            else if drive {("OVERDRIVE",GOLD)}
            else if g.finale {("SIEGE FINALE",PINK)}
            else if ui.mouse {("Mouse or arrow keys",SOFT)}
            else {("Slide to steer",SOFT)};
        center(c,f,msg,360,1314,31,col);
        for x in (70..661).step_by(20) {
            let dy=if x%100==70 {13}else{6};
            line(c,x,1365-dy,x,1365+dy,2.,0xff43557a);
        }
        let thumb=(g.paddle_x as i32).clamp(68,652);
        c.round_rect(Rect::new(thumb-39,1358,thumb+39,1372),7.,edge);
        let mut text=String::new();
        for (ch,t) in [('L',g.laser),('P',g.plasma),('S',g.slow),('X',g.blast),('C',g.contact)] {
            if t>0. {text.push_str(&format!("{} {}s   ",ch,t.ceil() as u32));}
        }
        if g.shield {text.push_str("B");}
        let status=if !text.is_empty() {text.trim()} else if g.ready && ui.mouse {"Drag sideways or use arrows to aim"}
            else if g.ready {"Slide here to move the paddle"}
            else {"Catch Reactor Cells  ·  Dodge red bolts"};
        center(c,f,status,360,1440,24,SOFT);
    }
}

fn aim_strip(c:&mut Canvas,f:&Fonts,ui:&Session,cancel:bool) {
    let angle=ui.game.serve_angle();
    let degrees=angle.round() as i32;
    let color=if cancel {PINK}else{CYAN};
    let heading=if cancel {"Release to cancel".to_string()} else {
        let direction=if degrees<0 {"left"} else if degrees>0 {"right"} else {"straight up"};
        let fire=if ui.aim==Aim::Keyboard && ui.mouse {"Click or Space"} else if ui.aim==Aim::Keyboard {"Space to fire"}else{"Release to fire"};
        format!("{}° {direction}   ·   {fire}",degrees.abs())
    };
    center(c,f,&heading,360,1314,32,if cancel {PINK}else{WHITE});
    // Major ticks at 15 degrees, centered on vertical.
    let cursor=360+(angle/MAX_SERVE_ANGLE*288.).round() as i32;
    for tick in -12i32..=12 {
        let x=360+tick*24;
        let dy=if tick==0 {17} else if tick%3==0 {12} else {6};
        let lit=(360.min(cursor)..=360.max(cursor)).contains(&x);
        line(c,x,1365-dy,x,1365+dy,3.,if lit {color}else{0xff516084});
    }
    c.round_rect(Rect::new(cursor-5,1346,cursor+5,1385),5.,color);
    let hint=if cancel {"Drag back into the arena to aim"}
        else if ui.aim==Aim::Keyboard && ui.mouse {"Move to position · Arrows to aim"}
        else if ui.aim==Aim::Keyboard {"Use the arrow keys to adjust your shot"}
        else {"Drag down here to cancel"};
    center(c,f,hint,360,1440,25,SOFT);
}

pub fn buttons(ui:&mut Session) {
    let x=if ui.left {0}else{608};
    ui.buttons.push((Rect::new(x,60,x+112,178),Action::Pause));
    if ui.page==Page::Play {ui.buttons.push((Rect::new(0,180,720,1488),Action::Pad));}
}
