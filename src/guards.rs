//! Guarda-costas: cria, arma, põe do seu lado e manda para cima de quem te ataca.
//! O jeito de criar e alistar é o de `spawn.cpp` e `bodyguards.cpp` do Kerosene (MIT).

use std::time::{Duration, Instant};

use crate::game::{Entity, Game, NONE, distance, f, id, joaat, model_key, vector};
use crate::task::{PED, State, Task};

pub const MOST: usize = 4;
const LOAD_TIME: Duration = Duration::from_secs(6);
const HEALTH: u64 = 600;
const FOLLOW_AGAIN: Duration = Duration::from_secs(4);
const FIGHT_AGAIN: Duration = Duration::from_secs(5);
/// Longe demais: reaparece perto de você.
const LOST: f32 = 70.0;

/// Os modelos de cada opção de `Choice::GuardKind`.
const MODELS: [&[&str]; 4] = [
    &["s_m_x_aa_privatesecurityhighend_00", "s_m_x_aa_privatesecurityhigh_00"],
    &["s_f_x_aa_privatesecurityhighend_00", "s_f_x_di_privatesecurity_00"],
    &["s_m_m_aa_bouncerhigh_00", "s_m_x_aa_bouncerlow_00"],
    &["cs_the_hitman", "cs_hitman"],
];
const LOADOUTS: [&str; 3] = [
    "LOADOUT_CHEAT_BASIC_WEAPONS",
    "LOADOUT_CHEAT_GUNSLINGER_WEAPONS",
    "LOADOUT_CHEAT_HEAVY_WEAPONS",
];

enum Hire {
    Load { key: u64, weapons: usize, since: Instant },
    Make { key: u64, weapons: usize, task: Task },
}

struct Guard {
    ped: Entity,
    ordered: Option<Instant>,
    fighting: bool,
}

#[derive(Default)]
pub struct Guards {
    hire: Option<Hire>,
    team: Vec<Guard>,
    /// Seu personagem escondido enquanto você é outra pessoa: também não é alvo de nada.
    pub spare: Entity,
}

impl Guards {
    pub fn has(&self, e: Entity) -> bool {
        e == self.spare && e != NONE || self.team.iter().any(|g| g.ped == e)
    }

    pub fn is_empty(&self) -> bool {
        self.team.is_empty()
    }

    pub fn hire(&mut self, kind: usize, weapons: usize) -> String {
        if self.hire.is_some() {
            return "O outro ainda está chegando".into();
        }
        if self.team.len() >= MOST {
            return format!("Você já tem {MOST} guarda-costas");
        }
        let names = MODELS[kind];
        let key = model_key(names[self.team.len() % names.len()]);
        self.hire = Some(Hire::Load { key, weapons, since: Instant::now() });
        "Chamando um guarda-costas...".into()
    }

    pub fn dismiss(&mut self, g: &Game) -> String {
        let gone = self.team.drain(..).filter(|w| g.delete(w.ped)).count();
        if gone == 0 { "Nenhum guarda-costas com você".into() } else { "Guarda-costas dispensados".into() }
    }

    /// Sem jogador: eles somem com o mundo antigo. Uma criação em andamento segue acompanhada.
    pub fn lost(&mut self) {
        self.team.clear();
        if !matches!(&self.hire, Some(Hire::Make { task, .. }) if task.holding()) {
            self.hire = None;
        }
    }

    /// Roda em toda chamada da thread de script.
    pub fn hire_tick(&mut self, g: &Game, me: Entity) -> Option<String> {
        match self.hire.as_mut()? {
            Hire::Load { key, weapons, since } => {
                let (key, weapons) = (*key, *weapons);
                g.run(id::LOAD_MODEL, &[key, 0]);
                if !g.yes(id::MODEL_LOADED, &[key]) && since.elapsed() < LOAD_TIME {
                    return None;
                }
                let heading = g.float(id::HEADING, &me).unwrap_or(0.0);
                let [x, y, z] = g.coords(me)?;
                let side = if self.team.len() % 2 == 0 { 2.0 } else { -2.0 };
                let at = vector([
                    x + heading.cos() * side + heading.sin() * 1.5,
                    y + heading.sin() * side - heading.cos() * 1.5,
                    z,
                ]);
                let odd = u64::from(-15_793_149i32 as u32);
                let args = vec![key, at[0], at[1], f(heading), 1, 0, 1, 0, 0, odd, 1, 0, 0];
                let task = Task::new(PED, id::CREATE_PED, args);
                self.hire = Some(Hire::Make { key, weapons, task });
                None
            }
            Hire::Make { key, weapons, task } => {
                let (key, weapons) = (*key, *weapons);
                let made = match task.tick(g) {
                    State::Waiting => return None,
                    State::Done(e) if g.exists(e) => Ok(e),
                    State::Done(_) => Err("O jogo recusou este guarda-costas"),
                    State::Failed(why) => Err(why),
                };
                self.hire = None;
                g.run(id::FREE_MODEL, &[key]);
                Some(match made {
                    Ok(ped) => {
                        enlist(g, me, ped, weapons);
                        self.team.push(Guard { ped, ordered: None, fighting: false });
                        format!("Guarda-costas pronto ({} de {MOST})", self.team.len())
                    }
                    Err(why) => {
                        g.0.log(&format!("guarda-costas {key:#018x}: {why}"));
                        why.into()
                    }
                })
            }
        }
    }

