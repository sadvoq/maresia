//! Dublê: guarda o carro num instante, com a velocidade, e devolve tudo igual para tentar de novo.
//! O salto é medido como em `placar.rs`, sem mexer nos recordes.

use crate::direcao::at_wheel;
use crate::game::{Entity, Game, NONE, distance, id};
use crate::gravador::{Angles, Clock, State, push, read, restore};
use crate::placar::{Air, Flight};

/// Mais longe que isto, o lugar pode nem estar carregado.
const REACH: f32 = 500.0;
/// Quadros em que a velocidade é posta de novo: o jogo pode zerar ao mudar o carro de lugar.
const PUSHES: u8 = 3;
/// Um quique na calçada não é um salto.
const LEAST: (f32, f32) = (0.3, 3.0);

/// O mostrador do dublê, em décimos de metro: distância e altura.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub now: Option<[i32; 2]>,
    pub best: Option<[i32; 2]>,
    /// Alguma opção está ajudando: esta tentativa não vira a melhor.
    pub helped: bool,
}

#[derive(Default)]
pub struct Stunt {
    point: Option<State>,
    car: Entity,
    angles: Angles,
    clock: Clock,
    air: Air,
    last: Option<Flight>,
    best: Option<[f32; 2]>,
    helped: bool,
    pushes: u8,
    /// Você está no carro marcado.
    here: bool,
}

fn tenths(v: [f32; 2]) -> [i32; 2] {
    v.map(|v| (v * 10.0).round() as i32)
}

impl Stunt {
    pub fn on(&self) -> bool {
        self.point.is_some()
    }

    pub fn mark(&mut self, g: &Game, me: Entity, car: Entity) -> String {
        if !at_wheel(g, me, car) {
            return "Sente ao volante primeiro".into();
        }
        let mut angles = self.angles;
        let Some(s) = read(g, car, &mut angles) else { return "O veículo não respondeu".into() };
        *self = Self { point: Some(s), car, angles, ..Self::default() };
        let kmh = distance(s.vel, [0.0; 3]) * 3.6;
        format!("Ponto marcado a {kmh:.0} km/h")
    }

    /// `repair` conserta o carro. Falso: nada mudou de lugar.
    pub fn again(&mut self, g: &Game, me: Entity, car: Entity, repair: impl Fn(&Game, Entity) -> bool) -> (bool, String) {
        let Some(point) = self.point else { return (false, "Marque o ponto antes".into()) };
        if !at_wheel(g, me, car) {
            return (false, "Sente ao volante primeiro".into());
        }
        if car != self.car && g.exists(self.car) && !g.is(id::DEAD, self.car) {
            return (false, "Volte ao carro em que você marcou".into());
        }
        if g.coords(car).is_none_or(|at| distance(at, point.at) > REACH) {
            return (false, "O ponto ficou longe: chegue mais perto".into());
        }
        // O carro marcado não existe mais: vale o de agora.
        self.car = car;
        let _ = read(g, car, &mut self.angles);
        repair(g, car);
        if !restore(g, car, &point, self.angles) {
            return (false, "Esta versão do jogo não tem essa função".into());
        }
        self.air.clear();
        (self.last, self.helped, self.pushes) = (None, false, PUSHES);
        (true, "De novo!".into())
    }

    /// Esquece o ponto. Falso se não havia um.
    pub fn clear(&mut self) -> bool {
        std::mem::take(self).point.is_some()
    }

    /// Carregando: o ponto continua valendo, o carro não.
    pub fn lost(&mut self) {
        self.air.clear();
        (self.car, self.clock, self.pushes, self.here, self.last) = (NONE, Clock::default(), 0, false, None);
    }

    pub fn tally(&self) -> Option<Tally> {
        if self.point.is_none() || !self.here {
            return None;
        }
        let now = self.air.now().or(self.last).map(|l| tenths([l.far, l.high.max(0.0)]));
        Some(Tally { now, best: self.best.map(tenths), helped: self.helped })
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, foul: bool) -> Option<String> {
        let point = self.point?;
        let car = g.vehicle(me);
        self.here = car != NONE && car == self.car && g.exists(car);
        if !self.here {
            self.air.clear();
            self.pushes = 0;
            return None;
        }
        let fresh = self.pushes > 0;
        if fresh {
            self.pushes -= 1;
            push(g, car, point.vel);
        }
        self.helped |= foul && !fresh;
        let gone = self.clock.step(g, dt)?;
        if gone == 0 {
            return None;
        }
        let (Some(at), Some(speed)) = (g.coords(car), g.float(id::SPEED, &car)) else { return None };
        let flight = self.air.step(at, gone as f32 / 1000.0, speed, g.is(id::IN_AIR, car))?;
        if flight.time < LEAST.0 || flight.far < LEAST.1 {
            return None;
        }
        self.last = Some(flight);
        let now = [flight.far, flight.high.max(0.0)];
        let old = self.best;
        if std::mem::take(&mut self.helped) {
            return None;
        }
        let best = old.map_or(now, |b| [b[0].max(now[0]), b[1].max(now[1])]);
        self.best = Some(best);
        old.filter(|b| now[0] > b[0] + 0.05 || now[1] > b[1] + 0.05)?;
        Some(format!("Sua melhor marca: {:.1} m, altura {:.1} m", best[0], best[1]))
    }
}
