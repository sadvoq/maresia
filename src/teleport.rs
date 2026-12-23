//! Teleporte a pé (pelo teleporte do próprio jogo) e com veículo. A ordem dos passos segue o
//! Cheat Menu do PengVIn, que já trata chão que ainda não carregou.

use std::time::{Duration, Instant};

use crate::game::{Entity, Game, NONE, f, id, vector};
use crate::surface::{
    LANDING_TICKS, SEEK_REQUEST_TICKS, SEEK_TICKS, Surface, WATER_FROM_HOLD, WATER_SETTLE_TICKS,
    hold, landing_surface, needs_descent, probe_surface, seek_aim, waypoint_aim,
};

const BEGIN_TICKS: u32 = 120;
const FLIGHT_TICKS: u32 = 900;
const SAFE_AFTER: Duration = Duration::from_secs(10);

enum Step {
    /// Parado, esperando o chão de lá carregar.
    Seek,
    /// O teleporte do jogo em andamento; `ladder` diz se ainda falta achar o chão.
    Flight { to: [f32; 3], begun: bool, ladder: Option<usize>, probing: u32, held: bool, last: bool },
    /// Veículo parado no ar até o chão aparecer.
    Land { moved: Entity, collision: u32 },
}

pub struct Teleport {
    at: [f32; 3],
    home: [f32; 3],
    name: &'static str,
    since: u32,
    step: Step,
    /// Quem está indo.
    who: Entity,
    /// Carregou no meio: conferir se ainda é a mesma pessoa, no mesmo carro.
    check: bool,
}

/// Quem fica sem tomar dano por causa de um teleporte, e até quando.
#[derive(Default)]
pub struct Safe {
    pub entities: Vec<Entity>,
    pub until: Option<Instant>,
}

impl Safe {
    pub fn add(&mut self, e: Entity) {
        if !self.entities.contains(&e) {
            self.entities.push(e);
        }
        self.until = Some(Instant::now() + SAFE_AFTER);
    }
    pub fn expired(&self) -> bool {
        self.until.is_some_and(|t| Instant::now() >= t)
    }
}

fn start(g: &Game, to: [f32; 3]) {
    let v = vector(to);
    g.run(id::TELEPORT, &[0, v[0], v[1], f(0.0), 0, 0, 0, 0, 0, 0]);
}

fn flight(to: [f32; 3], ladder: Option<usize>, last: bool) -> Step {
    Step::Flight { to, begun: false, ladder, probing: 0, held: false, last }
}

fn request(g: &Game, at: [f32; 3]) {
    g.run(id::REQUEST_COLLISION, &vector(at));
}

