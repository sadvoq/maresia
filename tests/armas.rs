//! Armas e combate contra um jogo de mentira. Nada disto prova o jogo real.

mod falso;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::Arc;

use falso::*;
use maresia::arma::{self, Look};
use maresia::bancada::*;
use maresia::engine::Engine;
use maresia::fly::Fly;
use maresia::game::{Api, Entity, Game, NONE, id};
use maresia::menu::*;

const RIFLE: u32 = 0x5DD5_E66D;
const JASON: u64 = 0x072B_3FF4;

#[derive(Clone)]
struct Node { up: usize, item: u32, slot: u32, worn: bool }

/// O inventário do jogo: uma árvore de itens, com o número de cada um no GUID.
struct Shop {
    fake: Fake,
    tree: RefCell<Vec<Node>>,
    hand: Cell<u32>,
    refuse: Cell<bool>,
    closed: Cell<bool>,
    aims: RefCell<Vec<(u32, bool, bool)>>,
}

const fn guid(n: usize) -> Entity { [n as u64 + 1, 0x7700] }
fn index(at: u64) -> Option<usize> {
    let [a, b] = unsafe { (at as *const [u64; 2]).read() };
    (b == 0x7700 && a != 0).then(|| a as usize - 1)
}

impl Shop {
    fn new() -> Self {
        let gun = arma::gun(RIFLE).unwrap();
        let n = |up, item, slot, worn| Node { up, item, slot, worn };
        let tree = vec![
            n(usize::MAX, 0x48C5_8E62, 0, false),
            // O outro personagem vem primeiro, com um guarda-roupa.
            n(0, CHARACTER, 0xD07C_7F8D, false),
            n(1, WARDROBE, WARDROBE_SLOT, false),
            n(2, BODIES[1], 1, true),
            n(0, CHARACTER, 0xDEA7_1BFA, false),
            n(4, WARDROBE, WARDROBE_SLOT, false),
            n(5, BODIES[0], 1, true),
            n(4, LOCKER, 1, false),
            n(7, RIFLE, CARRIED[0], true),
            n(8, gun.base, gun.base_slot, true),
        ];
        Self { fake: Fake::new(), tree: RefCell::new(tree), hand: Cell::new(RIFLE), refuse: Cell::new(false), closed: Cell::new(false), aims: RefCell::default() }
    }
    fn write(&self, n: usize, to: u64) {
        let t = self.tree.borrow();
        let kids = t.iter().filter(|k| k.up == n).count() as u32;
        let mut b = [0u8; 128];
        let up = if t[n].up == usize::MAX { NONE } else { guid(t[n].up) };
        for (at, w) in [(0, guid(n)[0]), (8, guid(n)[1]), (0x14, up[0]), (0x1C, up[1])] {
            b[at..at + 8].copy_from_slice(&w.to_le_bytes());
        }
        for (at, w) in [(0x10, t[n].item), (0x24, t[n].slot), (0x38, kids)] {
            b[at..at + 4].copy_from_slice(&w.to_le_bytes());
        }
        b[0x28] = u8::from(t[n].worn);
        unsafe { (to as *mut [u8; 128]).write(b) };
    }
    fn on(&self, slot: u32) -> Vec<u32> {
        self.tree.borrow().iter().filter(|n| n.slot == slot && n.worn).map(|n| n.item).collect()
    }
}

