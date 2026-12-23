//! Navegação, controle e desenho, sem o jogo.

use std::sync::Arc;
use std::time::{Duration, Instant};

use maresia::PadState;
use maresia::draw::{Loose, Painter};
use maresia::icones::{self};
use maresia::menu::*;
use pengvin_mod::input::*;

fn at(path: &[usize]) -> Menu {
    let mut m = Menu::default();
    m.open = true;
    for (i, &n) in path.iter().enumerate() {
        // As categorias são contadas a partir de Dinheiro: Favoritos e Destaques vêm antes.
        for _ in 0..n + 2 * usize::from(i == 0) { m.nav(Nav::Down) }
        if i + 1 < path.len() { m.nav(Nav::Enter) }
    }
    m
}

#[test]
fn navigation_wraps_scrolls_and_backs_out() {
    let mut m = at(&[4, 1, 0]);
    assert_eq!(m.view().unwrap().title, "Armas > Pegar arma");
    m.nav(Nav::Up);
    let v = m.view().unwrap();
    assert_eq!((v.selected, v.top), (v.total - 1, v.total - VISIBLE));
    m.nav(Nav::Back);
    assert_eq!(m.view().unwrap().title, "Armas");
    m.nav(Nav::Back);
    m.nav(Nav::Back);
    assert!(!m.open && m.view().is_none());
}

#[test]
fn sides_change_switches_and_choices() {
    let mut m = at(&[1, 0]);
    m.nav(Nav::Right);
    assert!(m.on(Toggle::God));
    m.nav(Nav::Left);
    assert!(!m.on(Toggle::God));
    for _ in 0..10 { m.nav(Nav::Down) }
    m.nav(Nav::Left);
    assert_eq!(m.pick(Choice::Jump), 4);
}

#[test]
fn pad_opens_navigates_and_never_leaks_its_buttons() {
    let (mut p, mut m, t) = (PadState::default(), Menu::default(), Instant::now());
    assert_eq!(p.poll(0, PAD_DPAD_RIGHT, t, &mut m), 0, "fechado, o jogo recebe tudo");
    p.poll(0, PAD_RIGHT_SHOULDER, t, &mut m);
    let mask = p.poll(0, PAD_RIGHT_SHOULDER | PAD_DPAD_RIGHT, t, &mut m);
    assert!(m.open && mask & PAD_DPAD_RIGHT != 0);
    p.poll(0, 0, t, &mut m);
    p.poll(0, PAD_DPAD_DOWN, t, &mut m);
    p.poll(0, PAD_DPAD_DOWN, t + Duration::from_millis(100), &mut m);
    assert_eq!(m.view().unwrap().selected, 1);
    p.poll(0, PAD_DPAD_DOWN, t + Duration::from_millis(401), &mut m);
    assert_eq!(m.view().unwrap().selected, 2);
    p.poll(0, 0, t, &mut m);
    let mask = p.poll(0, PAD_B, t, &mut m);
    assert!(!m.open && mask & PAD_B != 0);
    assert_eq!(p.poll(0, PAD_B, t, &mut m), PAD_B, "o B que fechou não chega ao jogo");
    p.poll(0, 0, t, &mut m);
    assert_eq!(p.poll(0, PAD_B, t, &mut m), 0);
}

