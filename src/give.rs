//! Dar uma arma pelo inventário do jogo, onde ficam as armas dos personagens da história.

use std::time::{Duration, Instant};

use crate::game::{Entity, Game, id};
use crate::task::{ITEM, State, Task};

const CARRY_TIME: Duration = Duration::from_secs(1);
const REASON: u64 = 0xE4DF_46D5 << 32;
const ONE: u64 = 1 | (0xFFFF_FFFF << 32);
/// Guardar se couber; senão, trocar pela arma do mesmo tipo.
const KEEP: u64 = 0;
const SWAP: u64 = 1 | (2 << 32);

enum Step {
    Ask(Task),
    Carry(Instant),
}

pub struct Give {
    pub weapon: u32,
    pub name: &'static str,
    fit: u64,
    step: Step,
}

pub enum Outcome {
    Waiting,
    Carried,
    Failed(&'static str),
}

fn ask(me: Entity, weapon: u32, fit: u64) -> Step {
    let args = vec![me[0], me[1], 0, 0, u64::from(weapon), ONE, REASON, fit, 0];
    Step::Ask(Task::new(ITEM, id::GIVE_ITEM, args))
}

impl Give {
    pub fn new(me: Entity, weapon: u32, name: &'static str) -> Self {
        Self { weapon, name, fit: KEEP, step: ask(me, weapon, KEEP) }
    }

    pub fn tick(&mut self, g: &Game, me: Entity) -> Outcome {
        match &mut self.step {
            Step::Ask(task) => {
                match task.tick(g) {
                    State::Waiting => {}
                    State::Done(_) => self.step = Step::Carry(Instant::now()),
                    State::Failed(why) => return Outcome::Failed(why),
                }
                Outcome::Waiting
            }
            Step::Carry(since) => {
                if g.yes(id::CARRYING, &[me[0], me[1], u64::from(self.weapon)]) {
                    return Outcome::Carried;
                }
                if since.elapsed() < CARRY_TIME {
                    return Outcome::Waiting;
                }
                if self.fit == KEEP {
                    self.fit = SWAP;
                    self.step = ask(me, self.weapon, SWAP);
                    return Outcome::Waiting;
                }
                Outcome::Failed("O jogo não aceitou esta arma")
            }
        }
    }

    /// Verdadeiro enquanto há uma tarefa do jogo em nossas mãos.
    pub fn holding(&self) -> bool {
        matches!(&self.step, Step::Ask(task) if task.holding())
    }
}
