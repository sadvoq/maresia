//! Tudo ligado ao mesmo tempo, em ordem sorteada, com carregamento, morte, cena e estrelas no meio:
//! depois de "Desligar tudo", nada pode ficar preso, escondido, lento, forçado ou sobrando.

mod falso;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use falso::*;
use maresia::engine::take;
use maresia::game::{Entity, Game, NONE, id, joaat, vector};
use maresia::menu::*;
use maresia::pistas::Tracks;

const CUTSCENE: u64 = 0x5729_0336_25ED_A6F2;

#[derive(Default)]
struct World {
    born: Cell<u64>,
    alive: RefCell<BTreeSet<u64>>,
    at: RefCell<BTreeMap<u64, [f32; 3]>>,
    seat: Cell<Entity>,
    vel: Cell<[f32; 3]>,
    clock: Cell<u64>,
    minutes: Cell<u32>,
    sky: Cell<u32>,
    stars: Cell<u64>,
    dead: Cell<bool>,
    cutscene: Cell<bool>,
    nobody: Cell<bool>,
    /// O que está fora do normal, por função e entidade: só o que alguém do mod mudou.
    odd: RefCell<BTreeMap<(&'static str, u64), String>>,
}

impl World {
    fn set(&self, what: &'static str, who: u64, normal: bool, now: &[u64]) {
        if normal {
            self.odd.borrow_mut().remove(&(what, who));
        } else {
            self.odd.borrow_mut().insert((what, who), format!("{now:x?}"));
        }
    }
}

fn un(a: u64, b: u64) -> [f32; 3] {
    [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits)
}

fn world() -> (Run, Rc<World>) {
    let r = Run::new();
    r.api.poke(0x20_5000 + 136 * 5 + 0x10, 0x5A67_CA80_1EB4_3EC7);
    let w = Rc::new(World { clock: Cell::new(1000), minutes: Cell::new(845), sky: Cell::new(joaat("am_sunny")), seat: Cell::new(CAR), ..World::default() });
    let s = Rc::clone(&w);
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, hash, a| {
        let yes = |b: bool| Some([u64::from(b), 0]);
        let who = a.first().copied().unwrap_or(0);
        let made = who >= 0x1000 && s.at.borrow().contains_key(&who);
        let one = 1.0f32.to_bits() as u64;
        match hash {
            id::PLAYER_PED if s.nobody.get() => return Some(NONE),
            id::GAME_TIMER => return Some([s.clock.get(), 0]),
            id::VEHICLE => return Some(if who == ME[0] { s.seat.get() } else { NONE }),
            id::IN_SEAT => return Some(if s.seat.get()[0] == who && a[2] == u64::from(u32::MAX) { ME } else { NONE }),
            id::ON_FOOT => return yes(s.seat.get() == NONE),
            id::PUT_IN_CAR => {
                s.seat.set([a[2], a[3]]);
                if let Some(at) = s.at.borrow().get(&a[2]) { fake.at.set(*at) }
            }
            id::STOP_NOW => s.seat.set(NONE),
            id::CREATE_PED | id::CREATE_OBJECT | id::CREATE_CAR => {
                let e = 0x1000 + s.born.get();
                s.born.set(s.born.get() + 1);
                s.alive.borrow_mut().insert(e);
                s.at.borrow_mut().insert(e, fake.at.get());
                fake.poke(0x30_0010, 5 << 16);
                fake.poke(0x30_0028, e);
                fake.poke(0x30_0030, match hash { id::CREATE_PED => 0xA, id::CREATE_CAR => 0xB, _ => 0xC });
                return Some([0x30_0000, 0]);
            }
            id::DELETE_PED | id::DELETE_ANY | id::DELETE_CAR => {
                let e = unsafe { *(who as *const u64) };
                assert!(e >= 0x1000, "apagou quem não era do mod: {e:#x}");
                assert_ne!(e, s.seat.get()[0], "apagou o carro com você dentro");
                s.alive.borrow_mut().remove(&e);
            }
            id::EXISTS if made => return yes(s.alive.borrow().contains(&who)),
            id::IS_PED if made => return yes(a[1] == 0xA),
            id::IS_VEHICLE if made => return yes(a[1] == 0xB),
            id::COORDS if made && s.seat.get()[0] != who => return Some(vector(s.at.borrow()[&who])),
            id::PLACE => {
                let to = un(a[2], a[3]);
                if who == ME[0] || who == s.seat.get()[0] { fake.at.set(to) }
                if made { s.at.borrow_mut().insert(who, to); }
            }
            id::SET_VELOCITY if who == s.seat.get()[0] => s.vel.set(un(a[2], a[3])),
            id::VELOCITY => return Some(vector(s.vel.get())),
            id::SPEED => return Some([u64::from(s.vel.get().iter().map(|c| c * c).sum::<f32>().sqrt().to_bits()), 0]),
            id::RAY_RESULT => {
                unsafe { (a[1] as *mut u64).write(0) };
                return Some([2, 0]);
            }
            id::GAME_CAM => return yes(true),
            id::DEAD => return yes(s.dead.get() && who == ME[0]),
            CUTSCENE => return yes(s.cutscene.get()),
            id::HOURS => return Some([u64::from(s.minutes.get() / 60), 0]),
            id::MINUTES => return Some([u64::from(s.minutes.get() % 60), 0]),
            id::SET_CLOCK => s.minutes.set((a[0] * 60 + a[1]) as u32),
            id::NEXT_WEATHER => return Some([u64::from(s.sky.get()), 0]),
            id::WANTED => return Some([s.stars.get(), 0]),
            id::CLEAR_WANTED => s.stars.set(0),
            id::RAISE_WANTED => s.stars.set(a[2]),
            id::WEATHER => {
                s.sky.set(a[0] as u32);
                s.set("clima preso", 0, a[2] == 0, a);
            }
            h if id::FREE_WEATHER.contains(&h) => s.set("clima preso", 0, true, a),
            id::HOLD_WEATHER => s.set("clima travado", 0, a[0] == 0, a),
            id::PAUSE_CLOCK => s.set("relógio", 0, a[0] == 0, a),
            id::TIME_SCALE => s.set("tempo", 0, a[0] == one, a),
            id::GRAVITY => s.set("gravidade", 0, a[0] == 0, a),
            id::WIND => s.set("vento", 0, a[0] == u64::from((-1.0f32).to_bits()), a),
            id::RENDER_CAMS => s.set("câmera", 0, a[0] == 0, a),
            id::HUD_ON => s.set("tela", 0, a[0] == 1, a),
            id::FOCUS_AT => s.set("foco", 0, false, a),
            id::FOCUS_CLEAR => s.set("foco", 0, true, a),
            id::MAX_WANTED => s.set("teto de estrelas", 0, a[0] >= 5, a),
            id::FREEZE => s.set("preso", who, a[2] == 0, a),
            id::VISIBLE => s.set("invisível", who, a[2] == 1, a),
            id::INVINCIBLE => s.set("indestrutível", who, a[2] == 0, a),
            id::NO_COLLISION | id::COLLISION => s.set("sem colisão", who, a[2] == 1, a),
            id::HAS_GRAVITY | id::CAR_GRAVITY => s.set("sem peso", who, a[2] == 1, a),
            id::POWER => s.set("potência", who, a[2] == one, a),
            id::MIN_FUEL => s.set("combustível", who, a[2] == 0, a),
            id::CAN_RAGDOLL => s.set("não cai", who, a[2] == 1, a),
            id::IGNORE_ALL | id::IGNORE_POLICE if a.len() == 3 => s.set("ignorado", who, a[2] == 0, a),
            _ => return None,
        }
        Some([0, 0])
    }));
    (r, w)
}

struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

fn go(r: &mut Run, w: &World, n: u32) {
    for _ in 0..n {
        let (at, vel) = (r.api.at.get(), w.vel.get());
        r.api.at.set([0, 1, 2].map(|i| at[i] + vel[i] * 0.016));
        w.clock.set(w.clock.get() + 16);
        r.ticks(1);
    }
}

fn load(r: &mut Run, n: u32) {
    for _ in 0..n {
        r.frame += 1;
        let (t, c, q) = take(&mut r.menu);
        r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    }
}

const TOGGLES_HERE: [Toggle; 17] = [
    Toggle::Fuel,
    Toggle::God, Toggle::Invisible, Toggle::Fly, Toggle::NeverWanted, Toggle::CarGod, Toggle::CarFloat, Toggle::FreezeClock, Toggle::HoldWeather,
    Toggle::FreeCam, Toggle::Siege, Toggle::Getaway, Toggle::Replay, Toggle::LiveChase, Toggle::Measure, Toggle::NoRagdoll, Toggle::IgnoreAll,
];
const CHOICES_HERE: [Choice; 7] =
    [Choice::Director, Choice::Speed, Choice::CamTime, Choice::Gravity, Choice::Wind, Choice::Power, Choice::Cuts];

fn step(r: &mut Run, w: &World, d: &mut Dice) -> String {
    let what = d.roll(30);
    match what {
        0..=6 => {
            let t = TOGGLES_HERE[d.roll(TOGGLES_HERE.len())];
            r.menu.toggles[t as usize] ^= true;
            format!("{t:?}={}", r.menu.on(t))
        }
        7..=10 => {
            let c = CHOICES_HERE[d.roll(CHOICES_HERE.len())];
            r.menu.choices[c as usize] = d.roll(c.labels().len());
            format!("{c:?}={}", r.menu.pick(c))
        }
        11..=22 => {
            let all = [
                Command::RaceStart, Command::RaceFinish, Command::Race(0), Command::RaceAgain, Command::RaceStop, Command::StuntMark,
                Command::StuntAgain, Command::Rewatch, Command::Rewatch, Command::Scene(d.roll(10)), Command::SceneUndo, Command::DayRun,
                Command::Film, Command::CameraBack, Command::SixStars, Command::RaiseWanted, Command::ClearWanted, Command::CamMark,
                Command::CamPlay, Command::CamOrbit, Command::Place([900.0, 900.0, 5.0], "Longe"), Command::TeleBack, Command::Boost,
                Command::AllOff, Command::Weather(d.roll(3)), Command::WeatherFree, Command::ClockStep(3), Command::KeepScene, Command::DriveStop,
            ];
            let c = all[d.roll(all.len())];
            r.menu.push(c);
            format!("{c:?}")
        }
        23 => {
            let n = 1 + d.roll(20) as u32;
            load(r, n);
            if d.roll(2) == 0 { w.seat.set(NONE) }
            format!("carregou {n}")
        }
        24 => {
            w.nobody.set(true);
            go(r, w, 5);
            w.nobody.set(false);
            "ninguém".into()
        }
        25 => {
            w.dead.set(true);
            go(r, w, 20);
            w.dead.set(false);
            "morreu".into()
        }
        26 => {
            w.cutscene.set(true);
            go(r, w, 40);
            w.cutscene.set(false);
            "cena do jogo".into()
        }
        27 => {
            w.seat.set(if w.seat.get() == NONE { CAR } else { NONE });
            "entrou ou saiu".into()
        }
        28 => {
            // Corre e bate.
            w.vel.set([0.0, 25.0, 0.0]);
            go(r, w, 130);
            w.vel.set([0.0; 3]);
            go(r, w, 130);
            "bateu".into()
        }
        _ => {
            w.vel.set([0.0, [0.0, 20.0][d.roll(2)], 0.0]);
            "velocidade".into()
        }
    }
}