fn save(name: &str, shot: &Shot) {
    let Ok(dir) = std::env::var("MARESIA_PREVIEW") else { return };
    let ((x, y), (w, h)) = (shot.origin, shot.size);
    let mut out = format!("P7\n# {x} {y}\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
    out.extend(shot.pixels.iter().flatten());
    std::fs::write(format!("{dir}/{name}.pam"), out).unwrap();
}

struct Shot {
    origin: (u32, u32),
    size: (u32, u32),
    pixels: Vec<[u8; 4]>,
}

/// Desenha um quadro já parado: o segundo sai um bom tempo depois do primeiro.
fn still(size: (u32, u32), menu: &Menu, loose: impl Fn() -> Loose, pad: bool) -> Shot {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    // O brilho da última escolha usa o relógio de verdade.
    std::thread::sleep(Duration::from_millis(300));
    let mut last = None;
    for s in 0..500 {
        last = canvas.render(size, |o| {
            painter.paint(o, menu.view(), &menu.hud, menu.look(), loose(), pad, t + Duration::from_secs(s));
        });
        if s > 2 && !painter.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = last.unwrap();
    Shot { origin: f.origin, size: f.size, pixels: f.pixels }
}

fn shots() -> Vec<(&'static str, Menu)> {
    let hud = Hud { speed: Some(38.0), at: Some([-1520.0, 804.0, 12.0]), clock: Some((14, 5)), hour: Some(14), ..Hud::default() };
    let mut player = at(&[1, 4]);
    player.toggles[Toggle::God as usize] = true;
    player.toggles[Toggle::Fly as usize] = true;
    player.choices[Choice::Jump as usize] = 3;
    let mut root = at(&[0]);
    root.toggles = player.toggles;
    root.hud = hud;
    let mut jump = at(&[1, 10]);
    jump.choices[Choice::Jump as usize] = 3;
    jump.toggles = player.toggles;
    let mut cars = at(&[5, 0, 0, 12]);
    cars.say("Granforma Zorrusso na área".into());
    cars.choices[Choice::Theme as usize] = 1;
    let mut money = at(&[0, 1]);
    money.choices[Choice::Theme as usize] = 2;
    let mut places = at(&[7, 7, 1, 0]);
    places.choices[Choice::Theme as usize] = 3;
    let mut big = at(&[1, 5]);
    big.choices[Choice::Size as usize] = 1;
    let mut small = at(&[4]);
    small.choices[Choice::Size as usize] = 2;
    small.choices[Choice::Side as usize] = 1;
    let paint = Page::Cars.items().iter().position(|i| matches!(i.kind, Kind::Link(Page::Paint))).unwrap();
    let mut ink = at(&[5, paint, 2]);
    ink.choices[Choice::Theme as usize] = 4;
    ink.hud.hour = Some(22);
    // As páginas da pessoa.
    let mut mine = at(&[5, 0, 0]);
    (0..3).for_each(|_| { mine.favorite(); mine.nav(Nav::Down) });
    for _ in 0..3 { mine.nav(Nav::Back) }
    mine.open = true;
    mine.nav(Nav::PrevTab);
    for _ in 0..11 { if mine.view().unwrap().tab != 0 { mine.nav(Nav::PrevTab) } }
    mine.nav(Nav::Enter);
    let mut find = at(&[1]);
    find.extra();
    "carro".chars().for_each(|c| { find.write(c); });
    find.held(Nav::Up, Duration::ZERO);
    find.nav(Nav::Up);
    vec![("favoritos", mine), ("busca", find), ("raiz", root), ("jogador", player), ("pulo", jump), ("dinheiro", money), ("carros", cars), ("lugares", places), ("grande", big), ("pequeno", small), ("tinta", ink)]
}

#[test]
fn draws_every_size_and_saves_previews() {
    // Uma thread por tela: em fila, isto leva perto de um minuto.
    std::thread::scope(|s| {
        for (name, menu) in shots() {
            s.spawn(move || {
                for size in [(1280, 720), (1280, 800), (1920, 1080), (2560, 1440), (3840, 2160)] {
                    let frame = still(size, &menu, Loose::default, name != "dinheiro" && name != "grande");
                    assert!(frame.origin.0 + frame.size.0 <= size.0 && frame.origin.1 + frame.size.1 <= size.1);
                    if size.1 != 2160 || name == "raiz" {
                        save(&format!("{name}-{}", size.1), &frame);
                    }
                }
            });
        }
    });
    let toast = |text: &str| {
        let (icon, mood) = icones::of_message(text);
        Toast { text: text.into(), icon, mood, age: 1.0, length: 3.0 }
    };
    let three = || Loose {
        toasts: vec![toast("Carteira: $20.000"), toast("Criando Pegassi Vitello..."), toast("Não achei chão lá; te trouxe de volta")],
        ..Loose::default()
    };
    let frame = still((1920, 1080), &Menu::default(), three, true);
    save("aviso-1080", &frame);
    for (name, theme, unit) in [("mostrador", 0, 0), ("mostrador-mph", 7, 1)] {
        let mut m = Menu::default();
        (m.choices[Choice::Theme as usize], m.choices[Choice::Unit as usize]) = (theme, unit);
        m.hud = Hud { speed: Some(54.0), gear: Some(4), rpm: Some(0.72), ..Hud::default() };
        save(name, &still((1920, 1080), &m, Loose::default, true));
        // Carro mal e nitro queimando mudam o mostrador; carro inteiro e nitro parado, não.
        let shot = |m: &Menu| still((1920, 1080), m, Loose::default, true).pixels;
        let plain = shot(&m);
        (m.hud.health, m.hud.nitro) = (Some(0.9), Some(false));
        assert!(shot(&m) == plain);
        (m.hud.health, m.hud.nitro) = (Some(0.2), Some(true));
        assert!(shot(&m) != plain);
        save(&format!("{name}-aviso"), &still((1920, 1080), &m, Loose::default, true));
    }
}

/// Um painel por tema, na página que mostra de tudo.
#[test]
fn every_theme_previews() {
    std::thread::scope(|s| {
        for theme in 0..Choice::Theme.labels().len() {
            s.spawn(move || {
                let mut menu = at(&[1, 5]);
                menu.toggles[Toggle::God as usize] = true;
                menu.toggles[Toggle::Regen as usize] = true;
                menu.choices[Choice::Jump as usize] = 3;
                menu.choices[Choice::Theme as usize] = theme;
                menu.hud = Hud { speed: Some(38.0), hour: Some(7), ..Hud::default() };
                save(&format!("tema{theme}"), &still((1920, 1080), &menu, Loose::default, true));
            });
        }
    });
}

/// Toda categoria, do começo ao fim da lista, para conferir os ícones.
#[test]
fn every_page_previews() {
    if std::env::var_os("MARESIA_PREVIEW").is_none() { return }
    let tabs = Page::Root.items();
    for (i, item) in tabs.iter().enumerate() {
        let Kind::Link(page) = item.kind else { continue };
        let Some(i) = i.checked_sub(2) else { continue };
        for (part, down) in [("a", 0), ("b", page.items().len() - 1)] {
            if part == "a" || page.items().len() > VISIBLE {
                save(&format!("pagina{i}{part}"), &still((1920, 1080), &at(&[i, down]), Loose::default, true));
            }
        }
    }
    save("pagina-mais", &still((1920, 1080), &at(&[9, 9, 0]), Loose::default, true));
    save("pagina-dirigir", &still((1920, 1080), &at(&[5, 3, 0]), Loose::default, true));
    save("pagina-clima", &still((1920, 1080), &at(&[8, 4, 1]), Loose::default, true));
    save("pagina-pegar", &still((1920, 1080), &at(&[4, 0, 1]), Loose::default, true));
    save("pagina-criar", &still((1920, 1080), &at(&[5, 0, 15]), Loose::default, true));
}

/// As novidades ficam a dois toques: Destaques e a linha.
#[test]
fn the_news_is_two_presses_away() {
    let rows = Page::Highlights.items();
    for want in ["Cenas prontas", "Diretor de cinema", "Perseguição viva", "Fuga com nota", "Corrida contra você", "Desafio do dia", "Dublê: tentar de novo", "Rever a batida"] {
        assert!(rows.iter().any(|i| i.label == want), "{want}");
    }
    let at = Page::Root.items().iter().position(|i| matches!(i.kind, Kind::Link(Page::Highlights)));
    assert_eq!(at, Some(1));
    assert!(rows.len() <= VISIBLE);
}

/// Uma página de cada tipo, com o caminho até ela.
fn one_of_each() -> Vec<(Page, Vec<&'static str>)> {
    let mut pages = vec![(Page::Root, Vec::new())];
    let mut at = 0;
    while at < pages.len() {
        let (page, path) = pages[at].clone();
        for item in page.items() {
            if let Kind::Link(p) = item.kind
                && !pages.iter().any(|k| std::mem::discriminant(&k.0) == std::mem::discriminant(&p))
            {
                pages.push((p, [path.as_slice(), &[item.label]].concat()));
            }
        }
        at += 1;
    }
    pages
}

/// Rótulos, valores e ajudas cabem inteiros, nos dois idiomas. Nomes próprios das listas ficam de fora.
#[test]
fn nothing_is_cut_short() {
    use maresia::tinta::{Face, Kit};
    let kit = Kit::default();
    let mut long = Vec::new();
    for lang in [maresia::idioma::Lang::Portuguese, maresia::idioma::Lang::English] {
        for (page, _) in one_of_each() {
            for item in page.items() {
                let (label, help) = (lang.text(item.label), lang.text(item.help));
                // A linha tem 422 de ponta a ponta, já sem o ícone.
                let value = match item.kind {
                    Kind::Choice(c) => c.labels().iter().map(|l| kit.width(Face::Semi, 16.0, lang.text(l), 0.0)).fold(64.0, f32::max) + 46.0,
                    Kind::Toggle(_) => 46.0,
                    _ => 30.0,
                };
                if kit.width(Face::Semi, 17.5, label, 0.0) + value + 18.0 > 422.0 { long.push(label.to_owned()) }
                if kit.wrap(Face::Medium, 15.5, help, 472.0).last().is_some_and(|l| l.ends_with('…')) { long.push(help.to_owned()) }
            }
        }
    }
    assert!((4..=6).contains(&maresia::cartoes::NEWS.len()), "o cartão de novidades é curto");
    for (_, text) in maresia::cartoes::NEWS {
        for lang in [maresia::idioma::Lang::Portuguese, maresia::idioma::Lang::English] {
            if kit.width(Face::Medium, 16.0, lang.text(text), 0.0) > 474.0 { long.push(text.to_owned()) }
        }
    }
    assert!(long.is_empty(), "{long:#?}");
}

/// Todas as páginas, nos dois idiomas, do começo ao fim da lista, para olhar.
#[test]
fn whole_menu_previews() {
    if std::env::var_os("MARESIA_PREVIEW").is_none() { return }
    let all = one_of_each();
    std::thread::scope(|s| {
        for part in all.chunks(all.len().div_ceil(8)) {
            s.spawn(move || for (page, path) in part {
                for lang in [0, 1] {
                    let mut m = Menu::default();
                    m.open = true;
                    m.choices[Choice::Language as usize] = lang;
                    for label in path {
                        let want = m.lang().text(label);
                        for _ in 0..40 {
                            let v = m.view().unwrap();
                            if v.rows[v.selected - v.top].label == want { break }
                            m.nav(Nav::Down);
                        }
                        m.nav(Nav::Enter);
                    }
                    let name: String = format!("{page:?}").chars().take_while(|c| c.is_alphanumeric()).collect();
                    save(&format!("tudo-{name}-{lang}a"), &still((1920, 1080), &m, Loose::default, true));
                    if m.view().unwrap().total > VISIBLE {
                        m.nav(Nav::Up);
                        save(&format!("tudo-{name}-{lang}b"), &still((1920, 1080), &m, Loose::default, true));
                    }
                }
            });
        }
    });
}

/// Meio da troca de página, da rolagem e do interruptor, para olhar.
#[test]
fn in_between_previews() {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    let mut menu = at(&[1, 11]);
    let mut ms = 0;
    let mut show = |menu: &Menu, step: u64| {
        ms += step;
        let f = canvas.render((1920, 1080), |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_millis(ms)));
        // Fechado, não sai quadro nenhum.
        f.map_or(Shot { origin: (0, 0), size: (0, 0), pixels: Vec::new() }, |f| Shot { origin: f.origin, size: f.size, pixels: f.pixels })
    };
    std::thread::sleep(Duration::from_millis(300));
    show(&menu, 0);
    std::thread::sleep(Duration::from_millis(900));
    show(&menu, 1000);
    menu.nav(Nav::Down);
    show(&menu, 16);
    save("meio-rolagem", &show(&menu, 25));
    show(&menu, 1000);
    menu.nav(Nav::NextTab);
    show(&menu, 16);
    save("meio-pagina", &show(&menu, 40));
    // A abertura, quadro a quadro; o interruptor; e a luz que atravessa a linha.
    menu.open = false;
    for _ in 0..40 { show(&menu, 50); }
    menu.open = true;
    for i in 0..6 { save(&format!("meio-abrir{i}"), &show(&menu, 45)); }
    let mut menu = at(&[1, 0]);
    for _ in 0..4 { show(&menu, 500); }
    menu.nav(Nav::Right);
    show(&menu, 16);
    save("meio-liga", &show(&menu, 24));
    for i in 0..60 {
        let shot = show(&menu, 200);
        if i % 5 == 0 { save(&format!("meio-luz{:02}", i / 5), &shot); }
    }
}

/// Rótulo e valor compridos, linha sem ícone e transparência: nada pode passar da borda.
#[test]
fn long_texts_stay_inside() {
    let menu = at(&[1, 5]);
    let shot = |stretch: bool| {
        let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
        let mut last = None;
        for s in 0..500 {
            let mut v = menu.view().unwrap();
            v.pressed = f32::MAX;
            if stretch {
                v.title = "Teleporte > Uma região de nome comprido > Outra página de nome comprido demais da conta".into();
                for (i, r) in v.rows.iter_mut().enumerate() {
                    r.label = "Uma opção com um rótulo comprido demais para caber na linha";
                    if i % 3 == 0 { r.icon = None }
                    if i % 2 == 1 { r.value = Value::Choice { label: "Um valor também comprido demais da conta", changed: true, at: 3, of: 40 } }
                }
            }
            last = canvas.render((1280, 800), |o| painter.paint(o, Some(v), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_secs(s)));
            if s > 2 && !painter.busy() { break }
            std::thread::sleep(Duration::from_millis(10));
        }
        let f = last.unwrap();
        Shot { origin: f.origin, size: f.size, pixels: f.pixels }
    };
    let (long, plain) = (shot(true), shot(false));
    assert_eq!((long.origin, long.size), (plain.origin, plain.size));
    save("comprido-800", &long);
}

/// Com animações reduzidas, parado o desenho sai igual: é o que deixa o PengVIn reaproveitar o quadro.
/// Com a cena viva, o quadro só muda no compasso dela, e ela para sozinha. Fechado, some de vez.
#[test]
fn settles_and_disappears() {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    let mut menu = at(&[1, 0]);
    menu.choices[Choice::Motion as usize] = 1;
    std::thread::sleep(Duration::from_millis(300));
    let mut show = |menu: &Menu, ms: u64| {
        canvas.collect((1920, 1080), |o| {
            painter.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_millis(ms));
        })
    };
    for i in 0..60 {
        show(&menu, i * 16);
        std::thread::sleep(Duration::from_millis(5));
    }
    let rest = show(&menu, 1000).remember();
    assert!(show(&menu, 1016).paints_as(&rest));
    menu.choices[Choice::Motion as usize] = 0;
    show(&menu, 1017);
    let mut last = show(&menu, 2000).remember();
    let mut changes = 0;
    for i in 1..=125 {
        let list = show(&menu, 2000 + i * 8);
        changes += u32::from(!list.paints_as(&last));
        last = list.remember();
    }
    assert!((20..=26).contains(&changes), "um segundo da cena: {changes} quadros");
    for i in 0..60 { show(&menu, 3000 + i * 1000); }
    let rest = show(&menu, 70_000).remember();
    assert!(show(&menu, 70_500).paints_as(&rest), "sem ninguém mexer, a cena para");
    menu.nav(Nav::Down);
    assert!(!show(&menu, 70_516).paints_as(&rest), "o destaque começa a andar");
    menu.open = false;
    assert!(show(&menu, 70_532).area().is_some(), "some aos poucos");
    for i in 0..60 {
        show(&menu, 70_548 + i * 16);
    }
    assert!(show(&menu, 73_000).area().is_none());
}

