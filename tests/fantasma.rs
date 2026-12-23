//! Corrida contra você, dublê e reprise da batida contra um jogo de mentira. Nada daqui prova o jogo
//! real.

mod falso;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use falso::*;
use maresia::corrida::Outcome;
use maresia::game::{Game, NONE, id};
use maresia::gravador::*;
use maresia::menu::*;
use maresia::pistas::{self, Best, Track, Tracks};

const DT: f32 = 0.016;
const MADE: u64 = 0x1000;

#[derive(Default)]
struct World {
    vel: Cell<[f32; 3]>,
    rot: Cell<[f32; 3]>,
    air: Cell<bool>,
    dead: Cell<bool>,
    clock: Cell<u64>,
    /// As cópias: criadas, vivas, e se o jogo ainda está fazendo a próxima.
    born: Cell<u64>,
    alive: RefCell<Vec<u64>>,
    slow: Cell<bool>,
    stubborn: Cell<bool>,
    near: Cell<bool>,
    near_at: Cell<[f32; 3]>,
    at: RefCell<HashMap<u64, [f32; 3]>>,
    unseen: RefCell<Vec<u64>>,
    frozen: RefCell<Vec<u64>>,
    scale: Cell<f32>,
    filming: Cell<bool>,
    cams: Cell<i32>,
    /// O chão de lá ainda não carregou.
    empty: Cell<bool>,
}

fn un(a: u64, b: u64) -> [f32; 3] {
    [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits)
}
fn num(v: f32) -> [u64; 2] {
    [u64::from(v.to_bits()), 0]
}
fn mark(list: &RefCell<Vec<u64>>, e: u64, on: bool) {
    let mut l = list.borrow_mut();
    l.retain(|x| *x != e);
    if on {
        l.push(e);
    }
}

/// Com MARESIA_CALLS_FANTASMA, grava as funções chamadas para conferir as assinaturas.
fn note(hash: u64, cells: usize) {
    use std::io::Write;
    static SEEN: std::sync::Mutex<Vec<(u64, usize)>> = std::sync::Mutex::new(Vec::new());
    let Ok(path) = std::env::var("MARESIA_CALLS_FANTASMA") else { return };
    let mut seen = SEEN.lock().unwrap();
    if !seen.contains(&(hash, cells)) {
        seen.push((hash, cells));
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        writeln!(file, "{hash:016X} {cells}").unwrap();
    }
}

fn attach(r: &Run, w: &Rc<World>) {
    let s = Rc::clone(w);
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, hash, a| {
        note(hash, a.len());
        let yes = |b: bool| Some([u64::from(b), 0]);
        let who = a.first().copied().unwrap_or(0);
        let mine = who == CAR[0];
        let copy = (MADE..MADE + 1000).contains(&who);
        match hash {
            id::GAME_TIMER => Some([s.clock.get(), 0]),
            id::CREATE_CAR => {
                assert_eq!(a.len(), 14);
                s.born.set(s.born.get() + 1);
                let e = MADE + s.born.get();
                s.alive.borrow_mut().push(e);
                fake.poke(0x30_0020, 0);
                fake.poke(0x30_0028, e);
                fake.poke(0x30_0030, 0xB);
                fake.poke(0x30_0010, if s.slow.get() { 0 } else { 5 << 16 });
                Some([0x30_0000, 0])
            }
            id::DELETE_CAR => {
                let e = unsafe { *(a[0] as *const u64) };
                assert!(e != CAR[0] && e != NEAR[0], "apagou um carro que não era cópia");
                if !s.stubborn.get() {
                    s.alive.borrow_mut().retain(|x| *x != e);
                }
                Some([0, 0])
            }
            id::EXISTS if copy => yes(s.alive.borrow().contains(&who)),
            id::EXISTS if mine => yes(!fake.gone.get()),
            id::EXISTS if who == NEAR[0] => yes(s.near.get()),
            id::IS_PED if copy || mine || who == NEAR[0] => yes(false),
            id::IS_VEHICLE if copy => yes(true),
            id::NEARBY_CARS if s.near.get() => {
                unsafe { (a[2] as *mut u64).write(0x10_0000) };
                Some([0, 0])
            }
            id::VEHICLE if who == NEAR[0] => Some(NONE),
            id::COORDS if copy => Some(v(s.at.borrow().get(&who).copied().unwrap_or([0.0; 3]))),
            id::COORDS if who == NEAR[0] => Some(v(s.near_at.get())),
            id::PLACE => {
                let to = un(a[2], a[3]);
                if copy {
                    s.at.borrow_mut().insert(who, to);
                } else if mine || (who == ME[0]) {
                    fake.at.set(to);
                }
                Some([0, 0])
            }
            id::SET_ROTATION if mine => {
                s.rot.set(un(a[2], a[3]));
                Some([0, 0])
            }
            id::ROTATION => Some(v(s.rot.get())),
            id::HEADING => Some(num(s.rot.get()[2])),
            id::SET_VELOCITY if mine => {
                s.vel.set(un(a[2], a[3]));
                Some([0, 0])
            }
            id::VELOCITY => Some(v(if mine || who == ME[0] { s.vel.get() } else { [0.0; 3] })),
            id::SPEED => Some(num(s.vel.get().iter().map(|c| c * c).sum::<f32>().sqrt())),
            id::MODEL if mine => Some([pengvin_mod::vehicles::VEHICLES[1].key, 0]),
            id::MODEL if who == NEAR[0] => Some([pengvin_mod::vehicles::VEHICLES[2].key, 0]),
            id::IN_SEAT => Some(if a[2] == u64::from(u32::MAX) { ME } else { NONE }),
            id::COLLISION_LOADED => yes(!s.empty.get()),
            id::IN_AIR => yes(s.air.get()),
            id::DEAD => yes(s.dead.get() && who == ME[0]),
            id::VISIBLE => {
                mark(&s.unseen, who, a[2] == 0);
                Some([0, 0])
            }
            id::FREEZE => {
                mark(&s.frozen, who, a[2] == 1);
                Some([0, 0])
            }
            id::TIME_SCALE => {
                s.scale.set(f32::from_bits(a[0] as u32));
                Some([0, 0])
            }
            id::RENDER_CAMS => {
                s.filming.set(a[0] == 1);
                Some([0, 0])
            }
            id::CAM_DESTROY => {
                s.cams.set(s.cams.get() + 1);
                Some([0, 0])
            }
            _ => None,
        }
    }));
}