impl Api for Shop {
    fn call(&self, hash: u64, a: &[u64]) -> Option<[u64; 2]> {
        let yes = |b: bool| Some([u64::from(b), 0]);
        if self.fake.missing.get() {
            return self.fake.call(hash, a);
        }
        let ours = [id::INVENTORY_OF, id::STORY_WHO, id::ITEM_FIND, id::ITEM_RECORD, id::ITEM_CHILD, id::ITEM_EQUIP, id::WEAPON_IN_HAND];
        if !ours.contains(&hash) {
            return self.fake.call(hash, a);
        }
        self.fake.calls.borrow_mut().push((hash, a.to_vec()));
        match hash {
            id::INVENTORY_OF => Some([if self.closed.get() { 0 } else { 7 }, 0]),
            id::STORY_WHO => Some([JASON, 0]),
            id::WEAPON_IN_HAND => { unsafe { (a[2] as *mut u64).write(self.hand.get().into()) }; yes(true) }
            id::ITEM_FIND => { unsafe { (a[4] as *mut [u64; 2]).write(guid(2)) }; yes(true) }
            id::ITEM_RECORD => { let n = index(a[1])?; self.write(n, a[2]); yes(true) }
            id::ITEM_CHILD => {
                let n = index(a[1])?;
                let k = self.tree.borrow().iter().enumerate().filter(|k| k.1.up == n).nth(a[2] as usize).map(|k| k.0);
                if let Some(k) = k { self.write(k, a[3]) }
                yes(k.is_some())
            }
            _ => { let n = index(a[1])?; self.tree.borrow_mut()[n].worn = a[2] != 0; yes(true) }
        }
    }
    fn part_homes(&self, _: u32, _: u32) -> Vec<(Entity, i64)> { vec![([9, 9], 5), (guid(9), 1)] }
    fn book_part(&self, inv: u32, item: u32, slot: u32, owner: Entity) -> bool {
        assert_eq!((inv, owner), (7, guid(9)), "a peça vai na base da arma");
        if self.refuse.get() { return false }
        self.tree.borrow_mut().push(Node { up: 9, item, slot, worn: false });
        true
    }
    fn steady(&self, w: u32, s: bool, r: bool) -> bool { self.aims.borrow_mut().push((w, s, r)); true }
    fn read(&self, at: u64, out: &mut [u8]) -> bool { self.fake.read(at, out) }
    fn build(&self) -> u32 { self.fake.build() }
    fn script_thread(&self) -> u64 { self.fake.script_thread() }
    fn tls_block(&self) -> u64 { self.fake.tls_block() }
    fn call_internal(&self, o: u64, a: &[u64]) -> bool { self.fake.call_internal(o, a) }
    fn spawn_vehicle(&self, p: &str) -> bool { self.fake.spawn_vehicle(p) }
    fn log(&self, _: &str) {}
    fn camera(&self) -> Option<u32> { self.fake.camera() }
    fn ask_frame(&self, seq: u32, s: f32) { self.fake.ask_frame(seq, s) }
    fn take_frame(&self, seq: u32) -> Option<maresia::estudio::Frame> { self.fake.take_frame(seq) }
    fn image_base(&self) -> u64 { self.fake.image_base() }
    fn wallet(&self, n: i64) -> Result<(i64, i64), &'static str> { self.fake.wallet(n) }
    fn bank(&self, n: i64) -> Result<i64, &'static str> { self.fake.bank(n) }
    fn story(&self, ask: maresia::story::Ask) -> String { self.fake.story(ask) }
    fn run_speed(&self, t: f32) -> bool { self.fake.run_speed(t) }
}

struct Play { api: Shop, engine: Engine, menu: Menu, frame: u32, dir: std::path::PathBuf }

