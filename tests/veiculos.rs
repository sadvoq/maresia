//! Oficina, versões, garagem e o carro recém-criado contra um jogo de mentira, com as funções internas
//! de peças simuladas em cima do `Fake`. Nada daqui prova o jogo real.

mod falso;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::Arc;

use falso::*;
use maresia::engine::{Engine, take};
use maresia::estudio::Frame;
use maresia::fly::Fly;
use maresia::game::{Api, BUILD, Entity, Game, id};
use maresia::garagem::{Garage, Saved};
use maresia::menu::*;
use maresia::pecas::{Goal, Op, plan};
use maresia::rastreador;

const ENGINE: u32 = 0x1324_C9DA;
const SPOILER: u32 = 0x8CB8_1681;
const STAGE1: u32 = 0x1D07_C02C;
const STAGE4: u32 = 0x05F7_B77F;
const WING_A: u32 = 0x7000_0001;
const WING_B: u32 = 0x7000_0002;
/// Vem dentro de outra peça: as funções comuns não mexem nela.
const LAYER: u32 = 0x7000_0003;
/// Os vidros de fábrica.
const WINDOWS: u32 = 0x7000_0004;
const TRACKER: u32 = rastreador::ITEMS[1];
const SLOT_OF: &[(u32, u32, bool)] = &[
    (STAGE1, ENGINE, true),
    (STAGE4, ENGINE, true),
    (WING_A, SPOILER, true),
    (WING_B, SPOILER, true),
    (LAYER, 0x659D_A09B, false),
    (TRACKER, rastreador::SLOT, true),
    (maresia::oficina::GLASS, 0xBF7D_CC43, true),
    (maresia::oficina::TYRES, 0xC496_B855, true),
    (maresia::oficina::BODY, 0x7669_4229, true),
    (WINDOWS, 0xBF7D_CC43, false),
];
const BASE: u64 = 0x1000_0000;
const DB: u64 = 0x70_0000;

/// O `Fake` com peças: as de `CAR` e as de `PARKED`.
struct Garagem {
    fake: Fake,
    on: RefCell<[Vec<u32>; 2]>,
    /// As funções comuns fingem que aceitam e não fazem nada.
    deaf: Cell<bool>,
    fault: Cell<bool>,
    /// Uma peça que o jogo nunca põe.
    refused: Cell<u32>,
    /// O carro sumiu: chamar o jogo com ele seria o fim.
    gone: Cell<bool>,
    freed: Cell<u32>,
    listed: Cell<u32>,
}

fn at_of(item: u32) -> u64 {
    DB + 0x100 * (1 + SLOT_OF.iter().position(|s| s.0 == item).unwrap() as u64)
}
fn which(e: u64) -> usize {
    usize::from(e == PARKED[0])
}

