//! Virar outra pessoa e voltar, contra um jogo de mentira com corpos; nada disso prova o jogo real.

mod falso;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use falso::{Fake, ME, v};
use maresia::animacoes::{PLAY, PLAYING, SCENES};
use maresia::corpo::{BODIES, LEADS, n};
use maresia::cuidados::{DROWNS, KNOCKED_OFF, WASH};
use maresia::engine::{Engine, take};
use maresia::fly::Fly;
use maresia::game::{Entity, Game, id, model_key};
use maresia::menu::*;
use maresia::pessoas::{PEOPLE, Person};

const LUCIA: Entity = [0xB1, 0xB2];
const RECORDS: [Entity; 2] = [[0xC1, 1], [0xC2, 2]];

/// Quem existe, onde está e quem é o jogador.
struct World {
    player: Cell<Entity>,
    peds: RefCell<BTreeMap<u64, ([f32; 3], u64)>>,
    hidden: RefCell<BTreeSet<u64>>,
    records: RefCell<[Entity; 2]>,
    /// O que está acontecendo agora: funções do jogo que respondem sim.
    on: RefCell<BTreeSet<u64>>,
    dead: RefCell<BTreeSet<u64>>,
    /// O jogo não passa o controle.
    stubborn: Cell<bool>,
    next: Cell<u64>,
    moved: Cell<bool>,
}

struct Play { api: Fake, w: Rc<World>, engine: Engine, menu: Menu, frame: u32, dir: PathBuf }

fn at(a: &[u64]) -> [f32; 3] {
    [f32::from_bits(a[1] as u32), f32::from_bits((a[1] >> 32) as u32), f32::from_bits(a[2] as u32)]
}

fn answer(w: &World, f: &Fake, hash: u64, a: &[u64]) -> Option<[u64; 2]> {
    let yes = |b: bool| Some([u64::from(b), 0]);
    let known = |e: u64| w.peds.borrow().contains_key(&e);
    match hash {
        id::PLAYER_PED => Some(w.player.get()),
        n::MODEL_IS_PED | n::HUMAN | n::RECORD_VALID | n::SWAP_READY => yes(true),
        id::EXISTS if a[0] < 0x31 || a[0] > 0x90 => yes(known(a[0])),
        id::COORDS if known(a[0]) => Some(v(w.peds.borrow()[&a[0]].0)),
        id::MODEL if known(a[0]) => Some([w.peds.borrow()[&a[0]].1, 0]),
        id::DEAD => yes(w.dead.borrow().contains(&a[0])),
        PLAYING | n::PHONE | n::CUTSCENE | n::SAVE_QUEUED | n::FADED_OUT => yes(w.on.borrow().contains(&hash)),
        id::VISIBLE => {
            if a[2] == 0 { w.hidden.borrow_mut().insert(a[0]); } else { w.hidden.borrow_mut().remove(&a[0]); }
            None
        }
        n::PUT | id::PLACE => {
            let to = at(&[0, a[2], a[3]]);
            if let Some(p) = w.peds.borrow_mut().get_mut(&a[0]) { p.0 = to }
            w.moved.set(true);
            None
        }
        n::CONTROL => {
            // Mover e passar o controle no mesmo quadro derruba o jogo de verdade.
            assert!(!w.moved.get(), "moveu e passou o controle no mesmo quadro");
            assert!(known(a[1]), "controle para quem não existe");
            if !w.stubborn.get() { w.player.set([a[1], a[2]]) }
            None
        }
        id::CREATE_PED => {
            let e = w.next.get();
            w.next.set(e + 2);
            w.peds.borrow_mut().insert(e, ([10.0, 20.0, 5.0], a[0]));
            f.poke(0x30_0010, 5 << 16);
            f.poke(0x30_0028, e);
            f.poke(0x30_0030, e + 1);
            None
        }
        id::DELETE_PED => {
            // A função recebe o endereço de quem apagar; quem importa é o que o teste sabe.
            let e = unsafe { *(a[0] as *const u64) };
            w.peds.borrow_mut().remove(&e);
            Some([0, 0])
        }
        n::RECORD => Some(RECORDS[LEADS.iter().position(|l| u64::from(*l) == a[0])?]),
        n::RECORD_PED => Some(w.records.borrow()[RECORDS.iter().position(|r| r[0] == a[0])?]),
        n::RECORD_OF => Some(w.records.borrow().iter().position(|r| r[0] == a[0]).map_or([0, 0], |i| RECORDS[i])),
        n::RECORD_NAME => Some([u64::from(LEADS[RECORDS.iter().position(|r| r[0] == a[0])?]), 0]),
        n::RECORD_SPAWN => {
            let i = RECORDS.iter().position(|r| r[0] == a[0])?;
            if w.records.borrow()[i] == [0, 0] {
                let e = w.next.get();
                w.next.set(e + 2);
                w.peds.borrow_mut().insert(e, ([0.0; 3], BODIES[i]));
                w.records.borrow_mut()[i] = [e, e + 1];
            }
            None
        }
        n::RECORD_DESPAWN => {
            let i = RECORDS.iter().position(|r| r[0] == a[0])?;
            let old = std::mem::replace(&mut w.records.borrow_mut()[i], [0, 0]);
            w.peds.borrow_mut().remove(&old[0]);
            None
        }
        _ => None,
    }
}

