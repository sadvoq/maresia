//! O motor contra um jogo de mentira: cada opção liga, desliga e desfaz; nada disso prova o jogo real.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use maresia::data::{REGIONS, WEAPONS};
use maresia::engine::{Engine, money};
use maresia::fly::{Fly, Motion};
use maresia::game::{Api, BUILD, Entity, Game, id};
use maresia::menu::*;

const ME: Entity = [0x11, 0x12];
const CAR: Entity = [0x21, 0x22];
const NEAR: Entity = [0x31, 0x32];
const GUARD: Entity = [0x41, 0x42];
const PARKED: Entity = [0x61, 0x62];

struct Fake {
    calls: RefCell<Vec<(u64, Vec<u64>)>>,
    memory: RefCell<HashMap<u64, u8>>,
    in_car: Cell<bool>,
    ground: Cell<bool>,
    flying: Cell<u32>,
    at: Cell<[f32; 3]>,
    carried: Cell<bool>,
    shooting: Cell<bool>,
    jumping: Cell<bool>,
    air: Cell<bool>,
    internal: RefCell<Vec<u64>>,
    spawns: RefCell<Vec<String>>,
    missing: Cell<bool>,
    wallet: Cell<i64>,
    bank: Cell<i64>,
    run: Cell<f32>,
    hostile: Cell<bool>,
    gone: Cell<bool>,
    /// Carro criado pelo estúdio, e os quadros entregues.
    parked: Cell<bool>,
    dark: Cell<bool>,
    asked: Cell<u32>,
}

impl Fake {
    fn new() -> Self {
        let f = Self {
            calls: RefCell::default(),
            memory: RefCell::default(),
            in_car: Cell::new(false),
            ground: Cell::new(true),
            flying: Cell::new(0),
            at: Cell::new([10.0, 20.0, 5.0]),
            carried: Cell::new(false),
            shooting: Cell::new(false),
            jumping: Cell::new(false),
            air: Cell::new(false),
            internal: RefCell::default(),
            spawns: RefCell::default(),
            missing: Cell::new(false),
            wallet: Cell::new(0),
            bank: Cell::new(0),
            run: Cell::new(1.0),
            hostile: Cell::new(false),
            gone: Cell::new(false),
            parked: Cell::new(false),
            dark: Cell::new(false),
            asked: Cell::new(0),
        };
        // Lista de carros em 0x110000: um, que só aparece quando criado.
        f.poke(0x11_0010, 1);
        f.poke(0x11_0028, PARKED[0]);
        f.poke(0x11_0030, PARKED[1]);
        // Lista de vizinhos em 0x100000: uma entidade.
        f.poke(0x10_0010, 1);
        f.poke(0x10_0028, NEAR[0]);
        f.poke(0x10_0030, NEAR[1]);
        // Programa de script com o tipo da tarefa no registro 3 (número 100 + 3).
        f.poke(0x20_0048, 0x20_1000);
        f.poke(0x20_1008, 0x20_2000);
        f.poke(0x20_2140, 1 << 32);
        f.poke(0x20_2148, 0x20_3000);
        f.poke(0x20_3000, 0x20_4000);
        f.poke(0x20_3010, 100 | (110 << 32));
        f.poke(0x20_4030, 0x20_5000);
        for a in 0..136 * 10 {
            f.memory.borrow_mut().entry(0x20_5000 + a).or_insert(0);
        }
        f.poke(0x20_5000 + 136 * 3 + 0x10, 0xB160_382E_3F59_FF92);
        f.poke(0x20_5000 + 136 * 4 + 0x10, 0x50C4_00F3_3D4A_0D55);
        // Catálogo com duas tintas: vermelho e azul.
        f.poke(0x1000_0000 + 0x0AB8_3EB8, 0x50_0000);
        f.poke(0x1000_0000 + 0x0AB8_3EC0, 0x51_0000);
        f.poke(0x50_0010, 2 << 32);
        f.poke(0x50_0018, 0x50_1000);
        f.poke(0x50_1000, 0x100 | (0x200 << 32));
        for (at, item) in [(0x51_0100, 0xAAA1u64), (0x51_0200, 0xAAA2)] {
            for i in 0..0x74 {
                f.memory.borrow_mut().insert(at + i, 0);
            }
            f.memory.borrow_mut().insert(at + 0x19, 1);
            f.poke(at + 0x20, item);
            f.poke(at + 0x10, 0x52_0000);
        }
        f.poke(0x52_0008, 0xFDB5_08CB << 32);
        // Tarefa em 0x300000, segura pelo número 5.
        for a in 0..0x40 {
            f.memory.borrow_mut().insert(0x30_0000 + a, 0);
        }
        f.poke(0x40_1470, 0x40_2000);
        f.poke(0x40_3610, 0x40_4000);
        f.poke(0x40_3618, 8 << 32);
        f.poke(0x40_4000 + 5 * 8, 0x30_0000 | (1 << 56));
        f
    }
    fn poke(&self, at: u64, v: u64) {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            self.memory.borrow_mut().insert(at + i as u64, b);
        }
    }
    fn last(&self, hash: u64) -> Option<Vec<u64>> {
        self.calls.borrow().iter().rev().find(|c| c.0 == hash).map(|c| c.1.clone())
    }
}