impl Garagem {
    fn new() -> Self {
        let fake = Fake::new();
        fake.poke(BASE + 0x0AB8_3EB8, 0x60_0000);
        fake.poke(BASE + 0x0AB8_3EC0, DB);
        fake.poke(0x60_0010, (SLOT_OF.len() as u64) << 32);
        fake.poke(0x60_0018, 0x60_1000);
        for (i, &(item, slot, alone)) in SLOT_OF.iter().enumerate() {
            let at = at_of(item);
            for (j, b) in ((at - DB) as u32).to_le_bytes().into_iter().enumerate() {
                fake.memory.borrow_mut().insert(0x60_1000 + i as u64 * 4 + j as u64, b);
            }
            for j in 0..0x28 { fake.memory.borrow_mut().insert(at + j, 0); }
            fake.memory.borrow_mut().insert(at + 0x19, u8::from(alone));
            fake.poke(at + 0x20, u64::from(item));
            fake.poke(at + 0x10, at + 0x40);
            fake.poke(at + 0x48, u64::from(slot) << 32);
        }
        for i in 0..2u64 {
            fake.poke(0x80_0000 + i * 0x1000 + 0x9C, 1 + i);
            for j in 0..0x20 { fake.memory.borrow_mut().insert(0x90_0000 + i * 0x1000 + 0x280 + j, 0); }
            fake.poke(0x90_0000 + i * 0x1000 + 0x2E0, 0xAB);
        }
        let g = Self {
            fake,
            on: RefCell::new([vec![STAGE1, WING_A, LAYER], vec![STAGE1, WING_A, LAYER]]),
            deaf: Cell::default(), fault: Cell::default(), refused: Cell::default(), gone: Cell::default(), freed: Cell::default(), listed: Cell::default(),
        };
        (g.sync(0), g.sync(1));
        g
    }
    /// A lista na memória, como o jogo guarda.
    fn sync(&self, car: usize) {
        let comp = 0x90_0000 + car as u64 * 0x1000;
        let on = self.on.borrow()[car].clone();
        self.fake.poke(comp + 0x304, on.len() as u64);
        self.fake.poke(comp + 0x308, comp + 0x400);
        for (i, &p) in on.iter().enumerate() { self.fake.poke(comp + 0x400 + i as u64 * 8, at_of(p)); }
    }
    fn marked(&self, item: u32) -> bool {
        self.fake.memory.borrow()[&(at_of(item) + 0x19)] == 1
    }
    fn slot(item: u32) -> u32 {
        SLOT_OF.iter().find(|s| s.0 == item).unwrap().1
    }
    fn put(&self, car: usize, item: u32) {
        let old = self.on.borrow()[car].iter().copied().find(|&o| Self::slot(o) == Self::slot(item));
        if old.is_some_and(|o| !self.marked(o)) { return }
        let mut on = self.on.borrow_mut();
        on[car].retain(|o| Some(*o) != old);
        on[car].push(item);
        drop(on);
        self.sync(car);
    }
    fn remove(&self, car: usize, item: u32) {
        if self.on.borrow()[car].contains(&item) && self.marked(item) {
            self.on.borrow_mut()[car].retain(|o| *o != item);
            self.sync(car);
        }
    }
    fn give(&self, out: u64, items: &[u32]) {
        let at = 0xA0_0000 + u64::from(self.listed.replace(self.listed.get() + 1)) * 0x100;
        for (i, &p) in items.iter().enumerate() {
            for (j, b) in p.to_le_bytes().into_iter().enumerate() {
                self.fake.memory.borrow_mut().insert(at + (i * 4 + j) as u64, b);
            }
        }
        unsafe { (out as *mut [u64; 2]).write([(items.len() as u64) << 32, at]) };
    }
}

impl Api for Garagem {
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        if hash == id::PART_FIT || hash == id::PART_REMOVE || hash == id::PART_SLOT {
            let r = self.fake.call(hash, args)?;
            let (car, item) = (which(args[0]), args[2] as u32);
            let known = SLOT_OF.iter().any(|s| s.0 == item);
            match hash {
                id::PART_SLOT => {
                    let on = self.on.borrow()[car].iter().copied().find(|&p| Self::slot(p) == item);
                    return Some([u64::from(on.unwrap_or(item)), 0]);
                }
                _ if self.deaf.get() || !known || !self.marked(item) => {}
                id::PART_FIT if self.refused.get() == item => {}
                id::PART_FIT => self.put(car, item),
                _ => self.remove(car, item),
            }
            return Some(r);
        }
        if hash == id::EXISTS && self.gone.get() { return Some([0, 0]) }
        self.fake.call(hash, args)
    }
    fn read(&self, addr: u64, out: &mut [u8]) -> bool { self.fake.read(addr, out) }
    fn build(&self) -> u32 { BUILD }
    fn script_thread(&self) -> u64 { self.fake.script_thread() }
    fn tls_block(&self) -> u64 { self.fake.tls_block() }
    fn call_internal(&self, o: u64, a: &[u64]) -> bool { self.fake.call_internal(o, a) }
    fn internal(&self, offset: u64, a: &[u64]) -> Option<u64> {
        if self.fault.get() { return None }
        assert!(!self.gone.get() || offset == 0x04D9_C130, "função interna com um carro que sumiu");
        Some(match offset {
            0x00D3_5050 => 0x80_0000 + which(unsafe { (a[0] as *const u64).read() }) as u64 * 0x1000,
            0x04E6_8150 => 0x90_0000 + (a[0] - 1) * 0x1000,
            0x0381_6DB0 => { self.give(a[1], &[ENGINE, SPOILER, 0x975A_C445, rastreador::SLOT]); 0 }
            0x0381_7190 => {
                let all: Vec<u32> = SLOT_OF.iter().filter(|s| u64::from(s.1) == a[1]).map(|s| s.0).collect();
                self.give(a[2], &all);
                0
            }
            0x04D9_C130 => { self.freed.set(self.freed.get() + 1); 0 }
            _ => panic!("função interna desconhecida {offset:#x}"),
        })
    }
    fn spawn_vehicle(&self, p: &str) -> bool { self.fake.spawn_vehicle(p) }
    fn image_base(&self) -> u64 { BASE }
    fn wallet(&self, n: i64) -> Result<(i64, i64), &'static str> { self.fake.wallet(n) }
    fn bank(&self, n: i64) -> Result<i64, &'static str> { self.fake.bank(n) }
    fn story(&self, ask: maresia::story::Ask) -> String { self.fake.story(ask) }
    fn run_speed(&self, t: f32) -> bool { self.fake.run_speed(t) }
    fn camera(&self) -> Option<u32> { self.fake.camera() }
    fn ask_frame(&self, s: u32, h: f32) { self.fake.ask_frame(s, h) }
    fn take_frame(&self, s: u32) -> Option<Frame> { self.fake.take_frame(s) }
    fn log(&self, _: &str) {}
}

