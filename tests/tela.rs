//! Navegação, controle e desenho, sem o jogo.

use std::sync::Arc;
use std::time::{Duration, Instant};

use maresia::PadState;
use maresia::draw::Painter;
use maresia::menu::*;
use pengvin_mod::input::*;

fn at(path: &[usize]) -> Menu {
    let mut m = Menu::default();
    m.open = true;
    for (i, &n) in path.iter().enumerate() {
        for _ in 0..n { m.nav(Nav::Down) }
        if i + 1 < path.len() { m.nav(Nav::Enter) }
    }
    m
}

#[test]
fn navigation_wraps_scrolls_and_backs_out() {
    let mut m = at(&[4, 0, 0]);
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
fn still(size: (u32, u32), menu: &Menu, toast: Option<&Toast>, pad: bool) -> Shot {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    // O brilho da última escolha usa o relógio de verdade.
    std::thread::sleep(Duration::from_millis(300));
    let mut last = None;
    for s in 0..500 {
        last = canvas.render(size, |o| {
            painter.paint(o, menu.view(), &menu.hud, menu.look(), toast, pad, t + Duration::from_secs(s));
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
    let hud = Hud { speed: Some(38.0), at: Some([-1520.0, 804.0, 12.0]), clock: Some((14, 5)), hour: Some(14) };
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
    let mut places = at(&[7, 6, 1, 0]);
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
    vec![("raiz", root), ("jogador", player), ("pulo", jump), ("dinheiro", money), ("carros", cars), ("lugares", places), ("grande", big), ("pequeno", small), ("tinta", ink)]
}

#[test]
fn draws_every_size_and_saves_previews() {
    // Uma thread por tela: em fila, isto leva perto de um minuto.
    std::thread::scope(|s| {
        for (name, menu) in shots() {
            s.spawn(move || {
                for size in [(1280, 720), (1920, 1080), (3840, 2160)] {
                    let frame = still(size, &menu, None, name != "dinheiro" && name != "grande");
                    assert!(frame.origin.0 + frame.size.0 <= size.0 && frame.origin.1 + frame.size.1 <= size.1);
                    if size.1 != 2160 {
                        save(&format!("{name}-{}", size.1), &frame);
                    }
                }
            });
        }
    });
    let toast = Toast { text: "Carteira cheia: $20.000".into(), age: 1.0, length: 3.0 };
    let frame = still((1920, 1080), &Menu::default(), Some(&toast), true);
    save("aviso-1080", &frame);
}

/// Parado, o desenho sai igual: é o que deixa o PengVIn reaproveitar o quadro. Fechado, some de vez.
#[test]
fn settles_and_disappears() {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    let mut menu = at(&[1, 0]);
    std::thread::sleep(Duration::from_millis(300));
    let mut show = |menu: &Menu, ms: u64| {
        canvas.collect((1920, 1080), |o| {
            painter.paint(o, menu.view(), &menu.hud, menu.look(), None, true, t + Duration::from_millis(ms));
        })
    };
    for i in 0..60 {
        show(&menu, i * 16);
        std::thread::sleep(Duration::from_millis(5));
    }
    let rest = show(&menu, 1000).remember();
    assert!(show(&menu, 1016).paints_as(&rest));
    menu.nav(Nav::Down);
    assert!(!show(&menu, 1032).paints_as(&rest), "o destaque começa a andar");
    menu.open = false;
    assert!(show(&menu, 1048).area().is_some(), "some aos poucos");
    for i in 0..60 {
        show(&menu, 1064 + i * 16);
    }
    assert!(show(&menu, 3000).area().is_none());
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
                painter.paint(o, menu.view(), &menu.hud, menu.look(), None, true, t + Duration::from_millis(ms));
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
            let name = matches!(item.kind, Kind::Run(Command::GiveWeapon(..) | Command::Spawn(_) | Command::Place(..)) | Kind::Link(Page::Region(_)));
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
        save(&format!("en-{name}-1080"), &still((1920, 1080), &menu, None, true));
    }
    let mut look = at(&[10, 0]);
    look.choices[Choice::Language as usize] = 1;
    save("en-aparencia-1080", &still((1920, 1080), &look, None, true));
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
            last = canvas.render((1920, 1080), |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), None, true, t + Duration::from_secs(s)));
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
                last = canvas.render((1920, 1080), |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), None, true, t + Duration::from_secs(s)));
                if s > 6 && !painter.busy() { break }
                std::thread::sleep(Duration::from_millis(10));
            }
            let f = last.unwrap();
            save(name, &Shot { origin: f.origin, size: f.size, pixels: f.pixels });
        }
    }
}