fn v(a: [f32; 3]) -> [u64; 2] {
    maresia::game::vector(a)
}

impl Api for Fake {
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        if self.missing.get() && hash != id::PLAYER_PED {
            return None;
        }
        self.calls.borrow_mut().push((hash, args.to_vec()));
        let yes = |b: bool| [u64::from(b), 0];
        // Os ponteiros são sempre do teste: só escreve onde a função de verdade escreveria.
        let put = |i: usize, w: [u64; 2]| unsafe {
            (args[i] as *mut [u64; 2]).write(w);
        };
        Some(match hash {
            id::PLAYER_PED => ME,
            id::VEHICLE => if self.in_car.get() { CAR } else { [0, 0] },
            id::COORDS if args[0] == PARKED[0] => v([10.0, 30.0, 8.0]),
            id::EXISTS if args[0] == PARKED[0] => yes(self.parked.get()),
            id::IS_PED if args[0] == PARKED[0] => yes(false),
            id::NEARBY_CARS if self.parked.get() => { put(2, [0x11_0000, 0]); [0, 0] }
            id::COORDS if args[0] == NEAR[0] => v([12.0, 20.0, 5.0]),
            id::COORDS => v(self.at.get()),
            id::EXISTS if args[0] == NEAR[0] => yes(!self.gone.get()),
            id::FIGHTING => yes(self.hostile.get()),
            id::MODEL_LOADED | id::SAVE | id::FOCUS_ON | id::SEAT_FREE => yes(true),
            id::HEALTH => [150, 0],
            id::LAST_VEHICLE => NEAR,
            id::VITAL_MAX => [u64::from(100.0f32.to_bits()), 0],
            id::MODEL_SIZE => {
                put(1, v([-1.0, -2.4, -0.7]));
                put(2, v([1.0, 2.3, 0.8]));
                [0, 0]
            }
            id::IS_VEHICLE => yes(args[0] == PARKED[0] || args[0] == NEAR[0] || args[0] == CAR[0]),
            id::CREATE_PED => [0x30_0000, 0],
            id::DELETE_PED | id::DELETE_CAR => { self.gone.set(true); self.parked.set(false); [0, 0] }
            id::SIDE => [0x77, 0],
            id::GROUP => [0x51, 0x52],
            id::PART_SLOT => [args[2], 0],
            id::ITEM_SLOT => [0xFDB5_08CB, 0],
            id::PAINT_RGB => {
                let red = args[0] == 0xAAA1;
                put(1, [if red { 210 } else { 10 }, 0]);
                put(2, [15, 0]);
                put(3, [if red { 15 } else { 230 }, 0]);
                yes(true)
            }
            id::HOURS => [14, 0],
            id::MINUTES => [5, 0],
            id::ON_FOOT => yes(!self.in_car.get()),
            id::EXISTS | id::IS_PED | id::WAYPOINT_ACTIVE | id::COLLISION_LOADED => yes(true),
            id::WAYPOINT => v([500.0, 600.0, 0.0]),
            id::CAM_COORD => v([10.0, 10.0, 5.4]),
            id::CAM_ROTATION => v([0.0, 0.0, 0.0]),
            id::NEARBY_PEDS => { put(2, [0x10_0000, 0]); [0, 0] }
            id::MAX_HEALTH => [200, 0],
            id::GROUND_Z => {
                put(2, [u64::from(7.0f32.to_bits()), 0]);
                yes(self.ground.get())
            }
            id::TELEPORT => {
                let f = |w: u64| f32::from_bits(w as u32);
                self.at.set([f(args[1]), f(args[1] >> 32), f(args[2]) + 0.942]);
                self.flying.set(5);
                [0, 0]
            }
            id::TELEPORT_ACTIVE => {
                let n = self.flying.get();
                self.flying.set(n.saturating_sub(1));
                yes(n > 0)
            }
            id::CARRYING => yes(self.carried.get()),
            id::AMMO_TYPE => [0xABCD, 0],
            id::MAX_AMMO => { put(2, [250, 0]); yes(true) }
            id::WEAPON_IN_HAND => { put(2, [0x6370_1876, 0]); yes(true) }
            id::JUMPING => yes(self.jumping.get()),
            id::IN_AIR => yes(self.air.get()),
            id::SHOOTING => yes(self.shooting.get()),
            id::RAY => [77, 0],
            id::RAY_RESULT => {
                put(1, [1, 0]);
                put(2, v([10.0, 80.0, 5.0]));
                put(4, NEAR);
                [2, 0]
            }
            id::GIVE_ITEM => [0x30_0000, 0],
            _ => [0, 0],
        })
    }
    fn read(&self, addr: u64, out: &mut [u8]) -> bool {
        let m = self.memory.borrow();
        for (i, b) in out.iter_mut().enumerate() {
            match m.get(&(addr + i as u64)) {
                Some(v) => *b = *v,
                None => return false,
            }
        }
        true
    }
    fn build(&self) -> u32 { BUILD }
    fn script_thread(&self) -> u64 { 0x20_0000 }
    fn tls_block(&self) -> u64 { 0x40_0000 }
    fn call_internal(&self, offset: u64, args: &[u64]) -> bool {
        self.internal.borrow_mut().push(offset);
        if args[1] != 0 {
            unsafe { (args[0] as *mut u64).write(5 << 4) };
        }
        true
    }
    fn spawn_vehicle(&self, p: &str) -> bool {
        self.spawns.borrow_mut().push(p.into());
        true
    }
    fn log(&self, _: &str) {}
    fn camera(&self) -> Option<u32> { (!self.missing.get()).then_some(9) }
    fn ask_frame(&self, seq: u32, _: f32) { self.asked.set(seq) }
    fn take_frame(&self, seq: u32) -> Option<maresia::estudio::Frame> {
        let c = if self.dark.get() { 0 } else { 120 };
        (self.asked.get() == seq).then(|| (1382, 777, [c, c / 2, c, 255].repeat(1382 * 777)))
    }
    fn image_base(&self) -> u64 { 0x1000_0000 }
    fn wallet(&self, n: i64) -> Result<(i64, i64), &'static str> {
        let before = self.wallet.get();
        self.wallet.set((before + n).clamp(0, 20_000));
        if self.wallet.get() == before { Err("cheia") } else { Ok((before, self.wallet.get())) }
    }
    fn bank(&self, n: i64) -> Result<i64, &'static str> {
        let paid = n.min(5_000_000);
        self.bank.set(self.bank.get() + paid);
        Ok(paid)
    }
    fn story(&self, ask: maresia::story::Ask) -> String { format!("{ask:?}") }
    fn run_speed(&self, times: f32) -> bool { self.run.set(times); true }
}