struct Play { api: Garagem, engine: Engine, menu: Menu, frame: u32 }

impl Play {
    fn new() -> Self {
        let mut p = Self { api: Garagem::new(), engine: Engine::new("/nada/lugar.txt".into(), Arc::new(Fly::default())), menu: Menu::default(), frame: 0 };
        // Você está sempre no carro que diz `in_car`, e entra de verdade quando pedem.
        *p.api.fake.extra.borrow_mut() = Some(Box::new(|f, hash, a| match hash {
            id::VEHICLE if f.memory.borrow().get(&0x1).is_some() => Some(PARKED),
            id::PUT_IN_CAR if a[2] == PARKED[0] => { f.poke(0x1, 1); None }
            id::MODEL if a[0] == CAR[0] => Some([pengvin_mod::vehicles::VEHICLES[0].key, 0]),
            _ => None,
        }));
        p.api.fake.in_car.set(true);
        p.ticks(80);
        p
    }
    fn ticks(&mut self, n: u32) -> Vec<String> {
        let mut notes = Vec::new();
        for _ in 0..n {
            self.frame += 1;
            let (t, c, q) = take(&mut self.menu);
            notes.extend(self.engine.tick(&Game(&self.api), self.frame, 0.016, true, t, c, q));
            self.engine.display(&mut self.menu);
        }
        notes
    }
    fn ask(&mut self, c: Command, n: u32) -> Vec<String> {
        self.menu.push(c);
        let notes = self.ticks(n);
        for n in &notes { assert!(maresia::idioma::english(n).is_some(), "sem inglês: {n}"); }
        notes
    }
    fn on(&self, car: usize) -> BTreeSet<u32> { self.api.on.borrow()[car].iter().copied().collect() }
    /// Entra nas páginas pelo rótulo.
    fn open(&mut self, path: &[&str]) {
        self.menu.open = true;
        for label in path {
            for _ in 0..200 {
                let v = self.menu.view().unwrap();
                if v.rows[v.selected - v.top].label == *label { break }
                self.menu.nav(Nav::Down);
            }
            self.menu.nav(Nav::Enter);
            self.ticks(60);
        }
    }
    fn labels(&self) -> Vec<&'static str> { self.menu.view().unwrap().rows.iter().map(|r| r.label).collect() }
    fn born(&mut self, n: u32) -> Vec<String> {
        self.api.fake.parked.set(true);
        self.engine.spawn_result("ok");
        self.ticks(n)
    }
}

fn set<const N: usize>(items: [u32; N]) -> BTreeSet<u32> { BTreeSet::from(items) }

#[test]
fn the_shop_shows_only_what_fits_and_changes_it() {
    let mut p = Play::new();
    p.open(&["Veículos", "Oficina", "Carroceria"]);
    assert_eq!(p.labels(), ["Aerofólio"]);
    p.open(&["Aerofólio"]);
    assert_eq!(p.labels(), ["Original", "Aerofólio 1", "Aerofólio 2"]);
    assert_eq!(p.menu.view().unwrap().rows[1].value, Value::Note("No carro"));
    p.open(&["Aerofólio 2"]);
    assert_eq!(p.on(0), set([STAGE1, WING_B, LAYER]));
    assert_eq!(p.menu.view().unwrap().rows[2].value, Value::Note("No carro"));
    p.menu.nav(Nav::Up);
    p.menu.nav(Nav::Up);
    p.open(&["Original"]);
    assert_eq!(p.on(0), set([STAGE1, WING_A, LAYER]));
    assert!(p.api.freed.get() > 0 && p.api.freed.get() == p.api.listed.get(), "devolve cada lista");
    // Desceu: a vitrine sai do menu.
    p.api.fake.in_car.set(false);
    p.ticks(2);
    assert_eq!(p.labels(), ["Ler as peças do carro"]);
}

