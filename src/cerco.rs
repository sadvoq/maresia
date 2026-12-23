//! "Todos contra você": quem está em volta vem para cima, no soco, e cada rodada pede mais gente
//! derrotada. O jeito de virar e mandar alguém é o do modo zumbi de `sandbox.cpp` do Kerosene (MIT).

use crate::game::{Entity, Game, NONE, id};
use crate::guards::Guards;
use crate::placar::{Record, Scores};

const REACH: f32 = 60.0;
const MOST: usize = 24;
const REST: f32 = 5.0;

struct Fight {
    round: u32,
    downed: u32,
    total: u32,
    rest: f32,
    /// Sem ajuda desde o começo: vale recorde.
    fair: bool,
}

#[derive(Default)]
pub struct Siege {
    fight: Option<Fight>,
    foes: Vec<Entity>,
    wait: f32,
}

fn goal(round: u32) -> u32 {
    1 + 2 * round
}

impl Siege {
    /// Os que sobraram voltam para a vida deles.
    fn release(&mut self, g: &Game) {
        for e in self.foes.drain(..) {
            if g.exists(e) && !g.is(id::DEAD, e) {
                g.on(id::CALM, e, &[0]);
                g.on(id::STOP_TASKS, e, &[0, 0]);
            }
        }
    }

    pub fn lost(&mut self) {
        // Quem ficou para trás é solto no próximo quadro, se ainda existir.
        self.fight = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, on: bool, helped: bool, guards: &Guards, scores: &mut Scores) -> Option<String> {
        if !on {
            self.fight = None;
            self.release(g);
            return None;
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        self.wait = 0.5;
        if g.is(id::DEAD, me) {
            let f = self.fight.take()?;
            self.release(g);
            // A rodada em que você caiu não foi vencida.
            let won = f.round - 1;
            if f.fair && won > 0 && scores.beat(g, Record::Rounds, won as f32) {
                return Some(format!("Recorde! {won} rodadas vencidas"));
            }
            return Some(format!("Fim: {won} rodadas, {} derrotados", f.total));
        }
        if self.fight.is_none() {
            self.release(g);
            self.fight = Some(Fight { round: 1, downed: 0, total: 0, rest: 0.0, fair: !helped });
            return Some(if helped { "Rodada 1 (com ajuda, não vale recorde)" } else { "Rodada 1" }.into());
        }
        let f = self.fight.as_mut()?;
        f.fair &= !helped;
        let before = self.foes.len();
        self.foes.retain(|&e| g.exists(e));
        let standing = self.foes.iter().filter(|&&e| !g.is(id::DEAD, e)).count();
        let fell = (self.foes.len() - standing) as u32;
        if before > standing {
            self.foes.retain(|&e| !g.is(id::DEAD, e));
        }
        if f.rest > 0.0 {
            f.rest -= 0.5;
            if f.rest > 0.0 {
                return None;
            }
            return Some(format!("Rodada {}", f.round));
        }
        f.downed += fell;
        f.total += fell;
        if f.downed >= goal(f.round) {
            let won = f.round;
            (f.round, f.downed, f.rest) = (won + 1, 0, REST);
            self.release(g);
            return Some(format!("Rodada {won} vencida! Respire"));
        }
        let room = (3 + 2 * f.round as usize).min(MOST);
        if self.foes.len() < room {
            for (e, ..) in g.around(me, REACH) {
                if self.foes.len() >= room {
                    break;
                }
                if self.foes.contains(&e) || guards.has(e) || !g.is(id::IS_PED, e) || g.is(id::DEAD, e) || g.vehicle(e) != NONE {
                    continue;
                }
                let fists = g.0.call(id::FISTS, &e).map_or(0, |r| r[0] & 0xFFFF_FFFF);
                if fists != 0 {
                    g.on(id::HOLD_WEAPON, e, &[fists, 1, 0, 0, 0, 0]);
                }
                g.on(id::CALM, e, &[1]);
                // Sempre luta, mesmo contra quem está armado.
                for flag in [46, 5] {
                    g.on(id::COMBAT_FLAG, e, &[flag, 1]);
                }
                self.foes.push(e);
            }
        }
        for &e in &self.foes {
            if !g.yes(id::FIGHTING, &[e[0], e[1], me[0], me[1]]) {
                g.on(id::FIGHT, e, &[me[0], me[1], 0, 0, 0, 0]);
            }
        }
        None
    }
}
