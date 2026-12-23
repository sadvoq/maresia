//! Fila de criação: carrega o modelo, cria uma coisa por vez e entrega pronta. O pedido de objeto e
//! os argumentos são os de `spawn.cpp` do Kerosene (MIT).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pengvin_mod::vehicles::VEHICLES;

use crate::game::{Entity, Game, NONE, Out, f, id, vector};
use crate::task::{ITEM, PED, State, Task};

pub const OBJECT: u64 = 0x5A67_CA80_1EB4_3EC7;
const LOAD_TIME: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub key: u64,
    pub ped: bool,
    pub at: [f32; 3],
    pub heading: f32,
    /// Objeto que pode cair e ser empurrado.
    pub loose: bool,
    /// O que quem pediu quiser lembrar.
    pub tag: usize,
}

enum Step {
    Load(Instant),
    Make(Task),
}

#[derive(Default)]
pub struct Maker {
    queue: VecDeque<Order>,
    now: Option<(Order, Step)>,
    /// Pedido cancelado com a tarefa do jogo ainda rodando: o que nascer é apagado.
    stale: bool,
}

impl Maker {
    pub fn push(&mut self, order: Order) {
        self.queue.push_back(order);
    }

    /// Quantos ainda vão nascer.
    pub fn waiting(&self) -> usize {
        self.queue.len() + usize::from(self.now.is_some() && !self.stale)
    }

    pub fn cancel(&mut self) {
        self.queue.clear();
        if matches!(&self.now, Some((_, Step::Make(task))) if task.holding()) {
            self.stale = true;
        } else {
            self.now = None;
        }
    }

    /// Roda em toda chamada da thread de script.
    pub fn tick(&mut self, g: &Game) -> Option<(Order, Result<Entity, &'static str>)> {
        if self.now.is_none() {
            let order = self.queue.pop_front()?;
            self.stale = false;
            if g.0.call(id::MODEL_VALID, &[order.key]).is_some_and(|r| r[0] & 0xFF == 0) {
                return Some((order, Err("O jogo não tem este modelo")));
            }
            self.now = Some((order, Step::Load(Instant::now())));
        }
        let (order, step) = self.now.as_mut()?;
        let order = *order;
        let made = match step {
            Step::Load(since) => {
                g.run(id::LOAD_MODEL, &[order.key, 0]);
                if g.yes(id::MODEL_LOADED, &[order.key]) {
                    *step = Step::Make(task(&order));
                    return None;
                }
                if since.elapsed() < LOAD_TIME {
                    return None;
                }
                Err("O jogo demorou demais")
            }
            Step::Make(task) => match task.tick(g) {
                State::Waiting => return None,
                State::Done(e) if g.exists(e) => Ok(e),
                State::Done(_) => Err("O jogo recusou o pedido"),
                State::Failed(why) => Err(why),
            },
        };
        self.now = None;
        if self.queue.front().is_none_or(|next| next.key != order.key) {
            g.run(id::FREE_MODEL, &[order.key]);
        }
        if std::mem::take(&mut self.stale) {
            if let Ok(e) = made {
                erase(g, e);
            }
            return None;
        }
        if let Err(why) = made {
            g.0.log(&format!("criar {:#018x}: {why}", order.key));
        }
        Some((order, made))
    }
}

fn task(o: &Order) -> Task {
    let at = vector(o.at);
    if o.ped {
        let odd = u64::from(-15_793_149i32 as u32);
        Task::new(PED, id::CREATE_PED, vec![o.key, at[0], at[1], f(o.heading), 1, 0, 1, 0, 0, odd, 1, 0, 0])
    } else if VEHICLES.iter().any(|v| v.key == o.key) {
        let args = vec![o.key, 0, 0, 0xFFFF_FFFF_0000_0000, at[0], at[1], f(o.heading), 0x10100, 0, 0, 0xBF80_0000_0000_0000, 0, 0];
        Task::new(ITEM, id::CREATE_CAR, args)
    } else {
        Task::new(OBJECT, id::CREATE_OBJECT, vec![o.key, at[0], at[1], 0, 1, 0, u64::from(o.loose), 0, 0, 0])
    }
}

/// O jogo cria invisível até um script mostrar, e apaga o que ninguém segura.
pub fn show(g: &Game, e: Entity) {
    g.on(id::VISIBLE, e, &[1]);
    g.on(id::KEEP, e, &[1, 1]);
}

/// Tira do mundo uma pessoa ou um objeto criado aqui.
pub fn erase(g: &Game, e: Entity) -> bool {
    if e == NONE || e == g.player() || !g.exists(e) {
        return false;
    }
    if g.is(id::IS_PED, e) || g.is(id::IS_VEHICLE, e) {
        return g.delete(e);
    }
    g.on(id::KEEP, e, &[1, 1]);
    let mut out = Out::new();
    out.0[..2].copy_from_slice(&e);
    g.run(id::DELETE_ANY, &[out.ptr()])
}