/// Devolve o que sobrou fora do normal.
fn play(seed: u64, patient: bool) -> Result<(), String> {
    let (mut r, w) = world();
    r.engine.race.tracks = Tracks::default();
    let mut d = Dice(seed);
    let mut story = Vec::new();
    for _ in 0..40 {
        story.push(step(&mut r, &w, &mut d));
        let n = [1, 5, 30, 120, 300][d.roll(5)];
        go(&mut r, &w, n);
    }
    w.vel.set([0.0; 3]);
    w.seat.set(NONE);
    go(&mut r, &w, 5);
    r.menu.push(Command::AllOff);
    go(&mut r, &w, 1500);
    // Desfazer a cena devolve o clima que você tinha escolhido; só depois ele volta a ser do jogo.
    r.menu.push(Command::WeatherFree);
    w.seat.set(NONE);
    go(&mut r, &w, 100);
    if patient {
        std::thread::sleep(std::time::Duration::from_millis(10_200));
        go(&mut r, &w, 40);
    }
    let alive = w.alive.borrow();
    let odd: Vec<String> = w.odd.borrow().iter()
        .filter(|((what, who), _)| (*who < 0x1000 || alive.contains(who)) && (patient || *what != "indestrutível"))
        .map(|((what, who), v)| format!("{what} {who:#x} {v}")).collect();
    if odd.is_empty() && alive.is_empty() && !r.engine.replay.busy() && !r.engine.race.on() && !r.engine.camera.on() && !r.engine.director.on() {
        return Ok(());
    }
    Err(format!("{seed}: {odd:?} vivos {alive:x?}\n  {}", story.join(" | ")))
}

fn many(seeds: std::ops::Range<u64>, patient: bool) {
    let all: Vec<u64> = seeds.collect();
    let bad: Vec<String> = std::thread::scope(|s| {
        let jobs: Vec<_> = all.chunks(all.len().div_ceil(if patient { 64 } else { 8 }))
            .map(|c| s.spawn(move || c.iter().filter_map(|&n| play(n, patient).err()).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} de {}:\n{}", bad.len(), all.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn anything_together_goes_back_to_normal() {
    many(0..160, false);
}

/// `cargo test --test combinacoes -- --ignored`: mais sorteios, e espera os dez segundos da proteção.
#[test]
#[ignore = "demora"]
fn anything_together_goes_back_to_normal_and_mortal() {
    many(1000..1640, true);
}