fn driver() -> (Run, Rc<World>) {
    let mut r = Run::new();
    r.engine.race.tracks = Tracks::default();
    let w = Rc::new(World { clock: Cell::new(1000), scale: Cell::new(1.0), near_at: Cell::new([30.0, 20.0, 5.0]), ..World::default() });
    attach(&r, &w);
    r.api.in_car.set(true);
    go(&mut r, &w, 5, |_| {});
    (r, w)
}

/// O mod saiu sem poder chamar o jogo e voltou no mesmo processo.
fn again(w: &Rc<World>) -> Run {
    let file = std::env::temp_dir().join(format!("maresia-{}-{:?}", std::process::id(), std::thread::current().id()));
    let r = Run { api: Fake::new(), engine: maresia::engine::Engine::new(file, Default::default()), menu: Menu::default(), frame: 0 };
    attach(&r, w);
    r.api.in_car.set(true);
    r
}

/// Anda `n` quadros: o relógio passa e o carro sai do lugar conforme a velocidade.
fn go(r: &mut Run, w: &World, n: u32, mut each: impl FnMut(&World)) -> Vec<String> {
    let mut notes = Vec::new();
    for _ in 0..n {
        each(w);
        let (at, vel) = (r.api.at.get(), w.vel.get());
        r.api.at.set([0, 1, 2].map(|i| at[i] + vel[i] * DT));
        w.clock.set(w.clock.get() + 16);
        notes.extend(r.ticks(1));
    }
    notes
}
fn ask(r: &mut Run, w: &World, c: Command) -> Vec<String> {
    r.menu.push(c);
    go(r, w, 1, |_| {})
}
fn load(r: &mut Run, n: u32) {
    for _ in 0..n {
        r.frame += 1;
        let (t, c, _) = maresia::engine::take(&mut r.menu);
        r.engine.tick(&Game(&r.api), r.frame, DT, false, t, c, Vec::new());
    }
}
fn has(notes: &[String], text: &str) -> bool {
    notes.iter().any(|n| n.contains(text))
}
fn seen(r: &Run, w: &World) -> Vec<u64> {
    let _ = r;
    w.alive.borrow().iter().copied().filter(|e| !w.unseen.borrow().contains(e)).collect()
}
/// Nada preso, escondido, em câmera lenta ou sobrando.
fn clean(w: &World, why: &str) {
    assert!(w.alive.borrow().is_empty(), "{why}: sobrou cópia {:?}", w.alive.borrow());
    assert!(w.frozen.borrow().iter().all(|e| *e >= MADE), "{why}: preso {:?}", w.frozen.borrow());
    assert!(w.unseen.borrow().iter().all(|e| *e >= MADE), "{why}: escondido {:?}", w.unseen.borrow());
    assert!((w.scale.get() - 1.0).abs() < 1e-6, "{why}: tempo {}", w.scale.get());
    assert!(!w.filming.get(), "{why}: câmera");
}

