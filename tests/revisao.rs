//! O que a revisão final achou: carregar no meio de um teleporte, recarregar o mod e opções antigas.

mod falso;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use falso::*;
use maresia::engine::{Engine, take};
use maresia::fly::Fly;
use maresia::game::{Game, id};
use maresia::menu::*;

/// Quadros sem jogador: carregando.
fn load(r: &mut Run, n: u32) {
    for _ in 0..n {
        r.frame += 1;
        let (t, c, q) = take(&mut r.menu);
        r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    }
}

#[test]
fn a_loading_in_the_middle_of_a_teleport_never_leaves_the_car_frozen() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.api.ground.set(false);
    r.ask(Command::Waypoint, 10);
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [CAR[0], CAR[1], 1]);
    load(&mut r, 30);
    r.api.ground.set(true);
    let notes = r.ticks(100);
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [CAR[0], CAR[1], 0]);
    assert!(notes.iter().any(|n| n.starts_with("Chegou")), "{notes:?}");

    // Na volta você não está mais nele: o carro é solto onde estava, e não no ar.
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.api.ground.set(false);
    r.ask(Command::Waypoint, 10);
    load(&mut r, 1);
    r.api.in_car.set(false);
    r.ticks(100);
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [CAR[0], CAR[1], 0]);
    let at = v([10.0, 20.0, 5.0]);
    assert_eq!(r.api.last(id::PLACE).unwrap()[..4], [CAR[0], CAR[1], at[0], at[1] & 0xFFFF_FFFF]);
    // E o próximo teleporte funciona.
    assert!(r.ask(Command::Waypoint, 1)[0].starts_with("Indo"));
}

#[test]
fn a_loading_in_the_middle_of_a_teleport_on_foot_never_leaves_you_frozen() {
    let mut r = Run::new();
    r.api.ground.set(false);
    r.ask(Command::Waypoint, 1);
    while r.api.last(id::FREEZE).is_none_or(|a| a != [ME[0], ME[1], 1]) { r.ticks(1); }
    load(&mut r, 5);
    r.api.ground.set(true);
    r.ticks(200);
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [ME[0], ME[1], 0]);
}

#[test]
fn a_reloaded_mod_knows_the_normal_clock_and_speed() {
    let minute = Rc::new(Cell::new(2000u64));
    let scale = Rc::new(Cell::new(1.0f32));
    let file = std::env::temp_dir().join(format!("maresia-relogio-{}", std::process::id()));
    let open = || {
        let mut r = Run { api: Fake::new(), engine: Engine::new(file.clone(), Arc::new(Fly::default())), menu: Menu::default(), frame: 0 };
        let (m, s) = (minute.clone(), scale.clone());
        *r.api.extra.borrow_mut() = Some(Box::new(move |_, native, args| match native {
            id::CLOCK_RATE => Some([m.get(), 0]),
            id::SET_CLOCK_RATE => { m.set(args[0]); Some([0, 0]) }
            id::TIME_SCALE => { s.set(f32::from_bits(args[0] as u32)); Some([0, 0]) }
            _ => None,
        }));
        r.ticks(80);
        r
    };
    let mut r = open();
    r.menu.choices[Choice::ClockSpeed as usize] = 3;
    r.menu.choices[Choice::Speed as usize] = 3;
    r.ticks(20);
    assert_eq!((minute.get(), scale.get()), (100, 0.1));
    // A opção não volta ligada: o relógio e a velocidade também não.
    let mut r = open();
    assert_eq!((minute.get(), scale.get()), (2000, 1.0));
    r.menu.choices[Choice::ClockSpeed as usize] = 3;
    r.ticks(20);
    // Recarregou e a pessoa escolheu outra antes do primeiro quadro.
    let mut r = Run { menu: Menu::default(), ..open() };
    r.menu.choices[Choice::ClockSpeed as usize] = 1;
    r.ticks(20);
    assert_eq!(minute.get(), 1000);
    r.menu.choices[Choice::ClockSpeed as usize] = 0;
    r.ticks(20);
    assert_eq!(minute.get(), 2000);
    assert!(!file.with_extension("relogio").exists());
    // De outra vez que o jogo abriu, a marca não vale.
    std::fs::write(file.with_extension("relogio"), "1 777").unwrap();
    open();
    assert_eq!(minute.get(), 2000);
    assert!(!file.with_extension("relogio").exists());
}