impl Play {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("maresia-armas-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = Self { api: Shop::new(), engine: Engine::new(dir.join("lugar.txt"), Arc::new(Fly::default())), menu: Menu::default(), frame: 0, dir };
        p.engine.arsenal = maresia::arsenal::Arsenal::load(p.dir.join("conjuntos.txt"));
        p.ticks(80);
        p
    }
    fn ticks(&mut self, n: u32) -> Vec<String> {
        let mut notes = Vec::new();
        for _ in 0..n {
            self.frame += 1;
            let (t, c, q) = maresia::engine::take(&mut self.menu);
            notes.extend(self.engine.tick(&Game(&self.api), self.frame, 0.016, true, t, c, q));
            self.engine.display(&mut self.menu);
        }
        for n in &notes { assert!(maresia::idioma::english(n).is_some(), "sem inglês: {n}") }
        notes
    }
    fn ask(&mut self, c: Command, n: u32) -> Vec<String> { self.menu.push(c); self.ticks(n) }
    fn set(&mut self, t: Toggle, on: bool) { self.menu.toggles[t as usize] = on }
    fn last(&self, hash: u64) -> Vec<u64> { self.api.fake.last(hash).unwrap_or_default() }
    fn clear(&self) { self.api.fake.calls.borrow_mut().clear() }
    /// Abre a página pelo nome das linhas e devolve o que ela mostra.
    fn go(&mut self, path: &[&str]) {
        self.menu.open = true;
        while !self.menu.view().unwrap().root { self.menu.nav(Nav::Back) }
        for name in path {
            self.pick(name);
            self.menu.nav(Nav::Enter);
            self.ticks(40);
        }
    }
    fn pick(&mut self, name: &str) {
        for _ in 0..200 {
            let v = self.menu.view().unwrap();
            if v.rows[v.selected - v.top].label == name { return }
            self.menu.nav(Nav::Down);
        }
        panic!("não achei {name}");
    }
    fn rows(&self) -> Vec<&'static str> { self.menu.view().unwrap().rows.iter().map(|r| r.label).collect() }
    fn calls(&self, hash: u64) -> usize { self.api.fake.calls.borrow().iter().filter(|c| c.0 == hash).count() }
}

