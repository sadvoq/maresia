//! Bagunça nova, jeito de dirigir, desafios e painel contra um jogo de mentira. Nada daqui prova o
//! jogo real.

mod falso;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use falso::*;
use maresia::direcao::{Controls, Gauges};
use maresia::game::{Api, BUILD, Game, NONE, id};
use maresia::menu::*;
use maresia::placar::{Record, Scores};

const DT: f32 = 0.016;

/// O que o jogo de mentira responde sobre o carro e sobre quem está perto.
struct World {
    vel: Cell<[f32; 3]>,
    heading: Cell<f32>,
    air: Cell<bool>,
    clock: Cell<u64>,
    /// Quanto o relógio do jogo anda por quadro, em milésimos.
    pace: Cell<u64>,
    stars: Cell<u64>,
    me_dead: Cell<bool>,
    near_dead: Cell<bool>,
    near_ped: Cell<bool>,
    near_at: Cell<[f32; 3]>,
    limp: Cell<bool>,
    water: Cell<Option<f32>>,
    /// Os empurrões do mod mudam a velocidade, como no jogo.
    real: Cell<bool>,
}

fn un(a: u64, b: u64) -> [f32; 3] {
    [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits)
}
fn num(v: f32) -> [u64; 2] {
    [u64::from(v.to_bits()), 0]
}

fn world(r: &Run) -> Rc<World> {
    let w = Rc::new(World {
        vel: Cell::new([0.0; 3]),
        heading: Cell::new(0.0),
        air: Cell::new(false),
        clock: Cell::new(1000),
        pace: Cell::new(16),
        stars: Cell::new(0),
        me_dead: Cell::new(false),
        near_dead: Cell::new(false),
        near_ped: Cell::new(false),
        near_at: Cell::new([22.0, 20.0, 5.0]),
        limp: Cell::new(true),
        water: Cell::new(None),
        real: Cell::new(false),
    });
    let s = Rc::clone(&w);
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, hash, a| {
        let yes = |b: bool| Some([u64::from(b), 0]);
        let near = a.first() == Some(&NEAR[0]);
        match hash {
            id::GAME_TIMER => Some([s.clock.get(), 0]),
            id::VEHICLE if near => Some(NONE),
            id::LAST_VEHICLE => Some(NONE),
            id::IS_VEHICLE if near => yes(!s.near_ped.get()),
            id::IS_PED if near => yes(true),
            id::COORDS if near => Some(v(s.near_at.get())),
            id::PLACE if near => {
                s.near_at.set(un(a[2], a[3]));
                Some([0, 0])
            }
            id::RAGDOLL if near => yes(s.limp.get()),
            id::DEAD => yes(if near { s.near_dead.get() } else { s.me_dead.get() }),
            id::IN_AIR => yes(s.air.get()),
            id::WANTED => Some([s.stars.get(), 0]),
            id::HEADING => Some(num(s.heading.get())),
            id::SPEED => Some(num(s.vel.get().iter().map(|c| c * c).sum::<f32>().sqrt())),
            id::VELOCITY => Some(v(s.vel.get())),
            id::MODEL if a[0] == CAR[0] => Some([car_model(), 0]),
            id::IN_SEAT => Some(ME),
            id::SET_VELOCITY if a[0] == CAR[0] && s.real.get() => {
                s.vel.set(un(a[2], a[3]));
                Some([0, 0])
            }
            id::FORCE_CENTRE if a[0] == CAR[0] && s.real.get() => {
                let (now, by) = (s.vel.get(), un(a[3], a[4]));
                s.vel.set([0, 1, 2].map(|i| now[i] + by[i]));
                Some([0, 0])
            }
            id::WATER_Z => {
                let z = s.water.get();
                unsafe { (a[2] as *mut u64).write(u64::from(z.unwrap_or(0.0).to_bits())) };
                yes(z.is_some())
            }
            id::GROUND_Z if s.water.get().is_some() => Some([0, 0]),
            id::FX_READY => yes(true),
            id::FX_AT => Some([900, 0]),
            _ => {
                let _ = fake;
                None
            }
        }
    }));
    w
}

fn car_model() -> u64 {
    use pengvin_mod::vehicles::{VEHICLES, VehicleCategory};
    let v = VEHICLES.iter().find(|v| !v.is_aircraft() && !v.is_boat() && v.category != VehicleCategory::TrailersTrains);
    v.unwrap().key
}