/// No máximo três avisos; repetido só renova; e o cartão some quando o menu abre.
#[test]
fn notices_queue_and_the_welcome_goes_away() {
    let mut m = Menu::default();
    for text in ["um", "dois", "dois", "três", "Não quatro"] { m.notify(text.into(), 3.0) }
    let seen: Vec<_> = m.toasts().into_iter().map(|t| (t.text, t.mood)).collect();
    use icones::Mood::*;
    assert_eq!(seen, [("dois".into(), News), ("três".into(), News), ("Não quatro".into(), Trouble)]);
    m.greet();
    assert!(m.welcome().is_some());
    m.open = true;
    assert!(m.welcome().is_none() && m.toasts().is_empty());
    for lang in [0, 1] {
        let mut m = Menu::default();
        m.choices[Choice::Language as usize] = lang;
        let card = || Loose { welcome: Some(WELCOME_TIME * 0.5), lang: m.lang(), ..Loose::default() };
        save(&format!("boasvindas{lang}"), &still((1920, 1080), &m, card, true));
    }
}

/// Todo texto precisa existir na fonte.
#[test]
fn every_letter_is_in_the_font() {
    let painter = Painter::default();
    let mut pages = vec![Page::Root];
    let mut i = 0;
    while i < pages.len() {
        let mut texts = vec![pages[i].title()];
        for item in pages[i].items() {
            texts.extend([item.label, item.help]);
            if let Kind::Link(p) = item.kind { pages.push(p) }
        }
        for t in texts {
            assert!(painter.can_write(t), "{t}");
        }
        i += 1;
    }
}