struct Run { api: Fake, engine: Engine, menu: Menu, frame: u32 }

impl Run {
    fn new() -> Self {
        let mut r = Self {
            api: Fake::new(),
            engine: Engine::new(std::env::temp_dir().join(format!("maresia-{}-{:?}", std::process::id(), std::thread::current().id())), Arc::new(Fly::default())),
            menu: Menu::default(),
            frame: 0,
        };
        r.ticks(80);
        r
    }
    fn ticks(&mut self, n: u32) -> Vec<String> {
        let mut notes = Vec::new();
        for _ in 0..n {
            self.frame += 1;
            let (t, c, q) = maresia::engine::take(&mut self.menu);
            notes.extend(self.engine.tick(&Game(&self.api), self.frame, 0.016, true, t, c, q));
        }
        notes
    }
    fn ask(&mut self, c: Command, n: u32) -> Vec<String> {
        self.menu.push(c);
        self.ticks(n)
    }
}

fn every_page() -> Vec<Page> {
    let mut pages = vec![Page::Root];
    let mut i = 0;
    while i < pages.len() {
        for item in pages[i].items() {
            if let Kind::Link(p) = item.kind { pages.push(p) }
        }
        i += 1;
    }
    pages
}

#[test]
fn every_page_has_items_and_the_lists_are_whole() {
    let pages = every_page();
    assert!(pages.iter().all(|p| !p.items().is_empty() && !p.title().is_empty()));
    assert!(WEAPONS.len() > 90);
    assert_eq!(REGIONS.iter().flat_map(|r| &r.groups).map(|g| g.places.len()).sum::<usize>(), 1319);
    let cars = pages.iter().flat_map(|p| p.items()).filter(|i| matches!(i.kind, Kind::Run(Command::Spawn(_)))).count();
    assert_eq!(cars, pengvin_mod::vehicles::VEHICLES.len());
}

