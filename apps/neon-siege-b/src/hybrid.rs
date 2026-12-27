//! Prefiltered metal housings and their live instruments. Positions are screen
//! pixels. All animation except the launch sequence is purely cosmetic.
use crate::{art::{line, WHITE, RED, CYAN}, engine::Kind};
use violet::{Canvas, Rect, mix};

const ATLAS: &[u8] = include_bytes!("../art/hybrids.bgra");
const SIZES: [(i32,i32);6] = [(72,44),(63,44),(56,44),(50,44),(78,49),(78,58)];

// All textures are packed BGRA. Only the beveled corners are transparent.
// Keep the common 1:1 path a row copy, even for the 63-brick formations.
pub fn sprite(c:&mut Canvas, data:&[u8], width:i32, r:Rect) {
    let visible=r.intersect(c.clip());
    if visible.x0>=visible.x1 || visible.y0>=visible.y1 { return; }
    let height=data.len() as i32/(width*4);
    let stride=width as usize*4;
    for y in visible.y0..visible.y1 {
        let start=((y-r.y0)*height/r.height()) as usize*stride;
        let row=&data[start..start+stride];
        let offset=y as usize*c.w;
        let dst=&mut c.px[offset+visible.x0 as usize..offset+visible.x1 as usize];
        if width==r.width() {
            let left=(visible.x0-r.x0) as usize*4;
            for (px,src) in dst.iter_mut().zip(row[left..].chunks_exact(4)) {
                if src[3]>=128 { *px=u32::from_le_bytes([src[0],src[1],src[2],255]); }
            }
        } else {
            for (x,px) in (visible.x0..visible.x1).zip(dst.iter_mut()) {
                let i=((x-r.x0)*width/r.width()) as usize*4;
                if row[i+3]>=128 { *px=u32::from_le_bytes([row[i],row[i+1],row[i+2],255]); }
            }
        }
    }
}

#[derive(Default,Copy,Clone)]
pub struct Motion {
    pub time:f32, pub slot:usize, pub look:f32, pub charge:Option<f32>,
    pub alarm:f32,
}