impl Play {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("maresia-pessoa-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = Rc::new(World {
            player: Cell::new(ME),
            peds: RefCell::new(BTreeMap::from([(ME[0], ([10.0, 20.0, 5.0], BODIES[0])), (LUCIA[0], ([90.0, 20.0, 5.0], BODIES[1]))])),
            hidden: RefCell::default(),
            records: RefCell::new([ME, LUCIA]),
            on: RefCell::default(),
            dead: RefCell::default(),
            stubborn: Cell::new(false),
            next: Cell::new(0xA01),
            moved: Cell::new(false),
        });
        let api = Fake::new();
        let world = Rc::clone(&w);
        *api.extra.borrow_mut() = Some(Box::new(move |f, hash, a| answer(&world, f, hash, a)));
        let mut p = Self { api, w, engine: Self::engine(&dir), menu: Menu::default(), frame: 0, dir };
        p.ticks(80);
        p
    }
    fn engine(dir: &std::path::Path) -> Engine {
        Engine::new(dir.join("lugar.txt"), Arc::new(Fly::default()))
    }
    fn step(&mut self, here: bool) -> Vec<String> {
        self.frame += 1;
        self.w.moved.set(false);
        let (t, c, q) = take(&mut self.menu);
        let notes = self.engine.tick(&Game(&self.api), self.frame, 0.016, here, t, c, q);
        for n in &notes { assert!(maresia::idioma::english(n).is_some(), "sem inglês: {n}") }
        notes
    }
    fn ticks(&mut self, n: u32) -> Vec<String> {
        (0..n).flat_map(|_| self.step(true)).collect()
    }
    fn ask(&mut self, c: Command, n: u32) -> Vec<String> {
        self.menu.push(c);
        self.ticks(n)
    }
    fn become_one(&mut self) -> Entity {
        let notes = self.ask(Command::Become(who(0)), 60);
        assert_eq!(notes.last().unwrap(), "Agora você é: Boobie Ike", "{notes:?}");
        assert_ne!(self.me(), ME);
        self.me()
    }
    fn me(&self) -> Entity { self.w.player.get() }
    fn hidden(&self, e: Entity) -> bool { self.w.hidden.borrow().contains(&e[0]) }
    fn alive(&self, e: Entity) -> bool { self.w.peds.borrow().contains_key(&e[0]) }
    fn place(&self, e: Entity) -> [f32; 3] { self.w.peds.borrow()[&e[0]].0 }
    fn marker(&self) -> bool { self.dir.join("corpo.txt").exists() }
    /// Você é você, à vista, sem sobrar o outro corpo nem o aviso em disco.
    fn whole(&self, other: Entity) {
        assert_eq!(self.me(), ME);
        assert!(!self.hidden(ME) && !self.alive(other) && !self.marker());
        assert_eq!(self.api.calls.borrow().iter().rfind(|c| c.0 == id::FREEZE && c.1[0] == ME[0]).unwrap().1[2], 0);
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        // As funções chamadas, para conferir os argumentos fora daqui.
        if let Ok(path) = std::env::var("MARESIA_CALLS_MORE") {
            use std::io::Write;
            let seen: BTreeSet<_> = self.api.calls.borrow().iter().map(|c| (c.0, c.1.len())).collect();
            let text: String = seen.iter().map(|(h, n)| format!("{h:016X} {n}\n")).collect();
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(text.as_bytes()));
        }
    }
}

fn who(group: usize) -> &'static Person { &PEOPLE[group].1[0] }

#[test]
fn the_lists_have_no_repeats_and_short_names() {
    let all: Vec<_> = PEOPLE.iter().flat_map(|g| g.1).collect();
    assert!(all.len() > 100);
    let models: BTreeSet<_> = all.iter().map(|p| model_key(p.model)).collect();
    assert_eq!(models.len(), all.len());
    for p in all { assert!(p.name.chars().count() <= 28, "{}", p.name) }
}

