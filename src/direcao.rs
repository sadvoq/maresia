//! O jeito de o carro andar: derrapagem, freio, cruzeiro, turbo e pulo na buzina, andar sobre a
//! água e planar. Freio e pulo seguem `vehicles.cpp` do Kerosene (MIT),
//! conferidos no jogo. A derrapagem, a água e o planar são contas nossas com as mesmas funções.

use std::f32::consts::{PI, TAU};

use crate::game::{Entity, Game, NONE, Out, id, vector};
use crate::menu::{CHOICES, Choice, TOGGLES, Toggle};

const G: f32 = 9.81;
/// O freio de fábrica, em m/s por segundo.
const BRAKE: f32 = 8.0;
const BRAKES: [f32; 5] = [1.0, 2.0, 3.0, 5.0, 0.0];
pub const HOPS: [f32; 4] = [3.0, 6.0, 10.0, 1.0];
/// Os pneus não passam disto; mais que isso é batida, e batida não se desfaz.
const TYRE: f32 = 40.0;
const TURBO: f32 = 18.0;
const TURBO_MOST: f32 = 110.0;

/// Pedais, volante e buzina, do controle e do teclado.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub gas: f32,
    pub brake: f32,
    /// Direita é positivo.
    pub steer: f32,
    pub horn: bool,
}

struct Hop {
    car: Entity,
    want: f32,
    added: f32,
    time: f32,
    rose: bool,
}

#[derive(Default)]
pub struct Driving {
    car: Entity,
    ticks: u32,
    /// Você dirige, e é um carro ou moto.
    ok: bool,
    /// Velocidade e empurrão do quadro anterior.
    slide: Option<([f32; 3], [f32; 2])>,
    cruise: Option<f32>,
    cruising: bool,
    gas: bool,
    horn: bool,
    air: f32,
    hop: Option<Hop>,
    rest: f32,
}

/// Carro ou moto: nem barco, nem aeronave, nem reboque.
pub fn road(g: &Game, car: Entity) -> bool {
    use pengvin_mod::vehicles::{VEHICLES, VehicleCategory};
    let model = g.0.call(id::MODEL, &car).map_or(0, |r| r[0]);
    match VEHICLES.iter().find(|v| v.key == model) {
        Some(v) => !crate::portas::NOT_CARS.contains(&v.model) && !v.is_aircraft() && !v.is_boat() && v.category != VehicleCategory::TrailersTrains,
        None => !g.yes(id::MODEL_IS_BOAT, &[model]),
    }
}

