//! Carros de mentira: iguais aos de verdade, parados, sem colisão e sem ninguém dentro. Quem os move é
//! o gravador, a cada quadro. Todo carro criado aqui é contado e apagado, até depois de um carregamento
//! ou de o mod ser recarregado. O pedido é o de `poderes.rs`; o carro translúcido vem do voo do Kerosene
//! e da vitrine do VISE (os dois MIT).

use std::path::PathBuf;

use crate::game::{Entity, Game, NONE, id, vector};
use crate::gravador::{Angles, LANES, State, put};
use crate::task::{ITEM, State as Made, Task};

/// De 0 a 255.
pub const GHOST: u64 = 120;
const SOLID: u64 = 255;
/// Quadros entre uma arrumada e outra: o jogo pode religar a colisão.
const AGAIN: u32 = 30;
const LOAD_TICKS: u32 = 900;
const MOST_TRASH: usize = 16;

#[derive(Clone, Copy, Default)]
struct Copy {
    key: u64,
    e: Entity,
    shown: bool,
    alpha: u64,
    failed: bool,
}

struct Job {
    lane: usize,
    key: u64,
    /// `None` enquanto o modelo carrega.
    task: Option<Task>,
    ticks: u32,
    /// Ninguém quer mais: o que nascer é apagado.
    stale: bool,
}

#[derive(Default)]
pub struct Copies {
    lanes: [Copy; LANES],
    job: Option<Job>,
    trash: Vec<Entity>,
    /// O que está escondido ou preso por uma reprise: volta ao normal se o mod for recarregado.
    held: Vec<Entity>,
    ticks: u32,
    /// Existe enquanto há algo fora do lugar no mundo.
    mark: PathBuf,
    dirty: bool,
}

impl Copies {
    pub fn new(mark: PathBuf) -> Self {
        let text = crate::data::read_text(&mark).unwrap_or_default();
        let mut lines = text.lines();
        let mut c = Self::default();
        // Só vale no mesmo processo: em outro, os números são de outras coisas.
        if lines.next().is_some_and(|p| p == std::process::id().to_string()) {
            for l in lines.take(64) {
                let mut words = l.split(' ');
                let kind = words.next();
                let mut hex = || words.next().and_then(|w| u64::from_str_radix(w, 16).ok());
                let Some(e) = hex().zip(hex()).map(|(a, b)| [a, b]) else { continue };
                if kind == Some("apaga") { c.trash.push(e) } else { c.held.push(e) }
            }
        } else {
            let _ = std::fs::remove_file(&mark);
        }
        c.mark = mark;
        c
    }

    /// Quantos existem ou ainda podem nascer.
    pub fn count(&self) -> usize {
        self.lanes.iter().filter(|c| c.e != NONE).count() + self.trash.len() + usize::from(self.job.is_some())
    }

    pub fn has(&self, e: Entity) -> bool {
        e != NONE && (self.lanes.iter().any(|c| c.e == e) || self.trash.contains(&e))
    }

    pub fn ready(&self, lane: usize) -> bool {
        self.lanes[lane].e != NONE
    }

    /// Nada mais vai nascer nesta faixa.
    pub fn settled(&self, lane: usize) -> bool {
        let c = &self.lanes[lane];
        c.key == 0 || c.e != NONE || c.failed
    }

    /// Quer um carro deste modelo nesta faixa. Já tendo um igual, fica com ele.
    pub fn ask(&mut self, lane: usize, key: u64, alpha: u64) {
        let c = &mut self.lanes[lane];
        if c.key == key && !c.failed {
            c.alpha = alpha;
            return;
        }
        self.drop_lane(lane);
        self.lanes[lane] = Copy { key, alpha, ..Copy::default() };
    }

    pub fn solid(&mut self, lane: usize, key: u64) {
        self.ask(lane, key, SOLID);
    }

    fn drop_lane(&mut self, lane: usize) {
        let old = std::mem::take(&mut self.lanes[lane]);
        if old.e != NONE {
            self.trash.push(old.e);
            self.dirty = true;
        }
        if let Some(job) = self.job.as_mut().filter(|j| j.lane == lane) {
            job.stale = true;
        }
    }

    /// Apaga tudo agora; o que o jogo não deixar é tentado de novo depois.
    pub fn clear(&mut self, g: &Game) {
        (0..LANES).for_each(|i| self.drop_lane(i));
        self.sweep(g);
        self.write();
    }

    /// Carregando: o que ainda existir na volta é apagado.
    pub fn lost(&mut self) {
        (0..LANES).for_each(|i| self.drop_lane(i));
        self.write();
    }

    /// O que uma reprise prendeu, até `leftover` devolver.
    pub fn hold(&mut self, all: &[Entity]) {
        if self.held != all {
            self.held.clear();
            self.held.extend_from_slice(all);
            self.dirty = true;
            self.write();
        }
    }

    /// O que ficou preso de antes de o mod ser recarregado.
    pub fn leftover(&mut self) -> Vec<Entity> {
        let all = std::mem::take(&mut self.held);
        self.dirty |= !all.is_empty();
        self.write();
        all
    }

    pub fn holding(&self) -> bool {
        !self.held.is_empty()
    }