fn count(r: &Run, hash: u64) -> usize {
    r.api.calls.borrow().iter().filter(|c| c.0 == hash).count()
}
fn has(notes: &[String], text: &str) -> bool {
    notes.iter().any(|n| n.contains(text))
}
fn set(r: &mut Run, t: Toggle, on: bool) {
    r.menu.toggles[t as usize] = on;
}
fn pick(r: &mut Run, c: Choice, n: usize) {
    r.menu.choices[c as usize] = n;
}
fn file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("maresia-recordes-{name}-{}.txt", std::process::id()))
}

/// Anda `n` quadros: o relógio passa e o carro sai do lugar conforme a velocidade.
fn go(r: &mut Run, w: &World, n: u32, mut each: impl FnMut(&World)) -> Vec<String> {
    let mut notes = Vec::new();
    for _ in 0..n {
        each(w);
        let (at, vel) = (r.api.at.get(), w.vel.get());
        r.api.at.set([0, 1, 2].map(|i| at[i] + vel[i] * DT));
        w.clock.set(w.clock.get() + w.pace.get());
        notes.extend(r.ticks(1));
    }
    notes
}
/// Um quadro sem jogador, como num carregamento.
fn load(r: &mut Run) {
    r.frame += 1;
    let (t, c, _) = maresia::engine::take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, DT, false, t, c, Vec::new());
}
fn faster(by: f32) -> impl FnMut(&World) {
    move |w| w.vel.set([0.0, w.vel.get()[1] + by * DT, 0.0])
}
fn driver() -> (Run, Rc<World>) {
    let mut r = Run::new();
    let w = world(&r);
    r.api.in_car.set(true);
    set(&mut r, Toggle::Measure, true);
    go(&mut r, &w, 100, |_| {});
    (r, w)
}
fn best(r: &Run, k: Record) -> Option<f32> {
    r.engine.scores.best()[k as usize]
}

// ---- desafios ----

#[test]
fn sprint_is_timed_between_frames() {
    let (mut r, w) = driver();
    // 10 m/s²: 27,78 m/s em 2,78 s e 55,56 em 5,56, menos o instante até os 0,3 m/s.
    let notes = go(&mut r, &w, 360, faster(10.0));
    let (a, b) = (best(&r, Record::Sprint100).unwrap(), best(&r, Record::Sprint200).unwrap());
    assert!((a - 2.748).abs() < 0.03, "{a}");
    assert!((b - 5.526).abs() < 0.03, "{b}");
    assert!(has(&notes, "0 a 100 km/h") && has(&notes, "0 a 200 km/h"), "{notes:?}");
    // A máxima sai quando tira o pé.
    let notes = go(&mut r, &w, 120, faster(-8.0));
    assert!(has(&notes, "Velocidade:"), "{notes:?}");
    assert!((190.0..215.0).contains(&best(&r, Record::TopSpeed).unwrap()));
}

#[test]
fn cheats_and_accidents_do_not_count() {
    let none = |r: &Run, why: &str| assert!(r.engine.scores.best().iter().all(Option::is_none), "{why}: {:?}", r.engine.scores.best());
    // Turbo no meio.
    let (mut r, w) = driver();
    go(&mut r, &w, 60, faster(10.0));
    r.menu.push(Command::Boost);
    go(&mut r, &w, 200, faster(10.0));
    none(&r, "turbo");
    // Câmera lenta ligada pelo menu.
    let (mut r, w) = driver();
    pick(&mut r, Choice::Speed, 1);
    go(&mut r, &w, 300, faster(10.0));
    none(&r, "lenta");
    // Teleporte de fora do mod.
    let (mut r, w) = driver();
    go(&mut r, &w, 60, faster(10.0));
    r.api.at.set([900.0, 900.0, 5.0]);
    go(&mut r, &w, 180, faster(10.0));
    none(&r, "teleporte");
    // Salto no relógio (pausa longa ou carregamento).
    let (mut r, w) = driver();
    go(&mut r, &w, 60, faster(10.0));
    w.clock.set(w.clock.get() + 5000);
    go(&mut r, &w, 180, faster(10.0));
    none(&r, "relógio");
    // Carro que nasce no ar e cai.
    let mut r = Run::new();
    let w = world(&r);
    set(&mut r, Toggle::Measure, true);
    r.api.in_car.set(true);
    w.air.set(true);
    w.vel.set([0.0, 15.0, 0.0]);
    go(&mut r, &w, 120, |_| {});
    w.air.set(false);
    go(&mut r, &w, 30, |_| {});
    none(&r, "nasceu no ar");
    // Desligado não mede.
    let (mut r, w) = driver();
    set(&mut r, Toggle::Measure, false);
    go(&mut r, &w, 360, faster(10.0));
    none(&r, "desligado");
}