#[test]
fn max_tuning_and_back_to_original() {
    let mut p = Play::new();
    assert_eq!(p.ask(Command::Original, 1), ["A oficina não mudou este veículo"]);
    assert_eq!(p.ask(Command::MaxTune, 80).last().unwrap(), "Tunado no máximo");
    assert_eq!(p.on(0), set([STAGE4, WING_A, LAYER]));
    assert_eq!(p.ask(Command::MaxTune, 80).last().unwrap(), "Este veículo já está no máximo");
    p.ask(Command::Shield(3), 80);
    assert!(p.on(0).contains(&maresia::oficina::GLASS));
    assert_eq!(p.ask(Command::Original, 80).last().unwrap(), "Voltou ao original");
    assert_eq!(p.on(0), set([STAGE1, WING_A, LAYER]));
}

/// Só as funções comuns: nada é posto à força, e o que não dá é dito.
#[test]
fn refused_parts_never_leave_a_hole() {
    let mut p = Play::new();
    p.api.refused.set(WING_B);
    assert_eq!(p.ask(Command::Fit(SPOILER, WING_B), 150).last().unwrap(), "O jogo não aceitou esta peça");
    assert_eq!(p.on(0), set([STAGE1, WING_A, LAYER]), "a antiga volta");
    assert_eq!(p.ask(Command::Fit(0x659D_A09B, LAYER), 150).last().unwrap(), "Peça no lugar");
    p.api.deaf.set(true);
    assert_eq!(p.ask(Command::Fit(SPOILER, WING_B), 150).last().unwrap(), "O jogo não aceitou esta peça");
    // Quebrou uma vez: nunca mais chama, e responde.
    p.api.fault.set(true);
    p.ask(Command::Fit(SPOILER, WING_A), 100);
    p.api.fault.set(false);
    assert_eq!(p.ask(Command::MaxTune, 100).last().unwrap(), "Não consegui ler as peças deste veículo");
    // Sem ler o conjunto, a versão não troca o seu carro por outro.
    let first = &pengvin_mod::vehicles::VEHICLES[0];
    let i = maresia::versoes::VERSIONS.iter().position(|v| v.car.key == first.key).unwrap();
    assert_eq!(p.ask(Command::Version(i), 1), ["Não consegui ler as peças deste veículo"]);
    assert!(p.api.fake.spawns.borrow().is_empty());
}

#[test]
fn taking_the_armour_off_keeps_the_windows() {
    for known in [true, false] {
        let mut p = Play::new();
        let glass = if known { WINDOWS } else { maresia::oficina::GLASS };
        p.api.on.borrow_mut()[0] = vec![STAGE1, glass];
        p.api.sync(0);
        if known {
            p.ask(Command::Shield(2), 100);
            assert_eq!(p.on(0), set([STAGE1, WINDOWS, maresia::oficina::BODY]));
        } else {
            p.api.on.borrow_mut()[0].push(maresia::oficina::BODY);
            p.api.sync(0);
        }
        assert_eq!(p.ask(Command::Shield(4), 100).last().unwrap(), "Sem blindagem");
        assert_eq!(p.on(0), set([STAGE1, glass]));
    }
}

#[test]
fn a_car_that_vanishes_while_measured_is_never_asked_about() {
    for wait in 0..12 {
        let mut p = Play::new();
        p.ask(Command::ReadParts, wait);
        p.api.gone.set(true);
        p.ticks(60);
    }
}

#[test]
fn a_passing_car_is_not_the_new_one() {
    let mut p = Play::new();
    p.api.fake.in_car.set(false);
    p.menu.toggles[Toggle::SpawnEnter as usize] = true;
    p.ticks(1);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(|_, hash, _| (hash == id::MODEL).then_some([0x1234, 0])));
    p.ask(Command::Spawn(&pengvin_mod::vehicles::VEHICLES[0]), 1);
    p.born(400);
    assert!(p.api.fake.last(id::PUT_IN_CAR).is_none());
}

