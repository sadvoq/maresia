//! As peças de um veículo, lidas e trocadas pelas funções internas do jogo. As funções e os campos vêm
//! de `vehmods.cpp` do Kerosene e de `vehparts.cpp` do ViceHook (MIT). Só na versão conhecida do jogo.

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::game::{BUILD, Entity, Game, Out, id};
use crate::oficina::{BODY, TYRES};
use crate::rastreador;

const DATABASE: u64 = 0x0AB8_3EC0;
const CATALOG: u64 = 0x0AB8_3EB8;
const VEHICLE_OF: u64 = 0x00D3_5050;
const COMPONENT_OF: u64 = 0x04E6_8150;
const SLOTS_OF: u64 = 0x0381_6DB0;
const PARTS_FOR: u64 = 0x0381_7190;
const FREE: u64 = 0x04D9_C130;
const READ_PER_TICK: usize = 1500;
const MOST: u32 = 1024;
/// A peça do Nitro infinito, que tem dono próprio.
const NITRO: u32 = 0x587B_20F4;

/// A ficha de uma peça no catálogo do jogo.
#[derive(Clone, Copy)]
pub struct Record {
    pub slot: u32,
    /// As funções comuns só mexem nas peças com esta marca.
    pub alone: bool,
}

/// Onde o jogo guarda as peças de um veículo.
#[derive(Clone, Copy)]
pub struct Rack {
    ecs: u64,
    at: u64,
}

#[derive(Default)]
enum Index {
    #[default]
    Unread,
    Reading { base: u64, offsets: Vec<u32>, at: usize },
    Ready,
    Broken,
}

#[derive(Default)]
pub struct Parts {
    index: Index,
    records: HashMap<u32, Record>,
    /// Uma chamada interna falhou: nenhuma outra até fechar o jogo.
    broken: Cell<bool>,
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap_or_default())
}

impl Parts {
    /// Lê um pedaço do catálogo. Verdadeiro quando não falta mais nada.
    pub fn prepare(&mut self, g: &Game) -> bool {
        match &mut self.index {
            Index::Ready | Index::Broken => return true,
            Index::Unread => {
                self.index = match open(g) {
                    Some((base, offsets)) => Index::Reading { base, offsets, at: 0 },
                    None => Index::Broken,
                };
            }
            Index::Reading { base, offsets, at } => {
                let end = (*at + READ_PER_TICK).min(offsets.len());
                for &offset in &offsets[*at..end] {
                    let from = *base + u64::from(offset);
                    let mut e = [0u8; 0x24];
                    if !g.0.read(from, &mut e) || word(&e, 0x20) == 0 {
                        continue;
                    }
                    let meta = u64::from_le_bytes(e[0x10..0x18].try_into().unwrap_or_default());
                    let slot = g.read_u32(meta.wrapping_add(0x0C)).unwrap_or(0);
                    self.records.entry(word(&e, 0x20)).or_insert(Record { slot, alone: e[0x19] == 1 });
                }
                *at = end;
                if end == offsets.len() {
                    g.0.log(&format!("peças no catálogo: {}", self.records.len()));
                    self.index = if self.records.is_empty() { Index::Broken } else { Index::Ready };
                }
            }
        }
        false
    }

    pub fn record(&self, item: u32) -> Option<Record> {
        self.records.get(&item).copied()
    }

    pub fn slot(&self, item: u32) -> u32 {
        self.record(item).map_or(0, |r| r.slot)
    }

    fn inside(&self, g: &Game, offset: u64, args: &[u64]) -> Option<u64> {
        let got = g.0.internal(offset, args);
        if got.is_none() {
            self.broken.set(true);
            g.0.log(&format!("peças: a função {offset:#x} falhou"));
        }
        got
    }

    pub fn rack(&self, g: &Game, car: Entity) -> Option<Rack> {
        if g.0.build() != BUILD || self.broken.get() || !g.exists(car) {
            return None;
        }
        let mut guid = Out::new();
        guid.0[..2].copy_from_slice(&car);
        let vehicle = self.inside(g, VEHICLE_OF, &[guid.ptr()]).filter(|v| *v != 0)?;
        let ecs = u64::from(g.read_u32(vehicle + 0x9C).filter(|e| *e != 0)?);
        let at = self.inside(g, COMPONENT_OF, &[ecs]).filter(|c| *c != 0)?;
        Some(Rack { ecs, at })
    }