/// Sem resposta do jogo, vale que é você.
pub fn at_wheel(g: &Game, me: Entity, car: Entity) -> bool {
    g.0.call(id::IN_SEAT, &[car[0], car[1], u64::from(u32::MAX)]).is_none_or(|p| p == me || p == NONE)
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// A altura da água aqui, se houver água embaixo e não chão.
fn water(g: &Game, at: [f32; 3]) -> Option<f32> {
    let mut out = Out::new();
    let v = vector([at[0], at[1], at[2] + 5.0]);
    let found = g.yes(id::WATER_Z, &[v[0], v[1], out.ptr()]);
    let z = f32::from_bits(out.0[0] as u32);
    let near = found && z.is_finite() && (z - 3.0..z + 1.4).contains(&at[2]);
    (near && g.ground_z(at[0], at[1], at[2] + 1.0).is_none_or(|ground| ground < z - 0.3)).then_some(z)
}

impl Driving {
    pub fn lost(&mut self) {
        *self = Self::default();
    }

    /// Um salto de `height` metros. `None`: no ar ou cedo demais.
    pub fn hop(&mut self, g: &Game, car: Entity, height: f32) -> Option<bool> {
        if self.rest > 0.0 || g.is(id::IN_AIR, car) {
            return None;
        }
        let want = (2.0 * G * height).sqrt();
        self.rest = 1.0;
        let ok = g.shove(car, [0.0, 0.0, want]);
        self.hop = ok.then_some(Hop { car, want, added: 0.0, time: 0.0, rose: false });
        Some(ok)
    }

    /// Devolve se o carro levou um empurrão que não veio do motor. `busy`: voo, teleporte ou piloto.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self, g: &Game, me: Entity, car: Entity, dt: f32, on: &[bool; TOGGLES], choices: &[usize; CHOICES], c: Controls,
        busy: bool,
    ) -> bool {
        let is = |t: Toggle| on[t as usize];
        let pick = |c: Choice| choices[c as usize];
        let dt = dt.clamp(0.0, 0.1);
        self.rest = (self.rest - dt).max(0.0);
        let mut pushed = self.hop_tick(g, car, dt, busy);
        let (drift, brake, horn) = (pick(Choice::Drift), pick(Choice::Brake), pick(Choice::Horn));
        let any = drift + brake + horn > 0 || is(Toggle::Cruise) || is(Toggle::WaterDrive) || is(Toggle::Glide);
        if !any || car == NONE || busy || dt <= 0.0 {
            (self.car, self.slide, self.cruise, self.cruising, self.air) = (NONE, None, None, false, 0.0);
            self.horn = c.horn;
            return pushed;
        }
        if self.car != car {
            let hop = self.hop.take();
            *self = Self { car, hop, rest: self.rest, horn: self.horn, ..Self::default() };
        }
        if self.ticks.is_multiple_of(15) {
            self.ok = at_wheel(g, me, car) && road(g, car);
        }
        self.ticks = self.ticks.wrapping_add(1);
        if !self.ok {
            return pushed;
        }
        let Some(v) = g.vec(id::VELOCITY, &[car[0], car[1], 0]) else { return pushed };
        let Some(h) = g.float(id::HEADING, &car) else { return pushed };
        let ahead = [-h.sin(), h.cos()];
        let forward = v[0] * ahead[0] + v[1] * ahead[1];
        let ground = v[0].hypot(v[1]);
        let air = g.is(id::IN_AIR, car);
        self.air = if air { self.air + dt } else { 0.0 };

        let held = std::mem::replace(&mut self.horn, c.horn);
        let pressed = c.horn && !held;
        if horn == 1 && pressed {
            pushed |= self.hop(g, car, HOPS[pick(Choice::HopHeight)]).is_some();
        }
        if horn == 2 && c.horn && forward < TURBO_MOST {
            pushed |= g.shove(car, [ahead[0] * TURBO * dt, ahead[1] * TURBO * dt, 0.0]);
        }

        let wet = if is(Toggle::WaterDrive) { g.coords(car).and_then(|at| Some((at, water(g, at)?))) } else { None };
        if let Some((at, z)) = wet {
            // Sem roda no chão, o motor não empurra: os pedais e o volante passam a valer aqui.
            let up = ((z + 0.55 - at[2]) * 6.0).clamp(-3.0, 6.0);
            let speed = forward + (c.gas - c.brake) * 14.0 * dt - forward * 0.25 * dt;
            hover(g, car, h, c.steer, 1.4, dt);
            let speed = speed.clamp(-10.0, 45.0);
            g.on(id::SET_VELOCITY, car, &vector([ahead[0] * speed, ahead[1] * speed, up]));
            self.slide = None;
            return true;
        }
        if is(Toggle::Glide) && self.air > 0.4 && self.hop.is_none() && v[2] < 0.0 {
            // Desce devagar e vira para onde o volante manda.
            hover(g, car, h, c.steer, 0.9, dt);
            let speed = (ground + (c.gas - c.brake) * 8.0 * dt).clamp(0.0, 60.0);
            let to = vector([ahead[0] * speed, ahead[1] * speed, v[2].max(-3.0)]);
            g.on(id::SET_VELOCITY, car, &to);
            self.slide = None;
            return true;
        }
        if air {
            self.slide = None;
            return pushed;
        }

        if drift > 0 {
            self.slip(g, car, v, dt, [0.35, 0.6, 0.85][drift - 1]);
        } else {
            self.slide = None;
        }

        if brake > 0 && c.brake > 0.25 && forward > 1.0 {
            let more = (BRAKES[brake] - 1.0) * BRAKE * dt;
            let keep = if BRAKES[brake] > 0.0 { (ground - more).max(0.0) / ground } else { 0.0 };
            g.on(id::SET_VELOCITY, car, &vector([v[0] * keep, v[1] * keep, v[2]]));
        }

        if !is(Toggle::Cruise) {
            (self.cruise, self.cruising) = (None, false);
        } else {
            // Vale a velocidade em que você soltou o acelerador; frear desliga até acelerar de novo.
            let gas = c.gas > 0.15;
            let begun = !std::mem::replace(&mut self.cruising, true);
            if c.brake > 0.1 || gas {
                self.cruise = None;
            } else if (self.gas || begun) && forward > 8.0 {
                self.cruise = Some(forward);
            }
            self.gas = gas;
            if let Some(target) = self.cruise {
                if forward < target * 0.6 {
                    // Bateu ou subiu demais: não insiste.
                    self.cruise = None;
                } else {
                    let k = (target - forward).clamp(-4.0 * dt, 6.0 * dt);
                    g.shove(car, [ahead[0] * k, ahead[1] * k, 0.0]);
                    pushed = true;
                }
            }
        }
        pushed
    }

    /// Devolve parte da força de lado dos pneus: a frente vira, e o carro segue reto por mais tempo.
    fn slip(&mut self, g: &Game, car: Entity, v: [f32; 3], dt: f32, share: f32) {
        let speed = v[0].hypot(v[1]);
        if speed < 6.0 {
            self.slide = None;
            return;
        }
        let mut back = [0.0; 2];
        if let Some((was, ours)) = self.slide {
            let len = was[0].hypot(was[1]).max(0.1);
            let dir = [was[0] / len, was[1] / len];
            let d = [v[0] - was[0] - ours[0], v[1] - was[1] - ours[1]];
            let side = d[0] * dir[1] - d[1] * dir[0];
            if side.abs() < TYRE * dt {
                back = [-side * dir[1] * share, side * dir[0] * share];
                g.shove(car, [back[0], back[1], 0.0]);
            }
        }
        self.slide = Some((v, back));
    }

    /// O carro nas molas não aceita o impulso todo: completa nos primeiros 0,25 s, no máximo metade.
    fn hop_tick(&mut self, g: &Game, car: Entity, dt: f32, busy: bool) -> bool {
        let Some(hop) = self.hop.as_mut() else { return false };
        hop.time += dt;
        if hop.car != car || busy || hop.time > 0.25 {
            self.hop = None;
            return true;
        }
        let Some(v) = g.vec(id::VELOCITY, &[car[0], car[1], 0]) else { return true };
        hop.rose |= v[2] > 0.2 * hop.want;
        let more = (hop.want - G * hop.time - v[2]).min(0.5 * hop.want - hop.added);
        if hop.rose && more > 0.25 {
            g.shove(car, [0.0, 0.0, more]);
            hop.added += more;
        }
        true
    }
}