    /// Umas duas vezes por segundo.
    pub fn orders(&mut self, g: &Game, me: Entity) -> Option<String> {
        if self.team.is_empty() {
            return None;
        }
        let before = self.team.len();
        self.team.retain(|w| g.exists(w.ped) && !g.is(id::DEAD, w.ped));
        let fell = (self.team.len() < before).then(|| "Um guarda-costas caiu".to_owned());
        let Some(here) = g.coords(me) else { return fell };
        let car = g.vehicle(me);
        let foes: Vec<Entity> = g
            .around(me, 60.0)
            .into_iter()
            .map(|n| n.0)
            .filter(|&e| {
                !self.has(e)
                    && g.is(id::IS_PED, e)
                    && !g.is(id::DEAD, e)
                    && g.yes(id::FIGHTING, &[e[0], e[1], me[0], me[1]])
            })
            .collect();
        for (i, w) in self.team.iter_mut().enumerate() {
            let p = w.ped;
            let theirs = g.vehicle(p);
            if car != NONE && theirs == NONE {
                for seat in 0..3u64 {
                    if g.yes(id::SEAT_FREE, &[car[0], car[1], seat]) {
                        g.on(id::PUT_IN_CAR, p, &[car[0], car[1], seat]);
                        break;
                    }
                }
                continue;
            }
            if car == NONE && theirs != NONE {
                g.on(id::LEAVE_CAR, p, &[0, 0]);
                w.ordered = None;
                continue;
            }
            let Some(at) = g.coords(p) else { continue };
            if car == NONE && distance(at, here) > LOST {
                g.place(p, [here[0] - 2.0, here[1] - 2.0 - i as f32, here[2]]);
                w.ordered = None;
            }
            let wait = if w.fighting { FIGHT_AGAIN } else { FOLLOW_AGAIN };
            let due = w.ordered.is_none_or(|t| t.elapsed() > wait);
            if let Some(foe) = foes.get(i % foes.len().max(1)) {
                if due || !w.fighting {
                    g.on(id::FIGHT, p, &[foe[0], foe[1], 0, 0, 0, 0]);
                    (w.ordered, w.fighting) = (Some(Instant::now()), true);
                }
            } else if car == NONE && (w.fighting || (due && distance(at, here) > 5.0)) {
                if w.fighting {
                    g.on(id::STOP_TASKS, p, &[0, 0]);
                }
                let side = if i % 2 == 0 { 2.0 } else { -2.0 };
                let off = vector([side, -1.5 - i as f32 * 0.5, 0.0]);
                let (pace, near) = (f(3.0), f(0.75));
                let any = u64::from(u32::MAX);
                g.on(id::FOLLOW, p, &[me[0], me[1], off[0], off[1], pace, any, near, 1, 0, 0, 0, 0]);
                (w.ordered, w.fighting) = (Some(Instant::now()), false);
            }
        }
        fell
    }

    /// Quem você acertou vira alvo.
    pub fn attack(&mut self, g: &Game, foe: Entity) {
        for w in &mut self.team {
            g.on(id::FIGHT, w.ped, &[foe[0], foe[1], 0, 0, 0, 0]);
            (w.ordered, w.fighting) = (Some(Instant::now()), true);
        }
    }
}

fn enlist(g: &Game, me: Entity, p: Entity, weapons: usize) {
    // O jogo cria invisível até um script mostrar.
    g.on(id::VISIBLE, p, &[1]);
    g.on(id::KEEP, p, &[1, 1]);
    // Modelos de segurança vêm com funções de polícia: sem elas, só obedecem a você.
    g.on(id::LAW, p, &[0]);
    if let Some([side, _]) = g.0.call(id::SIDE, &me) {
        let side = side & 0xFFFF_FFFF;
        if side != 0 {
            g.on(id::SET_SIDE, p, &[side]);
            g.on(id::SET_HOME_SIDE, p, &[side]);
            g.on(id::HURT_BY_SIDE, p, &[0, side]);
        }
    }
    if let Some(group) = g.0.call(id::GROUP, &me).filter(|e| *e != NONE) {
        g.on(id::JOIN_GROUP, p, &group);
    }
    g.on(id::CALM, p, &[1]);
    g.on(id::ACCURACY, p, &[80]);
    // Sempre luta, mesmo contra quem está mais bem armado.
    for flag in [5, 46] {
        g.on(id::COMBAT_FLAG, p, &[flag, 1]);
    }
    g.on(id::SET_MAX_HEALTH, p, &[HEALTH]);
    g.on(id::SET_HEALTH, p, &[HEALTH, 0, 0, 0, 0]);
    let set = u64::from(joaat(LOADOUTS[weapons]));
    g.on(id::LOADOUT, p, &[set, u64::from(joaat("loadout"))]);
}