    /// O conjunto de fábrica com que o veículo foi feito.
    pub fn kit(&self, g: &Game, rack: Rack) -> u32 {
        g.read_u32(rack.at + 0x2E0).unwrap_or(0)
    }

    /// O que está no veículo, contando o que o jogo ainda vai pôr ou tirar.
    fn fitted(&self, g: &Game, rack: Rack) -> Option<Vec<u32>> {
        let read = |from: u64, count: u32| -> Option<Vec<u32>> {
            if count == 0 {
                return Some(Vec::new());
            }
            let mut raw = vec![0u8; (count <= MOST).then_some(count as usize)? * 8];
            g.0.read(from, &mut raw).then_some(())?;
            raw.chunks_exact(8)
                .map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
                .filter(|at| *at != 0)
                .map(|at| g.read_u32(at + 0x20))
                .collect()
        };
        let waiting = |at: u64| {
            let list = g.read_u64(rack.at + at).filter(|l| *l != 0)?;
            read(list + 0x10, g.read_u32(list + 0x0C)?)
        };
        let mut all = read(g.read_u64(rack.at + 0x308)?, g.read_u32(rack.at + 0x304)?)?;
        let leaving = waiting(0x290).unwrap_or_default();
        all.retain(|p| !leaving.contains(p));
        for p in waiting(0x288).unwrap_or_default() {
            if !all.contains(&p) {
                all.push(p);
            }
        }
        Some(all)
    }

    pub fn on(&self, g: &Game, car: Entity) -> Option<Vec<u32>> {
        let rack = self.rack(g, car)?;
        self.fitted(g, rack)
    }

    fn list(&self, g: &Game, offset: u64, args: &[u64]) -> Vec<u32> {
        if self.broken.get() {
            return Vec::new();
        }
        // { u32 capacidade, u32 quantidade, u64 dados }, com folga.
        let mut out = Out::new();
        if self.inside(g, offset, &[args, &[out.ptr()]].concat()).is_none() {
            return Vec::new();
        }
        let (count, data) = ((out.0[0] >> 32) as u32, out.0[1]);
        if data == 0 {
            return Vec::new();
        }
        let mut raw = vec![0u8; count.min(MOST) as usize * 4];
        let ok = g.0.read(data, &mut raw);
        self.inside(g, FREE, &[data]);
        if ok { raw.chunks_exact(4).map(|b| word(b, 0)).filter(|h| *h != 0).collect() } else { Vec::new() }
    }

    /// Os encaixes que este veículo tem.
    pub fn slots(&self, g: &Game, rack: Rack) -> Vec<u32> {
        self.list(g, SLOTS_OF, &[rack.ecs])
    }

    /// As peças que servem num encaixe deste veículo.
    pub fn choices(&self, g: &Game, rack: Rack, slot: u32) -> Vec<u32> {
        self.list(g, PARTS_FOR, &[rack.ecs, u64::from(slot)])
    }

    /// O que o jogo aceita: só peças com marca própria. A que sairia sem substituta fica, para o carro não
    /// perder um pedaço. Pôr à força pediria a trava interna do jogo, e errar nela fecha o jogo.
    fn doable(&self, ops: &[Op]) -> Vec<Op> {
        let alone = |i: u32| self.record(i).is_none_or(|r| r.alone);
        let bare = |i: u32| {
            let slot = self.slot(i);
            slot != 0 && ops.iter().any(|o| matches!(o, Op::Put(n) if !alone(*n) && self.slot(*n) == slot))
        };
        let ok = |op: &&Op| match **op {
            Op::Put(i) => alone(i),
            Op::Take(i) => alone(i) && !bare(i),
        };
        ops.iter().filter(ok).copied().collect()
    }
}