#[test]
fn turning_everything_off_puts_the_game_back() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.menu.toggles = [true; TOGGLES];
    r.menu.toggles[Toggle::Fly as usize] = false;
    r.menu.choices = [1; CHOICES];
    r.ticks(130);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1);
    r.ask(Command::AllOff, 16);
    for t in Toggle::ALL.iter().filter(|t| t.is_taste()) { r.menu.toggles[*t as usize] = false }
    r.ticks(2);
    let one = 1.0f32.to_bits() as u64;
    for (what, native, value) in [
        ("dano", id::CAN_BE_DAMAGED, 1), ("cair", id::CAN_RAGDOLL, 1), ("visível", id::VISIBLE, 1),
        ("pente", id::INFINITE_CLIP, 0), ("carro", id::INVINCIBLE, 0), ("pneu", id::TYRES_BURST, 1),
        ("tanque", id::MIN_FUEL, 0), ("motor", id::POWER, one), ("velocidade", id::TOP_SPEED, 0),
    ] {
        assert_eq!(r.api.last(native).unwrap()[2], value, "{what}");
    }
    assert_eq!(r.api.last(id::MAX_WANTED).unwrap(), [5]);
    assert_eq!(r.api.last(id::RANDOM_COPS).unwrap(), [1]);
    assert_eq!(r.api.last(id::PAUSE_CLOCK).unwrap(), [0, 0]);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [one]);
    assert_eq!(r.api.last(id::GRAVITY).unwrap(), [0]);
    assert_eq!(r.api.last(id::CAR_GRAVITY).unwrap()[2], 1);
    assert_eq!(r.api.last(id::WIND).unwrap(), [(-1.0f32).to_bits() as u64]);
    assert_eq!(r.api.run.get(), 1.0);
    // Depois de desligado, nenhuma escrita continua.
    r.ticks(5);
    r.api.calls.borrow_mut().clear();
    r.ticks(60);
    let left: BTreeSet<u64> = r.api.calls.borrow().iter().map(|c| c.0).collect();
    assert_eq!(left, BTreeSet::from([id::PLAYER_PED, id::VEHICLE, id::ON_FOOT]));
}

