//! Corrida contra você: uma largada, uma chegada e um carro translúcido que repete a sua melhor volta.
//! O carro é segurado na largada zerando a velocidade, nunca congelado: se algo der errado no meio da
//! contagem, basta parar de segurar. Quem ajuda o carro anula o recorde, como em `placar.rs`.

use crate::atalhos::fixed;
use crate::copias::{Copies, GHOST};
use crate::data::REGIONS;
use crate::direcao::at_wheel;
use crate::game::{Entity, Game, NONE, distance, id};
use crate::gravador::{Angles, Clock, State, Tape, push, put, read, restore};
use crate::pistas::{Best, SPACES, Track, Tracks};

/// A faixa do fantasma entre as cópias.
const LANE: usize = 0;
const COUNT: i32 = 3000;
/// Mais longe que isto, a largada pode nem estar carregada: vai pelo teleporte.
const NEAR: f32 = 150.0;
/// Precisa se afastar tanto da chegada para ela valer: é o que permite uma volta fechada.
const AWAY: f32 = 40.0;
const GATE: f32 = 15.0;
/// Colado em você, o fantasma só atrapalha a vista.
const CLOSE: [f32; 2] = [3.0, 4.5];
const LOST_ROAD: f32 = 40.0;
const TRAVEL: f32 = 60.0;
const CARD: f32 = 7.0;
const GO: i32 = 900;

/// O mostrador da corrida, já arredondado: só muda quando o número muda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    /// 3, 2, 1; zero é a largada; `None`, já correndo.
    pub count: Option<u8>,
    /// Décimos de segundo.
    pub time: i32,
    pub delta: Option<i32>,
    /// Metros até a chegada, de dez em dez.
    pub left: u32,
    pub fair: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    First,
    Record,
    Slower,
    Helped,
}

/// O cartão do fim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub name: &'static str,
    pub ms: i32,
    /// Contra a melhor volta que havia.
    pub diff: Option<i32>,
    pub result: Outcome,
    /// Quanto aparece, de 0 a 20.
    pub show: u8,
}

enum Phase {
    /// Esperando o teleporte chegar perto da largada.
    Travel(f32),
    Count(i32),
    Run,
}

/// O que fazer com o pedido de correr.
pub enum Ask {
    Go(String),
    /// Longe demais: o motor leva até lá antes.
    Far([f32; 3], &'static str),
}

struct Heat {
    space: usize,
    car: Entity,
    model: u64,
    start: State,
    finish: State,
    phase: Phase,
    clock: Clock,
    now: i32,
    fair: bool,
    /// Já se afastou da chegada.
    armed: bool,
    /// O momento e a distância da passagem mais perto da chegada.
    near: Option<(i32, f32)>,
    at: [f32; 3],
    speed: f32,
    /// Onde a melhor volta estava quando passou por aqui.
    cursor: usize,
    delta: Option<i32>,
    beside: bool,
    left: f32,
}

#[derive(Default)]
pub struct Race {
    pub tracks: Tracks,
    start: Option<State>,
    angles: Angles,
    heat: Option<Heat>,
    tape: Tape,
    last: Option<usize>,
    card: Option<(Card, f32)>,
}

/// O lugar conhecido mais perto.
fn place(at: [f32; 3]) -> &'static str {
    let far = |p: &[f32; 3]| (p[0] - at[0]).hypot(p[1] - at[1]);
    let places = REGIONS.iter().flat_map(|r| &r.groups).flat_map(|g| &g.places);
    places.min_by(|a, b| far(&a.at).total_cmp(&far(&b.at))).map_or("Pista", |p| p.name)
}

impl Race {
    pub fn on(&self) -> bool {
        self.heat.is_some()
    }