#[test]
fn becoming_someone_hides_you_and_going_back_undoes_it() {
    let mut p = Play::new("ida");
    let new = p.become_one();
    p.ticks(10);
    assert!(p.hidden(ME) && p.alive(ME) && !p.hidden(new) && p.marker());
    assert!(p.place(ME)[2] < p.place(new)[2] - 20.0, "o de verdade fica embaixo do chão");
    let notes = p.ask(Command::BackToYou, 60);
    assert_eq!(notes, ["Voltando...", "Você voltou a ser você"]);
    p.whole(new);
    assert!((p.place(ME)[0] - 10.0).abs() < 0.1);
    assert_eq!(p.ask(Command::BackToYou, 3), ["Você já é Jason"]);
}

#[test]
fn another_one_replaces_the_first_and_all_off_returns() {
    let mut p = Play::new("outra");
    let first = p.become_one();
    p.ask(Command::BecomeAgain, 60);
    let second = p.me();
    assert!(second != first && !p.alive(first) && p.alive(ME) && p.hidden(ME));
    p.ask(Command::AllOff, 80);
    p.whole(second);
}

#[test]
fn death_phone_scene_and_save_bring_you_back() {
    for what in [n::PHONE, n::CUTSCENE, n::SAVE_QUEUED, id::DEAD] {
        let mut p = Play::new(&format!("volta{what:x}"));
        let new = p.become_one();
        if what == id::DEAD { p.w.dead.borrow_mut().insert(new[0]); } else { p.w.on.borrow_mut().insert(what); }
        p.ticks(260);
        p.whole(new);
    }
}

#[test]
fn loading_in_the_middle_never_leaves_you_in_the_wrong_body() {
    for wait in [1, 3, 5, 8, 12, 40, 60] {
        let mut p = Play::new(&format!("carga{wait}"));
        p.ask(Command::Become(who(0)), wait);
        for _ in 0..5 { p.step(false); }
        p.ticks(400);
        assert_eq!(p.me(), ME, "{wait}");
        assert!(!p.hidden(ME) && !p.marker(), "{wait}");
        assert_eq!(p.w.peds.borrow().len(), 2, "sobrou alguém: {wait}");
    }
}

#[test]
fn loading_while_changing_bodies_again_leaves_nobody_behind() {
    for wait in [2, 4, 6, 10, 20] {
        let mut p = Play::new(&format!("denovo{wait}"));
        p.become_one();
        p.ask(Command::BecomeAgain, wait);
        for _ in 0..5 { p.step(false); }
        p.ticks(400);
        assert!(p.me() == ME && !p.hidden(ME) && !p.marker(), "{wait}");
        assert_eq!(p.w.peds.borrow().len(), 2, "{wait}");
    }
}