#[test]
fn switched_off_while_loading_is_still_undone() {
    let mut r = Run::new();
    r.menu.choices[Choice::Speed as usize] = 3;
    r.menu.toggles[Toggle::FreezeClock as usize] = true;
    r.ticks(5);
    r.frame += 1;
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, [false; TOGGLES], [0; CHOICES], vec![]);
    r.menu.all_off();
    r.ticks(70);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [1.0f32.to_bits() as u64]);
    assert_eq!(r.api.last(id::PAUSE_CLOCK).unwrap(), [0, 0]);
}

#[test]
fn every_command_answers_with_and_without_the_natives() {
    for missing in [false, true] {
        for in_car in [false, true] {
            for page in every_page() {
                let items = page.items();
                // Nas listas longas, uma basta: o caminho é o mesmo.
                let lists = matches!(page, Page::GunList(_) | Page::CarList(_) | Page::Places(..));
                for item in items.iter().take(if lists { 1 } else { usize::MAX }) {
                    if let Kind::Run(c) = item.kind {
                        let mut r = Run::new();
                        r.api.in_car.set(in_car);
                        r.api.missing.set(missing);
                        let notes = r.ask(c, 2);
                        assert!(!notes.is_empty() && notes.iter().all(|n| !n.is_empty()), "{c:?}");
                        for n in &notes {
                            // A história e a carteira falsas têm respostas próprias.
                            let fake = matches!(c, Command::Story(_)) || n == "cheia";
                            assert!(fake || maresia::idioma::english(n).is_some(), "sem inglês: {n}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn teleport_on_foot_and_by_car_lands_and_gives_damage_back() {
    let mut r = Run::new();
    let notes = r.ask(Command::Waypoint, 200);
    assert!(notes.iter().any(|n| n.starts_with("Chegou")), "{notes:?}");
    assert!((r.api.at.get()[2] - 7.942).abs() < 0.01);

    let mut r = Run::new();
    r.api.in_car.set(true);
    let notes = r.ask(Command::Waypoint, 200);
    assert!(notes.iter().any(|n| n.starts_with("Chegou")), "{notes:?}");
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [CAR[0], CAR[1], 0]);
}

#[test]
fn teleport_without_ground_brings_the_player_home() {
    let mut r = Run::new();
    r.api.ground.set(false);
    let notes = r.ask(Command::Waypoint, 2000);
    assert!(notes.iter().any(|n| n.contains("te trouxe de volta")), "{notes:?}");
    assert_eq!(r.api.at.get()[..2], [10.0, 20.0]);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0, "não fica parado no ar");
}

#[test]
fn a_weapon_is_asked_held_released_and_put_in_hand() {
    let mut r = Run::new();
    let w = &WEAPONS[0];
    r.ask(Command::GiveWeapon(w.hash, w.name), 3);
    let args = r.api.last(id::GIVE_ITEM).unwrap();
    assert_eq!((args[4], args[9], args.len()), (u64::from(w.hash), 103, 10));
    r.ticks(20);
    assert_eq!(*r.api.internal.borrow(), [0x381_A110], "tarefa rodando não é solta");
    r.api.poke(0x30_0010, 5 << 16);
    r.ticks(1);
    assert_eq!(*r.api.internal.borrow(), [0x381_A110, 0x205_D410]);
    r.api.carried.set(true);
    let notes = r.ticks(2);
    assert!(notes.iter().any(|n| n.ends_with("na mão")), "{notes:?}");
    assert_eq!(r.api.last(id::SET_AMMO).unwrap(), [ME[0], ME[1], 0xABCD, 250, 0]);
}

#[test]
fn shots_and_shockwave_reach_the_target() {
    let mut r = Run::new();
    r.api.shooting.set(true);
    r.menu.toggles[Toggle::OneHit as usize] = true;
    r.menu.toggles[Toggle::Explosive as usize] = true;
    r.ticks(3);
    assert_eq!(r.api.last(id::SET_HEALTH).unwrap(), [NEAR[0], NEAR[1], 0, ME[0], ME[1], 0, 0]);
    assert_eq!(r.api.last(id::EXPLOSION).unwrap()[..2], v([10.0, 80.0, 5.0]));
    let notes = r.ask(Command::Shockwave, 1);
    assert_eq!(notes, ["1 pelos ares"]);
    assert_eq!(r.api.last(id::FORCE).unwrap().len(), 13);
}

#[test]
fn super_jump_lifts_protects_the_fall_and_lets_go() {
    let mut r = Run::new();
    r.menu.choices[Choice::Jump as usize] = 2;
    r.ticks(5);
    assert!(r.api.last(id::SET_VELOCITY).is_none());
    r.api.jumping.set(true);
    r.ticks(2);
    r.api.air.set(true);
    r.ticks(20);
    let up = f32::from_bits(r.api.last(id::SET_VELOCITY).unwrap()[3] as u32);
    assert!((up - (2.0f32 * 9.81 * 6.0).sqrt()).abs() < 0.01);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1);
    (r.api.jumping.set(false), r.api.air.set(false));
    r.ticks(20);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1, "ainda protegido ao pousar");
    r.ticks(60);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 0);
    assert_eq!(r.api.last(id::CAN_RAGDOLL).unwrap()[2], 1);
}

#[test]
fn spawn_payload_and_answer() {
    let mut r = Run::new();
    let car = &pengvin_mod::vehicles::VEHICLES[0];
    r.ask(Command::Spawn(car), 1);
    assert_eq!(r.api.spawns.borrow()[0], format!("{:#x} 10 26 5 0", car.key));
    assert!(r.engine.spawn_result("ok").unwrap().contains(car.name));
    assert!(r.engine.spawn_result("ok").is_none());
}

/// Lista cada função chamada e quantos argumentos recebeu, para conferir com a tabela do jogo.
#[test]
fn calls_for_the_signature_check() {
    let mut seen = BTreeSet::new();
    for in_car in [false, true] {
        let mut r = Run::new();
        r.api.in_car.set(in_car);
        r.api.shooting.set(true);
        r.api.carried.set(true);
        r.menu.toggles = [true; TOGGLES];
        r.menu.choices = [1; CHOICES];
        r.ticks(320);
        r.menu.toggles[Toggle::Fly as usize] = false;
        r.ticks(5);
        r.menu.all_off();
        for page in every_page() {
            let lists = matches!(page, Page::GunList(_) | Page::CarList(_) | Page::Places(..));
            for item in page.items().iter().take(if lists { 1 } else { usize::MAX }) {
                if let Kind::Run(c) = item.kind {
                    r.api.gone.set(false);
                    r.ask(c, 20);
                }
            }
        }
        // Um guarda-costas, com e sem carro, brigando e seguindo.
        r.api.gone.set(false);
        r.menu.choices[Choice::Stars as usize] = 5;
        r.ask(Command::RaiseWanted, 1);
        r.api.poke(0x30_0010, 0);
        r.ask(Command::Hire, 3);
        r.api.poke(0x30_0028, GUARD[0]);
        r.api.poke(0x30_0030, GUARD[1]);
        r.api.poke(0x30_0010, 5 << 16);
        r.ticks(40);
        for (car, foe) in [(!in_car, false), (false, true), (false, false)] {
            r.api.in_car.set(car);
            r.api.hostile.set(foe);
            r.ticks(40);
        }
        r.ask(Command::Riot, 1);
        r.ask(Command::Dismiss, 1);
        r.ask(Command::Reveal, 1);
        r.ask(Command::Reveal, 400);
        r.api.carried.set(false);
        r.ask(Command::GiveWeapon(1, "x"), 5);
        seen.extend(r.api.calls.borrow().iter().map(|c| (c.0, c.1.len())));
    }
    if let Ok(path) = std::env::var("MARESIA_CALLS") {
        let text: String = seen.iter().map(|(h, n)| format!("{h:016X} {n}\n")).collect();
        std::fs::write(path, text).unwrap();
    }
}

#[test]
fn money_goes_to_the_wallet_and_the_bank() {
    let mut r = Run::new();
    assert_eq!(r.ask(Command::Cash(5_000), 1), ["Carteira: $5.000"]);
    assert_eq!(r.ask(Command::Bank(1_000_000), 1), ["Depositado: $1.000.000"]);
    let notes = r.ask(Command::Bank(999_999_999), 1);
    assert_eq!(notes, ["Depositado $5.000.000: foi até o limite"]);
    r.menu.toggles[Toggle::FullWallet as usize] = true;
    r.ticks(121);
    assert_eq!(r.api.wallet.get(), 20_000);
    assert_eq!([money(0), money(999), money(-1_000)], ["$0", "$999", "-$1.000"]);
}

#[test]
fn flying_freezes_and_gives_the_body_back() {
    let mut r = Run::new();
    r.menu.toggles[Toggle::Fly as usize] = true;
    r.ticks(3);
    assert!(r.engine.fly.on_foot());
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 1);
    assert_eq!(r.api.last(id::NO_COLLISION).unwrap()[2], 0);
    // Entrou num veículo voando: o corpo volta e o veículo voa.
    r.api.in_car.set(true);
    r.engine.fly.steer(1, Motion { forward: 1.0, ..Motion::default() });
    r.ticks(2);
    assert!(!r.engine.fly.on_foot());
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [ME[0], ME[1], 0]);
    assert_eq!(r.api.last(id::CAR_GRAVITY).unwrap(), [CAR[0], CAR[1], 0]);
    r.menu.toggles[Toggle::Fly as usize] = false;
    r.ticks(2);
    assert_eq!(r.api.last(id::CAR_GRAVITY).unwrap()[2], 1);
    assert_eq!(r.api.last(id::NO_COLLISION).unwrap()[2], 1);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1, "protegido até pousar");
    let v = maresia::fly::velocity(Motion { forward: 1.0, up: 1.0, ..Motion::default() }, [0.0, 1.0, 0.0], 1.0);
    assert!((v[1].hypot(v[2]) - 20.0).abs() < 0.01, "na diagonal não vai mais rápido");
}

