//! Raster primitives shared by the arena, guide and menus.
use violet::{Canvas, Color, Rect, mix};
use crate::engine::Kind;
pub const BAT_TEXTURE:&[u8]=include_bytes!("../art/paddle.bgra");
pub const WHITE:Color=0xfff4faff;
pub const CYAN:Color=0xff55efff;
pub const PINK:Color=0xffff4f9f;
pub const LIME:Color=0xffcbff65;
pub const GOLD:Color=0xffffb347;
pub const PURPLE:Color=0xffb098ff;
pub const RED:Color=0xffff535d;
pub const SOFT:Color=0xffafbcdf;
pub const INK:Color=0xff080f24;

pub fn tone(k:Kind)->Color {
    match k {Kind::Basic=>CYAN,Kind::Armor=>GOLD,Kind::Explosive=>PINK,Kind::Pulse=>LIME,Kind::Core=>PURPLE}
}

pub fn cell_info(ch:char)->(Color,&'static str,&'static str) {
    match ch {
        'W'=>(CYAN,"Fusion Paddle","Widens the paddle"),
        'M'=>(0xffff78e0,"Drone Split","Two extra balls"),
        'S'=>(LIME,"Time Rift","Slows balls and bolts for 7s"),
        'B'=>(0xffa4e3ff,"Bolt Shield","Blocks bolts for 12s or saves one miss"),
        'P'=>(0xffffdf75,"Plasma Lane","Pierces bricks. Double damage for 8s"),
        '+'=>(0xffff835e,"Extra Life","One extra life"),
        'L'=>(PINK,"Laser Battery","Fires twin beams for 12s"),
        'X'=>(GOLD,"Blast Rounds","Breaks nearby bricks for 10s"),
        _=>(PURPLE,"Contact Breach","Breaks adjacent bricks for 10s"),
    }
}
pub fn line(c:&mut Canvas,x:i32,y:i32,xx:i32,yy:i32,w:f32,col:Color) {
    c.line(x as f32,y as f32,xx as f32,yy as f32,w,col);
}

pub fn rand(seed:&mut u32,n:i32)->i32 {
    *seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed as u64*n as u64)>>32) as i32
}

pub struct Glow(Vec<Vec<u8>>);
impl Glow {
    pub fn new()->Self {
        Self([16,28,44,76].into_iter().map(|r:i32| {
            (-r..r).flat_map(|y|(-r..r).map(move |x|{
                let d=((x*x+y*y) as f32).sqrt()/r as f32;
                (175.*(1.-d).max(0.).powi(2)) as u8
            })).collect()
        }).collect())
    }
    pub fn at(&self,c:&mut Canvas,x:i32,y:i32,scale:usize,col:Color) {
        let r=[16,28,44,76][scale];
        for (i,row) in self.0[scale].chunks((2*r) as usize).enumerate() {
            c.blend_row(x-r,y-r+i as i32,row,col);
        }
    }
}

pub fn paddle(c:&mut Canvas,light:&Glow,x:i32,y:i32,w:i32,shield:bool,laser:bool) {
    let l=x-w/2; let r=l+w;
    let edge=if laser {PINK} else {CYAN};
    crate::hybrid::sprite(c,BAT_TEXTURE,164,Rect::new(l,y-12,r,y+11));
    if laser {
        for a in [l+8,r-8] {
            light.at(c,a,y,1,edge);
            c.round_rect(Rect::new(a-4,y-20,a+4,y-4),3.,PINK);
            line(c,a,y-18,a,y-8,2.,WHITE);
        }
    }
    if shield {
        c.round_rect_alpha(Rect::new(l-8,y-25,r+8,y+24),22.,CYAN,0.27);
        line(c,l,y-26,r,y-26,3.,WHITE);
    }
}

pub fn brick(c:&mut Canvas,x:i32,y:i32,w:i32,h:i32,k:Kind,hp:u32,max:u32) {
    crate::hybrid::draw(c,Rect::new(x,y,x+w,y+h),k,hp,max,Default::default());
}

// Four silhouettes and their reflections. Coordinates are percentages of
// the face. Preserve the center emblem and the hit markers along the upper lip.
pub fn fracture(c:&mut Canvas,x:i32,y:i32,w:i32,h:i32,pattern:usize,damage:u32,col:Color) {
    let paths = [
        ([(12,1),(26,26),(15,40),(30,65),(19,98)],[(15,40),(8,36),(1,48)]),
        ([(31,1),(16,23),(25,49),(11,66),(13,98)],[(25,49),(32,42),(35,29)]),
        ([(4,16),(20,32),(14,54),(32,75),(28,98)],[(20,32),(27,20),(26,1)]),
        ([(24,1),(29,19),(11,51),(22,74),(3,87)],[(22,74),(19,83),(24,98)]),
    ];
    let (split,fork)=paths[pattern/2];
    let mirror=pattern%2==1;
    let other=[(83,2),(73,30),(85,47),(70,69),(79,97)];
    let spur=[(70,69),(85,67),(98,80)];
    let point=|(a,b):(i32,i32)| (x+1+(if mirror {100-a}else{a})*(w-3)/100,y+1+b*(h-3)/100);
    for (offset,width,ink) in [(1,5.,mix(col,WHITE,0.58)),(0,3.6,0xff03071a)] {
        for (i,path) in [split.as_slice(),&fork,&other,&spur].iter().enumerate() {
            if i>=2 && damage<(i as u32) {continue;}
            for segment in path.windows(2) {
                let (a,b)=point(segment[0]);
                let (d,e)=point(segment[1]);
                line(c,a+offset,b,d+offset,e,width-if i%2==1 {1.4}else{0.},ink);
            }
        }
    }
}