#[test]
fn shoulder_taps_change_the_category() {
    let (mut p, mut m, t) = (PadState::default(), at(&[1, 3]), Instant::now());
    let ms = |n| t + Duration::from_millis(n);
    p.poll(0, PAD_RIGHT_SHOULDER, ms(0), &mut m);
    p.poll(0, 0, ms(90), &mut m);
    assert_eq!(m.view().unwrap().title, "Personagem");
    p.poll(0, PAD_LEFT_SHOULDER, ms(200), &mut m);
    p.poll(0, 0, ms(290), &mut m);
    p.poll(0, PAD_LEFT_SHOULDER, ms(300), &mut m);
    p.poll(0, 0, ms(390), &mut m);
    assert_eq!(m.view().unwrap().title, "Dinheiro");
    p.poll(0, PAD_LEFT_SHOULDER, ms(392), &mut m);
    p.poll(0, 0, ms(396), &mut m);
    assert_eq!(m.view().unwrap().title, "Destaques");
    p.poll(0, PAD_LEFT_SHOULDER, ms(397), &mut m);
    p.poll(0, 0, ms(399), &mut m);
    assert_eq!(m.view().unwrap().title, "Favoritos");
    // Para trás do primeiro cai em Aparência: "Desligar tudo" não é uma página.
    p.poll(0, PAD_LEFT_SHOULDER, ms(400), &mut m);
    p.poll(0, 0, ms(490), &mut m);
    assert_eq!(m.view().unwrap().title, "Aparência");
    // Segurar não troca, e fechar pelo atalho também não.
    p.poll(0, PAD_RIGHT_SHOULDER, ms(500), &mut m);
    p.poll(0, 0, ms(1500), &mut m);
    assert_eq!(m.view().unwrap().title, "Aparência");
    p.poll(0, PAD_RIGHT_SHOULDER, ms(1600), &mut m);
    p.poll(0, PAD_RIGHT_SHOULDER | PAD_DPAD_RIGHT, ms(1650), &mut m);
    p.poll(0, 0, ms(1700), &mut m);
    assert!(!m.open);
    m.open = true;
    assert_eq!(m.view().unwrap().title, "Aparência");
}