#[test]
fn autopilot_follows_the_route_and_gives_the_wheel_back() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.ask(Command::DriveTo, 2);
    let a = r.api.last(id::DRIVE).unwrap();
    assert_eq!((a.len(), a[5], a[6]), (7, 786_603 | 0x400_0000, 1));
    r.engine.takeover = true;
    r.ticks(1);
    assert!(r.api.last(id::STOP_TASKS).is_none(), "o botão que ligou não desliga");
    std::thread::sleep(std::time::Duration::from_millis(1600));
    r.engine.takeover = true;
    assert_eq!(r.ticks(1), ["O volante é seu"]);
    assert_eq!(r.api.last(id::STOP_TASKS).unwrap(), [ME[0], ME[1], 0, 0]);
    r.ask(Command::DriveTo, 1);
    r.api.at.set([505.0, 600.0, 0.0]);
    assert_eq!(r.ticks(20), ["Chegamos"]);
}

#[test]
fn paint_finds_the_closest_ink() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    let red = maresia::paint::COLOURS.iter().position(|c| c.0 == "Vermelho").unwrap();
    let notes = r.ask(Command::Paint(red), 6);
    assert!(notes.contains(&"Pintado: Vermelho".to_string()), "{notes:?}");
    assert_eq!(r.api.last(id::PART_FIT).unwrap(), [CAR[0], CAR[1], 0xAAA1, 0]);
    let blue = maresia::paint::COLOURS.iter().position(|c| c.0 == "Azul").unwrap();
    r.ask(Command::Paint(blue), 2);
    assert_eq!(r.api.last(id::PART_FIT).unwrap()[2], 0xAAA2);
}

