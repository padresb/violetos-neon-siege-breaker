use super::*;

#[test]
fn idle_wall_matches_full_paint_and_preserves_buttons() {
    let mut ui=Session::new();
    let mut live=Canvas::new(720,1600);
    let mut reference=Canvas::new(720,1600);
    let mut view=Renderer::new();
    let mut full=Renderer::new();
    for saved in [false,true] {
        ui.active=saved;
        ui.game.score=4578;
        view.menu_time=0.;
        assert_eq!(view.draw_frame(&mut live,&mut ui),None);
        assert_eq!(view.idle_interval(),Duration::from_millis(40));
        let buttons=ui.buttons.clone();
        for t in [0.04,0.3,0.55,0.76,1.0,1.22,assembly::SETTLED,2.,5.7,1199.8] {
            view.menu_time=t;
            full.menu_time=t;
            assert_eq!(view.draw_frame(&mut live,&mut ui),Some(assembly::WALL));
            assert_eq!(ui.buttons,buttons);
            full.draw(&mut reference,&mut ui);
            assert!(live.px[..]==reference.px[..],"wall mismatch at {t}s, saved={saved}");
        }
        assert_eq!(view.idle_interval(),Duration::from_millis(80));
    }
}

#[test]
fn idle_wall_invalidates_on_static_changes_and_navigation() {
    let mut ui=Session::new();
    let mut view=Renderer::new();
    let mut c=Canvas::new(720,1600);
    view.draw(&mut c,&mut ui);
    // Mark the two pixels just outside the animation. A full background copy
    // (even if only a smaller area is presented) would erase both marks.
    let above=assembly::WALL.y0 as usize*c.w-1;
    let below=assembly::WALL.y1 as usize*c.w;
    c.px[above]=0;
    c.px[below]=0;
    assert_eq!(view.draw_frame(&mut c,&mut ui),Some(assembly::WALL));
    assert_eq!((c.px[above],c.px[below]),(0,0));
    ui.stats.scores[0]=48502;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    assert!(c.px[above]!=0 && c.px[below]!=0);
    ui.active=true;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.game.wave+=1;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.error=true;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.error=false;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.buttons.clear();
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    assert!(!ui.buttons.is_empty());
    view.trim();
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    let mut replacement=Canvas::new(720,1600);
    assert_eq!(view.draw_frame(&mut replacement,&mut ui),None);
    assert!(c.px[..]==replacement.px[..]);
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.page=Settings;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.page=Home;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.effects=false;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    ui.effects=true;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    view.departure=Some(0.1);
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
    assert!(ui.buttons.is_empty());
    view.departure=None;
    assert_eq!(view.draw_frame(&mut c,&mut ui),None);
}

#[test]
fn every_reactor_cell_fits_the_guide_and_pickup_banner() {
    let fonts=Fonts::faceplate();
    let mut names=std::collections::BTreeSet::new();
    for &code in crate::engine::CELL_CODES {
        let (_,name,hint)=cell_info(code as char);
        assert!(names.insert(name));
        assert!(fonts.medium(31.).width(name)<=515,"{name}");
        assert!(fonts.medium(25.).width(hint)<=515,"{hint}");
        assert!(fonts.medium(31.).width(&name.to_uppercase())<=640,"{name}");
    }
}