/// Qualquer ordem abre, e segurar não fica abrindo e fechando.
#[test]
fn every_pad_chord_opens_in_any_order() {
    let (rb, lb, right, view) = (PAD_RIGHT_SHOULDER, PAD_LEFT_SHOULDER, PAD_DPAD_RIGHT, PAD_VIEW);
    for (first, second) in [(rb, right), (right, rb), (lb, right), (right, lb), (rb, view), (view, rb)] {
        let (mut p, mut m, t) = (PadState::default(), Menu::default(), Instant::now());
        p.poll(0, first, t, &mut m);
        assert!(!m.open);
        p.poll(0, first | second, t, &mut m);
        assert!(m.open, "{first:#x} depois {second:#x}");
        let mask = p.poll(0, first | second, t + Duration::from_secs(1), &mut m);
        assert!(m.open);
        assert_eq!(mask & view, (first | second) & view, "o View que abriu não troca a câmera");
        p.poll(0, 0, t, &mut m);
        p.poll(0, first | second, t, &mut m);
        assert!(!m.open, "os dois no mesmo instante também valem");
    }
}

#[test]
fn preferences_come_back_and_chaos_does_not() {
    let mut m = Menu::default();
    m.toggles = [true; TOGGLES];
    m.choices[Choice::Theme as usize] = 2;
    m.choices[Choice::Jump as usize] = 3;
    m.choices[Choice::Speed as usize] = 3;
    let mut back = Menu::default();
    back.load_prefs(&m.prefs());
    assert!(back.on(Toggle::God) && back.on(Toggle::Remember));
    assert!(!back.on(Toggle::Fly) && !back.on(Toggle::BlackHole));
    assert_eq!((back.pick(Choice::Theme), back.pick(Choice::Jump), back.pick(Choice::Speed)), (2, 3, 0));
    m.toggles[Toggle::Remember as usize] = false;
    let mut back = Menu::default();
    back.load_prefs(&(m.prefs() + "Theme = 99\nlixo\nGod = x\n"));
    assert!(!back.on(Toggle::God));
    assert_eq!((back.pick(Choice::Theme), back.pick(Choice::Jump)), (2, 0));
}