/// As chamadas destes testes, para conferir com a tabela do jogo.
impl Drop for Play {
    fn drop(&mut self) {
        if let Ok(path) = std::env::var("MARESIA_CALLS") {
            use std::io::Write;
            let seen: HashSet<String> = self.api.fake.calls.borrow().iter().map(|c| format!("{:016X} {}\n", c.0, c.1.len())).collect();
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
            file.write_all(seen.into_iter().collect::<String>().as_bytes()).unwrap();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn ready(fitted: Vec<(u32, u32)>) -> Look { Look::Ready { weapon: RIFLE, stored: fitted.clone(), fitted } }

#[test]
fn the_catalog_is_whole_and_translated() {
    let mut guns = 0;
    for w in maresia::data::WEAPONS.iter() {
        let Some(gun) = arma::gun(w.hash) else { continue };
        guns += 1;
        let ids: HashSet<u32> = gun.slots.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), gun.slots.len(), "{}", w.name);
        let look = Look::Ready { weapon: w.hash, fitted: vec![], stored: vec![] };
        let mut pages = vec![Page::GunBench];
        let mut i = 0;
        while i < pages.len() {
            for item in arma::page(pages[i], &look).unwrap() {
                assert!(maresia::idioma::english(item.label).is_some(), "{}", item.label);
                assert!(maresia::idioma::english(item.help).is_some(), "{}", item.help);
                if let Kind::Link(p) = item.kind { pages.push(p) }
            }
            i += 1;
        }
        assert!(arma::page(Page::GunBench, &look).unwrap().len() <= 18, "{}", w.name);
    }
    assert!(guns > 40, "{guns}");
}

#[test]
fn the_best_version_has_the_biggest_magazine_and_what_it_needs() {
    let gun = arma::gun(RIFLE).unwrap();
    let plan = gun.best(&ready(vec![]));
    assert!(!plan.is_empty());
    let mut given = 0;
    for (_, item) in &plan {
        let p = gun.part(*item).unwrap();
        assert_eq!(p.needs & !given, 0, "{} antes do que precisa", p.name);
        given |= p.gives;
    }
    assert!(gun.best(&ready(plan.clone())).is_empty(), "já é a melhor");
    assert!(!gun.stock(&ready(plan)).is_empty());
    assert!(gun.stock(&ready(vec![])).is_empty());
}

#[test]
fn a_part_goes_on_shows_and_comes_off() {
    let mut p = Play::new("peca");
    p.go(&["Armas", "Personalizar a arma"]);
    assert!(p.rows().contains(&"Silenciador"), "{:?}", p.rows());
    let (slot, item) = arma::gun(RIFLE).unwrap().silencer().unwrap();
    let notes = p.ask(Command::GunPart(slot, item), 60);
    assert!(notes.last().unwrap().ends_with(": na arma"), "{notes:?}");
    assert_eq!(p.api.on(slot), [item]);
    let v = p.menu.view().unwrap();
    assert_eq!(v.rows.iter().find(|r| r.label == "Silenciador").unwrap().value, Value::Note("Na arma"));
    // Outro modelo no mesmo lugar: o primeiro sai.
    let other = arma::gun(RIFLE).unwrap().slot(slot).unwrap().parts.iter().find(|p| p.item != item).unwrap().item;
    p.ask(Command::GunPart(slot, other), 60);
    assert_eq!(p.api.on(slot), [other]);
    p.ask(Command::BestGun, 200);
    let notes = p.ask(Command::BestGun, 200);
    assert_eq!(notes, ["Já é a melhor versão"]);
    let notes = p.ask(Command::StockGun, 300);
    assert!(notes.last().unwrap().starts_with("Arma montada"), "{notes:?}");
}

#[test]
fn a_refused_part_says_so_and_a_filled_finish_is_not_tried_again() {
    let mut p = Play::new("recusa");
    p.go(&["Armas", "Personalizar a arma"]);
    let gun = arma::gun(RIFLE).unwrap();
    let (slot, item) = gun.silencer().unwrap();
    p.api.refuse.set(true);
    let notes = p.ask(Command::GunPart(slot, item), 60);
    assert_eq!(notes.last().unwrap(), "O jogo não aceitou esta peça");
    p.api.refuse.set(false);
    let look = ready(vec![]);
    let finish = gun.slots.iter().find(|s| s.is_finish()).unwrap();
    let rows = arma::page(Page::GunSlot(0, finish.id), &look).unwrap();
    let pick = |n: usize| if let Kind::Run(Command::GunPart(_, i)) = rows[n].kind { i } else { panic!() };
    p.ask(Command::GunPart(finish.id, pick(0)), 60);
    let notes = p.ask(Command::GunPart(finish.id, pick(1)), 60);
    assert_eq!(notes.last().unwrap(), "O jogo não aceitou esta peça");
    assert_eq!(p.api.on(finish.id), [pick(0)]);
    assert_eq!(p.api.tree.borrow().iter().filter(|n| n.slot == finish.id).count(), 1);
}

#[test]
fn the_page_follows_the_hand_and_nothing_runs_when_closed() {
    let mut p = Play::new("mao");
    p.go(&["Armas", "Personalizar a arma"]);
    p.api.hand.set(UNARMED);
    p.ticks(40);
    assert_eq!(p.rows(), ["Nenhuma arma na mão"]);
    p.menu.open = false;
    p.ticks(30);
    p.api.fake.calls.borrow_mut().clear();
    p.ticks(60);
    assert_eq!(p.calls(id::ITEM_RECORD) + p.calls(id::WEAPON_IN_HAND), 0);
    // Sem as funções, a página diz por quê.
    let mut p = Play::new("sem");
    p.api.fake.missing.set(true);
    p.go(&["Armas", "Personalizar a arma"]);
    assert_eq!(p.rows(), ["Não dá para mexer agora"]);
}

#[test]
fn loading_forgets_the_gun() {
    let mut p = Play::new("carga");
    p.go(&["Armas", "Personalizar a arma"]);
    let (slot, item) = arma::gun(RIFLE).unwrap().silencer().unwrap();
    p.ask(Command::GunPart(slot, item), 1);
    p.frame += 1;
    let none = p.engine.tick(&Game(&p.api), p.frame, 0.016, false, [false; TOGGLES], [0; CHOICES], vec![Command::LookGun]);
    assert!(none.is_empty(), "{none:?}");
    p.menu.open = false;
    assert!(p.ticks(100).is_empty());
}

#[test]
fn packs_have_known_weapons_and_come_one_by_one() {
    for (name, help, guns) in maresia::arsenal::PACKS {
        assert!(guns.len() <= 6 && maresia::idioma::english(help).is_some(), "{name}");
        for g in guns { assert!(maresia::data::WEAPONS.iter().any(|w| w.hash == *g), "{name} {g:08X}") }
    }
    let mut p = Play::new("pacote");
    p.api.fake.carried.set(true);
    let notes = p.ask(Command::Pack(0), 20);
    assert_eq!(notes.iter().filter(|n| n.ends_with(" na mão")).count(), 5, "{notes:?}");
    assert_eq!(p.last(id::HOLD_WEAPON)[2], u64::from(RIFLE));
    // O furtivo põe os silenciadores depois; o armário de mentira só tem o fuzil.
    let notes = p.ask(Command::Pack(1), 60);
    assert!(notes.iter().any(|n| n.starts_with("Vom Feuer")), "{notes:?}");
}

#[test]
fn a_loadout_is_saved_with_parts_and_comes_back_after_a_restart() {
    let mut p = Play::new("conjunto");
    let only = |_: &Fake, h: u64, a: &[u64]| (h == id::CARRYING).then(|| [u64::from(a[2] == u64::from(RIFLE)), 0]);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(only));
    assert_eq!(p.ask(Command::TakeSet(0), 2), ["Este conjunto está vazio"]);
    p.go(&["Armas", "Personalizar a arma"]);
    let (slot, item) = arma::gun(RIFLE).unwrap().silencer().unwrap();
    p.ask(Command::GunPart(slot, item), 60);
    p.menu.open = false;
    let notes = p.ask(Command::SaveSet(0), 60);
    assert_eq!(notes.last().unwrap(), "Conjunto 1 guardado: 1 armas");
    let notes = p.ask(Command::SaveSet(0), 2);
    assert!(notes[0].contains("Aperte de novo"), "{notes:?}");
    p.engine.arsenal = maresia::arsenal::Arsenal::load(p.dir.join("conjuntos.txt"));
    p.api.tree.borrow_mut().iter_mut().filter(|n| n.item == item).for_each(|n| n.worn = false);
    p.ask(Command::TakeSet(0), 80);
    assert_eq!(p.api.on(slot), [item]);
    // Arquivo estragado: fica o que der para ler.
    let sets = maresia::arsenal::read("0|zz|5DD5E66D:1=2,x|FFFFFFFF\n9|5DD5E66D\nlixo\n");
    assert_eq!(sets[0], [(RIFLE, vec![(1, 2)])]);
    assert!(sets[1].is_empty() && sets[2].is_empty());
}

