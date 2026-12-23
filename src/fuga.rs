//! Fuga com nota: começa quando você ganha estrelas, mede a perseguição e, quando a polícia desiste,
//! dá uma nota de D a S. O tempo é o do relógio do jogo. Ser preso, morrer, carregar ou tirar as
//! estrelas pelo menu cancela; qualquer ajuda deixa a nota fora do recorde.

use std::path::PathBuf;

use crate::game::{Entity, Game, NONE, distance, id};
use crate::menu::{CHOICES, Choice, TOGGLES, Toggle};
use crate::viaturas::{Radar, crashed};

const KMH: f32 = 3.6;
/// Sem estrelas por este tempo, com você solto e de pé: escapou. Ser preso também zera as estrelas.
const QUIET: f32 = 4.0;
/// Uma fuga mais curta que isto não rende cartão.
const SHORTEST: f32 = 8.0;
const COPS: usize = 32;
/// Uma viatura a menos que isto chegou perto.
const CLOSE: f32 = 35.0;
/// Uma pancada só não conta duas vezes.
const SAME_HIT: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade { D, C, B, A, S }

impl Grade {
    pub const fn of(points: u32) -> Self {
        match points {
            80.. => Self::S,
            64.. => Self::A,
            47.. => Self::B,
            28.. => Self::C,
            _ => Self::D,
        }
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::D => "D",
            Self::C => "C",
            Self::B => "B",
            Self::A => "A",
            Self::S => "S",
        }
    }
}

/// Os números de uma fuga: segundos, metros e metros por segundo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub time: f32,
    pub far: f32,
    pub top: f32,
    pub hits: u32,
    pub cops: u32,
    pub stars: u32,
}

impl Tally {
    /// De 0 a 100. As estrelas valem mais da metade: fugir de uma, por mais bonito que seja, não dá A.
    pub fn points(&self) -> u32 {
        let part = |v: f32, full: f32, worth: f32| (v / full).clamp(0.0, 1.0) * worth;
        let good = self.stars.min(6) as f32 * 9.0
            + part(self.time, 180.0, 15.0)
            + part(self.far, 5000.0, 12.0)
            + part(self.top * KMH, 200.0, 9.0)
            + part(self.cops as f32, 8.0, 10.0);
        (good - (self.hits as f32 * 2.0).min(20.0)).clamp(0.0, 100.0).round() as u32
    }
}

/// O que o cartão mostra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub tally: Tally,
    pub points: u32,
    /// O recorde de antes desta fuga.
    pub best: Option<u32>,
    pub record: bool,
    /// Sem ajuda.
    pub fair: bool,
}

impl Card {
    pub fn grade(&self) -> Grade {
        Grade::of(self.points)
    }
}

struct Run {
    me: Entity,
    who: Entity,
    tally: Tally,
    seen: [Entity; COPS],
    fair: bool,
    at: Option<[f32; 3]>,
    speed: f32,
    since_hit: f32,
    quiet: f32,
}

#[derive(Default)]
pub struct Getaway {
    best: Option<Tally>,
    file: Option<PathBuf>,
    run: Option<Box<Run>>,
    clock: Option<i32>,
    /// Cancelada: só volta a medir depois que as estrelas zerarem.
    void: bool,
    card: Option<Card>,
}

pub fn minutes(time: f32) -> String {
    let t = time.max(0.0).round() as u32;
    if t < 60 { format!("{t} s") } else { format!("{} min {:02} s", t / 60, t % 60) }
}

/// Alguma opção do mod está ajudando na fuga. O que for novo conta como ajuda até alguém dizer que não.
pub fn helped(on: &[bool; TOGGLES], choices: &[usize; CHOICES]) -> bool {
    let plain = |t: &Toggle| {
        t.is_taste() || matches!(t, Toggle::FreezeClock | Toggle::HoldWeather | Toggle::FarDark | Toggle::Breathe | Toggle::FullWallet | Toggle::Replay | Toggle::LiveChase)
    };
    let calm = |c: &Choice| {
        c.is_taste() || matches!(c, Choice::Wind | Choice::ClockSpeed | Choice::Sea | Choice::CamTime | Choice::Director)
    };
    Toggle::ALL.iter().any(|t| on[*t as usize] && !plain(t)) || Choice::ALL.iter().any(|c| choices[*c as usize] != 0 && !calm(c))
}

