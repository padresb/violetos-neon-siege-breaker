//! Reactor Cell artwork. Cache each finish at both native sizes so a falling
//! cell only needs a clipped sprite copy and a small animated indicator.
use crate::art::{cell_info, INK, WHITE};
use crate::engine::CELL_CODES;
use std::sync::OnceLock;
use violet::{mix, Canvas, Color, Fonts, Rect};

pub const FIELD: (i32,i32) = (46,40);
const GUIDE: (i32,i32) = (76,66);

pub fn draw(c:&mut Canvas, fonts:&Fonts, code:char, x:i32, y:i32, time:Option<f32>) {
    static CACHE: [OnceLock<Vec<u8>>; 2*CELL_CODES.len()] = [const { OnceLock::new() }; 2*CELL_CODES.len()];
    let Some(slot)=CELL_CODES.iter().position(|&b| char::from(b)==code) else {return};
    let (w,h)=if time.is_some(){FIELD}else{GUIDE};
    let col=cell_info(code).0;
    let pixels=CACHE[2*slot+usize::from(time.is_none())].get_or_init(|| {
        let mut sprite=Canvas::new(w as usize,h as usize);
        for j in 0..h {
            for i in 0..w {
                let u=(2*i+1-w) as f32/w as f32;
                let v=(2*j+1-h) as f32/h as f32;
                // Four subpixels soften seams and vent slots at phone scale.
                let dx=0.5/w as f32;
                let dy=0.5/h as f32;
                let row=|v| mix(finish(u-dx,v,col),finish(u+dx,v,col),0.5);
                if side_radius(u,v)<=1. {
                    sprite.px[(j*w+i) as usize]=mix(row(v-dy),row(v+dy),0.5);
                } else {
                    sprite.px[(j*w+i) as usize]=0;
                }
            }
        }
        let size=match code {'W'=>0.50, 'M'=>0.53, 'X'=>0.58, _=>0.62};
        let face=fonts.bold(h as f32*size);
        let text=code.to_string();
        let baseline=h/2+(h as f32*size*0.36).round() as i32;
        face.centered(&mut sprite,&text,0,w,baseline+1,INK);
        face.centered(&mut sprite,&text,0,w,baseline,WHITE);
        if w==GUIDE.0 {
            face.centered(&mut sprite,&text,1,w+1,baseline,WHITE);
        }
        sprite.px.iter().flat_map(|p|p.to_le_bytes()).collect()
    });
    crate::hybrid::sprite(c,pixels,w,Rect::new(x-w/2,y-h/2,x+w/2,y+h/2));
    if let Some(t)=time {
        let power=0.5+0.5*(t*4.+slot as f32).sin();
        for offset in [-4,0,4] {
            c.blend(x+offset,y-17,WHITE,power*0.72);
        }
    }
}

fn side_radius(x:f32,y:f32)->f32 { (x.abs()+0.5*y.abs()).max(y.abs()) }

// Distance to the closest of six beveled faces in normalized coordinates.
// The top and two lower flanks have recessed luminous cooling vents.
fn finish(x:f32,y:f32,col:Color)->Color {
    let side=x.abs()+0.5*y.abs();
    let r=side_radius(x,y);
    if r>1. {return 0;}
    let light=(-0.62*y-0.36*x+0.48).clamp(0.,1.);
    let grain=(((x*1717.+y*4711.).sin()*548.3).fract()).abs();
    let steel=mix(0xff192334,0xffafbed0,light*0.77+grain*0.22);
    let rim=mix(steel,col,0.32);
    if r>0.95 {return rim;}
    if r<0.61 {
        // Keep the center dark enough to read the white glyph in motion.
        let intensity=0.32+0.60*(r/0.61).powi(3)+0.08*grain;
        return mix(0xff03091b,col,intensity);
    }
    if r<0.66 {return mix(col,WHITE,0.24*light);}
    if r<0.72 {return 0xff080e19;}
    let flat=y.abs()>=side;
    let vent=if flat {y<0.} else {y>0.};
    let along=if flat {x} else {(y-0.5*r)*1.5};
    if vent && (0.756..0.922).contains(&r) {
        let a=(along+(r-0.84)*0.24).abs();
        let dist=a.min((a-0.165).abs());
        if dist<0.048 {return col;}
        if dist<0.08 {return INK;}
    }
    if !vent && (along.abs()-0.255).powi(2)+(r-0.835).powi(2)<0.005 {
        return if r<0.81 {0xff9ba8b4} else {0xff060913};
    }
    if (side-y.abs()).abs()<0.042 {return INK;}
    if r<0.76 {return mix(steel,INK,0.55);}
    if vent {mix(rim,col,0.14)} else {mix(steel,INK,0.36)}
}