#[test]
fn slow_game_clock_is_the_one_that_counts() {
    let (mut r, w) = driver();
    // O jogo anda a um quarto: o mesmo carro leva o mesmo tempo no relógio dele.
    w.pace.set(4);
    go(&mut r, &w, 720, |w| w.vel.set([0.0, w.vel.get()[1] + 10.0 * 0.004, 0.0]));
    let a = best(&r, Record::Sprint100).unwrap();
    assert!((a - 2.748).abs() < 0.03, "{a}");
}

#[test]
fn jumps_and_drifts() {
    let (mut r, w) = driver();
    go(&mut r, &w, 180, faster(10.0));
    w.air.set(true);
    go(&mut r, &w, 125, |_| {});
    w.air.set(false);
    let notes = go(&mut r, &w, 20, |_| {});
    let (far, time) = (best(&r, Record::JumpLength).unwrap(), best(&r, Record::JumpTime).unwrap());
    assert!((time - 2.0).abs() < 0.05, "{time}");
    assert!((55.0..60.0).contains(&far), "{far}");
    assert!(has(&notes, "Salto de"), "{notes:?}");

    // De lado por 3 s, e depois reto.
    w.vel.set([0.0, 20.0, 0.0]);
    go(&mut r, &w, 200, |_| {});
    w.heading.set(0.6);
    go(&mut r, &w, 190, |_| {});
    w.heading.set(0.0);
    let notes = go(&mut r, &w, 80, |_| {});
    let points = best(&r, Record::Drift).unwrap();
    assert!((300.0..700.0).contains(&points), "{points}");
    assert!(has(&notes, "Derrapagem"), "{notes:?}");
    // Batida perde os pontos.
    let old = points;
    w.heading.set(0.6);
    go(&mut r, &w, 400, |_| {});
    w.vel.set([0.0, 2.0, 0.0]);
    w.heading.set(0.0);
    go(&mut r, &w, 100, |_| {});
    assert_eq!(best(&r, Record::Drift), Some(old));
}