    fn name(&self, a: [f32; 3], b: [f32; 3]) -> &'static str {
        let (from, to) = (place(a), place(b));
        let base = if from == to { from.to_owned() } else { format!("{from} - {to}") };
        let used = |n: &str| self.tracks.list.iter().flatten().any(|t| t.name == n);
        let names = std::iter::once(base.clone()).chain((2..=SPACES + 1).map(|i| format!("{base} {i}")));
        fixed(names.into_iter().find(|n| !used(n)).unwrap_or(base))
    }

    pub fn mark_start(&mut self, g: &Game, car: Entity) -> String {
        let Some(s) = self.look(g, car) else { return "Pare o carro no chão para marcar".into() };
        self.start = Some(s);
        "Largada marcada. Agora vá até a chegada".into()
    }

    pub fn mark_finish(&mut self, g: &Game, car: Entity) -> String {
        let Some(start) = self.start else { return "Marque a largada primeiro".into() };
        let Some(finish) = self.look(g, car) else { return "Pare o carro no chão para marcar".into() };
        let name = self.name(start.at, finish.at);
        let Some(space) = self.tracks.add(Track { name, start, finish, best: None }) else {
            return format!("São no máximo {SPACES} pistas: apague uma antes");
        };
        (self.start, self.last) = (None, Some(space));
        format!("Pista pronta: {name}")
    }

    /// Onde o carro está, se estiver parado e no chão.
    fn look(&mut self, g: &Game, car: Entity) -> Option<State> {
        if g.is(id::IN_AIR, car) {
            return None;
        }
        let s = read(g, car, &mut self.angles)?;
        (distance(s.vel, [0.0; 3]) < 3.0).then_some(State { vel: [0.0; 3], ..s })
    }

    pub fn forget(&mut self, space: usize) -> String {
        if self.last == Some(space) {
            self.last = None;
        }
        match self.tracks.get(space).map(|t| t.name) {
            Some(name) => {
                self.tracks.remove(space);
                format!("Pista apagada: {name}")
            }
            None => "Esta pista já foi apagada".into(),
        }
    }

    pub fn again(&self) -> Option<usize> {
        self.last.filter(|&s| self.tracks.get(s).is_some())
    }

    /// Prepara a corrida. Já correndo, começa outra vez da largada.
    pub fn ask(&mut self, g: &Game, me: Entity, car: Entity, space: usize, copies: &mut Copies) -> Result<Ask, &'static str> {
        let Some(t) = self.tracks.get(space) else { return Err("Esta pista já foi apagada") };
        if !at_wheel(g, me, car) {
            return Err("Sente ao volante primeiro");
        }
        let (Some(at), Some([model, _])) = (g.coords(car), g.0.call(id::MODEL, &car)) else {
            return Err("O veículo não respondeu");
        };
        let (start, finish, name) = (t.start, t.finish, t.name);
        let ghost = t.best.as_ref().map(|b| b.model);
        let far = distance(at, start.at) > NEAR;
        if self.tape.samples().is_empty() {
            self.tape = Tape::ready();
        }
        self.tape.clear();
        (self.card, self.last) = (None, Some(space));
        self.heat = Some(Heat {
            space,
            car,
            model,
            start,
            finish,
            phase: if far { Phase::Travel(TRAVEL) } else { Phase::Count(COUNT) },
            clock: Clock::default(),
            now: 0,
            fair: true,
            armed: false,
            near: None,
            at: start.at,
            speed: 0.0,
            cursor: 0,
            delta: None,
            beside: true,
            left: distance(start.at, finish.at),
        });
        if far {
            copies.clear(g);
            return Ok(Ask::Far(start.at, name));
        }
        self.line_up(g, car, &start);
        match ghost {
            Some(model) => copies.ask(LANE, model, GHOST),
            None => copies.clear(g),
        }
        copies.hide(g, LANE);
        Ok(Ask::Go(format!("Corrida: {name}")))
    }

    fn line_up(&mut self, g: &Game, car: Entity, start: &State) {
        // Aprende a unidade dos ângulos antes de escrever um.
        let _ = read(g, car, &mut self.angles);
        restore(g, car, start, self.angles);
    }

    /// Para sem resultado.
    pub fn stop(&mut self, g: &Game, copies: &mut Copies) -> bool {
        let was = self.heat.take().is_some();
        if was {
            copies.clear(g);
        }
        was
    }

    pub fn off(&mut self, g: &Game, copies: &mut Copies) {
        self.stop(g, copies);
        (self.start, self.card) = (None, None);
        // Devolve a memória da gravação.
        self.tape = Tape::default();
    }

    /// Carregando: as cópias já foram anotadas por quem cuida delas.
    pub fn lost(&mut self) {
        (self.heat, self.card) = (None, None);
    }

    pub fn live(&self) -> Option<Live> {
        let h = self.heat.as_ref()?;
        let count = match h.phase {
            Phase::Travel(_) => return None,
            Phase::Count(left) => Some((left.max(1) as u32).div_ceil(1000) as u8),
            Phase::Run => (h.now < GO).then_some(0),
        };
        let round = |ms: i32| (ms as f32 / 100.0).round() as i32;
        let left = (h.left / 10.0).round() as u32 * 10;
        Some(Live { count, time: h.now / 100, delta: h.delta.map(round), left, fair: h.fair })
    }

    pub fn card(&self) -> Option<Card> {
        let (card, age) = self.card?;
        let show = (age / 0.2).min((CARD - age) / 0.3).clamp(0.0, 1.0);
        Some(Card { show: (show * 20.0).round() as u8, ..card })
    }

    /// `busy`: um teleporte ou outra coisa está movendo você; `foul`: algo está ajudando o carro.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, busy: bool, foul: bool, copies: &mut Copies) -> Option<String> {
        let failed = self.tracks.tick().map(String::from);
        if let Some((_, age)) = &mut self.card {
            *age += dt.clamp(0.0, 0.1);
            if *age >= CARD {
                self.card = None;
            }
        }
        if self.heat.is_none() {
            return failed;
        }
        let said = match self.step(g, me, dt, busy, foul, copies) {
            Ok(()) => None,
            Err(why) => {
                self.stop(g, copies);
                why.map(String::from)
            }
        };
        said.or(failed)
    }

    /// `Err` quando acabou: com um motivo, ou com o cartão já pronto.
    fn step(&mut self, g: &Game, me: Entity, dt: f32, busy: bool, foul: bool, copies: &mut Copies) -> Result<(), Option<&'static str>> {
        let Some(h) = self.heat.as_mut() else { return Ok(()) };
        if g.is(id::DEAD, me) {
            return Err(Some("Corrida encerrada"));
        }
        if g.vehicle(me) != h.car || !g.exists(h.car) {
            return Err(Some("Corrida encerrada: você saiu do carro"));
        }
        let Some(track) = self.tracks.get(h.space) else { return Err(Some("Corrida encerrada")) };
        let best = track.best.as_ref();
        match &mut h.phase {
            Phase::Travel(left) => {
                *left -= dt.clamp(0.0, 0.25);
                if *left <= 0.0 {
                    return Err(Some("Não consegui chegar à largada"));
                }
                if busy {
                    return Ok(());
                }
                if g.coords(h.car).is_none_or(|at| distance(at, h.start.at) > NEAR) {
                    return Err(Some("Não consegui chegar à largada"));
                }
                (h.phase, h.clock) = (Phase::Count(COUNT), Clock::default());
                if let Some(b) = best {
                    copies.ask(LANE, b.model, GHOST);
                }
                let (car, start) = (h.car, h.start);
                self.line_up(g, car, &start);
                Ok(())
            }
            Phase::Count(left) => {
                if busy {
                    return Err(Some("Corrida encerrada"));
                }
                *left -= h.clock.step(g, dt).unwrap_or(0);
                if *left > 0 {
                    // Segurado de novo a cada quadro, sem congelar.
                    if g.coords(h.car).is_some_and(|at| distance(at, h.start.at) > 0.6) {
                        put(g, h.car, &h.start, self.angles);
                    }
                    push(g, h.car, [0.0; 3]);
                    g.run(id::SET_SPIN, &[h.car[0], h.car[1], 0, 0]);
                    return Ok(());
                }
                h.phase = Phase::Run;
                Ok(())
            }
            Phase::Run => {
                let gone = h.clock.step(g, dt);
                h.fair &= !foul && !busy && gone.is_some();
                let gone = gone.unwrap_or(0);
                if gone == 0 && h.now > 0 {
                    return Ok(());
                }
                h.now += gone;
                let Some(s) = read(g, h.car, &mut self.angles) else { return Err(Some("Corrida encerrada")) };
                let (speed, secs) = (distance(s.vel, [0.0; 3]), gone as f32 / 1000.0);
                // Andou mais do que a velocidade explica, ou ganhou velocidade de uma vez: não foi o motor.
                let moved = distance(s.at, h.at);
                h.fair &= moved <= h.speed.max(speed) * secs * 2.0 + 3.0 && speed - h.speed <= 60.0 * secs + 2.0;
                (h.at, h.speed) = (s.at, speed);
                if !self.tape.feed(h.now, &s) {
                    return Err(Some("Corrida encerrada: passou de 6 minutos"));
                }

                if let Some(b) = best {
                    let last = b.tape.samples().len();
                    let mut hit = b.tape.passed(s.at, h.cursor.saturating_sub(10), h.cursor + 30);
                    if hit.is_none_or(|p| p.1 > LOST_ROAD) {
                        hit = b.tape.passed(s.at, h.cursor, last);
                    }
                    if let Some((time, far, i)) = hit
                        && far <= LOST_ROAD
                    {
                        (h.cursor, h.delta) = (i, Some(h.now - time));
                    }
                    match b.tape.at(h.now).filter(|_| h.now <= b.tape.length()) {
                        Some(ghost) => {
                            h.beside = distance(ghost.at, s.at) < CLOSE[usize::from(h.beside)];
                            if h.beside { copies.hide(g, LANE) } else { copies.pose(g, LANE, &ghost, self.angles) }
                        }
                        None => copies.hide(g, LANE),
                    }
                }

                h.left = distance(s.at, h.finish.at);
                h.armed |= h.left > AWAY;
                if !h.armed {
                    return Ok(());
                }
                if h.left <= GATE && h.near.is_none_or(|n| h.left < n.1) {
                    h.near = Some((h.now, h.left));
                }
                let Some((ms, least)) = h.near else { return Ok(()) };
                // Passou do ponto mais perto, ou parou em cima dele.
                if h.left <= least + 0.5 && speed > 0.5 {
                    return Ok(());
                }
                let (space, model, fair) = (h.space, h.model, h.fair);
                self.finish(space, model, ms, fair);
                Err(None)
            }
        }
    }

    fn finish(&mut self, space: usize, model: u64, ms: i32, fair: bool) {
        let Some(t) = self.tracks.get(space) else { return };
        let (name, old) = (t.name, t.best.as_ref().map(|b| b.ms));
        let result = match old {
            _ if !fair => Outcome::Helped,
            None => Outcome::First,
            Some(old) if ms < old => Outcome::Record,
            Some(_) => Outcome::Slower,
        };
        if matches!(result, Outcome::First | Outcome::Record) {
            self.tracks.beat(space, Best { ms, model, tape: self.tape.trimmed() });
        }
        self.card = Some((Card { name, ms, diff: old.map(|o| ms - o), result, show: 0 }, 0.0));
    }

    /// O carro da corrida, para ninguém mais mexer nele.
    pub fn car(&self) -> Entity {
        self.heat.as_ref().map_or(NONE, |h| h.car)
    }
}

