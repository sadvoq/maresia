//! "Perseguição viva": o tempo fecha a cada estrela e abre quando a polícia desiste. O clima anda um
//! degrau por vez, sempre para um vizinho parecido, e a noite chega com o relógio correndo.

use crate::ceu::{self, Sky};
use crate::game::{Entity, Game, f, id, joaat};

/// Do céu limpo ao pior: cada troca muda pouco.
const LADDER: [&str; 8] =
    ["am_clear", "am_scattered_clouds", "am_clouds", "am_overcast", "am_drizzle", "am_rain", "am_thunder_storm", "am_hurricane"];
/// Até que degrau cada número de estrelas leva.
const REACH: [usize; 7] = [0, 1, 3, 5, 5, 6, 7];
/// A força do vento em cada número de estrelas.
const WINDS: [f32; 7] = [-1.0, -1.0, 6.0, 8.0, 9.0, 11.0, 14.0];
/// Segundos entre uma troca de clima e outra.
pub const PAUSE: f32 = 8.0;
/// A polícia precisa sumir por este tempo para a perseguição acabar.
const CALM: f32 = 5.0;
/// Quanto dura o céu limpo no fim, antes de tudo voltar.
const REST: f32 = 40.0;
/// Minutos do jogo por passo do relógio, e o tempo entre os passos.
const RUN: u32 = 3;
const TICK: f32 = 0.1;
const NIGHT: u32 = 21 * 60 + 30;
const DAWN: u32 = 6 * 60 + 30;
const DAY: u32 = 24 * 60;

struct Chase {
    sky: Sky,
    minutes: Option<u32>,
    /// O maior número de estrelas até aqui.
    top: usize,
    rung: usize,
    /// O clima e a hora ainda são nossos: a pessoa não mexeu neles.
    weather: bool,
    clock: bool,
    moved: bool,
    night: bool,
    windy: bool,
    since: f32,
    calm: f32,
    /// A polícia desistiu; há quanto tempo o céu já abriu.
    over: bool,
    rest: f32,
    flash: f32,
}

#[derive(Default)]
pub struct Alive {
    now: Option<Chase>,
    time: f32,
    step: f32,
    seed: u32,
    /// Carregou no meio: devolve quando o jogador voltar.
    broken: bool,
}

/// O que a pessoa escolheu segurar.
#[derive(Clone, Copy)]
pub struct Held {
    pub weather: bool,
    pub clock: bool,
    pub wind: bool,
}

impl Alive {
    /// A pessoa mudou o clima ou a hora no menu: vale o que ela escolheu.
    pub fn yield_weather(&mut self) {
        if let Some(c) = &mut self.now {
            c.weather = false;
        }
    }

    pub fn yield_clock(&mut self) {
        if let Some(c) = &mut self.now {
            c.clock = false;
        }
    }

    pub fn lost(&mut self) {
        self.broken = self.now.is_some();
    }