#[test]
fn options_from_2_4_1_keep_their_meaning() {
    // Todas as linhas da 2.4.1, na ordem em que ela gravava, com "Lembrar opções".
    let old = "God = 1\nStamina = 0\nNoRagdoll = 1\nInvisible = 0\nIgnoreAll = 0\nFocus = 1\nRegen = 0\nFullWallet = 1\nNeverWanted = 1\n\
        PoliceIgnore = 0\nNoCops = 0\nInfAmmo = 1\nNoReload = 0\nOneHit = 0\nExplosive = 0\nShove = 0\nCarGod = 1\nFuel = 0\nCarRepair = 0\n\
        CarFloat = 0\nNitro = 1\nPaintBoth = 1\nFreezeClock = 0\nShowSpeed = 1\nShowInfo = 0\nRemember = 1\nJump = 2\nRun = 1\nFlySpeed = 2\n\
        Power = 3\nDriveSpeed = 2\nPeople = 1\nStars = 4\nGuardKind = 3\nGuardGun = 2\nTheme = 4\nSide = 1\nSize = 2\nLanguage = 1\n";
    let mut m = Menu::default();
    m.load_prefs(old);
    let on: Vec<String> = Toggle::ALL.iter().filter(|t| m.on(**t)).map(|t| format!("{t:?}")).collect();
    let want: Vec<&str> = old.lines().filter(|l| l.ends_with("= 1")).filter_map(|l| l.split(' ').next())
        .filter(|n| Toggle::ALL.iter().any(|t| format!("{t:?}") == **n)).collect();
    assert_eq!(on, want);
    let label = |c: Choice| c.labels()[m.pick(c)];
    let all = [Choice::Jump, Choice::Run, Choice::FlySpeed, Choice::Power, Choice::DriveSpeed, Choice::People, Choice::Stars,
        Choice::GuardKind, Choice::GuardGun, Choice::Theme, Choice::Side, Choice::Size, Choice::Language];
    assert_eq!(all.map(label), ["6 m", "1.5x", "5x", "5x", "Voando baixo", "Metade", "5", "Matadores", "Pesadas", "Hora do jogo", "Direita", "Pequeno", "English"]);
    // O que é novo começa desligado, e gravar de novo não perde nada.
    assert_eq!(Choice::ALL.iter().filter(|c| m.pick(**c) != 0 && !all.contains(c)).count(), 0);
    let again = m.prefs();
    assert!(old.lines().all(|l| again.lines().any(|n| n == l)), "{again}");
    // Um arquivo de verdade, se houver um para conferir.
    if let Some(real) = std::env::var_os("MARESIA_OPCOES").map(|f| std::fs::read_to_string(f).unwrap()) {
        let mut m = Menu::default();
        m.load_prefs(&real);
        let again = m.prefs();
        assert!(real.lines().all(|l| again.lines().any(|n| n == l)), "{again}");
    }
}

#[test]
fn nothing_loud_comes_back_on_its_own() {
    let mut m = Menu::default();
    m.toggles = [true; TOGGLES];
    for c in Choice::ALL { m.choices[*c as usize] = 1; }
    let text = m.prefs() + "Director = 2\nSiege = 1\nFreeCam = 1\nClockSpeed = 3\nSpeed = 3\n";
    let mut m = Menu::default();
    m.load_prefs(&text);
    for c in [Choice::Director, Choice::Speed, Choice::Gravity, Choice::Wind, Choice::CamTime, Choice::ClockSpeed, Choice::Sea] {
        assert_eq!(m.pick(c), 0, "{c:?}");
    }
    for t in Toggle::ALL.iter().filter(|t| t.is_wild()) { assert!(!m.on(*t), "{t:?}") }
    assert!(m.queue.is_empty());
}