impl Getaway {
    pub fn open(&mut self, file: PathBuf) {
        if let Some(text) = crate::data::read_text(&file) {
            let get = |key: &str| {
                let value = text.lines().filter_map(|l| l.split_once('=')).find(|l| l.0.trim() == key)?.1;
                value.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0)
            };
            let read = || {
                Some(Tally {
                    time: get("tempo")?,
                    far: get("distancia")?,
                    top: get("velocidade")?,
                    hits: get("batidas")? as u32,
                    cops: get("viaturas")? as u32,
                    stars: get("estrelas")? as u32,
                })
            };
            self.best = read().filter(|t| t.time > 0.0 && (1..=6).contains(&t.stars));
        }
        self.file = Some(file);
    }

    pub fn best(&self) -> Option<Tally> {
        self.best
    }

    /// O cartão que acabou de sair, uma vez.
    pub fn take_card(&mut self) -> Option<Card> {
        self.card.take()
    }

    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    fn save(&self, g: &Game) {
        let Some(file) = &self.file else { return };
        let text = self.best.map_or_else(String::new, |t| {
            format!(
                "tempo = {:.1}\ndistancia = {:.0}\nvelocidade = {:.1}\nbatidas = {}\nviaturas = {}\nestrelas = {}\n",
                t.time, t.far, t.top, t.hits, t.cops, t.stars
            )
        });
        let part = file.with_extension("novo");
        if let Err(e) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file)) {
            g.0.log(&format!("melhor fuga só até fechar o jogo: {e}"));
        }
    }

    pub fn clear(&mut self, g: &Game) {
        self.best = None;
        self.save(g);
    }

    pub fn tell(&self) -> String {
        self.best.map_or_else(|| "Ainda sem nenhuma fuga com nota".into(), |t| {
            let points = t.points();
            format!("Melhor fuga: {}, {points} pontos, em {}", Grade::of(points).name(), minutes(t.time))
        })
    }

    /// As estrelas saíram, ou vão sair, pelo menu.
    pub fn cancel(&mut self) {
        self.void |= self.run.take().is_some();
    }

    /// Carregou no meio: preso, morto ou outro save.
    pub fn lost(&mut self) {
        (self.run, self.clock, self.void) = (None, None, false);
    }

    /// Segundos do jogo desde o último quadro; nenhum na pausa.
    fn step(&mut self, g: &Game, dt: f32) -> Option<f32> {
        let Some([now, _]) = g.0.call(id::GAME_TIMER, &[]) else { return Some(dt).filter(|d| *d > 0.0 && *d < 0.25) };
        let now = now as u32 as i32;
        let gone = now.wrapping_sub(self.clock.replace(now)?);
        (1..=250).contains(&gone).then_some(gone as f32 / 1000.0)
    }

    /// `helped`: alguma ajuda neste quadro; `never`: as estrelas estão presas em zero por uma opção.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, on: bool, radar: &Radar, helped: bool, never: bool) {
        if !on || never {
            if on {
                self.cancel();
            } else {
                self.lost();
            }
            return;
        }
        if radar.stars == 0 && self.run.is_none() {
            (self.void, self.clock) = (false, None);
            return;
        }
        if self.void {
            return;
        }
        let Some(dt) = self.step(g, dt) else { return };
        let run = self.run.get_or_insert_with(|| {
            Box::new(Run {
                me, who: NONE, tally: Tally::default(), seen: [NONE; COPS], fair: true, at: None, speed: 0.0, since_hit: SAME_HIT, quiet: 0.0,
            })
        });
        let caught = run.me != me || g.is(id::DEAD, me) || g.yes(id::ARRESTED, &[me[0], me[1], 1]);
        if caught {
            return self.cancel();
        }
        run.fair &= !helped;
        run.measure(g, me, dt, radar);
        if radar.stars > 0 {
            // Achado de novo antes de escapar: a mesma fuga, e a espera também conta.
            run.tally.time += std::mem::take(&mut run.quiet) + dt;
            return;
        }
        run.quiet += dt;
        if run.quiet >= QUIET
            && let Some(run) = self.run.take()
        {
            self.finish(g, &run);
        }
    }

    fn finish(&mut self, g: &Game, run: &Run) {
        let tally = run.tally;
        if tally.time < SHORTEST {
            return;
        }
        let (points, best) = (tally.points(), self.best.map(|b| b.points()));
        let record = run.fair && best.is_none_or(|b| points > b);
        if record {
            self.best = Some(tally);
            self.save(g);
        }
        self.card = Some(Card { tally, points, best, record, fair: run.fair });
    }
}

impl Run {
    fn measure(&mut self, g: &Game, me: Entity, dt: f32, radar: &Radar) {
        self.tally.stars = self.tally.stars.max(radar.stars);
        for p in radar.near().filter(|p| p.far < CLOSE) {
            let new = !self.seen.contains(&p.car);
            if new && let Some(slot) = self.seen.iter_mut().find(|s| **s == NONE) {
                *slot = p.car;
                self.tally.cops += 1;
            }
        }
        let car = g.vehicle(me);
        let who = if car == NONE { me } else { car };
        let same = std::mem::replace(&mut self.who, who) == who;
        let (Some(at), Some(speed)) = (g.coords(who), g.float(id::SPEED, &who)) else { return };
        let was = std::mem::replace(&mut self.speed, speed);
        self.since_hit += dt;
        if let Some(old) = self.at.replace(at) {
            let far = distance(old, at);
            if far > was.max(speed) * dt * 2.0 + 6.0 {
                // Um salto no mapa: foi teleporte.
                self.fair &= !same;
            } else if self.quiet <= 0.0 {
                self.tally.far += far;
            }
        }
        if !same || self.quiet > 0.0 {
            return;
        }
        self.tally.top = self.tally.top.max(speed.min(200.0));
        if car != NONE && self.since_hit >= SAME_HIT && crashed(was, speed, dt) {
            self.tally.hits += 1;
            self.since_hit = 0.0;
        }
    }
}