/// Vira pelo volante e vai deixando o carro reto.
fn hover(g: &Game, car: Entity, heading: f32, steer: f32, rate: f32, dt: f32) {
    let tilt = g.vec(id::ROTATION, &[car[0], car[1], 2]).unwrap_or([0.0; 3]);
    let ease = 1.0 - (4.0 * dt).min(1.0);
    let turn = vector([tilt[0] * ease, tilt[1] * ease, wrap(heading - steer * rate * dt)]);
    g.on(id::SET_SPIN, car, &[0, 0]);
    g.on(id::SET_ROTATION, car, &[turn[0], turn[1], 2, 1]);
}

impl Game<'_> {
    /// Muda a velocidade do veículo em `by` m/s, no mundo, qualquer que seja o peso.
    pub fn shove(&self, car: Entity, by: [f32; 3]) -> bool {
        let v = vector(by);
        self.on(id::FORCE_CENTRE, car, &[1, v[0], v[1], 0, 0, 1, 0])
    }
}

/// Marcha, giro, vida e nitro para o painel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauges {
    /// -1 é a ré.
    pub gear: Option<i32>,
    /// Do motor parado (0) ao limite (1).
    pub rpm: Option<f32>,
    pub health: Option<f32>,
    /// Só quando o carro tem nitro; verdadeiro enquanto queima.
    pub nitro: Option<bool>,
}