/// Quanto o desenho custa ao jogo: `cargo test --release --test tela -- --ignored --nocapture tempos`.
#[test]
#[ignore = "só mede"]
fn tempos() {
    std::thread::sleep(Duration::from_millis(300));
    for size in [(1920, 1080), (3840, 2160)] {
        let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
        let mut menu = at(&[1, 0]);
        menu.hud.speed = Some(20.0);
        let mut show = |menu: &Menu, ms: u64| {
            let from = Instant::now();
            canvas.collect(size, |o| {
                painter.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_millis(ms));
            });
            from.elapsed().as_micros()
        };
        menu.open = false;
        let loading = show(&menu, 0);
        menu.open = true;
        let first = show(&menu, 8);
        std::thread::sleep(Duration::from_millis(600));
        let mut open: Vec<u128> = (1..60).map(|i| show(&menu, 8 + i * 16)).collect();
        let mut still: Vec<u128> = (0..500).map(|i| show(&menu, 2000 + i * 8)).collect();
        let mut moving = Vec::new();
        for i in 0..500 {
            if i % 10 == 0 { menu.nav(Nav::Down) }
            menu.hud.speed = Some(20.0 + i as f32 * 0.1);
            moving.push(show(&menu, 6000 + i * 8));
        }
        for v in [&mut open, &mut still, &mut moving] { v.sort_unstable() }
        let line = |v: &Vec<u128>| format!("{} us no meio, {} us no pior", v[v.len() / 2], v[v.len() - 1]);
        // No Windows, cada quadro que muda é pintado no processador, na thread da tela.
        let mut layer = pengvin_canvas::ModCanvas::default();
        let mut own = Painter::default();
        let mut cpu: Vec<u128> = (0..40).map(|i| {
            let from = Instant::now();
            layer.render(size, |o| own.paint(o, menu.view(), &Hud::default(), menu.look(), Loose::default(), true, t + Duration::from_millis(i * 42)));
            std::thread::sleep(Duration::from_millis(5));
            from.elapsed().as_micros() - 5000
        }).collect();
        cpu.sort_unstable();
        println!("pintura no processador: {} us no meio", cpu[20]);
        println!("{size:?}: carregando {loading} us; primeiro {first} us; abrindo {}; parado {}; andando {}", line(&open), line(&still), line(&moving));
    }
}