#[test]
fn animations_stop_when_you_walk_ask_or_get_in_a_car() {
    let dance = SCENES[0].scenes[0].hash;
    let stops = |p: &Play| p.api.calls.borrow().iter().filter(|c| c.0 == id::STOP_TASKS).count();
    let mut p = Play::new("danca");
    assert_eq!(p.ask(Command::AnimAgain, 1), ["Escolha uma animação primeiro"]);
    p.w.on.borrow_mut().insert(PLAYING);
    p.ask(Command::Animate(dance), 60);
    assert_eq!(p.api.last(PLAY).unwrap()[2..], [u64::from(dance), 0xFFFF_FFFF, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
    assert_eq!(stops(&p), 1);
    p.engine.walked = true;
    p.ticks(1);
    assert_eq!(stops(&p), 2);
    assert_eq!(p.ask(Command::AnimStop, 1), ["Nenhuma animação para parar"]);
    p.ask(Command::AnimAgain, 10);
    assert_eq!(p.ask(Command::AnimStop, 1), ["Animação parada"]);
    p.ask(Command::Animate(dance), 10);
    p.ask(Command::AllOff, 1);
    assert_eq!(p.ask(Command::AnimStop, 1), ["Nenhuma animação para parar"]);
    p.ask(Command::Animate(dance), 10);
    p.api.in_car.set(true);
    p.ticks(1);
    assert_eq!(p.ask(Command::AnimStop, 1), ["Nenhuma animação para parar"]);
    assert_eq!(p.ask(Command::Animate(dance), 1), ["Saia do veículo antes"]);
    p.api.in_car.set(false);
    p.w.on.borrow_mut().clear();
    assert_eq!(p.ask(Command::Animate(dance), 250).last().unwrap(), "O jogo não fez esta com quem você é agora");
}

#[test]
fn a_restart_in_another_body_finds_the_way_home() {
    let mut p = Play::new("reinicio");
    let new = p.become_one();
    // O save trouxe o corpo trocado; o personagem não está no mundo.
    p.engine = Play::engine(&p.dir);
    p.w.records.borrow_mut()[0] = [0, 0];
    p.w.peds.borrow_mut().remove(&ME[0]);
    p.ticks(500);
    assert_eq!(p.me(), p.w.records.borrow()[0]);
    assert!(!p.alive(new) && !p.marker() && !p.hidden(p.me()));
}

#[test]
fn if_the_game_loses_your_character_its_record_brings_it() {
    let mut p = Play::new("sumiu");
    let new = p.become_one();
    p.w.peds.borrow_mut().remove(&ME[0]);
    p.w.records.borrow_mut()[0] = [0, 0];
    p.ask(Command::BackToYou, 200);
    assert_eq!(p.me(), p.w.records.borrow()[0]);
    assert!(!p.alive(new) && !p.marker());
}

#[test]
fn a_refused_control_changes_nothing_and_the_return_can_be_tried_again() {
    let mut p = Play::new("teimoso");
    p.w.stubborn.set(true);
    let notes = p.ask(Command::Become(who(0)), 200);
    assert_eq!(notes.last().unwrap(), "O jogo não passou o controle");
    assert_eq!((p.me(), p.w.peds.borrow().len(), p.marker()), (ME, 2, false));
    p.w.stubborn.set(false);
    let new = p.become_one();
    p.w.stubborn.set(true);
    let notes = p.ask(Command::BackToYou, 400);
    assert_eq!(notes.last().unwrap(), "O jogo não devolveu o controle; tente de novo");
    assert!(p.me() == new && p.hidden(ME));
    p.w.stubborn.set(false);
    p.ask(Command::BackToYou, 80);
    p.whole(new);
}

#[test]
fn jason_and_lucia_switch_and_rebuild() {
    let mut p = Play::new("troca");
    assert_eq!(p.ask(Command::SwapLead, 100), ["Trocando para Lucia...", "Agora você é Lucia"]);
    assert!(p.me() == LUCIA && p.alive(ME) && !p.hidden(LUCIA));
    p.ask(Command::SwapLead, 100);
    assert_eq!(p.me(), ME);
    p.ask(Command::Remake, 300);
    let jason = p.w.records.borrow()[0];
    assert!(p.me() == jason && jason != ME && !p.alive(ME) && !p.hidden(jason) && !p.marker());
    assert_eq!(p.w.peds.borrow().len(), 2);
}

#[test]
fn money_and_saving_wait_until_you_are_yourself() {
    let mut p = Play::new("dinheiro");
    p.become_one();
    for c in [Command::Cash(1000), Command::Bank(10_000), Command::SaveGame, Command::Studio, Command::Remake, Command::SwapLead] {
        assert_eq!(p.ask(c, 2), ["Volte a ser você antes"], "{c:?}");
    }
    assert_eq!(p.api.wallet.get(), 0);
}

#[test]
fn it_refuses_where_it_would_go_wrong() {
    let mut p = Play::new("recusa");
    p.api.in_car.set(true);
    assert_eq!(p.ask(Command::Become(who(0)), 3), ["Saia do veículo antes"]);
    p.api.in_car.set(false);
    p.api.air.set(true);
    assert_eq!(p.ask(Command::Become(who(0)), 3), ["Fique parado no chão primeiro"]);
    p.api.air.set(false);
    assert_eq!(p.ask(Command::Become(who(9)), 3), ["Entre na água antes"]);
    p.w.on.borrow_mut().insert(n::CUTSCENE);
    assert_eq!(p.ask(Command::SwapLead, 3), ["Espere a cena acabar"]);
    assert_eq!((p.me(), p.w.peds.borrow().len()), (ME, 2));
}

#[test]
fn staying_on_and_breathing_follow_you_and_leave_the_old_body() {
    let flag = |p: &Play, e: Entity| p.api.calls.borrow().iter().rfind(|c| c.0 == n::SET_FLAG && c.1[0] == e[0] && c.1[2] == DROWNS).map(|c| c.1[3]);
    let mut p = Play::new("cuidado");
    assert!(p.api.last(KNOCKED_OFF).is_none());
    p.menu.toggles[Toggle::StayOn as usize] = true;
    p.menu.toggles[Toggle::Breathe as usize] = true;
    p.ticks(2);
    assert_eq!((p.api.last(KNOCKED_OFF).unwrap()[2], flag(&p, ME)), (1, Some(0)));
    let new = p.become_one();
    p.ticks(3);
    assert_eq!((flag(&p, ME), flag(&p, new)), (Some(1), Some(0)));
    p.ask(Command::BackToYou, 60);
    assert_eq!(flag(&p, ME), Some(0));
    p.ask(Command::AllOff, 2);
    assert_eq!((p.api.last(KNOCKED_OFF).unwrap()[2], flag(&p, ME)), (0, Some(1)));
    assert_eq!(p.ask(Command::Wash, 1), ["Tudo limpo"]);
    assert!(WASH.iter().all(|w| p.api.last(*w).unwrap() == ME));
}

#[test]
fn chaos_and_sieges_leave_your_hidden_self_alone() {
    let mut p = Play::new("bagunca");
    p.become_one();
    p.ticks(3);
    // O jogo passa a listar o personagem escondido entre os vizinhos.
    p.api.poke(0x10_0028, ME[0]);
    p.api.poke(0x10_0030, ME[1]);
    p.api.calls.borrow_mut().clear();
    for t in [Toggle::Siege, Toggle::Magnet, Toggle::FloatPeople, Toggle::ForceField, Toggle::BlackHole] {
        p.menu.toggles[t as usize] = true;
    }
    p.ticks(200);
    let allowed = [id::VISIBLE, id::PLACE, n::COLLISION, id::FREEZE];
    let asks = [id::EXISTS, id::DEAD, id::COORDS, id::IS_VEHICLE, id::IS_PED, id::VEHICLE];
    let harm: Vec<_> = p.api.calls.borrow().iter()
        .filter(|c| c.1.first() == Some(&ME[0]) && !allowed.contains(&c.0) && !asks.contains(&c.0))
        .map(|c| format!("{:X}", c.0)).collect::<BTreeSet<_>>().into_iter().collect();
    assert!([id::HOLD_WEAPON, id::CALM, id::COMBAT_FLAG, id::SET_VELOCITY].iter().all(|h| !harm.contains(&format!("{h:X}"))), "{harm:?}");
}

#[test]
fn an_open_phone_does_not_hide_a_save_after_a_failed_return() {
    let mut p = Play::new("celular");
    let new = p.become_one();
    p.w.stubborn.set(true);
    p.w.on.borrow_mut().insert(n::PHONE);
    p.ticks(400);
    assert_eq!(p.me(), new);
    p.w.stubborn.set(false);
    p.w.on.borrow_mut().insert(n::SAVE_QUEUED);
    p.ticks(900);
    p.whole(new);
}

#[test]
fn asking_for_another_body_does_not_hold_the_return_before_a_save() {
    for wait in [1, 2, 3, 4] {
        let mut p = Play::new(&format!("saveoutra{wait}"));
        let new = p.become_one();
        p.ask(Command::BecomeAgain, wait);
        p.w.on.borrow_mut().insert(n::SAVE_QUEUED);
        p.ticks(300);
        p.whole(new);
        assert_eq!(p.w.peds.borrow().len(), 2, "{wait}");
    }
}

#[test]
fn rebuilding_waits_for_the_change_in_progress() {
    let mut p = Play::new("refazer");
    p.menu.push(Command::Become(who(0)));
    let notes = p.ask(Command::Remake, 80);
    assert_eq!(notes[1], "Espere a mudança de agora acabar");
    assert!(p.me() != ME && p.alive(ME) && p.hidden(ME));
}

#[test]
fn no_teleport_starts_while_the_body_changes() {
    let far = [500.0, 500.0, 5.0];
    for c in [Command::Spot(far, "longe"), Command::Place(far, "longe"), Command::TeleBack] {
        let mut p = Play::new("lugar");
        p.menu.push(Command::Become(who(0)));
        assert_eq!(p.ask(c, 1)[1], "Espere a mudança de agora acabar");
    }
}

#[test]
fn a_teleport_right_after_the_return_is_not_undone() {
    let mut p = Play::new("puxao");
    let new = p.become_one();
    p.menu.push(Command::BackToYou);
    while p.me() != ME || p.alive(new) { p.ticks(1); }
    p.ask(Command::Spot([500.0, 500.0, 5.0], "longe"), 5);
    p.w.peds.borrow_mut().get_mut(&ME[0]).unwrap().0 = [500.0, 500.0, 5.0];
    p.ticks(700);
    assert!(p.place(ME)[0] > 400.0, "{:?}", p.place(ME));
}
