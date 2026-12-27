//! Static design studies, compiled only in the Mac test suite.
use crate::{art::*,engine::Kind,view::{label,center}};
use violet::{Canvas,Rect,Fonts,mix};

fn sample(c:&mut Canvas,x:i32,y:i32,i:i32,style:i32) {
    let col=[CYAN,GOLD,PINK,LIME,PURPLE][i as usize];
    let b=Rect::new(x-36,y-22,x+36,y+22);
    c.round_rect_alpha(b.inset(-4),10.,col,0.14);
    c.round_rect(b,7.,col);
    c.round_rect(b.inset(2),5.,mix(INK,col,0.22));
    c.gradient(Rect::new(x-31,y-18,x+31,y+18),mix(INK,col,0.59),mix(INK,col,0.11));
    match style {
        0=>{
            c.round_rect(Rect::new(x-26,y-11,x+26,y+11),10.,INK);
            for d in [-1,1] {
                let u=x+d*12;
                match i {
                    0=>c.round_rect(Rect::new(u-3,y-6,u+3,y+6),3.,col),
                    1=>line(c,u-6*d,y+4,u+6*d,y-2,6.,col),
                    2=>{for a in [-1,1] {line(c,u-4,y+a*4,u+4,y-a*4,3.,col);}},
                    3=>{line(c,u-5,y+2,u,y-3,3.,col);line(c,u,y-3,u+5,y+2,3.,col);},
                    _=>{c.circle(x as f32,y as f32,10.,col);c.circle(x as f32,y as f32,6.,INK);c.circle(x as f32,y as f32,3.,WHITE);}
                }
                line(c,x+28*d,y-13,x+32*d,y-9,3.,col);
            }
            line(c,x-5,y+15,x+5,y+15,2.,col);
        }
        1=>{
            for d in [-1,1] {
                for j in [-1,1] {
                    line(c,x+30*d,y+15*j,x+20*d,y+15*j,3.,col);
                    line(c,x+20*d,y+15*j,x+12*d,y+6*j,3.,col);
                }
                for j in -1..=1 {line(c,x+23*d,y+j*5,x+31*d,y+j*5,2.,INK);}
            }
            if i==1 {
                for k in -1..=1 {line(c,x+8*k,y-11,x+8*k,y+11,7.,INK);line(c,x+8*k,y-9,x+8*k,y+5,4.,col);}
            } else {
                let r=[8.,11.,13.,10.,16.][i as usize];
                c.circle(x as f32,y as f32,r+2.,INK);
                c.ring(x as f32,y as f32,r,2.,col);
                if i==2 || i==4 {c.ring(x as f32,y as f32,r-5.,2.,col);}
                c.circle(x as f32,y as f32,4.,WHITE);
            }
        }
        _=>{
            for j in -30..31 {
                let t=j as f32*0.13;
                for k in -3..=3 {
                    let dy=match i {
                        0=>t.sin()*6.+k as f32*3.,
                        1=>((j+32)%12) as f32*0.72+k as f32*3.-4.,
                        2=>t.sin()*k as f32*4.,
                        3=>(2.*t).sin()*8.+k as f32*2.,
                        _=>(t+k as f32*0.45).cos()*13.,
                    };
                    c.circle((x+j) as f32,y as f32+dy,1.,mix(col,WHITE,((t+0.3*k as f32).cos()*0.85).max(0.)));
                }
            }
        }
    }
}