#[test]
fn records_live_in_a_text_file() {
    let path = file("arquivo");
    let api = Fake::new();
    let g = Game(&api);
    let mut s = Scores::default();
    s.open(path.clone());
    assert!(s.beat(&g, Record::Sprint100, 5.0) && s.beat(&g, Record::TopSpeed, 210.0));
    assert!(!s.beat(&g, Record::Sprint100, 6.0) && s.beat(&g, Record::Sprint100, 4.5));
    assert!(!s.beat(&g, Record::TopSpeed, 200.0) && !s.beat(&g, Record::TopSpeed, f32::NAN));
    let mut again = Scores::default();
    again.open(path.clone());
    assert_eq!(again.best()[Record::Sprint100 as usize], Some(4.5));
    // Um arquivo estragado não derruba nada.
    std::fs::write(&path, "de_0_a_100 = abc\nxx\nvelocidade_maxima = inf\nderrapagem = 700\n").unwrap();
    let mut odd = Scores::default();
    odd.open(path.clone());
    assert_eq!(odd.best().iter().flatten().count(), 1);

    let mut r = Run::new();
    r.engine.scores.open(path.clone());
    assert!(has(&r.ask(Command::Score(Record::Drift), 1), "700"));
    assert!(has(&r.ask(Command::ClearScores, 1), "de novo"));
    assert_eq!(best(&r, Record::Drift), Some(700.0));
    assert!(has(&r.ask(Command::ClearScores, 1), "apagados"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn six_stars_until_you_fall_or_load() {
    let mut r = Run::new();
    let w = world(&r);
    assert!(has(&r.ask(Command::SixStars, 1), "Valendo"));
    w.stars.set(6);
    go(&mut r, &w, 300, |_| {});
    w.me_dead.set(true);
    let notes = go(&mut r, &w, 2, |_| {});
    assert!(has(&notes, "Recorde!"), "{notes:?}");
    assert!((best(&r, Record::Stars).unwrap() - 4.8).abs() < 0.2);
    assert_eq!(r.api.last(id::MAX_WANTED).unwrap(), [5]);
    w.me_dead.set(false);
    // Imortal: conta, mas não vale.
    r.menu.push(Command::SixStars);
    set(&mut r, Toggle::God, true);
    go(&mut r, &w, 600, |_| {});
    let notes = r.ask(Command::SixStars, 1);
    assert!(has(&notes, "não vale"), "{notes:?}");
    assert!(best(&r, Record::Stars).unwrap() < 5.0);
    set(&mut r, Toggle::God, false);
    // Carregou no meio: fecha quando o jogador volta.
    r.menu.push(Command::SixStars);
    go(&mut r, &w, 500, |_| {});
    load(&mut r);
    let notes = go(&mut r, &w, 120, |_| {});
    assert!(has(&notes, "Recorde!"), "{notes:?}");
    assert!(!r.engine.scores.chasing());
}

#[test]
fn everyone_against_you_in_rounds() {
    let mut r = Run::new();
    let w = world(&r);
    w.near_ped.set(true);
    set(&mut r, Toggle::Siege, true);
    let notes = go(&mut r, &w, 100, |_| {});
    assert!(has(&notes, "Rodada 1"), "{notes:?}");
    assert_eq!(r.api.last(id::FIGHT).unwrap()[..4], [NEAR[0], NEAR[1], ME[0], ME[1]]);
    // A primeira rodada pede três: cai, outra pessoa vem, cai de novo.
    let mut all = Vec::new();
    for _ in 0..3 {
        w.near_dead.set(true);
        all.extend(go(&mut r, &w, 40, |_| {}));
        w.near_dead.set(false);
        all.extend(go(&mut r, &w, 40, |_| {}));
    }
    assert!(has(&all, "Rodada 1 vencida"), "{all:?}");
    let more = go(&mut r, &w, 420, |_| {});
    assert!(has(&all, "Rodada 2") || has(&more, "Rodada 2"), "{more:?}");
    w.me_dead.set(true);
    let end = go(&mut r, &w, 40, |_| {});
    assert!(has(&end, "Recorde! 1"), "{end:?}");
    w.me_dead.set(false);
    go(&mut r, &w, 60, |_| {});
    // Desligou: solta todo mundo e não manda mais ninguém.
    set(&mut r, Toggle::Siege, false);
    go(&mut r, &w, 2, |_| {});
    assert_eq!(r.api.last(id::CALM).unwrap()[2], 0);
    assert_eq!(r.api.last(id::STOP_TASKS).unwrap()[..2], NEAR);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 60, |_| {});
    assert_eq!(count(&r, id::FIGHT), 0);
}

// ---- bagunça ----

/// Liga, espera, desliga e confere que o vizinho parou de ser mexido.
fn mess(t: Toggle, ped: bool, at: [f32; 3], frames: u32) -> (Run, Rc<World>, usize) {
    let mut r = Run::new();
    let w = world(&r);
    w.near_ped.set(ped);
    w.near_at.set(at);
    r.api.calls.borrow_mut().clear();
    set(&mut r, t, true);
    go(&mut r, &w, frames, |_| {});
    let moved = touched(&r);
    set(&mut r, t, false);
    go(&mut r, &w, 3, |_| {});
    let calls = r.api.calls.borrow().len();
    go(&mut r, &w, 60, |_| {});
    let after = r.api.calls.borrow()[calls..].iter().filter(|c| MOVES.contains(&c.0) && c.1[..2] == NEAR).count();
    assert_eq!(after, 0, "{t:?} continuou depois de desligar");
    (r, w, moved)
}
const MOVES: [u64; 5] = [id::SET_VELOCITY, id::FORCE, id::FORCE_CENTRE, id::TELEPORT, id::SET_ON_FIRE];
fn touched(r: &Run) -> usize {
    r.api.calls.borrow().iter().filter(|c| MOVES.contains(&c.0) && c.1[..2] == NEAR).count()
}

#[test]
fn tornado_catches_and_its_smoke_goes_away() {
    // Nasce 40 m à frente.
    let (r, _, moved) = mess(Toggle::Tornado, false, [14.0, 60.0, 5.0], 60);
    assert!(moved > 20, "{moved}");
    let (made, gone) = (count(&r, id::FX_AT), count(&r, id::FX_REMOVE));
    assert!(made > 0 && made == gone, "{made} {gone}");
    // Você nunca entra nele.
    assert!(!r.api.calls.borrow().iter().any(|c| c.0 == id::SET_VELOCITY && c.1[..2] == ME));
}

#[test]
fn a_loading_in_the_middle_cleans_the_tornado() {
    let mut r = Run::new();
    let w = world(&r);
    set(&mut r, Toggle::Tornado, true);
    go(&mut r, &w, 60, |_| {});
    load(&mut r);
    set(&mut r, Toggle::Tornado, false);
    go(&mut r, &w, 120, |_| {});
    assert_eq!(count(&r, id::FX_AT), count(&r, id::FX_REMOVE));
}

#[test]
fn rain_float_and_magnet_move_only_what_they_should() {
    assert!(mess(Toggle::CarRain, false, [30.0, 20.0, 5.0], 120).2 > 0);
    assert_eq!(mess(Toggle::CarRain, true, [30.0, 20.0, 5.0], 120).2, 0);
    assert!(mess(Toggle::FloatPeople, true, [15.0, 20.0, 5.0], 60).2 > 20);
    assert_eq!(mess(Toggle::FloatPeople, false, [15.0, 20.0, 5.0], 60).2, 0);
    assert!(mess(Toggle::Magnet, false, [40.0, 20.0, 5.0], 60).2 > 2);
    // Perto demais, o ímã não puxa para cima de você.
    assert_eq!(mess(Toggle::Magnet, false, [15.0, 20.0, 5.0], 60).2, 0);
}

#[test]
fn light_cars_get_their_weight_back() {
    let (r, ..) = mess(Toggle::LightCars, false, [30.0, 20.0, 5.0], 60);
    let calls = r.api.calls.borrow();
    let weight: Vec<u64> = calls.iter().filter(|c| c.0 == id::HAS_GRAVITY && c.1[..2] == NEAR).map(|c| c.1[2]).collect();
    assert_eq!(weight, [0, 1]);
}

#[test]
fn fire_goes_out_and_never_starts_under_you() {
    let mut r = Run::new();
    let w = world(&r);
    set(&mut r, Toggle::FireTrail, true);
    w.vel.set([0.0, 6.0, 0.0]);
    go(&mut r, &w, 900, |_| {});
    let lit = count(&r, id::SCRIPT_FIRE);
    assert!(lit > 10, "{lit}");
    let y = f32::from_bits((r.api.last(id::SCRIPT_FIRE).unwrap()[0] >> 32) as u32);
    assert!(r.api.at.get()[1] - y > 2.0);
    set(&mut r, Toggle::FireTrail, false);
    go(&mut r, &w, 5, |_| {});
    assert_eq!(count(&r, id::STOP_FIRES), lit);
    assert_eq!(count(&r, id::FX_AT), count(&r, id::FX_REMOVE));

    let (r, _, moved) = mess(Toggle::FireTouch, true, [11.0, 20.0, 5.0], 60);
    assert_eq!(moved, 1);
    assert_ne!(r.api.last(id::SET_ON_FIRE).unwrap()[..2], ME);
}

#[test]
fn an_explosion_spreads_once() {
    let mut r = Run::new();
    let w = world(&r);
    r.api.parked.set(true);
    // Dois carros lado a lado; o de `NEAR` explode.
    w.near_at.set([12.0, 30.0, 8.0]);
    set(&mut r, Toggle::Chain, true);
    go(&mut r, &w, 30, |_| {});
    w.near_dead.set(true);
    go(&mut r, &w, 120, |_| {});
    assert_eq!(count(&r, id::CAR_EXPLODE), 1);
    assert_eq!(r.api.last(id::CAR_EXPLODE).unwrap()[..2], PARKED);
}

#[test]
fn ejector_seat_protects_only_while_falling() {
    let mut r = Run::new();
    let w = world(&r);
    assert!(has(&r.ask(Command::Eject, 1), "Entre em um veículo"));
    r.api.in_car.set(true);
    assert!(has(&r.ask(Command::Eject, 1), "Ejetado"));
    r.api.in_car.set(false);
    w.air.set(true);
    go(&mut r, &w, 90, |_| {});
    // As batidas com o carro voltam.
    assert_eq!(r.api.last(id::PASS_THROUGH).unwrap()[..], [CAR[0], CAR[1], ME[0], ME[1], 0]);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[..3], [ME[0], ME[1], 1]);
    w.air.set(false);
    go(&mut r, &w, 40, |_| {});
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[..3], [ME[0], ME[1], 0]);
}