    /// Devolve tudo agora. Depois de um carregamento a hora é a do jogo.
    pub fn stop(&mut self, g: &Game, clock: bool) {
        self.broken = false;
        let Some(c) = self.now.take() else { return };
        if c.windy {
            g.run(id::WIND, &[f(-1.0)]);
        }
        if c.weather && c.rung != usize::MAX {
            ceu::give_back(g, c.sky);
        }
        if let Some(m) = c.minutes.filter(|_| clock && c.clock && c.moved) {
            ceu::set_minutes(g, m);
        }
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, on: bool, held: Held, picked: Option<u32>) -> Option<&'static str> {
        if !on && self.now.is_none() {
            return None;
        }
        if !on || self.broken {
            let clock = !self.broken;
            self.stop(g, clock);
            return None;
        }
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        self.step += dt;
        if let Some(c) = &mut self.now {
            c.since += dt;
            c.flash -= dt;
            if c.over && (c.rung <= 1 || c.rung == usize::MAX || !c.weather) {
                c.rest += dt;
            }
            if self.step >= TICK && c.clock && !held.clock {
                self.step = 0.0;
                run_clock(g, c);
            }
        }
        // As estrelas mudam devagar: duas leituras por segundo bastam.
        if self.time < 0.5 {
            return None;
        }
        let gone = std::mem::take(&mut self.time);
        let stars = g.0.call(id::WANTED, &me).map_or(0, |r| r[0] as usize).min(6);
        let Some(c) = &mut self.now else {
            // Missão e cena têm o próprio clima e a própria hora.
            if stars >= 2 && ceu::playing(g).is_none() {
                self.now = Some(Chase {
                    sky: ceu::read(g, picked), minutes: ceu::minutes(g), top: stars, rung: usize::MAX, weather: true,
                    clock: true, moved: false, night: false, windy: false, since: PAUSE, calm: 0.0, over: false, rest: 0.0, flash: 6.0,
                });
            }
            return None;
        };
        if ceu::playing(g).is_some() {
            self.stop(g, true);
            return None;
        }
        if stars > 0 {
            // De novo atrás de você: o tempo fecha outra vez.
            if std::mem::take(&mut c.over) {
                (c.top, c.rest) = (stars, 0.0);
            }
            (c.top, c.calm) = (c.top.max(stars), 0.0);
        } else if !c.over {
            c.calm += gone;
            c.over = c.calm >= CALM;
        }
        if held.wind {
            c.windy = false;
        } else {
            let wind = if c.over { -1.0 } else { WINDS[c.top] };
            if wind >= 0.0 || c.windy {
                g.run(id::WIND, &[f(wind)]);
                c.windy = wind >= 0.0;
            }
        }
        // Com o clima travado, espera: ao soltar, continua de onde parou.
        if c.weather && !held.weather && c.since >= PAUSE {
            let goal = if c.over { 0 } else { REACH[c.top] };
            let next = match c.rung {
                usize::MAX => match LADDER.iter().position(|n| joaat(n) == c.sky.hash) {
                    Some(r) => (r < goal).then_some(r + 1),
                    None => (goal > 0).then_some(goal.min(2)),
                },
                r if r < goal => Some(r + 1),
                r if r > goal => Some(r - 1),
                _ => None,
            };
            if let Some(next) = next {
                (c.rung, c.since) = (next, 0.0);
                ceu::named(g, LADDER[next]);
            }
        }
        if !c.over && c.top >= 5 && c.flash <= 0.0 {
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            c.flash = 7.0 + (self.seed >> 24) as f32 / 255.0 * 9.0;
            g.run(id::LIGHTNING, &[]);
        }
        let settled = !c.weather || c.rung <= 1 || c.rung == usize::MAX;
        let home = !c.clock || !c.moved || held.clock || c.minutes.is_none_or(|m| ceu::minutes(g).is_some_and(|n| near(n, m)));
        if c.over && settled && (c.rest >= REST || c.rung == usize::MAX || !c.weather) && home {
            c.moved = false;
            self.stop(g, true);
            return Some("Despistou: o tempo abriu");
        }
        None
    }
}

fn near(now: u32, to: u32) -> bool {
    (now + DAY - to) % DAY < 30
}

/// Um passo do relógio, sempre para a frente: até a noite, até o amanhecer e, no fim, até a hora de antes.
fn run_clock(g: &Game, c: &mut Chase) {
    let goal = if !c.over {
        if c.top < 4 || c.night {
            return;
        }
        NIGHT
    } else if c.night {
        DAWN
    } else if c.moved && c.rest >= REST {
        match c.minutes {
            Some(m) => m,
            None => return,
        }
    } else {
        return;
    };
    let Some(now) = ceu::minutes(g) else { return };
    let dark = now >= NIGHT || now < 5 * 60;
    if !c.over && dark || near(now, goal) {
        c.night = !c.over;
        return;
    }
    c.moved = true;
    ceu::set_minutes(g, (now + RUN.min((goal + DAY - now) % DAY)) % DAY);
}