#[test]
#[ignore="Review-only art sheet"]
fn studies() {
    let mut c=Canvas::new(720,1600);
    let f=Fonts::faceplate();
    let light=Glow::new();
    let mut seed=98;
    c.fill(c.bounds(),INK);
    for (i,title) in ["A    Breach the wall","B    The citadel","C    The watcher"].iter().enumerate() {
        let y=78+i as i32*302;
        label(&mut c,&f,title,38,y-24,29,WHITE);
        let bounds=Rect::new(32,y,688,y+228);
        c.set_clip(bounds);
        c.gradient(bounds,0xff06091b,0xff25164f);
        for _ in 0..90 { c.circle((32+rand(&mut seed,656)) as f32,(y+rand(&mut seed,228)) as f32,1.,SOFT); }
        if i==0 {
            for row in 0..5 {
                for col in 0..10 {
                    let x=37+col*68-30*(row%2);
                    let v=y+5+row*46;
                    let r=((x-366) as f32).hypot((v-y-79) as f32);
                    if r<95. {continue;}
                    let ink=mix(PINK,PURPLE,(r-90.)/215.);
                    let b=Rect::new(x,v,x+61,v+37);
                    c.round_rect(b,5.,ink);
                    c.round_rect(b.inset(2),4.,mix(INK,ink,0.28));
                    if r<145. {fracture(&mut c,x,v,61,37,(col+row) as usize%8,1,ink);}
                }
            }
            for _ in 0..105 {
                let a=rand(&mut seed,628) as f32/100.;
                let r=26.+rand(&mut seed,106) as f32;
                let x=395+(r*a.cos()) as i32;let v=y+97+(r*a.sin()) as i32;
                line(&mut c,x,v,x+(a.cos()*16.) as i32,v+(a.sin()*16.) as i32,rand(&mut seed,6) as f32+1.,if x%3==0 {WHITE}else{PINK});
            }
            for k in (0..165).rev() {
                let t=k as f32/165.;
                c.circle(395.-k as f32,y as f32+97.+t*136.,16.-t*15.,mix(CYAN,0xff154b99,t));
            }
            light.at(&mut c,395,y+97,3,CYAN);
            c.circle(395.,(y+97) as f32,16.,WHITE);
        } else if i==1 {
            for d in [-1,1] {
                for j in 0..7 {
                    line(&mut c,360+d*38,y+94,360+d*(130+j*80),y+228,1.5,0xff484f91);
                }
                for j in 0..6 {
                    let x=360+d*(82+53*j);
                    let v=y+[6,55,32,85,60,100][j as usize];
                    let b=Rect::new(x-24,v,x+24,y+134+j*11);
                    c.round_rect(b,5.,PURPLE);c.round_rect(b.inset(2),4.,0xff120d32);
                    for a in (v+9..b.y1-7).step_by(10) {
                        line(&mut c,x-16,a,x+16,a,3.,mix(PURPLE,PINK,rand(&mut seed,10) as f32/10.));
                    }
                    line(&mut c,x-21*d,v,x-21*d,b.y1,3.,PINK);
                }
                line(&mut c,360+d*48,y+198,360+d*13,y+86,3.,CYAN);
            }
            light.at(&mut c,360,y+75,3,PINK);
            for j in [17.,30.,45.] {c.ring(360.,(y+75) as f32,j,3.,PINK);}
            c.circle(360.,(y+75) as f32,11.,WHITE);
            paddle(&mut c,&light,360,y+202,137,false,true);
        } else {
            for d in [-1,1] {
                for j in 0..5 {
                    let x=360+d*(127+j*53);
                    let a=52-j*9;
                    for s in [-1,1] {
                        let v=y+114+s*a;
                        line(&mut c,x-22,v-9*d,x+22,v+9*d,13.,mix(PINK,PURPLE,j as f32/5.));
                        line(&mut c,x-19,v-9*d,x+19,v+9*d,4.,WHITE);
                    }
                }
            }
            for j in 0..24 {
                let t=j as f32*std::f32::consts::TAU/24.;
                c.arc(360.,(y+114) as f32,96.,12.,t,t+0.20,PURPLE);
            }
            light.at(&mut c,360,y+114,3,PINK);
            for r in [85.,66.,36.] {c.ring(360.,(y+114) as f32,r,4.,PINK);}
            c.circle(360.,(y+114) as f32,26.,PINK);
            c.circle(360.,(y+114) as f32,16.,INK);
            c.circle(350.,(y+104) as f32,7.,WHITE);
        }
        c.reset_clip();
    }
    for (i,s) in ["Drones","Reactors","Shimmer"].iter().enumerate() {
        let y=1020+i as i32*100;
        label(&mut c,&f,&format!("{}   {}",i+1,s),38,y+9,26,WHITE);
        for j in 0..5 {sample(&mut c,249+j*99,y,j,i as i32);}
    }
    line(&mut c,32,1290,688,1290,2.,0xff283459);
    center(&mut c,&f,"Live build   /   Damage patterns",360,1356,30,WHITE);
    for i in 0..8 {
        let x=36+i*82;
        for (y,k,damage) in [(1398,Kind::Armor,1),(1482,Kind::Core,3)] {
            brick(&mut c,x,y,72,44,k,1,damage+1);
            fracture(&mut c,x,y,72,44,i as usize,damage,tone(k));
        }
    }
    let pixels:Vec<u8>=c.px.iter().flat_map(|p|p.to_le_bytes()).collect();
    let out=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../checks");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("Breaker-Studies.bgra"),pixels).unwrap();
}