#[test]
fn everything_answers_without_the_natives() {
    let mut r = Run::new();
    r.api.missing.set(true);
    r.api.in_car.set(true);
    r.menu.toggles = [true; TOGGLES];
    set(&mut r, Toggle::Fly, false);
    for c in [Choice::Drift, Choice::Brake, Choice::Horn, Choice::HopHeight] {
        pick(&mut r, c, 1);
    }
    r.engine.controls = Controls { gas: 1.0, brake: 1.0, steer: 1.0, horn: true };
    r.ticks(200);
    for c in [Command::Eject, Command::SixStars, Command::ClearScores, Command::Score(Record::Drift)] {
        assert!(!r.ask(c, 1).is_empty(), "{c:?}");
    }
    assert!(!r.engine.scores.chasing());
    let h = &r.engine.hud;
    assert_eq!((h.gear, h.rpm, h.health, h.nitro), (None, None, None, None));
}

// ---- dirigir ----

#[test]
fn stronger_brakes_and_cruise() {
    let mut r = Run::new();
    let w = world(&r);
    r.api.in_car.set(true);
    w.real.set(true);
    w.vel.set([0.0, 30.0, 0.0]);
    pick(&mut r, Choice::Brake, 3);
    go(&mut r, &w, 30, |_| {});
    assert_eq!(w.vel.get()[1], 30.0, "sem freio, nada muda");
    r.engine.controls.brake = 1.0;
    go(&mut r, &w, 30, |_| {});
    let v = w.vel.get()[1];
    assert!((10.0..20.0).contains(&v), "{v}");
    pick(&mut r, Choice::Brake, 0);

    // Cruzeiro: o carro perde 2 m/s por segundo, e o mod devolve.
    set(&mut r, Toggle::Cruise, true);
    r.engine.controls = Controls { gas: 1.0, ..Controls::default() };
    w.vel.set([0.0, 25.0, 0.0]);
    go(&mut r, &w, 5, |_| {});
    r.engine.controls.gas = 0.0;
    go(&mut r, &w, 300, faster(-2.0));
    let v = w.vel.get()[1];
    assert!((24.0..26.0).contains(&v), "{v}");
    r.engine.controls.brake = 1.0;
    go(&mut r, &w, 2, |_| {});
    r.engine.controls.brake = 0.0;
    go(&mut r, &w, 100, faster(-2.0));
    assert!(w.vel.get()[1] < 23.0, "freou e continuou");
}