/// Todo texto fixo tem inglês; só nomes próprios ficam de fora.
#[test]
fn every_text_has_english() {
    let painter = Painter::default();
    let mut missing = Vec::new();
    let mut check = |t: &str| match maresia::idioma::english(t) {
        _ if t.is_empty() => {}
        Some(e) => assert!(painter.can_write(&e), "{e}"),
        None => missing.push(t.to_owned()),
    };
    let mut pages = vec![Page::Root];
    let mut i = 0;
    while i < pages.len() {
        if !matches!(pages[i], Page::Profile(_) | Page::Region(_)) { check(pages[i].title()) }
        for item in pages[i].items() {
            let name = matches!(item.kind, Kind::Run(Command::GiveWeapon(..) | Command::Spawn(_) | Command::SpawnVersion(_) | Command::Place(..) | Command::DriveSpot(..)) | Kind::Link(Page::Region(_)));
            if !name { check(item.label) }
            check(item.help);
            if let Kind::Link(p) = item.kind { pages.push(p) }
        }
        i += 1;
    }
    for c in Choice::ALL {
        let plain = |l: &&&str| l.chars().next().is_some_and(char::is_alphabetic) && *c != Choice::Language;
        c.labels().iter().filter(plain).for_each(|l| check(l));
    }
    maresia::cartoes::NEWS.iter().for_each(|n| check(n.1));
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn language_changes_at_once_and_is_remembered() {
    let mut m = at(&[10, 0]);
    m.say("Carteira: $20.000".into());
    m.nav(Nav::Right);
    let v = m.view().unwrap();
    assert_eq!((v.title.as_str(), v.status.as_deref()), ("Appearance", Some("Wallet: $20,000")));
    assert_eq!(v.rows[0].value, Value::Choice { label: "English", changed: true, at: 1, of: 2 });
    let mut back = Menu::default();
    back.load_prefs(&m.prefs());
    back.all_off();
    back.open = true;
    assert_eq!(back.view().unwrap().title, "Main menu");
    m.nav(Nav::Left);
    assert_eq!(m.view().unwrap().title, "Aparência");
}

#[test]
fn first_start_follows_the_system() {
    use maresia::idioma::Lang;
    let with = |all: &str, lang: &str| {
        let (all, lang) = (all.to_owned(), lang.to_owned());
        Lang::of_system(move |n| match n { "LC_ALL" => Some(all.clone()), "LANG" => Some(lang.clone()), _ => None })
    };
    assert_eq!(with("", "pt_BR.UTF-8"), Lang::Portuguese);
    assert_eq!(with("", "en_US.UTF-8"), Lang::English);
    assert_eq!(with("en_GB.UTF-8", "pt_BR.UTF-8"), Lang::English);
}

/// O menu inteiro em inglês, para olhar.
#[test]
fn english_previews() {
    for (name, mut menu) in shots() {
        menu.choices[Choice::Language as usize] = 1;
        save(&format!("en-{name}-1080"), &still((1920, 1080), &menu, Loose::default, true));
    }
    let mut look = at(&[10, 4]);
    look.choices[Choice::Glass as usize] = 2;
    look.choices[Choice::Theme as usize] = 5;
    look.choices[Choice::Language as usize] = 1;
    save("en-aparencia-1080", &still((1920, 1080), &look, Loose::default, true));
}

/// A foto aparece ao lado e some com o menu; sem foto, nada muda.
#[test]
fn the_photo_shows_beside_the_menu() {
    let folder = std::env::temp_dir().join(format!("maresia-album-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut menu = at(&[5, 0, 0, 0]);
    let car = menu.view().unwrap().car.unwrap();
    // Uma cena qualquer no lugar da foto.
    let (w, h) = (1382usize, 777usize);
    let sky = |x: usize, y: usize| -> [u8; 4] {
        let car = (300..1080).contains(&x) && (380..560).contains(&y);
        if car { [200, 40, 50, 255] } else if y < 430 { [120, 170, 220 - (y / 8) as u8, 255] } else { [110, 108, 104, 255] }
    };
    let px: Vec<u8> = (0..w * h).flat_map(|i| sky(i % w, i / w)).collect();
    std::fs::write(maresia::estudio::file(&folder, car), maresia::estudio::develop(&(w as u32, h as u32, px)).unwrap()).unwrap();
    let shot = |menu: &Menu, painter: &mut Painter| {
        let (mut canvas, t) = (pengvin_canvas::ModCanvas::default(), Instant::now());
        let mut last = None;
        for s in 0..200 {
            last = canvas.render((1920, 1080), |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_secs(s)));
            if s > 4 && !painter.busy() { break }
            std::thread::sleep(Duration::from_millis(10));
        }
        let f = last.unwrap();
        Shot { origin: f.origin, size: f.size, pixels: f.pixels }
    };
    std::thread::sleep(Duration::from_millis(300));
    let with = shot(&menu, &mut Painter::with_photos([folder.clone()], Arc::default()));
    let without = shot(&menu, &mut Painter::default());
    assert!(with.size.0 > without.size.0 + 350);
    save("foto-1080", &with);
    menu.choices[Choice::Side as usize] = 1;
    menu.choices[Choice::Size as usize] = 1;
    menu.choices[Choice::Theme as usize] = 1;
    let right = shot(&menu, &mut Painter::with_photos([folder.clone()], Arc::default()));
    assert!(right.origin.0 + right.size.0 <= 1920);
    save("fotodireita-1080", &right);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Com o jogo de verdade: `MARESIA_JOGO=<pasta do jogo>`. Sem ela, não faz nada.
#[test]
fn the_games_own_photos_open() {
    let Ok(game) = std::env::var("MARESIA_JOGO") else { return };
    let shelf = Arc::new(maresia::fotos::Shelf::new(game));
    let all = pengvin_mod::vehicles::VEHICLES;
    let (with, without): (Vec<_>, Vec<_>) = all.iter().partition(|v| shelf.has(v));
    let t = Instant::now();
    let opened = with.iter().filter(|v| shelf.picture(v).is_some_and(|f| f.2.iter().any(|&c| c > 60))).count();
    println!("{} de {}, {opened} abrem, {:?} cada; faltam: {:?}", with.len(), all.len(), t.elapsed() / with.len() as u32, without.iter().map(|v| v.model).collect::<Vec<_>>());
    assert_eq!(opened, with.len());
    if std::env::var_os("MARESIA_PREVIEW").is_some() {
        for v in with.iter().step_by(23) {
            let (w, h, px) = shelf.picture(v).unwrap();
            save(&format!("jogo-{}", v.model), &Shot { origin: (0, 0), size: (w, h), pixels: px.as_chunks::<4>().0.to_vec() });
        }
        for (name, theme) in [("jogofoto-1080", 0), ("jogofoto2-1080", 1)] {
            let mut menu = at(&[5, 0, theme, 0]);
            menu.choices[Choice::Theme as usize] = theme;
            let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::with_photos([], Arc::clone(&shelf)), Instant::now());
            let mut last = None;
            for s in 0..200 {
                last = canvas.render((1920, 1080), |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_secs(s)));
                if s > 6 && !painter.busy() { break }
                std::thread::sleep(Duration::from_millis(10));
            }
            let f = last.unwrap();
            save(name, &Shot { origin: f.origin, size: f.size, pixels: f.pixels });
        }
    }
}

/// Corrida, dublê e cartão do fim: cabem na tela e saem parados.
#[test]
fn the_race_shows_on_screen() {
    use maresia::corrida::{Card, Live, Outcome};
    use maresia::duble::Tally;
    let race = |count, delta, fair| Hud { race: Some(Live { count, time: 834, delta, left: 1240, fair }), ..Hud::default() };
    let card = |result, diff| Hud { finish: Some(Card { name: "Ocean Drive - Vice Port", ms: 83_440, diff, result, show: 20 }), ..Hud::default() };
    let stunt = |helped| Tally { now: Some([486, 72]), best: Some([451, 66]), helped };
    let all = [
        ("corrida-3", Hud { speed: Some(0.0), ..race(Some(3), None, true) }),
        ("corrida-vai", race(Some(0), None, true)),
        ("corrida-atras", Hud { speed: Some(41.0), clock: Some((14, 5)), ..race(None, Some(8), true) }),
        ("corrida-frente", race(None, Some(-3), true)),
        ("corrida-ajuda", race(None, Some(-3), false)),
        ("corrida-recorde", card(Outcome::Record, Some(-1270))),
        ("corrida-primeira", card(Outcome::First, None)),
        ("corrida-lenta", card(Outcome::Slower, Some(840))),
        ("duble", Hud { stunt: Some(stunt(false)), ..Hud::default() }),
        ("duble-corrida", Hud { stunt: Some(stunt(true)), ..race(None, Some(0), true) }),
    ];
    for (name, hud) in all {
        for lang in [0, 1] {
            for size in [(1920, 1080), (1280, 800)] {
                let mut m = Menu::default();
                m.hud = hud;
                m.choices[Choice::Language as usize] = lang;
                m.notify("Pista pronta: Ocean Drive".into(), 60.0);
                let shot = still(size, &m, || Loose::of(&m), true);
                assert!(shot.origin.0 + shot.size.0 <= size.0 && shot.origin.1 + shot.size.1 <= size.1);
                save(&format!("{name}-{lang}-{}", size.0), &shot);
            }
        }
    }
    let mut m = at(&[]);
    for want in ["Destaques", "Corrida contra você"] {
        let here = |m: &Menu| { let v = m.view().unwrap(); v.rows[v.selected - v.top].label == want };
        for _ in 0..40 { if !here(&m) { m.nav(Nav::Down) } }
        assert!(here(&m), "{want}");
        m.nav(Nav::Enter);
    }
    let line = |space, name, best| maresia::pistas::Line { space, name, best };
    m.set_tracks(vec![line(0, "Ocean Drive - Vice Port", Some(["1:23,4", "1:23.4"])), line(3, "Leonida Keys", None)]);
    save("menu-corrida", &still((1920, 1080), &m, Loose::default, true));
    m.nav(Nav::Back);
    save("menu-destaques", &still((1920, 1080), &m, Loose::default, true));
}

/// Seis telas para mostrar o mod.
#[test]
fn best_shots() {
    use maresia::fuga::{Card, Tally};
    if std::env::var_os("MARESIA_PREVIEW").is_none() { return }
    let into = |labels: &[&str], theme: usize| {
        let mut m = Menu::default();
        m.open = true;
        m.choices[Choice::Theme as usize] = theme;
        for want in labels {
            for _ in 0..40 {
                let v = m.view().unwrap();
                if v.rows[v.selected - v.top].label == *want { break }
                m.nav(Nav::Down);
            }
            if labels.last() != Some(want) { m.nav(Nav::Enter) }
        }
        m
    };
    let drive = Hud { speed: Some(38.0), clock: Some((19, 5)), hour: Some(19), gear: Some(4), rpm: Some(0.72), ..Hud::default() };
    let mut root = into(&["Destaques"], 0);
    root.toggles[Toggle::God as usize] = true;
    root.toggles[Toggle::CarGod as usize] = true;
    root.hud = Hud { speed: Some(22.0), ..drive };
    let mut xmas = into(&["Dinheiro"], 9);
    let mut news = into(&["Destaques", "Diretor de cinema"], 5);
    news.toggles[Toggle::Getaway as usize] = true;
    news.toggles[Toggle::LiveChase as usize] = true;
    let mut scenes = into(&["Destaques", "Cenas prontas", "Encontro de carros"], 2);
    let mut race = Menu::default();
    let live = maresia::corrida::Live { count: None, time: 834, delta: Some(-3), left: 1240, fair: true };
    race.hud = Hud { speed: Some(47.0), race: Some(live), clock: None, ..drive };
    let tally = Tally { time: 214.0, far: 7420.0, top: 61.0, hits: 3, cops: 11, stars: 5 };
    let card = Card { points: tally.points(), tally, best: Some(71), record: true, fair: true };
    let big = Menu::default();
    let mut tracks = into(&["Destaques", "Corrida contra você"], 0);
    tracks.nav(Nav::Enter);
    let line = |space, name, best| maresia::pistas::Line { space, name, best };
    tracks.set_tracks(vec![line(0, "Ocean Drive - Vice Port", Some(["1:23,4", "1:23.4"])), line(3, "Leonida Keys", None)]);
    let mut done = Menu::default();
    let end = maresia::corrida::Card { name: "Ocean Drive - Vice Port", ms: 83_440, diff: Some(-1270), result: maresia::corrida::Outcome::Record, show: 20 };
    done.hud = Hud { finish: Some(end), ..Hud::default() };
    root.hud = Hud { hour: Some(19), ..Hud::default() };
    race.hud.hour = None;
    let none = Loose::default;
    if std::env::var_os("MARESIA_ENGLISH").is_some() {
        for m in [&mut root, &mut xmas, &mut news, &mut scenes, &mut tracks] {
            m.choices[Choice::Language as usize] = 1;
        }
    }
    for (name, m) in [("menu-principal", &root), ("natal", &xmas), ("destaques", &news), ("cenas-prontas", &scenes), ("corrida-pistas", &tracks)] {
        save(&format!("melhor-{name}"), &still((2560, 1440), m, none, true));
    }
    save("melhor-corrida-agora", &still((2560, 1440), &race, none, true));
    save("melhor-corrida-fim", &still((2560, 1440), &done, none, true));
    let flee = || Loose { getaway: Some((card, maresia::cartao_fuga::TIME * 0.5)), ..Loose::default() };
    save("melhor-cartao-de-fuga", &still((3840, 2160), &big, flee, true));
}