#[test]
fn aircraft_in_mixed_lists_are_not_cars() {
    let p = Play::new();
    let find = |m: &str| pengvin_mod::vehicles::VEHICLES.iter().find(|v| v.model == m).unwrap().key;
    let (jet, car) = (find("lazer"), pengvin_mod::vehicles::VEHICLES[0].key);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(move |_, hash, a| (hash == id::MODEL).then_some([if a[0] == CAR[0] { car } else { jet }, 0])));
    assert!(maresia::direcao::road(&Game(&p.api), CAR));
    assert!(!maresia::direcao::road(&Game(&p.api), PARKED));
}

#[test]
fn odd_files_are_read_or_left_alone() {
    let file = std::env::temp_dir().join(format!("maresia-texto-{}.txt", std::process::id()));
    std::fs::write(&file, b"Size = 1\n\xFF\xFE\nSide = 1\n").unwrap();
    let mut m = Menu::default();
    m.load_prefs(&maresia::data::read_text(&file).unwrap());
    assert_eq!((m.pick(Choice::Size), m.pick(Choice::Side)), (1, 1));
    std::fs::write(&file, vec![b'a'; 2 << 20]).unwrap();
    assert!(maresia::data::read_text(&file).is_none());
    std::fs::remove_file(&file).unwrap();
    assert!(maresia::data::read_text(&file).is_none());
}

#[test]
fn a_garage_car_without_parts_survives_the_file() {
    let file = std::env::temp_dir().join(format!("maresia-vazia-{}.txt", std::process::id()));
    let mut g = Garage::open(file.clone());
    g.park(Saved { car: &pengvin_mod::vehicles::VEHICLES[0], kit: 1, parts: vec![] }).unwrap();
    assert_eq!(Garage::open(file.clone()).cars, g.cars);
    assert!(!file.with_extension("antigo").exists());
    std::fs::remove_file(file).unwrap();
}