#[test]
fn drift_gives_the_side_speed_back() {
    // Os pneus puxam o carro para o lado; com o drift, ele segue reto por mais tempo.
    let side = |level: usize| {
        let mut r = Run::new();
        let w = world(&r);
        r.api.in_car.set(true);
        w.real.set(true);
        w.vel.set([0.0, 20.0, 0.0]);
        pick(&mut r, Choice::Drift, level);
        go(&mut r, &w, 60, |w| {
            let v = w.vel.get();
            w.vel.set([v[0] + 5.0 * DT, v[1], 0.0]);
        });
        w.vel.get()[0]
    };
    let got = [0, 1, 2, 3].map(side);
    assert!(got.windows(2).all(|p| p[1] < p[0] - 0.3), "{got:?}");
    assert!(got[3] > 0.0, "não pode empurrar para o outro lado: {got:?}");
}

#[test]
fn horn_jumps_or_boosts() {
    let mut r = Run::new();
    let w = world(&r);
    r.api.in_car.set(true);
    w.real.set(true);
    w.vel.set([0.0, 20.0, 0.0]);
    pick(&mut r, Choice::Horn, 2);
    go(&mut r, &w, 10, |_| {});
    assert_eq!(w.vel.get()[1], 20.0);
    r.engine.controls.horn = true;
    go(&mut r, &w, 60, |_| {});
    let v = w.vel.get()[1];
    assert!((33.0..41.0).contains(&v), "{v}");
    r.engine.controls.horn = false;
    go(&mut r, &w, 30, |_| {});
    assert_eq!(w.vel.get()[1], v, "soltou e continuou");
    // Pulo: um por aperto, na altura escolhida (3 m pedem 7,7 m/s).
    pick(&mut r, Choice::Horn, 1);
    r.engine.controls.horn = true;
    go(&mut r, &w, 1, |_| {});
    let up = w.vel.get()[2];
    assert!((up - 7.67).abs() < 0.1, "{up}");
    w.air.set(true);
    let before = count(&r, id::FORCE_CENTRE);
    go(&mut r, &w, 100, |w| w.vel.set([0.0, 20.0, (w.vel.get()[2] - 9.81 * DT).max(-5.0)]));
    assert!(count(&r, id::FORCE_CENTRE) - before < 20);
    // Soltou, caiu e apertou de novo: pula de novo.
    w.air.set(false);
    w.vel.set([0.0, 20.0, 0.0]);
    r.engine.controls.horn = false;
    go(&mut r, &w, 5, |_| {});
    r.engine.controls.horn = true;
    go(&mut r, &w, 1, |_| {});
    assert!(w.vel.get()[2] > 7.0);
}