#[test]
fn recoil_and_spread_follow_the_switches() {
    let mut p = Play::new("recuo");
    p.set(Toggle::NoRecoil, true);
    p.ticks(40);
    assert!(p.api.aims.borrow().iter().all(|a| *a == (RIFLE, false, true)));
    assert!(p.api.aims.borrow().len() >= 3);
    p.ask(Command::AllOff, 2);
    assert_eq!(p.api.aims.borrow().last(), Some(&(0, false, false)));
    let n = p.api.aims.borrow().len();
    p.ticks(60);
    assert_eq!(p.api.aims.borrow().len(), n, "desligado, não mexe mais");
    p.set(Toggle::NoSpread, true);
    p.ticks(2);
    p.frame += 1;
    p.engine.tick(&Game(&p.api), p.frame, 0.016, false, [false; TOGGLES], [0; CHOICES], vec![]);
    p.menu.all_off();
    p.ticks(70);
    assert_eq!(p.api.aims.borrow().last(), Some(&(0, false, false)), "desligado carregando também volta");
}

#[test]
fn telekinesis_grabs_throws_and_lets_go() {
    let mut p = Play::new("tele");
    assert_eq!(p.ask(Command::Grab, 1), ["Ligue a telecinese primeiro"]);
    p.set(Toggle::Telekinesis, true);
    p.ticks(5);
    p.ask(Command::Grab, 1);
    p.clear();
    p.ticks(5);
    assert_eq!(p.last(id::SET_VELOCITY)[0], NEAR[0], "segue a mira");
    assert_eq!(p.ask(Command::Grab, 1).last().unwrap(), "Jogado!");
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 1, "o peso volta");
    p.ticks(40);
    p.clear();
    p.ticks(10);
    assert_eq!(p.calls(id::SET_VELOCITY), 0);
    // Pelo controle: soltar LT larga.
    let tele = Arc::clone(&p.engine.tele);
    assert!(tele.pad(true, true, false));
    p.ticks(3);
    assert!(p.calls(id::SET_VELOCITY) > 0);
    p.clear();
    assert!(!tele.pad(false, false, true));
    p.ticks(3);
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 1);
    // Desligar tudo com algo no ar, e sumir com o alvo na mão.
    p.ask(Command::Grab, 2);
    p.clear();
    p.ask(Command::AllOff, 2);
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 1);
    assert!(!tele.pad(true, true, false), "desligada, RB é do jogo");
    p.set(Toggle::Telekinesis, true);
    p.ticks(2);
    p.ask(Command::Grab, 2);
    p.api.fake.gone.set(true);
    p.ticks(3);
    assert_eq!(p.ask(Command::LetGo, 1), ["Nada na mão"]);
}