#[test]
fn a_bodyguard_is_made_armed_and_sent_after_attackers() {
    let mut r = Run::new();
    r.ask(Command::Hire, 3);
    let a = r.api.last(id::CREATE_PED).unwrap();
    assert_eq!((a.len(), a[13]), (14, 104));
    r.api.poke(0x30_0028, GUARD[0]);
    r.api.poke(0x30_0030, GUARD[1]);
    r.api.poke(0x30_0010, 5 << 16);
    assert_eq!(r.ticks(2), ["Guarda-costas pronto (1 de 4)"]);
    assert_eq!(r.api.last(id::VISIBLE).unwrap(), [GUARD[0], GUARD[1], 1]);
    assert_eq!(r.api.last(id::SET_SIDE).unwrap()[2], 0x77);
    r.api.hostile.set(true);
    r.ticks(31);
    assert_eq!(r.api.last(id::FIGHT).unwrap()[..4], [GUARD[0], GUARD[1], NEAR[0], NEAR[1]]);
}

#[test]
fn revealing_the_map_needs_a_second_press() {
    let mut r = Run::new();
    assert!(r.ask(Command::Reveal, 1)[0].contains("de novo"));
    assert!(r.api.last(id::REVEAL).is_none());
    r.ask(Command::Reveal, 1);
    assert!(r.api.last(id::REVEAL).is_some());
}