#[test]
fn a_garage_car_comes_back_equal_and_without_a_tracker() {
    let folder = std::env::temp_dir().join(format!("maresia-garagem-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("garagem.txt");
    let mut p = Play::new();
    p.engine.garage = Garage::open(file.clone());
    p.api.on.borrow_mut()[0] = vec![STAGE4, WING_B, LAYER, TRACKER];
    p.api.sync(0);
    // O catálogo é lido na primeira vez que alguém usa as peças.
    p.ask(Command::ReadParts, 60);
    assert!(p.ask(Command::Park, 2)[0].ends_with("guardado na vaga 1"));
    let saved = Garage::open(file.clone()).cars[0].clone().unwrap();
    assert_eq!(saved.parts, [STAGE4, WING_B, LAYER]);
    p.api.on.borrow_mut()[1] = vec![STAGE1, WING_A, LAYER, TRACKER];
    p.api.sync(1);
    p.ask(Command::SpawnParked(0), 1);
    let notes = p.born(700);
    assert!(notes.contains(&"Veículo da garagem pronto".to_string()), "{notes:?}");
    assert_eq!(p.on(1), set([STAGE4, WING_B, LAYER]));
    p.open(&["Veículos", "Garagem"]);
    assert_eq!(p.labels().len(), 2);
    assert_eq!(p.ask(Command::ClearSpace(0), 1), ["Aperte de novo para apagar da garagem"]);
    assert_eq!(p.ask(Command::ClearSpace(0), 1), ["Vaga liberada"]);
    assert_eq!(p.labels().len(), 1);
    assert_eq!(p.ask(Command::SpawnParked(0), 1), ["Esta vaga está vazia"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_broken_garage_file_never_hurts() {
    let file = std::env::temp_dir().join(format!("maresia-estragada-{}.txt", std::process::id()));
    let model = pengvin_mod::vehicles::VEHICLES[0].model;
    let good = format!("3|{model}|000000AB|0000000A,0000000B");
    let mut bytes = format!("0|{model}|1|2\n99|{model}|1|2\n1|{model}|zz|2\n2|nada|1|2\n|||\n4|{model}|1|2,x\n{good}\n5|{model}|1").into_bytes();
    bytes.extend([0xFF, 0xFE, 0, b'|', b'\n']);
    std::fs::write(&file, bytes).unwrap();
    let mut g = Garage::open(file.clone());
    assert_eq!(g.cars.iter().flatten().count(), 1);
    let saved = g.cars[2].clone().unwrap();
    assert_eq!(saved.parts, [10, 11]);
    for _ in 1..g.cars.len() { g.park(Saved { ..saved.clone() }).unwrap(); }
    assert!(g.park(saved).is_err());
    assert_eq!(Garage::open(file.clone()).cars, g.cars);
    let copy = file.with_extension("antigo");
    assert!(String::from_utf8_lossy(&std::fs::read(&copy).unwrap()).contains("2|nada|1|2"));
    std::fs::remove_file(copy).unwrap();
    std::fs::remove_file(file).unwrap();
}

#[test]
fn a_new_car_takes_you_in_tuned_and_the_previous_one_goes() {
    let mut p = Play::new();
    p.api.fake.in_car.set(false);
    p.api.on.borrow_mut()[1] = vec![STAGE1, LAYER, TRACKER];
    p.api.sync(1);
    p.menu.toggles[Toggle::SpawnEnter as usize] = true;
    p.menu.toggles[Toggle::SpawnTuned as usize] = true;
    p.menu.toggles[Toggle::SpawnReplace as usize] = true;
    p.ticks(1);
    let car = &pengvin_mod::vehicles::VEHICLES[0];
    p.ask(Command::Spawn(car), 1);
    p.born(700);
    assert_eq!(p.api.fake.last(id::PUT_IN_CAR).unwrap(), [ME[0], ME[1], PARKED[0], PARKED[1], 0xFFFF_FFFF]);
    assert_eq!(p.api.fake.last(id::CAR_LOCK).unwrap()[2], 1);
    assert_eq!(p.on(1), set([STAGE4, LAYER]), "no máximo e sem rastreador");
    assert!(p.api.fake.last(id::PRESET_APPLY).is_none(), "o visual não muda");
    assert!(p.api.fake.last(id::KEEP).is_none());
    // Outro: o primeiro some, mas nunca com você dentro.
    p.ask(Command::Spawn(car), 1);
    p.ticks(100);
    assert!(p.api.fake.last(id::KEEP).is_none());
}

#[test]
fn versions_swap_and_never_bring_a_tracker() {
    let mut p = Play::new();
    p.api.fake.poke(0x12_0010, 2);
    p.api.fake.poke(0x12_0028, 0x003B_3671 | (0xF472_39B4 << 32));
    // A primeira tem rastreador de fábrica: só a limpa entra na roda.
    let notes = p.ask(Command::NextVersion, 1);
    assert_eq!(notes, ["Variação 1 de 1"]);
    assert_eq!(p.api.fake.last(id::PRESET_APPLY).unwrap(), [CAR[0], CAR[1], 0xF472_39B4]);
    p.api.on.borrow_mut()[0] = vec![WING_B, TRACKER];
    p.api.sync(0);
    p.ticks(700);
    assert_eq!(p.on(0), set([WING_B]));
    // De outro modelo: não troca nada.
    let other = maresia::versoes::VERSIONS.iter().position(|v| v.name == "Police Lowline").unwrap();
    assert_eq!(p.ask(Command::Version(other), 1), ["Esta versão é de outro modelo"]);
    let key = maresia::versoes::VERSIONS[other].car.key;
    *p.api.fake.extra.borrow_mut() = Some(Box::new(move |_, hash, a| (hash == id::MODEL && a[0] == PARKED[0]).then_some([key, 0])));
    p.ask(Command::SpawnVersion(other), 1);
    assert!(p.api.fake.spawns.borrow()[0].starts_with(&format!("{:#x}", maresia::versoes::VERSIONS[other].car.key)));
    p.born(3);
    assert_eq!(p.api.fake.last(id::PRESET_APPLY).unwrap()[2], u64::from(maresia::versoes::VERSIONS[other].preset()));
}

/// Outro conjunto de fábrica: nasce um carro novo, você passa para ele e o antigo some.
#[test]
fn a_version_of_another_kit_replaces_the_car() {
    let mut p = Play::new();
    let first = &pengvin_mod::vehicles::VEHICLES[0];
    let i = maresia::versoes::VERSIONS.iter().position(|v| v.car.key == first.key).unwrap();
    assert!(p.ask(Command::Version(i), 1)[0].starts_with("Criando"));
    p.ticks(20);
    assert!(p.api.fake.last(id::KEEP).is_none(), "o antigo fica até o novo chegar");
    p.born(3);
    assert_eq!(p.api.fake.last(id::PUT_IN_CAR).unwrap()[2..4], PARKED);
    assert_eq!(p.api.fake.last(id::KEEP).unwrap()[..2], CAR);
    // No jogo de mentira, `CAR` conta como pessoa na hora de apagar.
    assert!(p.api.fake.last(id::DELETE_PED).is_some());
}

#[test]
fn loading_in_the_middle_forgets_the_work() {
    let mut p = Play::new();
    p.ask(Command::Fit(SPOILER, WING_B), 1);
    p.frame += 1;
    p.engine.tick(&Game(&p.api), p.frame, 0.016, false, [false; TOGGLES], [0; CHOICES], vec![]);
    assert!(p.ticks(200).is_empty());
    assert_eq!(p.ask(Command::Original, 1), ["A oficina não mudou este veículo"]);
}

#[test]
fn doors_grip_and_the_last_car() {
    let mut p = Play::new();
    p.ask(Command::OpenDoors, 1);
    assert_eq!(p.api.fake.last(id::OPEN_DOOR).unwrap(), [CAR[0], CAR[1], 5, 0, 0]);
    p.ask(Command::LockCar, 1);
    assert_eq!(p.api.fake.last(id::CAR_LOCK).unwrap()[2], 2);
    p.ask(Command::UnlockCar, 1);
    assert_eq!(p.api.fake.last(id::CAR_LOCK).unwrap()[2], 1);
    assert_eq!(p.ask(Command::BringLast, 1), ["Saia do veículo antes"]);
    // Aderência: empurra para baixo só enquanto ligada.
    let clock = Cell::new(0u64);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(move |_, hash, a| match hash {
        id::GAME_TIMER => { clock.set(clock.get() + 16); Some([clock.get(), 0]) }
        id::MODEL if a[0] == CAR[0] => Some([pengvin_mod::vehicles::VEHICLES[0].key, 0]),
        id::IN_SEAT => Some(ME),
        id::SPEED | id::UPRIGHT => Some([u64::from(if hash == id::SPEED { 40.0f32 } else { 1.0 }.to_bits()), 0]),
        _ => None,
    }));
    p.menu.choices[Choice::Grip as usize] = 3;
    p.ticks(3);
    let a = p.api.fake.last(id::FORCE_CENTRE).unwrap();
    assert!(a.len() == 9 && f32::from_bits(a[4] as u32) < 0.0);
    p.menu.all_off();
    p.ticks(1);
    p.api.fake.calls.borrow_mut().clear();
    p.ticks(5);
    assert!(p.api.fake.last(id::FORCE_CENTRE).is_none());
}

#[test]
fn bringing_the_last_car() {
    let mut r = Run::new();
    r.ask(Command::BringLast, 1);
    let a = r.api.last(id::PLACE).unwrap();
    assert_eq!(a[..2], NEAR);
    assert_eq!(a[2..4], v([10.0, 25.0, 8.0]));
}

#[test]
fn a_plan_takes_first_and_leaves_trackers_out() {
    let slot = |i: u32| i / 10;
    let goal = Goal::Exact(vec![11, 21, TRACKER], None);
    assert_eq!(plan(&goal, &[11, 22], slot), [Op::Take(22), Op::Put(21)]);
    let goal = Goal::Exact(vec![11, 21], Some([1].into()));
    assert_eq!(plan(&goal, &[12, 22], slot), [Op::Take(12), Op::Put(11)]);
}

#[test]
fn every_slot_and_group_has_english_and_the_data_is_whole() {
    use maresia::oficina::{GROUPS, SLOTS, part_name};
    for name in GROUPS.iter().chain(SLOTS.iter().map(|s| &s.1)) {
        assert!(maresia::idioma::english(name).is_some(), "{name}");
        assert!(name.chars().count() <= 28);
    }
    let numbers: BTreeSet<u32> = SLOTS.iter().map(|s| s.0).collect();
    assert_eq!(numbers.len(), SLOTS.len());
    assert!(!numbers.contains(&0x975A_C445), "tira as rodas");
    assert_eq!(part_name(STAGE4), Some("Engine Upgrade Stage 4"));
    assert!(maresia::versoes::VERSIONS.len() > 300);
    assert!(maresia::versoes::VERSIONS.iter().all(|v| v.presets.iter().all(|p| !maresia::versoes::BODYLESS.contains(p))));
    for t in ["Ler as peças do carro", "Nada para este carro", "Original", "No carro", "Versão comum", "Criar de novo ou apagar."] {
        assert!(maresia::idioma::english(t).is_some(), "{t}");
    }
    let _: Entity = CAR;
}
