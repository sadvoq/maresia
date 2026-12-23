//! Um jogo de mentira para os testes do motor. Nada daqui prova o jogo real.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use maresia::engine::Engine;
use maresia::fly::Fly;
use maresia::game::{Api, BUILD, Entity, Game, id};
use maresia::menu::*;

pub const ME: Entity = [0x11, 0x12];
pub const CAR: Entity = [0x21, 0x22];
pub const NEAR: Entity = [0x31, 0x32];
pub const GUARD: Entity = [0x41, 0x42];
pub const PARKED: Entity = [0x61, 0x62];

pub struct Fake {
    pub calls: RefCell<Vec<(u64, Vec<u64>)>>,
    pub memory: RefCell<HashMap<u64, u8>>,
    pub in_car: Cell<bool>,
    pub ground: Cell<bool>,
    pub flying: Cell<u32>,
    pub at: Cell<[f32; 3]>,
    pub carried: Cell<bool>,
    pub shooting: Cell<bool>,
    pub jumping: Cell<bool>,
    pub air: Cell<bool>,
    pub internal: RefCell<Vec<u64>>,
    pub spawns: RefCell<Vec<String>>,
    pub missing: Cell<bool>,
    pub wallet: Cell<i64>,
    pub bank: Cell<i64>,
    pub run: Cell<f32>,
    pub hostile: Cell<bool>,
    pub gone: Cell<bool>,
    /// Carro criado pelo estúdio, e os quadros entregues.
    pub parked: Cell<bool>,
    pub dark: Cell<bool>,
    pub asked: Cell<u32>,
    /// Peça no encaixe do rastreador; `stuck`: só sai trocando a versão.
    pub tracker: Cell<u32>,
    pub stuck: Cell<bool>,
    /// Respostas próprias de um teste: vem antes das de baixo; `None` deixa a resposta comum.
    pub extra: RefCell<Option<Answer>>,
}

pub type Answer = Box<dyn Fn(&Fake, u64, &[u64]) -> Option<[u64; 2]>>;

impl Fake {
    pub fn new() -> Self {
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
            tracker: Cell::new(0),
            stuck: Cell::new(false),
            extra: RefCell::default(),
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
    pub fn poke(&self, at: u64, v: u64) {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            self.memory.borrow_mut().insert(at + i as u64, b);
        }
    }
    pub fn last(&self, hash: u64) -> Option<Vec<u64>> {
        self.calls.borrow().iter().rev().find(|c| c.0 == hash).map(|c| c.1.clone())
    }
}

pub fn v(a: [f32; 3]) -> [u64; 2] {
    maresia::game::vector(a)
}

impl Api for Fake {
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        if self.missing.get() && hash != id::PLAYER_PED {
            return None;
        }
        self.calls.borrow_mut().push((hash, args.to_vec()));
        if let Some(r) = self.extra.borrow().as_ref().and_then(|f| f(self, hash, args)) {
            return Some(r);
        }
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
            id::MODEL if args[0] == PARKED[0] => [pengvin_mod::vehicles::VEHICLES[0].key, 0],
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
            id::PART_SLOT if args[2] == u64::from(maresia::rastreador::SLOT) && self.tracker.get() != 0 => [u64::from(self.tracker.get()), 0],
            id::PART_REMOVE => {
                if !self.stuck.get() && args[2] == u64::from(self.tracker.get()) { self.tracker.set(0) }
                [0, 0]
            }
            id::PRESETS_OF => { put(2, [0x12_0000, 0]); [0, 0] }
            id::PRESET_APPLY => { self.stuck.set(false); [0, 0] }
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

pub struct Run { pub api: Fake, pub engine: Engine, pub menu: Menu, pub frame: u32 }

impl Run {
    pub fn new() -> Self {
        let mut r = Self {
            api: Fake::new(),
            engine: Engine::new(std::env::temp_dir().join(format!("maresia-{}-{:?}", std::process::id(), std::thread::current().id())), Arc::new(Fly::default())),
            menu: Menu::default(),
            frame: 0,
        };
        r.ticks(80);
        r
    }
    pub fn ticks(&mut self, n: u32) -> Vec<String> {
        let mut notes = Vec::new();
        for _ in 0..n {
            self.frame += 1;
            let (t, c, q) = maresia::engine::take(&mut self.menu);
            notes.extend(self.engine.tick(&Game(&self.api), self.frame, 0.016, true, t, c, q));
        }
        notes
    }
    pub fn ask(&mut self, c: Command, n: u32) -> Vec<String> {
        self.menu.push(c);
        self.ticks(n)
    }
}
