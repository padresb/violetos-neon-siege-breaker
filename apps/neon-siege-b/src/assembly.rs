//! The title is a decorative wall. Its animation cannot advance
//! a suspended run or consume the playfield's random sequence.
use crate::{art::{rand,WHITE,Glow,tone}, engine::{Kind,Kind::*}, hybrid::{self,Motion,sprite}};
use violet::{Canvas,Rect,mix};

const MARK:&[u8]=include_bytes!("../art/title.bgra");
pub const START:Rect=Rect::new(68,1017,652,1123);
pub const CONTINUE:Rect=Rect::new(68,1017,390,1123);
pub const NEW:Rect=Rect::new(414,1017,652,1123);
pub const RECORDS:Rect=Rect::new(68,1142,652,1244);
pub const SETTINGS:Rect=Rect::new(68,1268,652,1370);
// All the moving housings and lock flashes stay inside this strip.
pub const WALL:Rect=Rect::new(0,438,720,991);
pub const SETTLED:f32=1.3;

pub fn stars(c:&mut Canvas) {
    c.gradient(c.bounds(),0xff05080e,0xff010308);
    let mut seed=93;
    for i in 0..1450 {
        let x=rand(&mut seed,720);
        let y=rand(&mut seed,1600);
        let a=rand(&mut seed,100) as f32/100.;
        c.blend(x,y,0xffb9dfff,a*a*0.8);
        if i%18==0 { c.circle(x as f32,y as f32,1.1,mix(0xff123044,WHITE,a)); }
    }
}

fn panel(c:&mut Canvas,r:Rect,primary:bool) {
    let (top,bottom)=if primary {(0xff57e9f1,0xff1bb6c9)}else{(0xff222b3a,0xff131824)};
    for (inset,ink) in [(0,0xff77777b),(1,0xffe4d8ca),(2,0xff343943),(5,0xff080c12),(6,top)] {
        c.round_rect(r.inset(inset),(22-inset) as f32,ink);
    }
    let mut seed=r.x1 as u32;
    for y in r.y0+6..r.y1-6 {
        let d=(r.y1-7-y).min(y-r.y0-6);
        let cut=16.-(256.-(16-d).max(0).pow(2) as f32).sqrt();
        let side=6+cut.ceil() as i32;
        let base=mix(top,bottom,(y-r.y0) as f32/r.height() as f32);
        for x in r.x0+side..r.x1-side {
            let grit=rand(&mut seed,120);
            let edge=d<2 || x==r.x0+side || x==r.x1-side-1;
            let chip=edge && grit<15;
            let ink=if chip {0xffa38c74} else if edge {mix(base,WHITE,0.23)}
                    else if grit<60 {mix(base,0xff030816,(60-grit) as f32/440.)}
                    else {mix(base,WHITE,(grit-60) as f32/1050.)};
            c.px[y as usize*c.w+x as usize]=ink;
        }
    }
}

pub fn background(c:&mut Canvas,saved:bool) {
    stars(c);
    sprite(c,MARK,540,Rect::new(90,162,630,418));
    if saved {panel(c,CONTINUE,true);panel(c,NEW,false);} else {panel(c,START,true);}
    for r in [RECORDS,SETTINGS] {panel(c,r,false);}
}

// A staggered armored wall. The inner pair locks first, then the wings.
// The housing stops moving after assembly. Only the instruments stay live.
const ROWS: [&[Kind];7]=[
    &[Armor,Basic,Explosive,Armor,Explosive,Basic,Armor],
    &[Basic,Pulse,Armor,Basic,Basic,Armor,Pulse,Basic],
    &[Explosive,Basic,Pulse,Explosive,Pulse,Basic,Explosive],
    &[Armor,Explosive,Basic,Armor,Armor,Basic,Explosive,Armor],
    &[Pulse,Basic,Armor,Explosive,Armor,Basic,Pulse],
    &[Basic,Explosive,Pulse,Pulse,Explosive,Basic],
    &[Armor,Basic,Armor,Basic,Armor],
];
pub const EXIT:f32=0.34;

fn tile(row:usize,col:usize,time:f32,departure:Option<f32>)->(Rect,f32) {
    let dx=(2*col as i32+1-ROWS[row].len() as i32)*42;
    let dy=(row as i32-3)*65;
    let side=if dx==0 {if row%4==0 {1}else{-1}}else{dx.signum()};
    let delay=dx.abs() as f32*0.0014+dy.abs() as f32*0.0015;
    let age=time-delay;
    let remaining=(1.-age/0.49).clamp(0.,1.);
    let leave=departure.map_or(0.,|t| (t/EXIT).clamp(0.,1.).powi(2));
    let travel=remaining.powi(3)+leave;
    let x=360+dx+side*(430.*travel) as i32;
    let y=715+dy+((dy as f32*0.85+side as f32*40.)*travel) as i32;
    (Rect::new(x-39,y-29,x+39,y+29),age-0.49)
}

pub fn draw(c:&mut Canvas,glow:&Glow,time:f32,departure:Option<f32>) {
    let clip=c.clip();
    c.set_clip(clip.intersect(WALL));
    for (row,kinds) in ROWS.iter().enumerate() {
        for (col,&kind) in kinds.iter().enumerate() {
            let (r,locked)=tile(row,col,time,departure);
            if r.x1<=0 || r.x0>=720 {continue;}
            let m=Motion{time,slot:row*9+col,look:(360-r.x0-39) as f32/470.,..Motion::default()};
            hybrid::draw(c,r,kind,1,1,m);
            if (0.0..0.14).contains(&locked) && departure.is_none() {
                glow.at(c,r.x0+39,r.y0+29,2,tone(kind));
            }
        }
    }
    c.set_clip(clip);
}

#[test]
fn wall_locks_once_and_clears_on_start() {
    for (row,kinds) in ROWS.iter().enumerate() {
        for col in 0..kinds.len() {
            let at=|t,exit|tile(row,col,t,exit).0;
            let off=|r:Rect|r.x1<=0 || r.x0>=720;
            assert!(off(at(0.,None)));
            let settled=at(SETTLED,None);
            assert!(tile(row,col,SETTLED,None).1>=0.14);
            assert_eq!(settled,at(1200.,None));
            assert!(settled.x0>=0 && settled.x1<=720 && settled.y0>418 && settled.y1<START.y0);
            assert!(off(at(2.,Some(EXIT))));
        }
    }
}
