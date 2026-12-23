//! Virar outra pessoa ou bicho, voltar a ser você e trocar entre Jason e Lucia.
//!
//! O jogo não troca o modelo do jogador: criamos uma pessoa com o modelo e passamos o controle
//! para ela. O personagem da história nunca é apagado; fica escondido 25 m abaixo.
//! O método é o do Kerosene (`game.cpp`, `asplayer.cpp`, MIT); a volta em etapas e o resgate pelo
//! registro do jogo seguem `model_swap.rs` do villain-wear, do PengVIn (GPL-3.0-or-later).
//! Mover alguém e passar o controle no mesmo quadro derruba o jogo: há sempre uma espera no meio.

use std::path::PathBuf;

use crate::game::{Entity, Game, NONE, distance, f, id, model_key, vector};
use crate::pessoas::{HUMANS, PEOPLE, Person};
use crate::task::{PED, State, Task};

pub mod n {
    /// Jogador, pessoa, controle novo, 0, 0.
    pub const CONTROL: u64 = 0x0AB7_68C9_0340_657C;
    pub const FADED_OUT: u64 = 0x20D0_07B8_0AB8_D37F;
    pub const FADING_OUT: u64 = 0x1847_72FF_FD0C_6410;
    pub const SWITCHING: u64 = 0xAD68_86E2_12DF_34E0;
    pub const SWAPPING: u64 = 0xDDDB_538E_4C47_4272;
    pub const CUTSCENE: u64 = 0x5729_0336_25ED_A6F2;
    pub const SAVING: u64 = 0xF5B0_5E48_C919_637E;
    pub const SAVE_QUEUED: u64 = 0x0F62_045B_14D3_B3B1;
    pub const PHONE: u64 = 0x7D0D_A88A_D501_AD08;
    pub const DYING: u64 = 0x7736_AFC7_CCE8_2124;
    pub const RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
    pub const IN_WATER: u64 = 0x53BB_98DC_221A_3EDA;
    pub const HUMAN: u64 = 0x566D_8862_467F_F9E2;
    pub const MODEL_IS_PED: u64 = 0x292E_8225_3C0F_6216;
    /// Põe a pessoa 1 m acima da altura pedida.
    pub const PUT: u64 = 0xF9F5_FD94_F97B_C258;
    pub const TURN: u64 = 0xBA3B_9AE4_30D4_63F9;
    pub const COLLISION: u64 = 0xF6BA_C473_0990_7DF6;
    pub const DROP_TASKS: u64 = 0x834C_DF67_555C_B075;
    pub const IN_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
    /// O registro do jogo para os personagens da história.
    pub const RECORD: u64 = 0xCFF4_391A_EED2_20A9;
    pub const RECORD_PED: u64 = 0x9351_E011_CE38_F58E;
    pub const RECORD_OF: u64 = 0xC2AF_EF69_CD5E_1C47;
    pub const RECORD_NAME: u64 = 0xE14D_40F7_F7B2_B95D;
    pub const RECORD_VALID: u64 = 0x6ECC_AA0C_7FF2_0C03;
    pub const RECORD_DEAD: u64 = 0x59F8_BD28_1467_4C73;
    pub const RECORD_SPAWN: u64 = 0x8866_8B8D_F352_3C56;
    pub const RECORD_DESPAWN: u64 = 0x093C_2D78_84DF_B077;
    pub const RECORD_REVIVE: u64 = 0x687E_ADEA_B657_3D32;
    pub const LEAD: u64 = 0x6BB6_83FC_651C_CE47;
    pub const SWAP_READY: u64 = 0x317F_C193_43F9_1A7B;
    pub const HOME_SIDE: u64 = 0xE84E_1C71_BD02_2F0F;
    pub const BRAWL: u64 = 0xBBA0_13AE_1394_A641;
    pub const SET_BRAWL: u64 = 0xD773_2A92_7457_C33B;
    pub const TEMPER: u64 = 0x4507_736D_2852_C381;
    pub const SET_TEMPER: u64 = 0xF8EF_A055_DB37_D109;
    pub const HEALTH_KIND: u64 = 0xFC4B_C5C8_0947_D031;
    pub const RANK: u64 = 0xD6FB_F21F_5B37_1DC1;
    pub const SET_RANK: u64 = 0xA2B8_2B1A_A25E_D1FD;
    pub const FLAG: u64 = 0x376D_4AEC_811A_CEE7;
    pub const SET_FLAG: u64 = 0x40BE_3B9C_E6EC_01B3;
}

/// Jason e Lucia, na ordem do resto do mod.
pub const LEADS: [u32; 2] = [0x072B_3FF4, 0xD058_819F];
const NAMES: [&str; 2] = ["Jason", "Lucia"];
/// O corpo próprio de cada um.
pub const BODIES: [u64; 2] = [0xFBF1_DAE4_1545_B75D, 0x6B13_B6B4_3F95_9856];

