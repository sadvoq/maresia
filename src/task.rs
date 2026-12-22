//! Tarefas do jogo que criam coisas aos poucos: dar uma arma, criar uma pessoa.
//!
//! A sequência (achar o tipo da tarefa no programa atual, criar, segurar, esperar o estado 5,
//! soltar) é a de `spawn.cpp` do Kerosene (MIT) e de `route/downtown.rs` do PengVIn.
//! Uma tarefa ainda rodando nunca é solta: isso estraga a memória do jogo.

use std::time::{Duration, Instant};

use crate::game::{BUILD, Entity, Game, NONE};

/// Tipo usado pelo jogo para veículos e itens.
pub const ITEM: u64 = 0xB160_382E_3F59_FF92;
pub const PED: u64 = 0x50C4_00F3_3D4A_0D55;
const PIN: u64 = 0x381_A110;
const UNPIN: u64 = 0x205_D410;
const RECORD: usize = 136;
const FIND_TIME: Duration = Duration::from_secs(15);
const TASK_TIME: Duration = Duration::from_secs(20);

enum Step {
    Find(Vec<u64>),
    Wait { holder: Box<[u64; 4]>, thread: u64 },
    Over,
}

pub struct Task {
    kind: u64,
    native: u64,
    /// Tudo menos o último argumento, que é o tipo da tarefa.
    args: Vec<u64>,
    step: Step,
    since: Instant,
}

pub enum State {
    Waiting,
    /// O que a tarefa criou, ou nada.
    Done(Entity),
    Failed(&'static str),
}

impl Task {
    pub fn new(kind: u64, native: u64, args: Vec<u64>) -> Self {
        Self { kind, native, args, step: Step::Find(Vec::new()), since: Instant::now() }
    }

    /// Roda em toda chamada da thread de script: o programa muda entre uma e outra.
    pub fn tick(&mut self, g: &Game) -> State {
        let waited = self.since.elapsed();
        match &mut self.step {
            Step::Find(checked) => {
                if g.0.build() != BUILD {
                    return State::Failed("Só funciona na versão 1.0.2.1 do jogo");
                }
                if waited > FIND_TIME {
                    return State::Failed("O jogo não deixou fazer isso agora");
                }
                let Some(program) = current_program(g).filter(|p| !checked.contains(p)) else {
                    return State::Waiting;
                };
                checked.push(program);
                let Some(token) = find_token(g, program, self.kind) else { return State::Waiting };
                self.args.push(u64::from(token));
                let Some([task, _]) = g.0.call(self.native, &self.args) else {
                    return State::Failed("Esta versão do jogo não tem essa função");
                };
                let mut holder = Box::new([0u64; 4]);
                if !g.0.read(task, &mut [0u8; 0x40])
                    || !g.0.call_internal(PIN, &[holder.as_mut_ptr() as u64, task])
                    || holder[0] as u32 == 0
                {
                    return State::Failed("O jogo recusou o pedido");
                }
                self.step = Step::Wait { holder, thread: g.0.script_thread() };
                self.since = Instant::now();
                State::Waiting
            }
            Step::Wait { holder, thread } => {
                if waited > TASK_TIME {
                    // Fica presa de propósito: o jogo ainda pode escrever nela.
                    return State::Failed("O jogo demorou demais");
                }
                if g.0.script_thread() != *thread {
                    return State::Waiting;
                }
                let Some(at) = resolve(g, holder[0] as u32) else { return State::Waiting };
                if g.read_u64(at + 0x10).is_none_or(|w| (w >> 16) & 0xFF < 5) {
                    return State::Waiting;
                }
                let word = |i: u64| g.read_u64(at + i).unwrap_or(0);
                let made = if word(0x20) == 0 { [word(0x28), word(0x30)] } else { NONE };
                g.0.call_internal(UNPIN, &[holder.as_mut_ptr() as u64, 0]);
                self.step = Step::Over;
                State::Done(made)
            }
            Step::Over => State::Failed("O jogo recusou o pedido"),
        }
    }

    /// Verdadeiro enquanto há uma tarefa do jogo em nossas mãos.
    pub fn holding(&self) -> bool {
        matches!(self.step, Step::Wait { .. })
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        if let Step::Wait { holder, .. } = std::mem::replace(&mut self.step, Step::Over) {
            // O jogo ainda pode mexer nela: não devolve a memória.
            std::mem::forget(holder);
        }
    }
}

fn current_program(g: &Game) -> Option<u64> {
    let thread = g.0.script_thread();
    let frame = (thread != 0).then(|| g.read_u64(thread + 0x48)).flatten()?;
    (frame != 0).then(|| g.read_u64(frame + 8)).flatten().filter(|&p| p != 0)
}

/// O número do tipo da tarefa dentro do programa de script atual.
fn find_token(g: &Game, program: u64, kind: u64) -> Option<u32> {
    let table = g.read_u64(program + 0x148)?;
    let count = g.read_u32(program + 0x144)?;
    let mut records = vec![0u8; RECORD * 4096];
    for i in 0..count.min(64) {
        let entry = table + u64::from(i) * 24;
        let (Some(module), Some(first), Some(end)) =
            (g.read_u64(entry), g.read_u32(entry + 16), g.read_u32(entry + 20))
        else {
            continue;
        };
        let Some(recs) = g.read_u64(module + 0x30).filter(|&r| r != 0) else { continue };
        if end <= first || end - first > 200_000 {
            continue;
        }
        let mut at = first;
        while at < end {
            let n = (end - at).min(4096);
            let buf = &mut records[..n as usize * RECORD];
            if !g.0.read(recs + u64::from(at - first) * RECORD as u64, buf) {
                break;
            }
            if let Some(k) = buf
                .chunks_exact(RECORD)
                .position(|r| r[0x10..0x18] == kind.to_le_bytes())
            {
                return Some(at + k as u32);
            }
            at += n;
        }
    }
    None
}

/// Onde a tarefa está agora (o jogo move os objetos na memória).
fn resolve(g: &Game, handle: u32) -> Option<u64> {
    let block = g.0.tls_block();
    let heap = (block != 0).then(|| g.read_u64(block + 0x1470)).flatten()?;
    let slots = g.read_u64(heap + 0x1610)?;
    let stride = g.read_u32(heap + 0x161C)?;
    let slot = slots + u64::from((handle >> 4) & 0xFF_FFFF) * u64::from(stride);
    Some(g.read_u64(slot)? & 0x00FF_FFFF_FFFF_FFFF).filter(|&p| p != 0)
}