fn open(g: &Game) -> Option<(u64, Vec<u32>)> {
    if g.0.build() != BUILD {
        return None;
    }
    let base = g.0.image_base();
    let (catalog, db) = (g.read_u64(base + CATALOG)?, g.read_u64(base + DATABASE)?);
    let count = g.read_u32(catalog + 0x14).filter(|n| (1..=262_144).contains(n))?;
    let mut raw = vec![0u8; count as usize * 4];
    let table = g.read_u64(catalog + 0x18)?;
    g.0.read(table, &mut raw).then(|| (db, raw.chunks_exact(4).map(|b| word(b, 0)).filter(|o| *o != 0).collect()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Put(u32),
    Take(u32),
}

pub enum Goal {
    Ops(Vec<Op>),
    /// O veículo inteiro como nesta lista; com encaixes, só o que é deles.
    Exact(Vec<u32>, Option<HashSet<u32>>),
}

struct Job {
    car: Entity,
    goal: Goal,
    /// O que dizer se der certo.
    said: &'static str,
    stage: u8,
    wait: f32,
    left: VecDeque<Op>,
    asked: usize,
    before: Option<Vec<u32>>,
    /// Muda o que "Voltar ao original" desfaz.
    counts: bool,
}

struct Original {
    car: Entity,
    parts: Vec<u32>,
    touched: HashSet<u32>,
    whole: bool,
}

/// Quantos carros lembrar para "Voltar ao original".
const ORIGINALS: usize = 6;
const JOBS: usize = 8;
const OPS_PER_TICK: usize = 8;
const SETTLE: f32 = 0.4;
/// Encaixes da blindagem de lataria, de pneu e dos vidros.
const SHIELD_SLOTS: [u32; 3] = [0x7669_4229, 0xC496_B855, 0xBF7D_CC43];

/// A bancada: faz os pedidos em pedaços e confere no carro se a peça ficou.
#[derive(Default)]
pub struct Bench {
    jobs: VecDeque<Job>,
    originals: Vec<Original>,
    /// Carros que mudaram desde a última olhada.
    pub changed: Vec<Entity>,
}

fn skip(item: u32, slot: u32) -> bool {
    item == NITRO || slot == rastreador::SLOT || rastreador::ITEMS.contains(&item)
}

impl Bench {
    /// `counts`: guarda antes como o carro era.
    pub fn ask(&mut self, car: Entity, goal: Goal, said: &'static str, counts: bool) -> bool {
        if self.jobs.len() >= JOBS {
            return false;
        }
        self.jobs.push_back(Job {
            car, goal, said, counts,
            stage: 0, wait: 0.0, left: VecDeque::new(), asked: 0, before: None,
        });
        true
    }

    pub fn lost(&mut self) {
        *self = Self::default();
    }

    pub fn busy(&self, car: Entity) -> bool {
        self.jobs.iter().any(|j| j.car == car)
    }

    /// Guarda como o carro é agora. `whole`: tudo nele vai mudar.
    pub fn remember(&mut self, g: &Game, parts: &Parts, car: Entity, whole: bool) {
        if let Some(o) = self.originals.iter_mut().find(|o| o.car == car) {
            o.whole |= whole;
        } else if let Some(now) = parts.on(g, car).filter(|n| !n.is_empty()) {
            if self.originals.len() >= ORIGINALS {
                self.originals.remove(0);
            }
            self.originals.push(Original { car, parts: now, touched: HashSet::new(), whole });
        }
    }

    /// Desfaz a oficina no carro todo.
    pub fn restore(&mut self, car: Entity) -> bool {
        let Some(o) = self.originals.iter().find(|o| o.car == car) else { return false };
        let only = (!o.whole).then(|| o.touched.clone());
        let goal = Goal::Exact(o.parts.clone(), only);
        self.ask(car, goal, "Voltou ao original", false)
    }

    /// Só um encaixe de volta ao que era; sem lembrança do carro, o encaixe fica vazio.
    pub fn restore_slot(&mut self, g: &Game, parts: &Parts, car: Entity, slot: u32) -> bool {
        self.remember(g, parts, car, false);
        let was = self.originals.iter().find(|o| o.car == car).map(|o| o.parts.clone()).unwrap_or_default();
        self.ask(car, Goal::Exact(was, Some(HashSet::from([slot]))), "Peça original de volta", false)
    }

    /// Vidros, pneus e lataria como eram. Sem lembrança do carro, os vidros ficam: tirar deixaria sem nenhum.
    pub fn unshield(&mut self, car: Entity) -> bool {
        let goal = match self.originals.iter().find(|o| o.car == car) {
            Some(o) => Goal::Exact(o.parts.clone(), Some(HashSet::from(SHIELD_SLOTS))),
            None => Goal::Ops(vec![Op::Take(TYRES), Op::Take(BODY)]),
        };
        self.ask(car, goal, "Sem blindagem", false)
    }

    pub fn tick(&mut self, g: &Game, parts: &mut Parts, dt: f32) -> Option<String> {
        let job = self.jobs.front_mut()?;
        job.wait -= dt;
        if job.wait > 0.0 || !parts.prepare(g) {
            return None;
        }
        let car = job.car;
        if !g.exists(car) {
            self.jobs.pop_front();
            return Some("O veículo sumiu".into());
        }
        if !job.left.is_empty() {
            let ops: Vec<Op> = job.left.drain(..job.left.len().min(OPS_PER_TICK)).collect();
            for op in ops {
                natural(g, parts, car, op);
            }
            if job.left.is_empty() {
                job.wait = SETTLE;
            }
            return None;
        }
        let Some(now) = parts.on(g, car) else {
            // Sem a lista não dá para conferir: vai pelo caminho comum, uma vez.
            let job = self.jobs.pop_front()?;
            let Goal::Ops(ops) = job.goal else { return Some("Não consegui ler as peças deste veículo".into()) };
            let ok = ops.iter().all(|op| match op {
                Op::Put(i) => g.on(id::PART_FIT, car, &[u64::from(*i), 0]),
                Op::Take(i) => g.on(id::PART_REMOVE, car, &[u64::from(*i)]),
            });
            return Some(if ok { job.said } else { "Esta versão do jogo não tem essa função" }.into());
        };
        if job.before.is_none() {
            job.before = Some(now.clone());
            if job.counts {
                let car = job.car;
                self.remember(g, parts, car, false);
                return None;
            }
        }
        let todo = plan(&job.goal, &now, |i| parts.slot(i));
        if job.stage == 0 {
            job.asked = todo.len();
        }
        let doable = parts.doable(&todo);
        if !doable.is_empty() && job.stage < 2 {
            job.stage += 1;
            job.left = doable.into();
            return None;
        }
        let job = self.jobs.pop_front()?;
        self.changed.push(car);
        let before = job.before.unwrap_or_default();
        // Uma peça saiu e a nova foi recusada: a antiga volta.
        for &old in before.iter().filter(|i| !now.contains(i) && !skip(**i, parts.slot(**i))) {
            let slot = parts.slot(old);
            let refused = todo.iter().any(|op| matches!(op, Op::Put(n) if parts.slot(*n) == slot));
            if slot != 0 && refused && !now.iter().any(|&i| parts.slot(i) == slot) {
                g.on(id::PART_FIT, car, &[u64::from(old), 0]);
            }
        }
        if job.counts
            && let Some(o) = self.originals.iter_mut().find(|o| o.car == car)
        {
            // Uma peça pode trazer outras: vale tudo o que mudou de verdade.
            let moved = now.iter().filter(|i| !before.contains(i)).chain(before.iter().filter(|i| !now.contains(i)));
            o.touched.extend(moved.map(|&i| parts.slot(i)));
        }
        if !todo.is_empty() {
            g.0.log(&format!("peças recusadas: {todo:08X?}"));
        }
        Some(match todo.len() {
            0 => job.said.into(),
            n if n >= job.asked => "O jogo não aceitou esta peça".into(),
            n => format!("{}, menos {n} de {}", job.said, job.asked),
        })
    }
}

/// O caminho das funções comuns, que a pintura já usa.
fn natural(g: &Game, parts: &Parts, car: Entity, op: Op) {
    let item = match op {
        Op::Put(item) => item,
        Op::Take(item) => {
            g.on(id::PART_REMOVE, car, &[u64::from(item)]);
            return;
        }
    };
    let slot = parts.slot(item);
    for old in parts.on(g, car).unwrap_or_default() {
        if old != item && slot != 0 && parts.slot(old) == slot {
            g.on(id::PART_REMOVE, car, &[u64::from(old)]);
        }
    }
    g.on(id::PART_FIT, car, &[u64::from(item), 0]);
}

/// O que falta para o carro ficar como pedido: primeiro o que sai.
pub fn plan(goal: &Goal, now: &[u32], slot: impl Fn(u32) -> u32) -> Vec<Op> {
    match goal {
        Goal::Ops(ops) => ops
            .iter()
            .filter(|op| match op {
                Op::Put(i) => !now.contains(i),
                Op::Take(i) => now.contains(i),
            })
            .copied()
            .collect(),
        Goal::Exact(want, only) => {
            let ours = |i: &u32| !skip(*i, slot(*i)) && only.as_ref().is_none_or(|o| o.contains(&slot(*i)));
            let off = now.iter().filter(|i| ours(i) && !want.contains(i)).map(|&i| Op::Take(i));
            let on = want.iter().filter(|i| ours(i) && !now.contains(i)).map(|&i| Op::Put(i));
            off.chain(on).collect()
        }
    }
}

/// Sem o que nunca volta para um carro: rastreador e a peça do nitro.
pub fn kept(parts: &Parts, all: Vec<u32>) -> Vec<u32> {
    all.into_iter().filter(|&i| !skip(i, parts.slot(i))).collect()
}