    fn sweep(&mut self, g: &Game) {
        let was = self.trash.len();
        if was == 0 {
            return;
        }
        // Com você dentro, espera sair.
        let inside = g.vehicle(g.player());
        self.trash.retain(|&e| g.exists(e) && (e == inside || !g.delete(e)));
        self.dirty |= was != self.trash.len();
    }

    fn write(&mut self) {
        if !std::mem::take(&mut self.dirty) || self.mark.as_os_str().is_empty() {
            return;
        }
        let line = |kind: &str, e: &Entity| format!("{kind} {:x} {:x}\n", e[0], e[1]);
        let made = self.lanes.iter().map(|c| c.e).filter(|e| *e != NONE);
        let mut text: String = made.chain(self.trash.iter().copied()).map(|e| line("apaga", &e)).collect();
        text.extend(self.held.iter().map(|e| line("solta", e)));
        // Sem disco, só se perde a arrumação depois de recarregar o mod.
        let _ = if text.is_empty() {
            std::fs::remove_file(&self.mark)
        } else {
            std::fs::write(&self.mark, format!("{}\n{text}", std::process::id()))
        };
    }

    /// Em toda chamada da thread de script: criar um carro depende do programa do momento.
    pub fn make_tick(&mut self, g: &Game, me: Entity) {
        let Some(job) = self.job.as_mut() else {
            if let Some(lane) = (0..LANES).find(|&i| !self.settled(i)) {
                // O jogo não está deixando apagar: não cria mais.
                if self.trash.len() >= MOST_TRASH {
                    self.lanes[lane].failed = true;
                    return;
                }
                self.job = Some(Job { lane, key: self.lanes[lane].key, task: None, ticks: 0, stale: false });
            }
            return;
        };
        job.ticks += 1;
        let key = job.key;
        let made = match &mut job.task {
            None if job.stale => None,
            None => {
                g.run(id::LOAD_MODEL, &[key, 0]);
                if g.yes(id::MODEL_LOADED, &[key]) && let Some([x, y, z]) = g.coords(me) {
                    // Nasce embaixo de você, onde ninguém vê.
                    let at = vector([x, y, z - 25.0]);
                    let args = vec![key, 0, 0, 0xFFFF_FFFF_0000_0000, at[0], at[1], 0, 0x10100, 0, 0, 0xBF80_0000_0000_0000, 0, 0];
                    job.task = Some(Task::new(ITEM, id::CREATE_CAR, args));
                    return;
                }
                if job.ticks < LOAD_TICKS {
                    return;
                }
                None
            }
            Some(task) if job.stale && !task.holding() => None,
            Some(task) => match task.tick(g) {
                Made::Waiting => return,
                Made::Done(e) => Some(e).filter(|&e| g.exists(e)),
                Made::Failed(why) => {
                    g.0.log(&format!("cópia de carro: {why}"));
                    None
                }
            },
        };
        let (lane, stale) = (job.lane, job.stale);
        self.job = None;
        g.run(id::FREE_MODEL, &[key]);
        let Some(e) = made else {
            if !stale {
                self.lanes[lane].failed = true;
            }
            return;
        };
        g.run(id::KEEP, &[e[0], e[1], 1, 1]);
        if stale {
            self.trash.push(e);
            self.dirty = true;
            self.sweep(g);
        } else {
            self.lanes[lane].e = e;
            self.dirty = true;
            tame(g, e, self.lanes[lane].alpha);
            g.run(id::VISIBLE, &[e[0], e[1], 0]);
        }
        self.write();
    }

    pub fn tick(&mut self, g: &Game) {
        if self.count() == 0 {
            return;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if !self.ticks.is_multiple_of(AGAIN) {
            return;
        }
        self.sweep(g);
        for c in self.lanes.iter_mut().filter(|c| c.e != NONE) {
            if g.exists(c.e) {
                tame(g, c.e, c.alpha);
            } else {
                // O jogo levou embora: não insiste até alguém pedir de novo.
                (c.e, c.failed, c.shown) = (NONE, true, false);
                self.dirty = true;
            }
        }
        self.write();
    }

    pub fn pose(&mut self, g: &Game, lane: usize, s: &State, a: Angles) {
        let c = &mut self.lanes[lane];
        if c.e == NONE || !g.exists(c.e) {
            return;
        }
        put(g, c.e, s, a);
        if !std::mem::replace(&mut c.shown, true) {
            g.run(id::VISIBLE, &[c.e[0], c.e[1], 1]);
            g.run(id::ALPHA, &[c.e[0], c.e[1], c.alpha, 0]);
        }
    }

    pub fn hide(&mut self, g: &Game, lane: usize) {
        let c = &mut self.lanes[lane];
        if std::mem::take(&mut c.shown) && g.exists(c.e) {
            g.run(id::VISIBLE, &[c.e[0], c.e[1], 0]);
        }
    }
}

/// Parado, atravessável, inteiro, trancado e sem peso.
fn tame(g: &Game, e: Entity, alpha: u64) {
    g.run(id::FREEZE, &[e[0], e[1], 1]);
    g.run(id::COLLISION, &[e[0], e[1], 0, 0, 0]);
    g.protect(e, true);
    g.run(id::CAR_GRAVITY, &[e[0], e[1], 0]);
    g.run(id::CAR_LOCK, &[e[0], e[1], 2]);
    g.run(id::ALPHA, &[e[0], e[1], alpha, 0]);
}