#[test]
fn water_and_glide() {
    let mut r = Run::new();
    let w = world(&r);
    r.api.in_car.set(true);
    w.real.set(true);
    w.water.set(Some(5.0));
    set(&mut r, Toggle::WaterDrive, true);
    r.engine.controls.gas = 1.0;
    go(&mut r, &w, 200, |_| {});
    let (z, v) = (r.api.at.get()[2], w.vel.get()[1]);
    assert!((5.2..5.9).contains(&z), "{z}");
    assert!(v > 15.0, "{v}");
    set(&mut r, Toggle::WaterDrive, false);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 60, |_| {});
    assert_eq!(count(&r, id::SET_VELOCITY), 0);

    w.water.set(None);
    set(&mut r, Toggle::Glide, true);
    w.air.set(true);
    w.vel.set([0.0, 20.0, -15.0]);
    go(&mut r, &w, 60, |_| {});
    assert!(w.vel.get()[2] >= -3.01, "{:?}", w.vel.get());
    set(&mut r, Toggle::Glide, false);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 60, |_| {});
    assert_eq!(count(&r, id::SET_VELOCITY) + count(&r, id::SET_ROTATION), 0);
}

// ---- painel ----

/// O `Fake` com o câmbio e o motor na memória.
struct Dash {
    fake: Fake,
    build: u32,
    asked: RefCell<Vec<u64>>,
}

const BASE: u64 = 0x1000_0000;
const CODE: [u8; 13] = [0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D, 0, 0, 4, 0, 0x75];
const FINDS: [u64; 3] = [0x0057_5280, 0x0505_6860, 0x0505_72A0];

impl Api for Dash {
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        match hash {
            id::GET_ENGINE_HEALTH => Some(num(0.8)),
            id::GET_BODY_HEALTH => Some(num(0.6)),
            id::HAS_NITRO => Some([1, 0]),
            _ => self.fake.call(hash, args),
        }
    }
    fn read(&self, a: u64, out: &mut [u8]) -> bool { self.fake.read(a, out) }
    fn build(&self) -> u32 { self.build }
    fn image_base(&self) -> u64 { BASE }
    fn lookup(&self, at: u64, _: &[u64]) -> u64 {
        self.asked.borrow_mut().push(at);
        match at {
            0x00D3_5050 => 0x80_0000,
            0x0505_6860 => 0x81_0000,
            0x0505_72A0 => 0x82_0000,
            _ => 0,
        }
    }
    fn script_thread(&self) -> u64 { self.fake.script_thread() }
    fn tls_block(&self) -> u64 { self.fake.tls_block() }
    fn call_internal(&self, o: u64, a: &[u64]) -> bool { self.fake.call_internal(o, a) }
    fn spawn_vehicle(&self, p: &str) -> bool { self.fake.spawn_vehicle(p) }
    fn log(&self, _: &str) {}
    fn camera(&self) -> Option<u32> { None }
    fn ask_frame(&self, _: u32, _: f32) {}
    fn take_frame(&self, _: u32) -> Option<maresia::estudio::Frame> { None }
    fn wallet(&self, n: i64) -> Result<(i64, i64), &'static str> { self.fake.wallet(n) }
    fn bank(&self, n: i64) -> Result<i64, &'static str> { self.fake.bank(n) }
    fn story(&self, a: maresia::story::Ask) -> String { self.fake.story(a) }
    fn run_speed(&self, t: f32) -> bool { self.fake.run_speed(t) }
}

