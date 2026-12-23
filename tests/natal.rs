//! O tema de Natal: quando entra, quando sai e quando não mexe.

use std::time::{Duration, Instant, UNIX_EPOCH};

use maresia::draw::{Loose, Painter};
use maresia::menu::*;
use maresia::natal::{THEME, today};

const DECEMBER: (i64, u32) = (2026, 12);
const JANUARY: (i64, u32) = (2027, 1);

fn theme(m: &Menu) -> usize { m.pick(Choice::Theme) }
fn loaded(text: &str) -> Menu {
    let mut m = Menu::default();
    m.load_prefs(text);
    m
}
/// O menu parado na linha das cores.
fn at_colours(m: &mut Menu) {
    m.open = true;
    let row = |p: Page, f: &dyn Fn(&Kind) -> bool| p.items().iter().position(|i| f(&i.kind)).unwrap();
    for _ in 0..row(Page::Root, &|k| matches!(k, Kind::Link(Page::Look))) { m.nav(Nav::Down) }
    m.nav(Nav::Enter);
    for _ in 0..row(Page::Look, &|k| matches!(k, Kind::Choice(Choice::Theme))) { m.nav(Nav::Down) }
}

#[test]
fn the_calendar_is_right() {
    let day = |d: u64, s: u64| today(UNIX_EPOCH + Duration::from_secs(d * 86_400 + s));
    assert_eq!(day(0, 0), (1970, 1));
    // 29/2/2024, 1/3/2024, 30/11/2026 23:59:59, 1/12/2026, 31/12/2026 23:59:59, 1/1/2027.
    assert_eq!((day(19_782, 0), day(19_783, 0)), ((2024, 2), (2024, 3)));
    assert_eq!((day(20_787, 86_399), day(20_788, 0)), ((2026, 11), (2026, 12)));
    assert_eq!((day(20_818, 86_399), day(20_819, 0)), ((2026, 12), (2027, 1)));
}

#[test]
fn comes_in_december_and_leaves_in_january() {
    let mut m = Menu::default();
    m.christmas((2026, 11), true);
    assert_eq!((theme(&m), m.toasts().len()), (0, 0));
    m.christmas(DECEMBER, true);
    assert_eq!(theme(&m), THEME);
    // Fechar e abrir o jogo não transforma o Natal automático em escolha.
    let mut m = loaded(&m.prefs());
    m.christmas(DECEMBER, false);
    assert_eq!(theme(&m), THEME);
    m.christmas(JANUARY, true);
    assert_eq!(theme(&m), 0);
    let mut m = loaded(&m.prefs());
    m.christmas(JANUARY, true);
    assert_eq!(theme(&m), 0);
}

#[test]
fn tells_once_and_only_when_it_can_be_seen() {
    let mut m = Menu::default();
    m.christmas(DECEMBER, false);
    m.open = true;
    m.christmas(DECEMBER, true);
    m.open = false;
    assert!(m.toasts().is_empty());
    m.greet();
    m.christmas(DECEMBER, true);
    assert!(m.toasts().is_empty());
    let mut m = Menu::default();
    m.christmas(DECEMBER, true);
    assert!(m.toasts()[0].text.starts_with("Cores de Natal"));
    let mut m = loaded(&m.prefs());
    m.christmas(DECEMBER, true);
    assert!(m.toasts().is_empty());
    assert!(maresia::idioma::english("Cores de Natal até o fim do mês. Mude em Aparência > Cores").is_some());
}

#[test]
fn a_saved_colour_is_never_touched() {
    // O arquivo das versões antigas sempre traz a cor, mesmo a primeira.
    for saved in 0..Choice::Theme.labels().len() {
        let mut m = loaded(&format!("God = 1\nTheme = {saved}\n"));
        for date in [DECEMBER, JANUARY, (2027, 12)] {
            m.christmas(date, true);
            assert_eq!((theme(&m), m.toasts().len()), (saved, 0));
            m = loaded(&m.prefs());
        }
    }
}

#[test]
fn a_choice_made_in_december_is_forever() {
    // Uma para o lado; a volta inteira até o próprio Natal; A, que passa para a próxima.
    for (steps, enter, want) in [(1, false, 0), (Choice::Theme.labels().len(), false, THEME), (0, true, 0)] {
        let mut m = Menu::default();
        m.christmas(DECEMBER, true);
        at_colours(&mut m);
        for _ in 0..steps { m.nav(Nav::Right) }
        if enter { m.nav(Nav::Enter) }
        for date in [DECEMBER, JANUARY, (2027, 6), (2027, 12)] {
            m.christmas(date, true);
            assert_eq!(theme(&m), want);
            m = loaded(&m.prefs());
        }
    }
}

#[test]
fn turning_everything_off_keeps_christmas_automatic() {
    let mut m = Menu::default();
    m.christmas(DECEMBER, true);
    m.all_off();
    assert_eq!(theme(&m), THEME);
    m.christmas(JANUARY, true);
    assert_eq!(theme(&m), 0);
}

/// O menu aberto num tema, quadro a quadro, sem ninguém mexer.
fn frames(theme: usize, calm: bool, size: (u32, u32), mut each: impl FnMut(&mut pengvin_canvas::ModCanvas, &mut dyn FnMut(&pengvin_mod::overlay::Overlay))) {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    let mut m = Menu::default();
    m.choices[Choice::Theme as usize] = theme;
    m.choices[Choice::Motion as usize] = usize::from(calm);
    m.open = true;
    let mut ms = 0;
    let mut show = |o: &pengvin_mod::overlay::Overlay| {
        ms += 42;
        painter.paint(o, m.view(), &m.hud, m.look(), Loose::default(), true, t + Duration::from_millis(ms));
    };
    for _ in 0..60 {
        canvas.collect(size, &mut show);
        std::thread::sleep(Duration::from_millis(15));
    }
    for _ in 0..400 { each(&mut canvas, &mut show) }
}

#[test]
fn reduced_animations_keep_the_scene_still() {
    for (calm, still) in [(true, true), (false, false)] {
        let (mut seen, mut n) = (Vec::new(), 0);
        frames(THEME, calm, (1280, 720), |c, show| {
            n += 1;
            if n == 1 || n == 40 {
                seen.push(c.render((1280, 720), &mut *show).unwrap().pixels);
            } else if n < 40 {
                c.collect((1280, 720), &mut *show);
            }
        });
        assert_eq!(seen[0] == seen[1], still, "reduzidas: {calm}");
    }
}

/// `cargo test --release --test natal -- --ignored --nocapture`
#[test]
#[ignore = "só mede"]
fn cost_per_frame() {
    for size in [(1920, 1080), (3840, 2160)] {
        for theme in 0..=THEME {
            let mut all = Vec::new();
            frames(theme, false, size, |c, show| {
                let from = Instant::now();
                c.collect(size, &mut *show);
                all.push(from.elapsed().as_nanos() / 100);
            });
            all.sort_unstable();
            println!("{size:?} {}: {} us no meio, {} us em 99%", Choice::Theme.labels()[theme], all[200] as f32 / 10.0, all[396] as f32 / 10.0);
        }
    }
}