const MISSING: &str = "Esta versão do jogo não tem essa função";
const REFUSED: &str = "O jogo recusou esta pessoa";
const ODD: &str = "O corpo não é o seu: use Refazer seu personagem";
const LOAD: f32 = 8.0;
const CONTROL: f32 = 2.0;
/// Entre mover alguém e passar o controle.
const APART: f32 = 0.3;
/// Entre passar o controle e mover quem chegou.
const SETTLE: f32 = 0.1;
const READY: f32 = 2.0;
const SHOW: f32 = 2.0;
const DEAD: f32 = 2.5;
const RETRY: f32 = 10.0;
const DEPTH: f32 = 25.0;
/// Vida e jeito de lutar de jogador, e as travas de combate dos figurantes.
const PLAYER_HEALTH: u64 = 0xBACA_8EF9;
const RANKS: [u64; 16] = [0, 1, 2, 3, 19, 20, 24, 25, 26, 27, 29, 30, 31, 32, 33, 35];
const BLOCKS: [u64; 4] = [25, 131, 197, 724];

/// Onde alguém está: lugar, rumo e, se for o caso, veículo e banco.
#[derive(Clone, Copy)]
struct Spot {
    at: [f32; 3],
    heading: f32,
    seat: Option<(Entity, i32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Bring {
    Revive,
    Spawn,
    Despawn,
    Respawn,
}

#[derive(Default)]
enum Step {
    #[default]
    Idle,
    Load { who: &'static Person, key: u64 },
    Make { who: &'static Person, key: u64, task: Task },
    /// Controle pedido para a pessoa nova.
    Enter { who: &'static Person, ped: Entity },
    /// Trazer do registro um personagem que sumiu.
    Bring { lead: usize, record: Entity, stage: Bring, swap: bool },
    BackWait,
    /// `again`: já tentou do outro jeito.
    BackEnter { again: bool },
    SwapWait { to: Entity, lead: usize },
    SwapEnter { to: Entity, lead: usize, again: bool },
    SwapSettle { to: Entity, lead: usize },
}

/// O que torna alguém um jogador completo.
struct Traits {
    side: u64,
    home: u64,
    temper: u64,
    brawl: u64,
    health: i32,
    max: i32,
    ranks: [u64; 16],
}

#[derive(Default)]
pub struct Body {
    /// Segundos de jogo com o jogador presente.
    now: f32,
    since: f32,
    step: Step,
    /// O personagem da história, escondido, e quem ele é em `LEADS`.
    own: Entity,
    lead: Option<usize>,
    /// A pessoa criada por nós que está sendo jogada.
    new: Entity,
    who: Option<&'static Person>,
    /// A última escolhida, para virar de novo depois de voltar.
    last: Option<&'static Person>,
    spot: Option<Spot>,
    show_until: f32,
    follow_at: f32,
    dead_since: Option<f32>,
    /// Depois de uma volta que falhou, espera antes de tentar sozinho outra vez.
    retry_at: f32,
    /// Assim que virar o substituto, manda o jogo refazer o personagem.
    rebuild: bool,
    /// Diz ao próximo quadro para voltar, e o que contar ao jogador.
    want_back: Option<&'static str>,
    /// Criação que ficou para trás num carregamento: o que nascer é apagado.
    stray: Option<Task>,
    trash: Vec<Entity>,
    /// Quem o jogo acabou de trazer pode ser levado de volta para onde ele o guarda.
    hold: Option<(Spot, f32)>,
    /// Existe enquanto você está em outro corpo: sobrevive a fechar o jogo.
    file: PathBuf,
    /// Conferir, no próximo quadro, se o personagem carregado é mesmo Jason ou Lucia.
    check: bool,
    random: u32,
}

fn word(r: Option<[u64; 2]>) -> u64 {
    r.map_or(0, |r| r[0] & 0xFFFF_FFFF)
}

fn int(v: i32) -> u64 {
    u64::from(v as u32)
}

fn model(g: &Game, e: Entity) -> u64 {
    g.0.call(id::MODEL, &e).map_or(0, |r| r[0])
}

fn health(g: &Game, e: Entity) -> (i32, i32) {
    (word(g.0.call(id::HEALTH, &e)) as i32, word(g.0.call(id::MAX_HEALTH, &[e[0], e[1], 0])) as i32)
}

/// Quem é esta pessoa na história, pelo registro do jogo.
fn lead_of(g: &Game, e: Entity) -> Option<usize> {
    let name = g.0.call(n::RECORD_OF, &e).filter(|r| *r != NONE);
    let name = name.map(|r| word(g.0.call(n::RECORD_NAME, &r)) as u32);
    LEADS.iter().position(|&l| Some(l) == name).or_else(|| {
        (0..2).find(|&l| {
            record(g, l).is_some_and(|r| g.0.call(n::RECORD_PED, &r) == Some(e))
        })
    })
}

fn record(g: &Game, lead: usize) -> Option<Entity> {
    let r = g.0.call(n::RECORD, &[u64::from(LEADS[lead])]).filter(|r| *r != NONE)?;
    g.is(n::RECORD_VALID, r).then_some(r)
}

fn dead(g: &Game, e: Entity) -> bool {
    g.is(id::DEAD, e) || g.yes(n::DYING, &[e[0], e[1], 1])
}

fn record_ped(g: &Game, record: Entity) -> Option<Entity> {
    g.0.call(n::RECORD_PED, &record).filter(|&p| g.exists(p) && !dead(g, p))
}

fn look(g: &Game, e: Entity) -> Option<Spot> {
    let at = g.coords(e)?;
    let heading = g.float(id::HEADING, &e).unwrap_or(0.0);
    let car = g.vehicle(e);
    let seat = (car != NONE)
        .then(|| (-1..=6).find(|&s| g.0.call(n::IN_SEAT, &[car[0], car[1], int(s)]) == Some(e)))
        .flatten()
        .map(|s| (car, s));
    Some(Spot { at, heading, seat })
}

fn put(g: &Game, e: Entity, at: [f32; 3], heading: f32) {
    let v = vector([at[0], at[1], at[2] - 1.0]);
    g.on(n::PUT, e, &[v[0], v[1], 0, 0, 0, 0, f(-1.0)]);
    g.on(n::TURN, e, &[f(heading)]);
}

fn beside(s: &Spot, side: f32) -> [f32; 3] {
    [s.at[0] + s.heading.cos() * side, s.at[1] + s.heading.sin() * side, s.at[2]]
}

fn take(g: &Game, e: Entity, fresh: bool) -> bool {
    let me = word(g.0.call(id::PLAYER_INDEX, &[]));
    g.run(n::CONTROL, &[me, e[0], e[1], u64::from(fresh), 0, 0])
}

fn hide(g: &Game, e: Entity) {
    g.on(id::VISIBLE, e, &[0]);
    g.on(n::COLLISION, e, &[0, 0, 0]);
    g.on(id::FREEZE, e, &[1]);
    g.protect(e, true);
}

fn wake(g: &Game, e: Entity) {
    g.on(id::VISIBLE, e, &[1]);
    g.on(n::COLLISION, e, &[1, 1, 0]);
    g.on(id::FREEZE, e, &[0]);
    g.protect(e, false);
    g.on(n::DROP_TASKS, e, &[0, 0]);
}

/// Por que não dá para mexer em quem você é agora. `leaving`: vai sair do seu corpo.
fn blocked(g: &Game, me: Entity, leaving: bool) -> Option<&'static str> {
    if g.yes(n::CUTSCENE, &[]) {
        return Some("Espere a cena acabar");
    }
    if g.yes(n::FADED_OUT, &[]) || g.yes(n::FADING_OUT, &[]) {
        return Some("Espere a tela voltar");
    }
    if g.yes(n::SWITCHING, &[]) || g.yes(n::SWAPPING, &[]) {
        return Some("Espere a troca de personagem acabar");
    }
    if !leaving {
        return None;
    }
    if g.yes(n::SAVING, &[]) || g.yes(n::SAVE_QUEUED, &[]) {
        return Some("O jogo está salvando; tente daqui a pouco");
    }
    if g.vehicle(me) != NONE {
        return Some("Saia do veículo antes");
    }
    if dead(g, me) || g.is(n::RAGDOLL, me) || g.is(id::IN_AIR, me) {
        return Some("Fique parado no chão primeiro");
    }
    None
}

/// O que não pode acontecer com outro corpo: é voltar na hora, e o que contar ao jogador.
fn urgent(g: &Game, me: Entity) -> Option<&'static str> {
    if g.yes(n::PHONE, &[me[0], me[1], 0]) {
        // Abrir os contatos com outro corpo derruba o jogo.
        Some("Celular aberto: você voltou a ser você")
    } else if g.yes(n::CUTSCENE, &[]) || g.yes(n::FADING_OUT, &[]) {
        Some("Você voltou a ser você para a cena")
    } else if g.yes(n::SAVING, &[]) || g.yes(n::SAVE_QUEUED, &[]) {
        Some("O jogo vai salvar: você voltou a ser você")
    } else {
        None
    }
}

impl Traits {
    fn of(g: &Game, e: Entity) -> Self {
        let get = |native| word(g.0.call(native, &e));
        let (health, max) = health(g, e);
        Self {
            side: get(id::SIDE),
            home: get(n::HOME_SIDE),
            temper: get(n::TEMPER),
            brawl: get(n::BRAWL),
            health,
            max,
            ranks: RANKS.map(|r| word(g.0.call(n::RANK, &[e[0], e[1], r]))),
        }
    }

    /// Sem isto a pessoa nova não luta nem atira direito, e a polícia a trata como figurante.
    fn give(&self, g: &Game, e: Entity) {
        let human = g.is(n::HUMAN, e);
        let set = |native, v: u64| {
            if v != 0 {
                g.on(native, e, &[v]);
            }
        };
        set(id::SET_SIDE, self.side);
        set(id::SET_HOME_SIDE, self.home);
        set(n::SET_TEMPER, self.temper);
        for (rank, v) in RANKS.into_iter().zip(self.ranks) {
            if v as i32 > 0 {
                g.on(n::SET_RANK, e, &[rank, v]);
            }
        }
        for flag in BLOCKS {
            if g.yes(n::FLAG, &[e[0], e[1], flag]) {
                g.on(n::SET_FLAG, e, &[flag, 0]);
            }
        }
        if human {
            set(n::SET_BRAWL, self.brawl);
            g.on(n::HEALTH_KIND, e, &[PLAYER_HEALTH]);
        }
        let mut max = health(g, e).1;
        if self.max > max {
            max = self.max;
            g.on(id::SET_MAX_HEALTH, e, &[int(max)]);
        }
        if max > 0 {
            g.on(id::SET_HEALTH, e, &[int(max.min(self.health.max(max / 2))), 0, 0, 0, 0]);
        }
    }
}

impl Body {
    pub fn new(file: PathBuf) -> Self {
        let saved = crate::data::read_text(&file);
        let lead = saved.as_ref().and_then(|t| t.trim().parse().ok()).filter(|&l: &usize| l < 2);
        Self { file, lead, check: saved.is_some(), random: 0x5EED_1234, ..Self::default() }
    }

    /// Você está em outro corpo.
    pub fn away(&self) -> bool {
        self.new != NONE
    }

    pub fn busy(&self) -> bool {
        !matches!(self.step, Step::Idle) || self.want_back.is_some()
    }

    /// O personagem escondido: ninguém mais deve mexer nele.
    pub fn hidden(&self) -> Entity {
        if self.away() { self.own } else { NONE }
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.since = self.now;
    }

    fn waited(&self, time: f32) -> bool {
        self.now - self.since >= time
    }

    // ---- pedidos ----

    pub fn become_one(&mut self, g: &Game, me: Entity, who: &'static Person) -> String {
        if self.busy() {
            return "Espere a mudança de agora acabar".into();
        }
        if let Some(why) = blocked(g, me, true) {
            return why.into();
        }
        if who.water && !g.is(n::IN_WATER, me) {
            return "Entre na água antes".into();
        }
        let key = model_key(who.model);
        match g.0.call(n::MODEL_IS_PED, &[key]) {
            None => return MISSING.into(),
            Some(r) if r[0] & 0xFF == 0 => return REFUSED.into(),
            _ => {}
        }
        if !g.run(id::LOAD_MODEL, &[key, 0]) {
            return MISSING.into();
        }
        self.go(Step::Load { who, key });
        "Mudando...".into()
    }

    pub fn become_random(&mut self, g: &Game, me: Entity) -> String {
        for _ in 0..3 {
            self.random ^= self.random << 13;
            self.random ^= self.random >> 17;
            self.random ^= self.random << 5;
        }
        let all: Vec<_> = PEOPLE[..HUMANS].iter().flat_map(|p| p.1).collect();
        self.become_one(g, me, all[self.random as usize % all.len()])
    }

    /// Criar de novo o mesmo modelo sorteia outra roupa.
    pub fn become_again(&mut self, g: &Game, me: Entity) -> String {
        match self.who.or(self.last) {
            Some(who) => self.become_one(g, me, who),
            None => "Escolha uma pessoa primeiro".into(),
        }
    }

    pub fn back(&mut self, g: &Game, me: Entity) -> String {
        if self.busy() {
            return "Espere a mudança de agora acabar".into();
        }
        if !self.away() {
            if let Some(lead) = lead_of(g, me) {
                self.settled();
                return if BODIES.contains(&model(g, me)) {
                    format!("Você já é {}", NAMES[lead])
                } else {
                    ODD.into()
                };
            }
            if !g.run(n::RECORD_OF, &me) {
                return MISSING.into();
            }
        }
        if let Some(why) = blocked(g, me, false) {
            return why.into();
        }
        match self.start_back(g) {
            Ok(()) => "Voltando...".into(),
            Err(why) => why.into(),
        }
    }

    /// Para o personagem que carregou sem rosto, invisível ou com outro corpo.
    pub fn remake(&mut self, g: &Game, me: Entity) -> String {
        if self.away() {
            return "Volte a ser você antes".into();
        }
        if self.busy() {
            return "Espere a mudança de agora acabar".into();
        }
        let Some(lead) = lead_of(g, me) else { return self.back(g, me) };
        let text = self.become_one(g, me, &STAND_INS[lead]);
        self.rebuild = matches!(self.step, Step::Load { .. });
        if self.rebuild { "Refazendo seu personagem...".into() } else { text }
    }

    pub fn swap(&mut self, g: &Game, me: Entity) -> String {
        if self.away() {
            return "Volte a ser você antes".into();
        }
        if self.busy() {
            return "Espere a mudança de agora acabar".into();
        }
        if let Some(why) = blocked(g, me, true) {
            return why.into();
        }
        let Some(from) = lead_of(g, me) else {
            return "Só dá para trocar sendo Jason ou Lucia".into();
        };
        let lead = 1 - from;
        let Some(record) = record(g, lead) else {
            return format!("O jogo não deixa trazer {} agora", NAMES[lead]);
        };
        match record_ped(g, record) {
            Some(to) => self.swap_place(g, me, to, lead),
            None if g.is(n::RECORD_DEAD, record) => {
                return format!("O jogo não deixa trazer {} agora", NAMES[lead]);
            }
            None => {
                g.run(n::RECORD_SPAWN, &record);
                self.go(Step::Bring { lead, record, stage: Bring::Respawn, swap: true });
            }
        }
        format!("Trocando para {}...", NAMES[lead])
    }

    /// "Desligar tudo".
    pub fn off(&mut self) {
        let leaving = matches!(self.step, Step::Load { .. } | Step::Make { .. } | Step::Enter { .. });
        if (self.away() || leaving) && self.want_back.is_none() {
            self.want_back = Some("Você voltou a ser você");
            self.retry_at = 0.0;
        }
    }

    // ---- o andamento ----

    /// Roda em toda chamada da thread de script: a criação depende dela.
    pub fn make_tick(&mut self, g: &Game, me: Entity) -> Option<String> {
        if let Some(task) = self.stray.as_mut() {
            match task.tick(g) {
                State::Waiting => {}
                State::Done(e) => {
                    self.throw(g, e);
                    self.stray = None;
                }
                State::Failed(_) => self.stray = None,
            }
        }
        let Step::Make { who, key, task } = &mut self.step else { return None };
        let (who, key) = (*who, *key);
        let made = match task.tick(g) {
            State::Waiting => return None,
            State::Done(e) if g.exists(e) => Ok(e),
            State::Done(_) => Err(REFUSED),
            State::Failed(why) => Err(why),
        };
        g.run(id::FREE_MODEL, &[key]);
        let ped = match made {
            Ok(ped) => ped,
            Err(why) => {
                g.0.log(&format!("corpo {}: {why}", who.model));
                return Some(self.fail(why));
            }
        };
        g.on(id::VISIBLE, ped, &[1]);
        g.on(id::KEEP, ped, &[1, 1]);
        if let Some(why) = blocked(g, me, true) {
            self.throw(g, ped);
            return Some(self.fail(why));
        }
        if !self.away() {
            self.own = me;
            self.lead = lead_of(g, me)
                .or_else(|| BODIES.iter().position(|&b| b == model(g, me)))
                .or(self.lead);
        }
        self.spot = look(g, me);
        g.on(id::STOP_TASKS, me, &[0, 0]);
        if !take(g, ped, true) {
            self.throw(g, ped);
            if !self.away() {
                self.own = NONE;
            }
            return Some(self.fail(MISSING));
        }
        self.go(Step::Enter { who, ped });
        None
    }

    fn fail(&mut self, why: &str) -> String {
        self.rebuild = false;
        self.step = Step::Idle;
        why.into()
    }

    /// Já em outro corpo e pedindo mais um: a troca não pode segurar a volta.
    fn give_up(&mut self, g: &Game) {
        match std::mem::take(&mut self.step) {
            Step::Load { key, .. } => {
                g.run(id::FREE_MODEL, &[key]);
            }
            Step::Make { key, task, .. } if !task.holding() || self.stray.is_none() => {
                g.run(id::FREE_MODEL, &[key]);
                self.stray = self.stray.take().or(Some(task).filter(Task::holding));
            }
            other => self.step = other,
        }
    }

    fn throw(&mut self, g: &Game, e: Entity) {
        if g.exists(e) && !g.delete(e) {
            hide(g, e);
            if self.trash.len() < 8 {
                self.trash.push(e);
            }
        }
    }

    /// Uma vez por quadro, por último: daqui para a frente quem está no controle pode ser outro.
    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, invisible: bool) -> Option<String> {
        self.now += dt.clamp(0.0, 0.1);
        if let Some((s, until)) = self.hold {
            if self.now > until || self.busy() || self.away() || g.vehicle(me) != NONE {
                self.hold = None;
            } else if g.coords(me).is_some_and(|at| distance(at, s.at) > 15.0) {
                put(g, me, s.at, s.heading);
            }
        }
        if !self.trash.is_empty() && self.now >= self.follow_at {
            self.follow_at = self.now + 1.0;
            self.trash.retain(|&e| g.exists(e) && !g.delete(e));
        }
        if self.check && !self.away() && matches!(self.step, Step::Idle) {
            self.check = false;
            return self.look_after_loading(g, me);
        }
        if self.away() && me == self.new && urgent(g, me).is_some() {
            self.give_up(g);
        }
        match self.step {
            Step::Idle => self.idle(g, me, invisible),
            Step::Load { who, key } => self.load(g, me, who, key),
            Step::Make { .. } => None,
            Step::Enter { who, ped } => self.enter(g, who, ped),
            Step::Bring { lead, record, stage, swap } => self.bring(g, me, lead, record, stage, swap),
            Step::BackWait => {
                if !self.waited(APART) {
                    return None;
                }
                if !g.exists(self.own) {
                    return self.start_back(g).err().map(|why| self.stay(g, why));
                }
                if !take(g, self.own, true) {
                    return Some(self.stay(g, MISSING));
                }
                self.go(Step::BackEnter { again: false });
                None
            }
            Step::BackEnter { again } => {
                if g.player() == self.own && self.waited(SETTLE) {
                    return Some(self.arrive(g));
                }
                if !self.waited(CONTROL) {
                    return None;
                }
                if again {
                    return Some(self.stay(g, "O jogo não devolveu o controle; tente de novo"));
                }
                take(g, self.own, false);
                self.go(Step::BackEnter { again: true });
                None
            }
            Step::SwapWait { to, lead } => {
                let ready = self.waited(APART) && g.is(n::SWAP_READY, to);
                if !ready && !self.waited(APART + READY) {
                    return None;
                }
                if !g.exists(to) || !take(g, to, false) {
                    return Some(self.fail("O jogo não fez a troca"));
                }
                self.go(Step::SwapEnter { to, lead, again: false });
                None
            }
            Step::SwapEnter { to, lead, again } => {
                if g.player() == to {
                    self.go(Step::SwapSettle { to, lead });
                } else if self.waited(CONTROL) {
                    if again {
                        return Some(self.fail("O jogo não fez a troca"));
                    }
                    take(g, to, true);
                    self.go(Step::SwapEnter { to, lead, again: true });
                }
                None
            }
            Step::SwapSettle { to, lead } => {
                if !self.waited(APART) {
                    return None;
                }
                let from = std::mem::replace(&mut self.own, NONE);
                if let Some(s) = self.spot.take() {
                    if g.exists(from) {
                        put(g, from, beside(&s, -3.0), s.heading);
                    }
                    put(g, to, s.at, s.heading);
                }
                self.step = Step::Idle;
                Some(format!("Agora você é {}", NAMES[lead]))
            }
        }
    }

    fn load(&mut self, g: &Game, me: Entity, who: &'static Person, key: u64) -> Option<String> {
        g.run(id::LOAD_MODEL, &[key, 0]);
        if !g.yes(id::MODEL_LOADED, &[key]) {
            if !self.waited(LOAD) {
                return None;
            }
            g.run(id::FREE_MODEL, &[key]);
            return Some(self.fail("O jogo demorou demais"));
        }
        let Some(s) = look(g, me) else {
            g.run(id::FREE_MODEL, &[key]);
            return Some(self.fail("Personagem indisponível agora"));
        };
        let at = vector([s.at[0], s.at[1], s.at[2] + 0.5]);
        let odd = u64::from(-15_793_149i32 as u32);
        let args = vec![key, at[0], at[1], f(s.heading), 1, 0, 1, 0, 0, odd, 1, 0, 0];
        self.go(Step::Make { who, key, task: Task::new(PED, id::CREATE_PED, args) });
        None
    }

    fn enter(&mut self, g: &Game, who: &'static Person, ped: Entity) -> Option<String> {
        if g.player() != ped || !self.waited(SETTLE) {
            if !self.waited(CONTROL) {
                return None;
            }
            self.throw(g, ped);
            if !self.away() {
                self.own = NONE;
            }
            return Some(self.fail("O jogo não passou o controle"));
        }
        Traits::of(g, if self.away() { self.new } else { self.own }).give(g, ped);
        if self.away() {
            self.throw(g, self.new);
        } else {
            hide(g, self.own);
        }
        if let Some(s) = self.spot {
            put(g, ped, s.at, s.heading);
        }
        self.new = ped;
        self.who = Some(who);
        self.show_until = self.now + SHOW;
        self.follow_at = self.now;
        self.dead_since = None;
        self.retry_at = 0.0;
        self.step = Step::Idle;
        let _ = std::fs::write(&self.file, self.lead.unwrap_or(0).to_string());
        if std::mem::take(&mut self.rebuild) {
            let lead = self.lead.unwrap_or(0);
            let Some(record) = record(g, lead) else {
                return self.start_back(g).err().map(Into::into);
            };
            // O antigo sai do mundo pelas mãos do próprio jogo.
            g.run(n::RECORD_DESPAWN, &record);
            self.own = NONE;
            self.go(Step::Bring { lead, record, stage: Bring::Despawn, swap: false });
            return None;
        }
        self.last = Some(who);
        Some(format!("Agora você é: {}", who.name))
    }

    fn idle(&mut self, g: &Game, me: Entity, invisible: bool) -> Option<String> {
        if !self.away() {
            self.want_back = None;
            return None;
        }
        if me != self.new {
            // O próprio jogo mudou quem você é (missão, carregamento, troca).
            if g.yes(n::SWITCHING, &[]) || g.yes(n::SWAPPING, &[]) {
                return None;
            }
            if g.exists(self.own) {
                wake(g, self.own);
                if let Some(s) = self.spot {
                    put(g, self.own, s.at, s.heading);
                }
            }
            self.throw(g, self.new);
            self.forget();
            self.check = true;
            return None;
        }
        let sudden = if let Some(text) = self.want_back.take() {
            Some(text)
        } else if let Some(text) = urgent(g, me) {
            Some(text)
        } else if dead(g, me) {
            let since = *self.dead_since.get_or_insert(self.now);
            (self.now - since > DEAD).then_some("Você voltou a ser você")
        } else {
            self.dead_since = None;
            None
        };
        if let Some(text) = sudden.filter(|_| self.now >= self.retry_at) {
            return match self.start_back(g) {
                Ok(()) => {
                    self.want_back = Some(text);
                    None
                }
                Err(why) => {
                    self.retry_at = self.now + RETRY;
                    Some(why.into())
                }
            };
        }
        if self.now < self.show_until && !invisible {
            g.on(id::VISIBLE, me, &[1]);
        }
        if self.now >= self.follow_at {
            self.follow_at = self.now + 1.0;
            self.spot = look(g, me).or(self.spot);
            if let Some(s) = self.spot.filter(|_| g.exists(self.own)) {
                let v = vector([s.at[0], s.at[1], s.at[2] - DEPTH]);
                g.on(id::PLACE, self.own, &[v[0], v[1], 1, 1, 0, f(-1.0)]);
                hide(g, self.own);
            }
        }
        None
    }

    /// Um teleporte leva você de propósito: ninguém puxa de volta.
    pub fn let_go(&mut self) {
        self.hold = None;
    }

    // ---- a volta ----

    fn start_back(&mut self, g: &Game) -> Result<(), &'static str> {
        let me = g.player();
        self.spot = look(g, me).or(self.spot);
        if g.exists(self.own) && !dead(g, self.own) {
            self.back_place(g);
            return Ok(());
        }
        self.own = NONE;
        // Um corpo que veio do save e não é de ninguém da história vai embora no fim, como os nossos.
        let loose = !self.away() && g.0.call(n::RECORD_OF, &me) == Some(NONE);
        let current = LEADS.iter().position(|&l| u64::from(l) == word(g.0.call(n::LEAD, &[0])));
        for lead in [self.lead, current, Some(0), Some(1)].into_iter().flatten() {
            let Some(record) = record(g, lead) else { continue };
            if loose {
                self.new = me;
            }
            if let Some(ped) = record_ped(g, record).filter(|&p| p != me) {
                (self.own, self.lead) = (ped, Some(lead));
                self.back_place(g);
                return Ok(());
            }
            let dead = g.is(n::RECORD_DEAD, record);
            g.run(if dead { n::RECORD_REVIVE } else { n::RECORD_SPAWN }, &record);
            let stage = if dead { Bring::Revive } else { Bring::Spawn };
            self.go(Step::Bring { lead, record, stage, swap: false });
            return Ok(());
        }
        Err("O jogo não entregou seu personagem agora")
    }

    fn back_place(&mut self, g: &Game) {
        wake(g, self.own);
        if let Some(s) = self.spot {
            if s.seat.is_some() {
                g.on(n::COLLISION, self.own, &[0, 0, 0]);
            }
            put(g, self.own, s.at, s.heading);
        }
        self.go(Step::BackWait);
    }

    fn bring(
        &mut self,
        g: &Game,
        me: Entity,
        lead: usize,
        record: Entity,
        stage: Bring,
        swap: bool,
    ) -> Option<String> {
        let there = record_ped(g, record).filter(|&p| p != me);
        if stage != Bring::Despawn
            && let Some(ped) = there
        {
            if swap {
                self.swap_place(g, me, ped, lead);
            } else {
                (self.own, self.lead) = (ped, Some(lead));
                self.back_place(g);
            }
            return None;
        }
        let next = |body: &mut Self, native, stage| {
            g.run(native, &record);
            body.go(Step::Bring { lead, record, stage, swap });
            None
        };
        match stage {
            Bring::Revive if self.waited(0.2) => next(self, n::RECORD_SPAWN, Bring::Spawn),
            Bring::Spawn if self.waited(5.0) => next(self, n::RECORD_DESPAWN, Bring::Despawn),
            Bring::Despawn if there.is_none() && self.waited(0.1) || self.waited(2.0) => {
                next(self, n::RECORD_SPAWN, Bring::Respawn)
            }
            Bring::Respawn if self.waited(5.0) && swap => {
                Some(self.fail(&format!("O jogo não deixa trazer {} agora", NAMES[lead])))
            }
            Bring::Respawn if self.waited(5.0) => {
                Some(self.stay(g, "O jogo não trouxe seu personagem; tente de novo"))
            }
            _ => None,
        }
    }

    /// A volta falhou: você continua como está e o personagem se esconde de novo.
    fn stay(&mut self, g: &Game, why: &str) -> String {
        if self.away() && g.exists(self.own) && g.player() != self.own {
            hide(g, self.own);
        }
        self.want_back = None;
        self.dead_since = None;
        self.retry_at = self.now + RETRY;
        self.fail(why)
    }

    fn arrive(&mut self, g: &Game) -> String {
        let own = self.own;
        let (now, max) = if self.away() { health(g, self.new) } else { (0, 0) };
        if g.exists(self.new) {
            self.spot = look(g, self.new).or(self.spot);
        }
        g.on(n::COLLISION, own, &[1, 1, 0]);
        // Apaga o outro corpo antes de sentar: ele ainda ocupa o banco.
        self.throw(g, self.new);
        if let Some(s) = self.spot {
            match s.seat.filter(|s| g.exists(s.0)) {
                Some((car, seat)) => {
                    g.on(id::PUT_IN_CAR, own, &[car[0], car[1], int(seat)]);
                }
                None => {
                    put(g, own, s.at, s.heading);
                    self.hold = Some((s, self.now + 1.5));
                }
            }
        }
        let most = health(g, own).1;
        if now > 0 && max > 0 && most > 0 {
            let share = (now as f32 / max as f32 * most as f32) as i32;
            g.on(id::SET_HEALTH, own, &[int(share.clamp(1, most)), 0, 0, 0, 0]);
        }
        let text = self.want_back.take().unwrap_or("Você voltou a ser você");
        self.forget();
        self.settled();
        text.into()
    }

    fn forget(&mut self) {
        (self.own, self.new, self.who, self.spot) = (NONE, NONE, None, None);
        self.want_back = None;
        self.dead_since = None;
        self.step = Step::Idle;
    }

    /// Você é mesmo Jason ou Lucia: nada a lembrar.
    fn settled(&mut self) {
        self.check = false;
        let _ = std::fs::remove_file(&self.file);
    }

    fn look_after_loading(&mut self, g: &Game, me: Entity) -> Option<String> {
        if blocked(g, me, false).is_some() {
            self.check = true;
            return None;
        }
        if lead_of(g, me).is_some() {
            self.settled();
            return (!BODIES.contains(&model(g, me))).then(|| ODD.into());
        }
        match self.start_back(g) {
            Ok(()) => None,
            Err(_) => Some("Use Voltar a ser você em Personagem".into()),
        }
    }

    // ---- trocar entre os dois ----

    fn swap_place(&mut self, g: &Game, me: Entity, to: Entity, lead: usize) {
        self.own = me;
        self.spot = look(g, me);
        wake(g, to);
        if let Some(s) = self.spot {
            put(g, to, beside(&s, 1.5), s.heading);
        }
        self.go(Step::SwapWait { to, lead });
    }

    /// Sem jogador (carregando). O que está no mundo é conferido quando ele voltar.
    pub fn lost(&mut self) {
        match std::mem::take(&mut self.step) {
            Step::Make { task, .. } if task.holding() => self.stray = Some(task),
            // O controle já pode ter passado: vale como estar no outro corpo.
            Step::Enter { ped, .. } => {
                if self.away() {
                    self.trash.push(self.new);
                }
                self.new = ped;
            }
            _ => {}
        }
        self.rebuild = false;
        self.dead_since = None;
        self.hold = None;
        self.retry_at = 0.0;
        if self.away() {
            self.want_back = Some("Você voltou a ser você");
        } else {
            self.own = NONE;
        }
    }

    /// Longe do seu personagem, o que é salvo ou pago iria para o corpo errado.
    pub fn astray(&self) -> bool {
        self.away() || self.busy()
    }
}

static STAND_INS: [Person; 2] = [
    Person { name: "Jason", en: "Jason", model: "player_story000_01", water: false },
    Person { name: "Lucia", en: "Lucia", model: "player_story000_00", water: false },
];