const RESOLVE: u64 = 0x00D3_5050;
const TRAILER: u64 = 0x0057_5280;
const GEARBOX: u64 = 0x0505_6860;
const ENGINES: u64 = 0x0505_72A0;
/// Os primeiros bytes das três buscas de componente, iguais nas três.
const LOOKUP: [u8; 13] = [0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D, 0, 0, 4, 0, 0x75];

/// O caminho até o câmbio e o motor é o de `drivetrain_car.cpp` do Kerosene. Só lê.
fn engine(g: &Game, car: Entity) -> Option<(i32, f32)> {
    if g.0.build() != crate::game::BUILD {
        return None;
    }
    let base = g.0.image_base();
    for at in [TRAILER, GEARBOX, ENGINES] {
        let mut code = [0; LOOKUP.len()];
        if !g.0.read(base + at, &mut code) || code != LOOKUP {
            return None;
        }
    }
    let mut handle = Out::new();
    handle.0[..2].copy_from_slice(&car);
    let some = |p: u64| (p >= 0x1_0000 && p & 7 == 0).then_some(p);
    let vehicle = some(g.0.lookup(RESOLVE, &[handle.ptr()]))?;
    let ecs = u64::from(g.read_u32(vehicle + 0x9C).filter(|e| *e != 0)?);
    if g.0.lookup(TRAILER, &[ecs]) != 0 {
        return None;
    }
    let gears = some(g.0.lookup(GEARBOX, &[ecs]))? + 0x10;
    let motor = some(g.read_u64(some(g.0.lookup(ENGINES, &[ecs]))? + 0xF0)?)?;
    let int = |at| g.read_u32(at).map(|v| v as i32);
    let (count, first, reverse, now) = (int(gears + 0xD4)?, int(gears + 0xE8)?, int(gears + 0xE4)?, int(gears + 0xC4)?);
    if !(1..=16).contains(&count) || !(0..count).contains(&first) || !(-1..first).contains(&reverse) || !(0..count).contains(&now) {
        return None;
    }
    let turn = |at| g.read_u32(at).map(f32::from_bits).filter(|v| v.is_finite() && *v >= 0.0);
    let (rpm, limit) = (turn(motor + 0x34)?, turn(motor + 0x70)?);
    // Em radianos por segundo: de 1000 a 25000 rpm.
    if !(104.0..2619.0).contains(&limit) {
        return None;
    }
    Some((if now == reverse { -1 } else { now - first + 1 }, (rpm / limit).min(1.2)))
}

/// A vida do veículo de 0 a 1: a pior entre motor e lataria.
pub fn health(g: &Game, car: Entity) -> Option<f32> {
    // Esta versão responde de 0 a 1; uma que responda até 1000 também serve.
    let part = |native| g.float(native, &car).map(|h| if h > 1.5 { h / 1000.0 } else { h }.clamp(0.0, 1.0));
    [part(id::GET_ENGINE_HEALTH), part(id::GET_BODY_HEALTH)].into_iter().flatten().reduce(f32::min)
}

impl Gauges {
    pub fn read(&mut self, g: &Game, car: Entity, ticks: u32) {
        if car == NONE {
            *self = Self::default();
            return;
        }
        if ticks.is_multiple_of(2) {
            (self.gear, self.rpm) = engine(g, car).unzip();
        }
        if ticks.is_multiple_of(15) {
            self.health = health(g, car);
            self.nitro = g.is(id::HAS_NITRO, car).then(|| g.is(id::NITRO_ON, car));
        }
    }
}