/// Com a bagunça ligada junto, só um mexe em cada coisa, e o peso volta quando os dois param.
#[test]
fn powers_and_mayhem_do_not_fight_over_the_same_car() {
    let mut p = Play::new("juntos");
    // O carro da mira está perto, e não é o último que você usou.
    *p.api.fake.extra.borrow_mut() = Some(Box::new(|_, h, a| match h {
        id::LAST_VEHICLE => Some([0, 0]),
        id::VEHICLE if a.first() == Some(&NEAR[0]) => Some([0, 0]),
        _ => None,
    }));
    let weight = |p: &Play| p.api.fake.calls.borrow().iter().rev().find(|c| c.0 == id::HAS_GRAVITY && c.1[0] == NEAR[0]).map(|c| c.1[2]);
    let push = |p: &Play| p.api.fake.calls.borrow().iter().filter(|c| c.0 == id::SET_VELOCITY && c.1[0] == NEAR[0]).count();
    p.set(Toggle::LightCars, true);
    p.ticks(20);
    assert_eq!(weight(&p), Some(0), "leve");
    for t in [Toggle::Telekinesis, Toggle::Tornado, Toggle::CarRain, Toggle::Magnet, Toggle::FlyCars] { p.set(t, true) }
    p.ticks(2);
    p.ask(Command::Grab, 1);
    assert_eq!(weight(&p), Some(1), "a bagunça larga o que está na mão");
    p.clear();
    p.ticks(60);
    assert_eq!(push(&p), 60, "só a telecinese move");
    assert_eq!(weight(&p), None);
    assert_eq!(p.calls(id::PLACE), 0, "a chuva não leva");
    p.ask(Command::LetGo, 1);
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 1);
    p.ticks(20);
    assert_eq!(weight(&p), Some(0), "largado, fica leve de novo");
    p.ask(Command::AllOff, 3);
    assert_eq!(weight(&p), Some(1));
    p.clear();
    p.ticks(20);
    assert_eq!(push(&p), 0);
}

#[test]
fn a_punch_throws_only_after_it_lands() {
    let mut p = Play::new("soco");
    let hurt = std::rc::Rc::new(Cell::new(false));
    let h2 = hurt.clone();
    *p.api.fake.extra.borrow_mut() = Some(Box::new(move |_, h, _| match h {
        id::IN_MELEE => Some([1, 0]),
        id::MELEE_TARGET => Some(NEAR),
        id::HURT_BY => Some([u64::from(h2.replace(false)), 0]),
        _ => None,
    }));
    p.set(Toggle::SuperPunch, true);
    p.ticks(60);
    assert_eq!(p.calls(id::SET_VELOCITY), 0);
    hurt.set(true);
    p.ticks(3);
    let v = p.last(id::SET_VELOCITY);
    assert_eq!(v[0], NEAR[0]);
    assert!(f32::from_bits(v[2] as u32) > 20.0, "para longe de você");
    p.menu.all_off();
    p.ticks(20);
    p.clear();
    hurt.set(true);
    p.ticks(20);
    assert_eq!(p.calls(id::SET_VELOCITY), 0);
}