/// A lista de veículos do PengVIn traz nome e chave: serve de prova para a conta.
#[test]
fn model_keys_match_the_known_vehicles() {
    for v in pengvin_mod::vehicles::VEHICLES {
        assert_eq!(maresia::game::model_key(v.model), v.key, "{}", v.model);
    }
}

fn studio(name: &str) -> (Run, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("maresia-fotos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut r = Run::new();
    r.engine.studio = maresia::estudio::Studio::new(folder.clone(), folder.join("nenhuma"), Arc::default());
    (r, folder)
}

/// Cria, fotografa, apaga, passa para o próximo; e parar devolve a câmera e o jogador.
#[test]
fn the_studio_photographs_and_gives_everything_back() {
    let (mut r, folder) = studio("boa");
    r.menu.open = true;
    let said = r.ask(Command::Studio, 2);
    assert!(!r.menu.open && said[0].starts_with("Estúdio aberto"), "{said:?}");
    assert!(said.iter().all(|t| maresia::idioma::english(t).is_some()));
    for n in 1..=3 {
        assert_eq!(r.api.spawns.borrow().len(), n);
        assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 1);
        r.api.parked.set(true);
        assert!(r.engine.spawn_result("ok").is_none());
        r.ticks(200);
        assert!(!r.api.parked.get(), "apagou o carro");
    }
    assert_eq!(r.api.last(id::VISIBLE).unwrap()[2], 0, "você fica fora da foto");
    r.engine.studio.stop();
    let said = r.ticks(3);
    assert_eq!(said, ["Estúdio fechado: 3 fotos novas"]);
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 0);
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [ME[0], ME[1], 0]);
    assert_eq!(r.api.last(id::VISIBLE).unwrap()[2], 1);
    assert_eq!(r.api.last(id::PAUSE_CLOCK).unwrap()[0], 0);
    assert_eq!(r.api.last(id::SET_CLOCK).unwrap()[0], 14);
    drop(r);
    let photos: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).collect();
    assert_eq!(photos.len(), 3);
    let (w, h, px) = {
        let mut f = maresia::estudio::open(&photos[0]).unwrap();
        maresia::estudio::round(&mut f, 0.045);
        f
    };
    assert_eq!((w, h, px[3]), (400, 225, 0), "canto redondo");
    let mid = (112 * 400 + 200) * 4;
    assert!(px[mid].abs_diff(120) < 4 && px[mid + 1].abs_diff(60) < 4 && px[mid + 3] == 255);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_studio_gives_up_and_survives_loading() {
    let (mut r, folder) = studio("ruim");
    r.api.dark.set(true);
    r.ask(Command::Studio, 2);
    let mut said = Vec::new();
    for _ in 0..12 {
        r.api.parked.set(true);
        r.engine.spawn_result("ok");
        said.extend(r.ticks(900));
    }
    assert!(said.iter().any(|t| t.starts_with("O estúdio parou")), "{said:?}");
    assert!(!r.engine.studio.on());
    // Carregando no meio: a câmera volta quando o jogador voltar.
    r.ask(Command::Studio, 2);
    r.frame += 1;
    let (t, c, q) = maresia::engine::take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    assert!(!r.engine.studio.on());
    r.ticks(80);
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 0);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0);
    let _ = std::fs::remove_dir_all(folder);
}