pub fn draw(c:&mut Canvas,r:Rect,kind:Kind,hp:u32,max:u32,m:Motion) {
    let (w,h)=(r.width(),r.height());
    let mut offset=0;
    for (sw,sh) in SIZES {
        let size=(sw*sh*4) as usize;
        if (sw,sh)==(w,h) || (sw,sh)==(78,58) {
            offset+=size*kind as usize;
            sprite(c,&ATLAS[offset..offset+size],sw,r);
            break;
        }
        offset+=5*size;
    }
    let (x,y)=(r.x0+w/2,r.y0+h/2);
    let phase=(m.slot*37%101) as f32*0.069;
    let t=m.time+phase;
    let look=m.look.clamp(-1.,1.);
    let power=0.5+0.5*(t*3.6).sin();
    let blink=(1.-((t%5.7)-4.).abs()*8.).max(0.);
    let charge=m.charge.unwrap_or(0.);
    match kind {
        Kind::Basic=>{
            // A pair of independently housed lenses track the nearest ball.
            for side in [-1,1] {
                let u=x+side*(w*18/100);
                let v=y+h/30;
                let radius=h as f32*0.103;
                c.circle(u as f32,v as f32,radius+1.,0xff006582);
                c.circle(u as f32+look*1.65,v as f32,radius,mix(0xff00cff7,CYAN,power));
                c.circle(u as f32+look*2.,v as f32,radius*(0.46+power*0.24),WHITE);
                if blink>0. {
                    let a=radius.ceil() as i32+1;
                    let open=(a as f32*(1.-blink)) as i32;
                    c.fill(Rect::new(u-a,v-a,u+a,v-open),0xff09202b);
                    c.fill(Rect::new(u-a,v+open,u+a,v+a),0xff09202b);
                }
            }
        }
        Kind::Armor=>{
            // The slits brighten from amber to white as the breech opens.
            for side in [-1,1] {
                let u=x+side*w/5;
                let v=y-h/25;
                let dx=(look*2.) as i32;
                line(c,u-side*3+dx,v+1,u+side*3+dx,v-1,2.5,
                    mix(0xffff9300,WHITE,0.14+0.55*power+charge));
            }
        }
        Kind::Explosive=>{
            // Two unstable arcs converge on a knot that leans toward the ball.
            let end=x+(look*3.) as i32;
            let v=y+h*18/100;
            for d in [-1,1] {
                let spark=(t*1.5+d as f32*0.22).rem_euclid(1.);
                let u=x+d*(w as f32*0.23*(1.-spark)) as i32;
                let y1=y+((spark-0.5)*h as f32*0.37) as i32;
                let start=x+d*w*23/100;
                let knee=x+d*w/10+(look*2.) as i32;
                let mid=y+((t*19.+d as f32).sin()*1.7) as i32;
                let arc=mix(0xfff8288a,0xffffd4f8,power);
                line(c,start,y-h/6,knee,mid,1.8,arc);
                line(c,knee,mid,end,v,1.8,arc);
                c.circle(u as f32,y1 as f32,2.2,0xffffbded);
                line(c,u,y1,u-d*2,y1+2,1.4,WHITE);
            }
            c.circle(end as f32,v as f32,1.5+power*1.6,0xffffdaf8);
        }
        Kind::Pulse=>{
            // A tracer runs down the waveguide, reversing with its target.
            let s=(t*1.14).fract();
            let s=if look<0. {1.-s} else {s};
            let wave=|q:f32| y as f32+((q*2.-0.50)*std::f32::consts::PI).sin()
                *h as f32*(0.05+power*0.04+charge*0.04);
            let mut last=(x as f32-0.34*w as f32,wave(0.));
            for i in 1..=10 {
                let q=i as f32*0.1;
                let u=x as f32+(q-0.5)*w as f32*0.68;
                let v=wave(q);
                let intensity=(1.-(q-s).abs()*3.).max(0.);
                c.line(last.0,last.1,u,v,1.6+intensity,mix(0xffb9fa22,WHITE,intensity));
                last=(u,v);
            }
            c.circle(x as f32+(s-0.5)*w as f32*0.68,wave(s),2.+charge,WHITE);
        }
        Kind::Core=>{
            let a=x as f32+look*2.8;
            let b=y as f32+1.;
            let radius=h as f32*0.176;
            c.circle(x as f32,b,radius,0xffc31575);
            c.circle(a,b,radius*0.84,mix(0xffee217f,0xffff89df,power));
            c.line(a,b-radius*0.72,a,b+radius*0.72,3.2+power*2.,0xff120616);
            c.circle(a-2.,b-2.,1.4,WHITE);
            if blink>0. {
                let half=(radius*(1.-blink)) as i32;
                let a=radius.ceil() as i32;
                c.fill(Rect::new(x-a,y-a,x+a,y-half),0xff30143c);
                c.fill(Rect::new(x-a,y+half,x+a,y+a+2),0xff30143c);
            }
        }
    }
    if m.alarm>0. {c.round_rect_alpha(r,8.,RED,m.alarm);}
    if max>1 {
        let n=hp.min(6) as i32;
        for j in 0..n {
            let a=x-3*n+6*j;
            c.fill(Rect::new(a-1,r.y0+1,a+5,r.y0+6),0xff140f18);
            c.fill(Rect::new(a,r.y0+2,a+4,r.y0+5),WHITE);
        }
    }
}

// Slide the two solid door panels apart over the recessed muzzle. Draw after
// cracks and regardless of the effects preference. Port stays open at lock.
pub fn port(c:&mut Canvas,r:Rect,charge:Option<f32>,open:f32) {
    let x=(r.x0+r.x1)/2;
    let y=r.y1-8;
    let p=charge.unwrap_or(0.);
    let gap=charge.map_or(open,|p|(p*1.8).min(1.));
    let dx=(gap*11.).round() as i32;
    c.round_rect(Rect::new(x-13,y-9,x+13,y+8),4.,0xff080507);
    c.circle(x as f32,y as f32,8.,0xff952322);
    c.circle(x as f32,y as f32,6.,mix(0xffd61623,0xffff5634,p));
    c.circle(x as f32,y as f32,1.5+p*3.5,WHITE);
    for side in [-1,1] {
        let a=x+side*(dx+5);
        c.round_rect(Rect::new(a-6,y-8,a+6,y+8),2.,0xff17131a);
        c.gradient(Rect::new(a-5,y-7,a+5,y+6),0xffbba68a,0xff413236);
        for j in [-3,1,5] { line(c,a-4,y+j,a+4,y+j,2.,0xff282028); }
        line(c,a-side*5,y-6,a-side*5,y+6,2.,0xffff382c);
    }
    if charge.is_none() {return;}
    let d=3.+p*4.;
    c.triangle([[x as f32-d,r.y1 as f32],[x as f32+d,r.y1 as f32],
        [x as f32,r.y1 as f32+d]],0xffff3838);
}