#[test]
fn special_shots_do_their_thing_and_clean_up() {
    let mut p = Play::new("tiros");
    p.api.fake.shooting.set(true);
    for t in [Toggle::Incendiary, Toggle::GravityGun, Toggle::TeleShot, Toggle::AimHelp] { p.set(t, true) }
    p.ticks(4);
    assert_eq!(p.last(id::SCRIPT_FIRE).len(), 6);
    assert_eq!(p.last(id::PLACE)[0], ME[0]);
    assert!(p.calls(id::SET_VELOCITY) > 0, "flutua");
    p.api.fake.shooting.set(false);
    p.ask(Command::AllOff, 3);
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 1);
    p.clear();
    p.ticks(30);
    assert_eq!(p.calls(id::SET_VELOCITY) + p.calls(id::SCRIPT_FIRE), 0);
}

#[test]
fn the_aim_help_only_hits_who_attacks_you() {
    let mut p = Play::new("mira");
    // Os dois raios do tiro passam direto; o terceiro, até a pessoa, chega nela.
    let rays = Cell::new(0);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(move |f, h, a| match h {
        id::COORDS if a[0] == NEAR[0] => Some(v([10.0, 40.0, 5.4])),
        id::IS_VEHICLE => Some([0, 0]),
        id::RAY_RESULT if f.hostile.get() && rays.replace(rays.get() + 1) % 3 != 2 => Some([1, 0]),
        id::RAY_RESULT if !f.hostile.get() => Some([1, 0]),
        _ => None,
    }));
    p.set(Toggle::AimHelp, true);
    p.api.fake.shooting.set(true);
    p.ticks(3);
    assert_eq!(p.calls(id::SET_HEALTH), 0, "quem não te ataca fica fora");
    p.api.fake.hostile.set(true);
    std::thread::sleep(std::time::Duration::from_millis(90));
    p.ticks(1);
    assert_eq!(p.last(id::SET_HEALTH), [NEAR[0], NEAR[1], 110, ME[0], ME[1], 0, 0]);
}

#[test]
fn the_car_gun_makes_hides_fires_and_deletes() {
    let mut p = Play::new("carros");
    p.api.fake.poke(0x30_0010, 0);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(|_, h, _| match h {
        id::CREATE_CAR => Some([0x30_0000, 0]),
        _ => None,
    }));
    p.set(Toggle::CarGun, true);
    p.ticks(5);
    assert_eq!(p.last(id::CREATE_CAR).len(), 14);
    p.api.fake.poke(0x30_0028, 0x71);
    p.api.fake.poke(0x30_0030, 0x72);
    p.api.fake.poke(0x30_0010, 5 << 16);
    p.ticks(5);
    assert_eq!(p.last(id::VISIBLE), [0x71, 0x72, 0]);
    p.api.fake.shooting.set(true);
    p.ticks(3);
    assert_eq!(p.last(id::VISIBLE), [0x71, 0x72, 1]);
    assert_eq!(p.last(id::SET_VELOCITY)[0], 0x71);
    p.api.fake.shooting.set(false);
    p.clear();
    p.ask(Command::AllOff, 4);
    assert!(p.calls(id::DELETE_CAR) + p.calls(id::DELETE_PED) > 0);
}

#[test]
fn landing_blasts_grow_with_the_fall_and_need_protection() {
    let mut p = Play::new("pouso");
    p.set(Toggle::BlastLanding, true);
    let fall = |p: &mut Play| {
        p.api.fake.air.set(true);
        p.api.fake.at.set([10.0, 20.0, 25.0]);
        p.ticks(3);
        p.api.fake.air.set(false);
        p.api.fake.at.set([10.0, 20.0, 5.0]);
        p.clear();
        p.ticks(5);
        p.calls(id::EXPLOSION)
    };
    assert_eq!(fall(&mut p), 0, "sem proteção não explode");
    p.set(Toggle::God, true);
    assert!(fall(&mut p) >= 1);
    p.set(Toggle::BlastLanding, false);
    assert_eq!(fall(&mut p), 0);
}