impl Teleport {
    /// `Err` com o motivo quando não dá para começar.
    pub fn begin(
        g: &Game,
        safe: &mut Safe,
        at: [f32; 3],
        name: &'static str,
        exact: bool,
    ) -> Result<Self, &'static str> {
        let me = g.player();
        let Some(home) = (me != NONE).then(|| g.coords(me)).flatten() else {
            return Err("Personagem indisponível agora");
        };
        if !at.iter().all(|c| c.is_finite()) {
            return Err("Destino inválido");
        }
        safe.add(me);
        g.protect(me, true);
        let car = g.vehicle(me);
        let step = if car != NONE {
            safe.add(car);
            g.protect(car, true);
            g.place(car, [at[0], at[1], waypoint_aim(at[2])]);
            g.on(id::FREEZE, car, &[1]);
            Step::Land { moved: car, collision: 0 }
        } else if exact {
            // Lugar salvo: a altura é a dos pés de quem estava lá.
            start(g, at);
            flight(at, None, false)
        } else {
            request(g, at);
            Step::Seek
        };
        Ok(Self { at, home, name, since: 0, step, who: me, check: false })
    }

    fn fly(&mut self, g: &Game, to: [f32; 3], ladder: Option<usize>, last: bool) {
        start(g, to);
        self.since = 0;
        self.step = flight(to, ladder, last);
    }

    /// Sem jogador: espera ele voltar. Largar aqui deixaria alguém congelado no ar.
    pub fn lost(&mut self) {
        self.check = true;
    }

    /// Já não é a mesma pessoa no mesmo carro: solta quem ficou parado.
    fn let_go(&self, g: &Game) -> String {
        match &self.step {
            Step::Land { moved, .. } if g.exists(*moved) => {
                g.place(*moved, self.home);
                g.on(id::FREEZE, *moved, &[0]);
            }
            Step::Flight { held: true, .. } if g.exists(self.who) => {
                g.on(id::FREEZE, self.who, &[0]);
            }
            _ => {}
        }
        "O teleporte parou em outro lugar".into()
    }

    /// `Some(aviso)` quando acabou.
    pub fn tick(&mut self, g: &Game, safe: &mut Safe) -> Option<String> {
        self.since += 1;
        let me = g.player();
        if std::mem::take(&mut self.check) {
            let seated = !matches!(&self.step, Step::Land { moved, .. } if g.vehicle(me) != *moved);
            if me != self.who || !seated {
                return Some(self.let_go(g));
            }
        }
        let [x, y, _] = self.at;
        match &mut self.step {
            Step::Seek => {
                if self.since.is_multiple_of(SEEK_REQUEST_TICKS) {
                    request(g, self.at);
                }
                let ground = g.ground_z(x, y, 1000.0);
                let surface = probe_surface(ground, || g.water_z(x, y), self.since, SEEK_TICKS)?;
                let (z, look) = seek_aim(surface, self.at[2]);
                self.fly(g, [x, y, z], look.then_some(0), false);
                None
            }
            Step::Flight { to, begun, ladder, probing, held, last } => {
                let to = *to;
                if g.yes(id::TELEPORT_ACTIVE, &[]) {
                    *begun = true;
                } else if *begun {
                    let here = g.coords(me).unwrap_or(to);
                    if let Some(step) = *ladder {
                        *probing += 1;
                        if !*held {
                            *held = true;
                            g.on(id::FREEZE, me, &[1]);
                        }
                        request(g, to);
                        let ticks = hold(self.at[2], step).map_or(0, |h| h.1);
                        let surface = match g.ground_z(x, y, 1000.0) {
                            Some(z) => landing_surface(Some(z), g.water_z(x, y)),
                            None if *probing < ticks => return None,
                            None if step >= WATER_FROM_HOLD => g.water_z(x, y).map(Surface::Water),
                            None => None,
                        };
                        g.on(id::FREEZE, me, &[0]);
                        *held = false;
                        match surface {
                            Some(s) if needs_descent(here[2], s) => {
                                self.fly(g, [x, y, s.height()], None, false);
                                return None;
                            }
                            Some(_) => {}
                            None => {
                                if let Some((z, _)) = hold(self.at[2], step + 1) {
                                    self.fly(g, [x, y, z], Some(step + 1), false);
                                } else {
                                    let home = self.home;
                                    self.fly(g, home, None, true);
                                }
                                return None;
                            }
                        }
                    }
                    let last = *last;
                    safe.add(me);
                    return Some(if last {
                        "Não achei chão lá; te trouxe de volta".into()
                    } else if (here[0] - to[0]).hypot(here[1] - to[1]) <= 15.0 {
                        format!("Chegou: {}", self.name)
                    } else {
                        "O teleporte parou em outro lugar".into()
                    });
                } else if self.since >= BEGIN_TICKS {
                    return self.fail(g, "O teleporte não começou");
                }
                if self.since >= FLIGHT_TICKS {
                    g.run(id::TELEPORT_STOP, &[]);
                    return self.fail(g, "O teleporte demorou demais");
                }
                None
            }
            Step::Land { moved, collision } => {
                let moved = *moved;
                if !g.exists(moved) {
                    return Some("O veículo sumiu no caminho".into());
                }
                request(g, [x, y, 0.0]);
                let loaded = g.is(id::COLLISION_LOADED, me);
                *collision += u32::from(loaded);
                let ground = loaded.then(|| g.ground_z(x, y, 1000.0)).flatten();
                let water = g.water_z(x, y);
                if ground.is_none()
                    && !(water.is_some() && *collision >= WATER_SETTLE_TICKS)
                    && self.since < LANDING_TICKS
                {
                    return None;
                }
                let text = match landing_surface(ground, water) {
                    Some(s) => {
                        g.place(moved, [x, y, s.z()]);
                        format!("Chegou: {}", self.name)
                    }
                    None => {
                        g.place(moved, self.home);
                        "Não achei chão lá; te trouxe de volta".into()
                    }
                };
                g.on(id::FREEZE, moved, &[0]);
                safe.add(moved);
                safe.add(me);
                Some(text)
            }
        }
    }

    /// Volta para onde estava, se já tinha saído de lá.
    fn fail(&mut self, g: &Game, why: &str) -> Option<String> {
        let away = g
            .coords(g.player())
            .is_none_or(|h| crate::game::distance(h, self.home) > 15.0);
        if away && !matches!(self.step, Step::Flight { last: true, .. }) {
            let home = self.home;
            self.fly(g, home, None, true);
            return None;
        }
        Some(why.into())
    }
}
