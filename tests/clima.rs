//! A cena do menu percebe chuva e polícia sem pesar: lê pouco, e só com o menu aberto.

mod falso;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use falso::*;
use maresia::draw::{Loose, Painter};
use maresia::game::{id, joaat};
use maresia::menu::*;

fn reads(r: &Run) -> usize {
    r.api.calls.borrow().iter().filter(|c| c.0 == id::NEXT_WEATHER).count()
}

/// Um jogo com o clima e as estrelas que o teste quiser.
fn game() -> (Run, Rc<Cell<&'static str>>, Rc<Cell<u64>>) {
    let r = Run::new();
    let (sky, stars) = (Rc::new(Cell::new("am_clear")), Rc::new(Cell::new(0)));
    let (a, b) = (Rc::clone(&sky), Rc::clone(&stars));
    *r.api.extra.borrow_mut() = Some(Box::new(move |_, native, _| match native {
        id::NEXT_WEATHER => Some([u64::from(joaat(a.get())), 0]),
        id::WANTED => Some([b.get(), 0]),
        _ => None,
    }));
    (r, sky, stars)
}

#[test]
fn reads_only_with_the_menu_open_and_rarely() {
    let (mut r, sky, stars) = game();
    (sky.set("am_heavyrain_su"), stars.set(3));
    r.ticks(300);
    assert_eq!((reads(&r), r.engine.hud.rain, r.engine.hud.chase), (0, 0.0, false));
    r.engine.senses.open = true;
    r.ticks(1);
    assert_eq!((reads(&r), r.engine.hud.rain, r.engine.hud.chase), (1, 1.0, true));
    r.ticks(59);
    assert_eq!(reads(&r), 2);
    (sky.set("am_drizzle"), stars.set(0));
    r.ticks(30);
    assert_eq!((r.engine.hud.rain, r.engine.hud.chase), (0.4, false));
    r.engine.senses.open = false;
    let before = reads(&r);
    r.ticks(300);
    assert_eq!(reads(&r), before);
}

#[test]
fn missing_functions_mean_a_calm_scene() {
    let (mut r, sky, stars) = game();
    (sky.set("am_rain"), stars.set(2));
    r.engine.senses.open = true;
    r.ticks(1);
    assert!(r.engine.hud.chase);
    r.api.missing.set(true);
    r.ticks(30);
    assert_eq!((r.engine.hud.rain, r.engine.hud.chase), (0.0, false));
    // Número sem sentido também não acende a polícia.
    r.api.missing.set(false);
    stars.set(0xFFFF_FFFF);
    r.ticks(30);
    assert!(!r.engine.hud.chase);
}

/// Pinta e, com `MARESIA_PREVIEW`, guarda.
fn paint(name: &str, theme: usize, hud: Hud) -> Vec<[u8; 4]> {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    let mut m = Menu::default();
    m.choices[Choice::Theme as usize] = theme;
    (m.open, m.hud) = (true, hud);
    let mut last = None;
    for s in 0..500 {
        last = canvas.render((1920, 1080), |o| painter.paint(o, m.view(), &m.hud, m.look(), Loose::default(), true, t + Duration::from_secs(s)));
        if s > 9 && !painter.busy() { break }
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = last.unwrap();
    if let Ok(dir) = std::env::var("MARESIA_PREVIEW") {
        let mut out = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", f.size.0, f.size.1).into_bytes();
        out.extend(f.pixels.iter().flatten());
        std::fs::write(format!("{dir}/{name}.pam"), out).unwrap();
    }
    f.pixels
}

#[test]
fn the_scene_changes_with_the_game() {
    let day = Hud { hour: Some(14), ..Hud::default() };
    let calm = paint("clima-dia", 1, day);
    for (name, hud) in [
        ("clima-chuva", Hud { rain: 1.0, ..day }),
        ("clima-policia", Hud { chase: true, ..day }),
        ("clima-noite", Hud { hour: Some(23), ..day }),
        ("clima-tarde", Hud { hour: Some(18), ..day }),
    ] {
        assert!(paint(name, 1, hud) != calm, "{name}");
    }
    paint("clima-natal-policia", 9, Hud { chase: true, rain: 1.0, ..day });
}