#[test]
fn everything_survives_missing_natives() {
    let mut p = Play::new("nada");
    p.api.fake.missing.set(true);
    p.menu.toggles = [true; TOGGLES];
    p.set(Toggle::Fly, false);
    p.ticks(60);
    for c in [Command::Grab, Command::LetGo, Command::Pack(0), Command::SaveSet(1), Command::BestGun] {
        assert!(!p.ask(c, 3).is_empty(), "{c:?}");
    }
    p.ask(Command::AllOff, 300);
}

#[test]
fn a_loadout_saved_after_being_someone_else_keeps_its_parts() {
    let mut p = Play::new("outrocorpo");
    let animal = std::rc::Rc::new(Cell::new(true));
    let who = std::rc::Rc::clone(&animal);
    *p.api.fake.extra.borrow_mut() = Some(Box::new(move |_, h, a| match h {
        id::CARRYING => Some([u64::from(a[2] == u64::from(RIFLE)), 0]),
        id::PLAYER_PED if who.get() => Some([0x71, 0x72]),
        _ => None,
    }));
    let (slot, item) = arma::gun(RIFLE).unwrap().silencer().unwrap();
    p.api.tree.borrow_mut().push(Node { up: 9, item, slot, worn: true });
    p.api.closed.set(true);
    p.ask(Command::LookGun, 5);
    p.ticks(20);
    p.api.closed.set(false);
    animal.set(false);
    p.ask(Command::SaveSet(0), 60);
    let text = std::fs::read_to_string(p.dir.join("conjuntos.txt")).unwrap();
    assert_eq!(maresia::arsenal::read(&text)[0], [(RIFLE, vec![(slot, item)])]);
}

#[test]
fn parts_of_an_unknown_weapon_do_not_jam_the_bench() {
    let mut p = Play::new("desconhecida");
    let odd = maresia::data::WEAPONS.iter().find(|w| arma::gun(w.hash).is_none()).unwrap().hash;
    p.api.tree.borrow_mut().push(Node { up: 7, item: odd, slot: CARRIED[0], worn: true });
    p.api.fake.carried.set(true);
    std::fs::write(p.dir.join("conjuntos.txt"), format!("0|{odd:08X}:1=2")).unwrap();
    p.engine.arsenal = maresia::arsenal::Arsenal::load(p.dir.join("conjuntos.txt"));
    p.ask(Command::TakeSet(0), 80);
    let (slot, item) = arma::gun(RIFLE).unwrap().silencer().unwrap();
    assert_eq!(p.ask(Command::GunPart(slot, item), 1), ["Mexendo na arma..."]);
}

#[test]
fn a_special_gun_stays_special_when_the_part_is_refused() {
    let mut p = Play::new("especial");
    let gun = arma::gun(RIFLE).unwrap();
    p.api.tree.borrow_mut()[9].worn = false;
    p.api.tree.borrow_mut().push(Node { up: 8, item: 0x1234_5678, slot: gun.base_slot, worn: true });
    p.api.refuse.set(true);
    let (slot, item) = gun.silencer().unwrap();
    let notes = p.ask(Command::GunPart(slot, item), 60);
    assert_eq!(notes.last().unwrap(), "O jogo não aceitou esta peça");
    assert_eq!(p.api.on(gun.base_slot), [0x1234_5678]);
}

#[test]
fn a_loading_lets_go_of_what_floated() {
    let mut p = Play::new("solta");
    p.set(Toggle::Telekinesis, true);
    p.ticks(5);
    p.ask(Command::Grab, 5);
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 0);
    p.frame += 1;
    let (t, c, q) = maresia::engine::take(&mut p.menu);
    p.engine.tick(&Game(&p.api), p.frame, 0.016, false, t, c, q);
    p.ticks(80);
    assert_eq!(*p.last(id::CAR_GRAVITY).last().unwrap(), 1);
    assert_eq!(p.ask(Command::LetGo, 1), ["Nada na mão"]);
}