#[test]
fn gauges_read_only_the_known_version() {
    let fake = Fake::new();
    for at in FINDS {
        for (i, b) in CODE.into_iter().enumerate() {
            fake.memory.borrow_mut().insert(BASE + at + i as u64, b);
        }
    }
    fake.poke(0x80_009C, 0x77);
    let gears = 0x81_0010;
    // Seis marchas mais ré e neutro; agora na terceira.
    fake.poke(gears + 0xD4, 8);
    fake.poke(gears + 0xE4, 2 << 32);
    fake.poke(gears + 0xC4, 4);
    fake.poke(0x82_00F0, 0x83_0000);
    fake.poke(0x83_0034, u64::from(400.0f32.to_bits()));
    fake.poke(0x83_0070, u64::from(800.0f32.to_bits()));
    let mut d = Dash { fake, build: BUILD, asked: RefCell::default() };
    let mut g = Gauges::default();
    g.read(&Game(&d), CAR, 0);
    assert_eq!(g, Gauges { gear: Some(3), rpm: Some(0.5), health: Some(0.6), nitro: Some(false) });
    d.fake.poke(gears + 0xC4, 0);
    g.read(&Game(&d), CAR, 30);
    assert_eq!(g.gear, Some(-1));
    g.read(&Game(&d), NONE, 60);
    assert_eq!(g, Gauges::default());
    // Código diferente do esperado: nenhuma busca é chamada.
    d.asked.borrow_mut().clear();
    d.fake.memory.borrow_mut().insert(BASE + FINDS[1], 0x90);
    g.read(&Game(&d), CAR, 0);
    assert_eq!((g.gear, g.rpm, g.health), (None, None, Some(0.6)));
    d.fake.memory.borrow_mut().insert(BASE + FINDS[1], CODE[0]);
    d.build = BUILD + 1;
    g.read(&Game(&d), CAR, 0);
    assert_eq!(g.gear, None);
    assert!(d.asked.borrow().is_empty());
}

#[test]
fn turning_all_off_stops_everything() {
    let mut r = Run::new();
    let w = world(&r);
    r.api.in_car.set(true);
    for t in [
        Toggle::Tornado, Toggle::CarRain, Toggle::Magnet, Toggle::Chain, Toggle::LightCars, Toggle::FireTrail,
        Toggle::FireTouch, Toggle::Siege, Toggle::Cruise, Toggle::WaterDrive, Toggle::Glide, Toggle::Measure,
    ] {
        set(&mut r, t, true);
    }
    pick(&mut r, Choice::Drift, 3);
    pick(&mut r, Choice::Mayhem, 2);
    w.vel.set([0.0, 10.0, 0.0]);
    go(&mut r, &w, 120, |_| {});
    r.menu.push(Command::SixStars);
    go(&mut r, &w, 5, |_| {});
    r.menu.push(Command::AllOff);
    go(&mut r, &w, 5, |_| {});
    assert!(!r.engine.scores.chasing());
    assert!(r.menu.toggles[Toggle::Measure as usize], "medir é gosto, não trapaça");
    assert_eq!(r.menu.choices[Choice::Drift as usize], 0);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 60, |_| {});
    let left: Vec<_> = r.api.calls.borrow().iter().filter(|c| MOVES.contains(&c.0)).map(|c| c.0).collect();
    assert!(left.is_empty(), "{left:x?}");
}

#[test]
fn auto_repair_waits_for_damage() {
    use maresia::game::id::{GET_BODY_HEALTH, GET_ENGINE_HEALTH, FIX};
    let mut r = Run::new();
    r.api.in_car.set(true);
    let body = Rc::new(Cell::new(1.0f32));
    let b = Rc::clone(&body);
    *r.api.extra.borrow_mut() = Some(Box::new(move |_, hash, _| match hash {
        GET_ENGINE_HEALTH => Some(num(1.0)),
        GET_BODY_HEALTH => Some(num(b.get())),
        _ => None,
    }));
    set(&mut r, Toggle::CarRepair, true);
    r.ticks(200);
    assert_eq!(count(&r, FIX), 0, "carro inteiro não se conserta");
    body.set(0.9);
    r.ticks(40);
    assert!(count(&r, FIX) > 0);
    // A escala antiga, até 1000.
    body.set(1000.0);
    r.api.calls.borrow_mut().clear();
    r.ticks(80);
    assert_eq!(count(&r, FIX), 0);
}