const HOME: [f32; 3] = [10.0, 20.0, 5.0];

/// Uma pista reta de 300 m para o norte.
fn track(r: &mut Run, w: &World) {
    r.api.at.set(HOME);
    w.vel.set([0.0; 3]);
    assert!(has(&ask(r, w, Command::RaceStart), "Largada marcada"));
    r.api.at.set([10.0, 320.0, 5.0]);
    assert!(has(&ask(r, w, Command::RaceFinish), "Pista pronta"));
}
/// Conta 3, 2, 1 e corre a `speed`, até acabar.
fn lap(r: &mut Run, w: &World, speed: f32) -> Vec<String> {
    let mut notes = ask(r, w, Command::Race(0));
    r.api.at.set(HOME);
    notes.extend(go(r, w, 190, |_| {}));
    notes.extend(run(r, w, speed));
    notes
}
fn run(r: &mut Run, w: &World, speed: f32) -> Vec<String> {
    let mut notes = Vec::new();
    for _ in 0..3000 {
        notes.extend(go(r, w, 1, |w| w.vel.set([0.0, (w.vel.get()[1] + 0.8).min(speed), 0.0])));
        if !r.engine.race.on() {
            break;
        }
    }
    w.vel.set([0.0; 3]);
    notes
}
fn best(r: &Run) -> Option<i32> {
    r.engine.race.tracks.get(0)?.best.as_ref().map(|b| b.ms)
}
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("maresia-fantasma-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---- gravador ----

#[test]
fn angles_survive_the_trip_and_half_turns() {
    for a in [[0.0, 0.0, 0.0], [0.3, -0.7, 3.1], [-0.9, 2.5, -3.0], [1.2, 0.1, 1.6]] {
        let s = State { at: [1.0, 2.0, 3.0], turn: quat(a), vel: [12.34, -5.0, 0.5] };
        let back = Sample::new(&s, 0).state();
        for i in 0..3 {
            assert!(wrap(angles(s.turn)[i] - a[i]).abs() < 1e-3, "{a:?}");
            assert!(wrap(angles(back.turn)[i] - a[i]).abs() < 0.012, "{a:?} {:?}", angles(back.turn));
            assert!((back.vel[i] - s.vel[i]).abs() < 0.006);
        }
    }
    // De 179 para -179 graus: passa por 180, não por zero.
    let mut t = Tape::ready();
    t.feed(0, &State { at: [0.0; 3], turn: quat([0.0, 0.0, 3.12]), vel: [0.0; 3] });
    t.feed(100, &State { at: [0.0; 3], turn: quat([0.0, 0.0, -3.12]), vel: [0.0; 3] });
    assert!(angles(t.at(50).unwrap().turn)[2].abs() > 3.1);
}

#[test]
fn the_curve_is_smooth_and_the_size_is_fixed() {
    // Uma curva de raio 30 m a 20 m/s: entre as amostras o erro é de milímetros.
    let real = |ms: i32| {
        let a = ms as f32 / 1000.0 * 20.0 / 30.0;
        State { at: [a.cos() * 30.0, a.sin() * 30.0, 0.0], turn: quat([0.0, 0.0, a]), vel: [-a.sin() * 20.0, a.cos() * 20.0, 0.0] }
    };
    let mut t = Tape::ready();
    let mut ms = 0;
    while ms < 5000 {
        assert!(t.feed(ms, &real(ms)));
        ms += 17;
    }
    for ms in (200..4800).step_by(7) {
        let got = t.at(ms).unwrap().at;
        assert!(maresia::game::distance(got, real(ms).at) < 0.02, "{ms}");
    }
    assert_eq!(size_of::<Sample>(), 24);
    assert!(t.feed((MOST as i32 - 1) * STEP, &real(0)));
    assert!(!t.feed(MOST as i32 * STEP, &real(0)), "acabou o espaço");
    assert_eq!(t.samples().len(), MOST);
}

#[test]
fn the_ring_keeps_only_the_last_seconds() {
    let mut r = Ring::default();
    let s = |x: f32| State { at: [x, 0.0, 0.0], turn: quat([0.0; 3]), vel: [30.0, 0.0, 0.0] };
    let mut size = 0;
    for i in 0..2000 {
        let now = i * 33;
        assert!(r.due(now));
        r.feed(now, [Some(s(now as f32 * 0.03)), None, None, None, None]);
        if i == 10 { size = r.holds() }
    }
    assert_eq!(r.holds(), size, "não cresce");
    assert!(size < 64 * 1024, "{size}");
    let (from, to) = r.span().unwrap();
    assert!((7500..8500).contains(&(to - from)), "{from} {to}");
    assert!((r.at(0, to - 1000).unwrap().at[0] - (to - 1000) as f32 * 0.03).abs() < 0.05);
    assert!(r.at(1, to).is_none());
}

// ---- arquivo ----

fn sample_track(name: &'static str) -> Track {
    let s = |y: f32| State { at: [1.0, y, 3.0], turn: quat([0.0, 0.0, 1.0]), vel: [0.0; 3] };
    let mut tape = Tape::ready();
    for i in 0..100 {
        tape.feed(i * 100, &s(i as f32));
    }
    Track { name, start: s(0.0), finish: s(99.0), best: Some(Best { ms: 9900, model: 77, tape: tape.trimmed() }) }
}

#[test]
fn tracks_come_back_and_a_bad_one_does_not_take_the_others() {
    let dir = temp("arquivo");
    let file = dir.join("pistas.bin");
    let mut t = Tracks::open(file.clone());
    for n in ["Praia", "Porto", "Centro"] {
        t.add(sample_track(n)).unwrap();
    }
    drop(t);
    let back = Tracks::open(file.clone());
    assert_eq!(back.get(1).unwrap().name, "Porto");
    assert_eq!(back.get(1).unwrap().best.as_ref().unwrap().tape, sample_track("x").best.unwrap().tape);
    drop(back);

    // Um byte trocado no meio da segunda.
    let good = std::fs::read(&file).unwrap();
    let mut bytes = good.clone();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x55;
    std::fs::write(&file, &bytes).unwrap();
    let mut t = Tracks::open(file.clone());
    assert!(t.get(0).is_some() && t.get(1).is_none() && t.get(2).is_some());
    assert_eq!(std::fs::read(file.with_extension("antigo")).unwrap(), bytes, "o que não deu para ler fica ao lado");
    assert_eq!(t.news().unwrap().len(), 2);
    drop(t);

    // Cortado em qualquer lugar, ou só lixo: nunca quebra.
    for cut in (0..good.len()).step_by(97) {
        pistas::read(&good[..cut]);
    }
    assert!(pistas::read(b"lixo").0.iter().all(Option::is_none));
    let mut huge = b"MARESIA1".to_vec();
    huge.extend([0xFF; 64]);
    assert!(pistas::read(&huge).0.iter().all(Option::is_none));
    // Grande demais: nem abre.
    std::fs::write(&file, vec![0u8; 2 * 1024 * 1024]).unwrap();
    assert!(Tracks::open(file.clone()).list.iter().all(Option::is_none));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ten_full_tracks_fit_in_the_limit() {
    let s = State { at: [1.0; 3], turn: quat([0.0; 3]), vel: [0.0; 3] };
    let mut tape = Tape::ready();
    tape.feed((MOST as i32 - 1) * STEP, &s);
    let track = Track { name: "Pista", start: s, finish: s, best: Some(Best { ms: 1000, model: 7, tape }) };
    let list: [Option<Track>; pistas::SPACES] = std::array::from_fn(|_| Some(track.clone()));
    let bytes = pistas::write(&list);
    assert!(bytes.len() < 1024 * 1024, "{}", bytes.len());
    let (back, bad) = pistas::read(&bytes);
    assert!(!bad && back.iter().all(Option::is_some));
    let mut t = Tracks::default();
    t.list = back;
    assert!(t.add(track).is_none(), "a décima primeira não entra");
}

// ---- corrida ----

#[test]
fn the_second_lap_races_the_first() {
    let (mut r, w) = driver();
    track(&mut r, &w);
    let first = lap(&mut r, &w, 30.0);
    assert!(!has(&first, "encerrada"), "{first:?}");
    let card = r.engine.race.card().unwrap();
    assert_eq!((card.result, card.diff), (Outcome::First, None));
    let one = best(&r).unwrap();
    // 300 m a 30 m/s, mais 0,3 s de arrancada.
    assert!((10_000..10_600).contains(&one), "{one}");
    assert_eq!(w.born.get(), 0, "sem volta anterior não há fantasma");

    // Mais rápido: o fantasma aparece, atravessável e translúcido, e fica para trás.
    r.menu.push(Command::Race(0));
    go(&mut r, &w, 1, |_| {});
    assert_eq!(r.api.at.get(), HOME, "voltou à largada");
    let mut counts = Vec::new();
    go(&mut r, &w, 188, |_| {});
    counts.extend(r.engine.hud.race.unwrap().count);
    assert_eq!(counts, [1]);
    assert!(seen(&r, &w).is_empty(), "em cima de você, não aparece");
    assert!(w.frozen.borrow().iter().all(|e| *e >= MADE), "o seu carro nunca é congelado");
    go(&mut r, &w, 200, |w| w.vel.set([0.0, (w.vel.get()[1] + 0.8).min(40.0), 0.0]));
    let ghost = seen(&r, &w);
    assert_eq!(ghost.len(), 1);
    let e = ghost[0];
    let calls = r.api.calls.borrow().clone();
    assert!(calls.iter().any(|c| c.0 == id::ALPHA && c.1 == [e, 0xB, 120, 0]));
    assert!(calls.iter().any(|c| c.0 == id::COLLISION && c.1 == [e, 0xB, 0, 0, 0]));
    assert!(calls.iter().any(|c| c.0 == id::FREEZE && c.1 == [e, 0xB, 1]));
    let live = r.engine.hud.race.unwrap();
    assert!(live.delta.unwrap() < 0 && live.fair && live.count.is_none(), "{live:?}");
    assert!(w.at.borrow()[&e][1] < r.api.at.get()[1]);
    run(&mut r, &w, 40.0);
    let card = r.engine.race.card().unwrap();
    assert_eq!(card.result, Outcome::Record);
    assert_eq!(card.diff, Some(best(&r).unwrap() - one));
    clean(&w, "fim");

    // Mais devagar: não troca, e a diferença ao vivo é positiva.
    let two = best(&r).unwrap();
    ask(&mut r, &w, Command::RaceAgain);
    go(&mut r, &w, 190, |_| {});
    go(&mut r, &w, 300, |w| w.vel.set([0.0, (w.vel.get()[1] + 0.8).min(20.0), 0.0]));
    assert!(r.engine.hud.race.unwrap().delta.unwrap() > 0);
    run(&mut r, &w, 20.0);
    assert_eq!((r.engine.race.card().unwrap().result, best(&r)), (Outcome::Slower, Some(two)));
    go(&mut r, &w, 500, |_| {});
    assert!(r.engine.hud.finish.is_none(), "o cartão some sozinho");
}

#[test]
fn the_same_place_makes_a_lap() {
    let (mut r, w) = driver();
    r.api.at.set(HOME);
    ask(&mut r, &w, Command::RaceStart);
    ask(&mut r, &w, Command::RaceFinish);
    ask(&mut r, &w, Command::Race(0));
    go(&mut r, &w, 190, |_| {});
    // Vai 200 m e volta.
    let mut back = false;
    for _ in 0..2000 {
        let y = r.api.at.get()[1];
        back |= y > 220.0;
        go(&mut r, &w, 1, |w| w.vel.set([0.0, if back { -30.0 } else { (w.vel.get()[1] + 0.8).min(30.0) }, 0.0]));
        if !r.engine.race.on() { break }
    }
    assert_eq!(r.engine.race.card().unwrap().result, Outcome::First);
    assert!((13_000..14_500).contains(&best(&r).unwrap()), "{:?}", best(&r));
}

#[test]
fn help_does_not_make_a_record() {
    let helps: [(&str, fn(&mut Run, &World)); 6] = [
        ("potência", |r, _| r.menu.choices[Choice::Power as usize] = 1),
        ("nitro", |r, _| r.menu.toggles[Toggle::Nitro as usize] = true),
        ("câmera lenta", |r, _| r.menu.choices[Choice::Speed as usize] = 1),
        ("turbo", |r, _| r.menu.push(Command::Boost)),
        ("salto no mapa", |r, _| { let a = r.api.at.get(); r.api.at.set([a[0], a[1] + 60.0, a[2]]) }),
        ("relógio", |_, w| w.clock.set(w.clock.get() + 4000)),
    ];
    for (why, help) in helps {
        let (mut r, w) = driver();
        track(&mut r, &w);
        ask(&mut r, &w, Command::Race(0));
        go(&mut r, &w, 190, |_| {});
        go(&mut r, &w, 60, |w| w.vel.set([0.0, (w.vel.get()[1] + 0.8).min(30.0), 0.0]));
        assert!(r.engine.hud.race.unwrap().fair, "{why}");
        help(&mut r, &w);
        go(&mut r, &w, 2, |_| {});
        assert!(!r.engine.hud.race.unwrap().fair, "{why}");
        run(&mut r, &w, 30.0);
        assert_eq!((r.engine.race.card().unwrap().result, best(&r)), (Outcome::Helped, None), "{why}");
    }
}

#[test]
fn every_way_out_of_a_race_cleans_up() {
    let ways: [(&str, fn(&mut Run, &World)); 7] = [
        ("saiu do carro", |r, _| r.api.in_car.set(false)),
        ("carro sumiu", |r, _| r.api.gone.set(true)),
        ("morreu", |_, w| w.dead.set(true)),
        ("parar", |r, _| r.menu.push(Command::RaceStop)),
        ("desligar tudo", |r, _| r.menu.push(Command::AllOff)),
        ("carregando", |r, _| load(r, 3)),
        ("apagou a pista", |r, _| { r.menu.push(Command::ForgetTrack(0)); r.menu.push(Command::ForgetTrack(0)) }),
    ];
    for (why, out) in ways {
        // Na contagem, correndo, e com o fantasma ainda nascendo.
        for (frames, slow) in [(60, false), (400, false), (60, true)] {
            let (mut r, w) = driver();
            track(&mut r, &w);
            lap(&mut r, &w, 30.0);
            w.slow.set(slow);
            ask(&mut r, &w, Command::Race(0));
            go(&mut r, &w, 190.min(frames), |_| {});
            go(&mut r, &w, frames.saturating_sub(190), |w| w.vel.set([0.0, 15.0, 0.0]));
            assert_eq!(w.alive.borrow().len(), 1, "{why}");
            out(&mut r, &w);
            go(&mut r, &w, 90, |_| {});
            assert!(!r.engine.race.on() && r.engine.hud.race.is_none(), "{why}");
            // O que ainda estava nascendo é apagado ao nascer.
            r.api.poke(0x30_0010, 5 << 16);
            go(&mut r, &w, 120, |_| {});
            clean(&w, why);
        }
    }
}

#[test]
fn a_ghost_that_will_not_go_is_tried_again_and_never_multiplies() {
    let (mut r, w) = driver();
    track(&mut r, &w);
    lap(&mut r, &w, 30.0);
    w.stubborn.set(true);
    for _ in 0..30 {
        ask(&mut r, &w, Command::Race(0));
        go(&mut r, &w, 20, |_| {});
        ask(&mut r, &w, Command::RaceStop);
    }
    assert!(w.alive.borrow().len() <= 17, "{}", w.alive.borrow().len());
    w.stubborn.set(false);
    go(&mut r, &w, 60, |_| {});
    clean(&w, "teimoso");
}

#[test]
fn a_far_start_goes_by_teleport_first() {
    let (mut r, w) = driver();
    track(&mut r, &w);
    r.api.at.set([4000.0, 4000.0, 5.0]);
    w.empty.set(true);
    let notes = ask(&mut r, &w, Command::Race(0));
    assert!(has(&notes, "Indo:"), "{notes:?}");
    go(&mut r, &w, 30, |_| {});
    assert!(r.engine.race.on() && r.engine.hud.race.is_none(), "ainda no caminho");
    w.empty.set(false);
    go(&mut r, &w, 60, |_| {});
    assert!(r.engine.hud.race.is_some_and(|h| h.count.is_some()), "chegou e conta");
    assert!(maresia::game::distance(r.api.at.get(), HOME) < 1.0);
    assert!(w.frozen.borrow().is_empty());
}

#[test]
fn a_game_without_the_functions_only_says_no() {
    let (mut r, w) = driver();
    r.api.missing.set(true);
    for c in [Command::RaceStart, Command::RaceFinish, Command::Race(0), Command::RaceAgain, Command::RaceStop,
        Command::ForgetTrack(0), Command::StuntMark, Command::StuntAgain, Command::StuntClear, Command::Rewatch] {
        assert!(!ask(&mut r, &w, c).is_empty(), "{c:?}");
    }
    assert!(!r.engine.race.on());
}

#[test]
fn a_reloaded_mod_deletes_the_old_ghost() {
    let (mut r, w) = driver();
    track(&mut r, &w);
    lap(&mut r, &w, 30.0);
    ask(&mut r, &w, Command::Race(0));
    go(&mut r, &w, 60, |_| {});
    assert_eq!(w.alive.borrow().len(), 1);
    let mut r = again(&w);
    go(&mut r, &w, 120, |_| {});
    clean(&w, "recarregado");
}

// ---- dublê ----

fn leap(r: &mut Run, w: &World, frames: u32, up: f32) -> Vec<String> {
    w.air.set(true);
    let mut t = 0.0;
    let mut notes = go(r, w, frames, |w| {
        t += DT;
        let v = w.vel.get();
        w.vel.set([v[0], v[1], up - 9.8 * t]);
    });
    w.air.set(false);
    notes.extend(go(r, w, 20, |w| w.vel.set([0.0, 20.0, 0.0])));
    notes
}

#[test]
fn the_stunt_comes_back_the_same_and_compares() {
    let (mut r, w) = driver();
    r.api.at.set(HOME);
    (w.vel.set([0.0, 20.0, 0.0]), w.rot.set([0.1, 0.0, 0.5]));
    let notes = ask(&mut r, &w, Command::StuntMark);
    assert!(has(&notes, "72 km/h"), "{notes:?}");
    let from = r.api.at.get();
    go(&mut r, &w, 10, |_| {});
    leap(&mut r, &w, 60, 4.7);
    let one = r.engine.hud.stunt.unwrap();
    assert_eq!(one.now, one.best);
    assert!((170..200).contains(&one.now.unwrap()[0]), "{one:?}");
    assert!(one.now.unwrap()[1] > 5, "{one:?}");

    (w.vel.set([3.0, 1.0, 0.0]), w.rot.set([0.0, 2.0, 0.0]));
    ask(&mut r, &w, Command::StuntAgain);
    let rot = w.rot.get();
    assert!((rot[0] - 0.1).abs() < 0.01 && rot[1].abs() < 0.01 && (rot[2] - 0.5).abs() < 0.01, "{rot:?}");
    assert!(maresia::game::distance(w.vel.get(), [0.0, 20.0, 0.0]) < 0.01);
    assert!(maresia::game::distance(r.api.at.get(), from) < 0.7);
    assert!(r.api.last(id::FIX).is_some(), "consertado");
    go(&mut r, &w, 10, |_| {});
    let notes = leap(&mut r, &w, 90, 7.0);
    assert!(has(&notes, "Sua melhor marca"), "{notes:?}");
    let two = r.engine.hud.stunt.unwrap();
    assert!(two.best.unwrap()[0] > one.best.unwrap()[0] && two.best == two.now);

    // Com turbo no meio não vira a melhor.
    ask(&mut r, &w, Command::StuntAgain);
    go(&mut r, &w, 10, |_| {});
    r.menu.push(Command::Boost);
    leap(&mut r, &w, 120, 9.0);
    assert_eq!(r.engine.hud.stunt.unwrap().best, two.best);

    // Fora do carro o mostrador some; carregando, o ponto fica; desligar tudo apaga.
    r.api.in_car.set(false);
    go(&mut r, &w, 2, |_| {});
    assert!(r.engine.hud.stunt.is_none());
    assert!(has(&ask(&mut r, &w, Command::StuntAgain), "Entre em um veículo"));
    r.api.in_car.set(true);
    load(&mut r, 3);
    go(&mut r, &w, 90, |_| {});
    r.api.at.set(HOME);
    assert!(has(&ask(&mut r, &w, Command::StuntAgain), "De novo"));
    r.api.at.set([5000.0, 0.0, 0.0]);
    assert!(has(&ask(&mut r, &w, Command::StuntAgain), "longe"));
    assert_eq!(r.api.at.get()[0], 5000.0);
    ask(&mut r, &w, Command::AllOff);
    assert!(has(&ask(&mut r, &w, Command::StuntAgain), "Marque o ponto"));
    clean(&w, "dublê");
}

// ---- reprise ----

/// Bate a 25 m/s e fica parado.
fn crash() -> (Run, Rc<World>) {
    let (mut r, w) = driver();
    w.near.set(true);
    r.menu.toggles[Toggle::Replay as usize] = true;
    r.api.at.set(HOME);
    w.vel.set([0.0, 25.0, 0.0]);
    let quiet = go(&mut r, &w, 300, |w| w.near_at.set([12.0, w.near_at.get()[1] + 0.3, 5.0]));
    assert!(!has(&quiet, "Batida"), "{quiet:?}");
    w.vel.set([0.0; 3]);
    let notes = go(&mut r, &w, 130, |_| {});
    assert!(has(&notes, "Batida gravada"), "{notes:?}");
    (r, w)
}

#[test]
fn the_crash_plays_from_outside_and_gives_everything_back() {
    let (mut r, w) = crash();
    let here = r.api.at.get();
    ask(&mut r, &w, Command::Rewatch);
    go(&mut r, &w, 30, |_| {});
    assert!(r.engine.replay.playing() && w.filming.get());
    assert!((w.scale.get() - 0.3).abs() < 1e-6);
    assert!(w.unseen.borrow().contains(&CAR[0]) && w.unseen.borrow().contains(&ME[0]) && w.unseen.borrow().contains(&NEAR[0]));
    assert!(w.frozen.borrow().contains(&CAR[0]));
    assert_eq!(seen(&r, &w).len(), 2, "você e o vizinho");
    let mut frames = 0;
    let mut notes = Vec::new();
    while r.engine.replay.busy() && frames < 2000 {
        notes.extend(go(&mut r, &w, 1, |_| {}));
        frames += 1;
    }
    assert!((300..1200).contains(&frames), "{frames}");
    assert!(has(&notes, "Cena encerrada"));
    go(&mut r, &w, 40, |_| {});
    clean(&w, "fim da cena");
    assert_eq!(r.api.at.get(), here);
    assert_eq!(w.cams.get(), 1);
    // Dá para ver outra vez.
    ask(&mut r, &w, Command::Rewatch);
    go(&mut r, &w, 30, |_| {});
    assert!(r.engine.replay.playing());
}

#[test]
fn every_way_out_of_the_replay_gives_everything_back() {
    let ways: [(&str, fn(&mut Run, &World)); 9] = [
        ("voltar", |r, _| r.engine.replay.stage.stop()),
        ("morreu", |_, w| w.dead.set(true)),
        ("carregando", |r, _| load(r, 5)),
        ("desligar tudo", |r, _| r.menu.push(Command::AllOff)),
        ("fora do carro", |r, _| r.api.in_car.set(false)),
        ("teleporte", |r, _| r.menu.push(Command::Place([900.0, 900.0, 5.0], "Longe"))),
        ("rever de novo", |r, _| r.menu.push(Command::Rewatch)),
        ("câmera livre", |r, _| r.menu.push(Command::CamMark)),
        ("parou de gravar", |r, _| { r.menu.toggles[Toggle::Replay as usize] = false; r.engine.replay.stage.stop() }),
    ];
    for (why, out) in ways {
        for frames in [1, 40, 200] {
            let (mut r, w) = crash();
            w.slow.set(frames == 1);
            ask(&mut r, &w, Command::Rewatch);
            go(&mut r, &w, frames, |_| {});
            assert_eq!(r.engine.replay.playing(), frames > 1, "{why}");
            out(&mut r, &w);
            if frames == 1 && (why == "voltar" || why == "parou de gravar") { r.menu.push(Command::Rewatch) }
            go(&mut r, &w, 100, |_| {});
            r.api.poke(0x30_0010, 5 << 16);
            r.menu.toggles[Toggle::FreeCam as usize] = false;
            go(&mut r, &w, 120, |_| {});
            assert!(!r.engine.replay.busy() && !r.engine.replay.stage.on(), "{why}");
            clean(&w, why);
        }
    }
}

#[test]
fn a_mod_reloaded_in_the_scene_shows_you_again() {
    let (mut r, w) = crash();
    ask(&mut r, &w, Command::Rewatch);
    go(&mut r, &w, 60, |_| {});
    assert!(w.unseen.borrow().contains(&ME[0]));
    let mut r = again(&w);
    go(&mut r, &w, 120, |_| {});
    clean(&w, "recarregado na cena");
}

#[test]
fn nothing_runs_while_off() {
    let (mut r, w) = driver();
    w.vel.set([0.0, 25.0, 0.0]);
    go(&mut r, &w, 10, |_| {});
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 100, |_| {});
    let calls = r.api.calls.borrow();
    for native in [id::ROTATION, id::GAME_TIMER, id::VELOCITY, id::PLACE, id::ALPHA, id::MODEL] {
        assert!(!calls.iter().any(|c| c.0 == native), "{native:#x}");
    }
    drop(calls);
    assert_eq!(r.engine.replay.holds(), 0);
    // Uma batida sem gravar não avisa, e não há o que rever.
    w.vel.set([0.0; 3]);
    assert!(!has(&go(&mut r, &w, 150, |_| {}), "Batida"));
    assert!(has(&ask(&mut r, &w, Command::Rewatch), "Nenhuma batida"));
    // Ligou e desligou: a memória volta.
    r.menu.toggles[Toggle::Replay as usize] = true;
    go(&mut r, &w, 50, |_| {});
    assert!((1..100_000).contains(&r.engine.replay.holds()));
    r.menu.toggles[Toggle::Replay as usize] = false;
    go(&mut r, &w, 2, |_| {});
    assert_eq!(r.engine.replay.holds(), 0);
}
