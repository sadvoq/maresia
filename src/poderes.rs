//! Poderes: soco que arremessa, telecinese, tiros especiais e pouso explosivo. As funções e as forças
//! são as de `sandbox.cpp`, `carry.cpp` e `punch_rules.h` do Kerosene (MIT), que as provou no jogo.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use pengvin_mod::vehicles::VEHICLES;

use crate::game::{Entity, Game, NONE, Out, distance, f, id, vector};
use crate::menu::{TOGGLES, Toggle};
use crate::task::{ITEM, State, Task};

const REACH: f32 = 80.0;
const HOLD: f32 = 8.0;
const THROW: f32 = 60.0;
const PUNCH: f32 = 30.0;
const FLOAT_TIME: f32 = 6.0;
const FLOATERS: usize = 6;
/// Carros atirados que ficam no mundo; o mais velho some.
const CARS: usize = 6;
const LOADED: usize = 2;
const SHOT_SPEED: f32 = 100.0;
/// Carros comuns, que o jogo quase sempre já tem na memória.
const MODELS: [&str; 3] = ["emperor", "dominatorbuggy", "mesa"];

/// O controle fala com o motor: LT segurado e RB apertado com a telecinese ligada.
#[derive(Default)]
pub struct Grip {
    pub on: AtomicBool,
    aiming: AtomicBool,
    pressed: AtomicU32,
}

impl Grip {
    /// Verdadeiro se RB é da telecinese agora e o jogo não deve ver.
    pub fn pad(&self, aim: bool, rb: bool, was: bool) -> bool {
        let mine = aim && self.on.load(Ordering::Relaxed);
        self.aiming.store(mine, Ordering::Relaxed);
        if mine && rb && !was {
            self.pressed.fetch_add(1, Ordering::Relaxed);
        }
        mine
    }
}

struct Held {
    e: Entity,
    far: f32,
    /// Pego pelo controle: soltar LT solta.
    pad: bool,
    nudge: f32,
}

/// Velocidade mantida por um instante, para o jogo não frear na hora.
struct Fling {
    e: Entity,
    v: [f32; 3],
    left: f32,
}

struct Floater {
    e: Entity,
    age: f32,
}

#[derive(Default)]
pub struct Powers {
    held: Option<Held>,
    flung: Vec<Fling>,
    floaters: Vec<Floater>,
    foe: Entity,
    rest: f32,
    since_shot: f32,
    top: Option<f32>,
    loaded: Vec<Entity>,
    fired: VecDeque<Entity>,
    make: Option<(u64, Option<Task>, f32)>,
    model: usize,
    /// Voltou de um carregamento: solta o que ficou no ar.
    back: bool,
}

/// De onde a câmera olha e para onde.
pub type Sight = ([f32; 3], [f32; 3]);

pub fn along(sight: Sight, far: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| sight.0[i] + sight.1[i] * far)
}

/// O que está no caminho: o ponto e a entidade, se for uma.
pub fn ray(g: &Game, me: Entity, from: [f32; 3], to: [f32; 3]) -> Option<([f32; 3], Entity)> {
    let (from, to) = (vector(from), vector(to));
    let [ray, _] = g.0.call(id::RAY, &[from[0], from[1], to[0], to[1], u64::from(u32::MAX), me[0], me[1], 7])?;
    let (mut hit, mut end, mut normal, mut e) = (Out::new(), Out::new(), Out::new(), Out::new());
    let state = g.0.call(id::RAY_RESULT, &[ray & 0xFFFF_FFFF, hit.ptr(), end.ptr(), normal.ptr(), e.ptr(), 0])?;
    if state[0] as u32 != 2 || hit.0[0] & 0xFF == 0 {
        return None;
    }
    let word = |w: u64| f32::from_bits(w as u32);
    let at = [word(end.0[0]), word(end.0[0] >> 32), word(end.0[1])];
    at.iter().all(|c| c.is_finite()).then_some((at, [e.0[0], e.0[1]]))
}

fn gravity(g: &Game, e: Entity, on: bool) {
    let native = if g.is(id::IS_VEHICLE, e) { id::CAR_GRAVITY } else { id::HAS_GRAVITY };
    g.on(native, e, &[u64::from(on)]);
}

fn wake(g: &Game, e: Entity) {
    if g.is(id::IS_PED, e) {
        g.on(id::CAN_RAGDOLL, e, &[1]);
    }
    g.on(id::FREEZE, e, &[0]);
    g.on(id::DYNAMIC, e, &[1]);
}

impl Powers {
    /// Carregando: o mundo antigo quase sempre se foi. O que ainda existir na volta é solto ou apagado.
    pub fn lost(&mut self) {
        let was = std::mem::take(self);
        let make = was.make.filter(|m| m.1.as_ref().is_some_and(Task::holding));
        let (held, floaters, loaded, fired) = (was.held, was.floaters, was.loaded, was.fired);
        *self = Self { make, held, floaters, loaded, fired, back: true, ..Self::default() };
    }

    fn settle(&mut self, g: &Game) {
        self.drop_it(g);
        for x in self.floaters.drain(..).filter(|x| g.exists(x.e)) {
            gravity(g, x.e, true);
        }
        self.loaded.retain(|&e| g.exists(e));
        self.fired.retain(|&e| g.exists(e));
    }

    /// Na mão, flutuando ou recém-jogado: por enquanto só os poderes movem.
    pub fn holds(&self, e: Entity) -> bool {
        self.held.as_ref().is_some_and(|h| h.e == e)
            || self.floaters.iter().any(|x| x.e == e)
            || self.flung.iter().any(|x| x.e == e)
    }

    /// Carro escondido, esperando o tiro.
    pub fn hides(&self, e: Entity) -> bool {
        self.loaded.contains(&e)
    }

    fn fling(&mut self, e: Entity, v: [f32; 3], left: f32) {
        self.flung.retain(|x| x.e != e);
        self.flung.push(Fling { e, v, left });
    }

    pub fn drop_it(&mut self, g: &Game) -> bool {
        let Some(h) = self.held.take() else { return false };
        if g.exists(h.e) {
            gravity(g, h.e, true);
        }
        true
    }

    /// Um botão só: pega o que está na mira; com algo na mão, joga.
    pub fn grab(&mut self, g: &Game, me: Entity, sight: Option<Sight>, pad: bool, mine: impl Fn(Entity) -> bool) -> &'static str {
        let Some(sight) = sight else { return "A câmera não respondeu" };
        if let Some(h) = self.held.take() {
            if !g.exists(h.e) {
                return "Já sumiu";
            }
            gravity(g, h.e, true);
            self.fling(h.e, sight.1.map(|c| c * THROW), 0.3);
            return "Jogado!";
        }
        let Some((_, mut e)) = ray(g, me, sight.0, along(sight, REACH)) else { return "Nada na mira" };
        if g.is(id::IS_PED, e) && g.exists(g.vehicle(e)) {
            e = g.vehicle(e);
        }
        if e == NONE || e == me || e == g.vehicle(me) || mine(e) || !g.exists(e) || !(g.is(id::IS_PED, e) || g.is(id::IS_VEHICLE, e)) {
            return "Só pessoas e carros";
        }
        wake(g, e);
        gravity(g, e, false);
        self.floaters.retain(|x| x.e != e);
        self.flung.retain(|x| x.e != e);
        let back = g.coords(me).map_or(0.0, |at| distance(at, sight.0));
        self.held = Some(Held { e, far: HOLD + back, pad, nudge: 0.0 });
        "Peguei! De novo para jogar"
    }

    /// Um tiro acertou algo.
    pub fn hit(&mut self, g: &Game, me: Entity, at: [f32; 3], e: Entity, on: &[bool; TOGGLES]) {
        let Some(here) = g.coords(me) else { return };
        let far = distance(at, here);
        if on[Toggle::Incendiary as usize] && far > 4.0 {
            let v = vector(at);
            g.run(id::SCRIPT_FIRE, &[v[0], v[1], f(25.0), 0, f(1.0), 0]);
        }
        if on[Toggle::GravityGun as usize] && e != NONE && e != g.vehicle(me) && self.held.as_ref().is_none_or(|h| h.e != e) {
            if self.floaters.len() >= FLOATERS {
                let old = self.floaters.remove(0);
                if g.exists(old.e) {
                    gravity(g, old.e, true);
                }
            }
            if self.floaters.iter().all(|x| x.e != e) {
                wake(g, e);
                gravity(g, e, false);
                self.floaters.push(Floater { e, age: 0.0 });
            }
        }
        if on[Toggle::TeleShot as usize] && far > 3.0 && far < 150.0 && g.vehicle(me) == NONE {
            // A altura de antes não conta para o pouso.
            self.top = None;
            g.place(me, [at[0], at[1], at[2] + 1.0]);
        }
    }

    pub fn shot(&mut self) {
        self.since_shot = 0.0;
    }

    /// Sai um carro do pente, na frente da câmera.
    pub fn fire_car(&mut self, g: &Game, sight: Sight) {
        self.loaded.retain(|&e| g.exists(e));
        let Some(car) = self.loaded.pop() else { return };
        let (d, at) = (sight.1, vector(along(sight, 9.0)));
        let turn = vector([d[2].asin().to_degrees(), 0.0, (-d[0]).atan2(d[1]).to_degrees()]);
        g.on(id::PLACE, car, &[at[0], at[1], 0, 0, 0, 0]);
        g.on(id::SET_ROTATION, car, &[turn[0], turn[1], 2, 1]);
        g.on(id::COLLISION, car, &[1, 1, 0]);
        g.on(id::VISIBLE, car, &[1]);
        g.protect(car, false);
        g.on(id::FREEZE, car, &[0]);
        g.on(id::DYNAMIC, car, &[1]);
        self.fling(car, d.map(|c| c * SHOT_SPEED), 0.3);
        self.fired.push_back(car);
        while self.fired.len() > CARS {
            let old = self.fired.pop_front().unwrap_or(NONE);
            if old != g.vehicle(g.player()) {
                g.delete(old);
            }
        }
    }

    /// Em toda chamada da thread de script: criar um carro depende do programa do momento.
    pub fn load_tick(&mut self, g: &Game, me: Entity, on: bool) {
        let Some((key, task, waited)) = self.make.as_mut() else {
            if on && self.loaded.len() < LOADED {
                let name = MODELS[self.model % MODELS.len()];
                self.model += 1;
                self.make = VEHICLES.iter().find(|v| v.model == name).map(|v| (v.key, None, 0.0));
            }
            return;
        };
        let key = *key;
        if key == 0 {
            if *waited > 8.0 {
                self.make = None;
            }
            return;
        }
        let Some(task) = task else {
            g.run(id::LOAD_MODEL, &[key, 0]);
            if g.yes(id::MODEL_LOADED, &[key]) && let Some([x, y, z]) = g.coords(me) {
                // Nasce escondido, bem embaixo de você.
                let at = vector([x, y, z - 25.0]);
                let args = vec![key, 0, 0, 0xFFFF_FFFF_0000_0000, at[0], at[1], 0, 0x10100, 0, 0, 0xBF80_0000_0000_0000, 0, 0];
                self.make = Some((key, Some(Task::new(ITEM, id::CREATE_CAR, args)), 0.0));
            } else if *waited > 8.0 || !on {
                self.make = None;
            }
            return;
        };
        let made = match task.tick(g) {
            State::Waiting => return,
            State::Done(e) if g.exists(e) => e,
            State::Done(_) => NONE,
            State::Failed(why) => {
                g.0.log(&format!("carro para atirar: {why}"));
                NONE
            }
        };
        g.run(id::FREE_MODEL, &[key]);
        if made == NONE {
            // Espera antes de insistir.
            self.rest_cars();
            return;
        }
        self.make = None;
        g.on(id::KEEP, made, &[1, 1]);
        g.on(id::FREEZE, made, &[1]);
        g.on(id::VISIBLE, made, &[0]);
        g.on(id::COLLISION, made, &[0, 0, 0]);
        g.protect(made, true);
        self.loaded.push(made);
        if !on {
            self.clear_cars(g);
        }
    }

    fn rest_cars(&mut self) {
        // Um modelo que não existe só ocupa a vez por alguns segundos.
        self.make = Some((0, None, 0.0));
    }

    fn clear_cars(&mut self, g: &Game) {
        let mine = g.vehicle(g.player());
        for car in self.loaded.drain(..).chain(self.fired.drain(..)).filter(|&c| c != mine) {
            g.delete(car);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        g: &Game,
        me: Entity,
        dt: f32,
        on: &[bool; TOGGLES],
        sight: Option<Sight>,
        grip: &Grip,
        mine: impl Fn(Entity) -> bool,
    ) -> Option<String> {
        let is = |t: Toggle| on[t as usize];
        self.since_shot += dt;
        if std::mem::take(&mut self.back) {
            self.settle(g);
        }
        if let Some(m) = self.make.as_mut() {
            m.2 += dt;
        }
        if !is(Toggle::CarGun) && !(self.loaded.is_empty() && self.fired.is_empty()) {
            self.clear_cars(g);
        }
        grip.on.store(is(Toggle::Telekinesis), Ordering::Relaxed);
        let pressed = grip.pressed.swap(0, Ordering::Relaxed) > 0;
        let mut said = None;
        if !is(Toggle::Telekinesis) {
            self.drop_it(g);
        } else if pressed {
            said = Some(self.grab(g, me, sight, true, &mine).to_owned());
        } else if self.held.as_ref().is_some_and(|h| h.pad) && !grip.aiming.load(Ordering::Relaxed) {
            self.drop_it(g);
        }
        // Quem entra no carro que estava no ar fica com ele.
        let ride = if self.held.is_some() || !self.floaters.is_empty() { g.vehicle(me) } else { NONE };
        if ride != NONE && self.held.as_ref().is_some_and(|h| h.e == ride) {
            self.drop_it(g);
        }
        self.carry(g, sight, dt);
        self.floaters.retain_mut(|x| {
            x.age += dt;
            if !g.exists(x.e) {
                return false;
            }
            if x.age > FLOAT_TIME || x.e == ride || !is(Toggle::GravityGun) {
                gravity(g, x.e, true);
                return false;
            }
            let v = g.vec(id::VELOCITY, &[x.e[0], x.e[1], 0]).unwrap_or([0.0; 3]);
            let v = if x.age < 1.5 { [v[0] * 0.9, v[1] * 0.9, 4.0] } else { v.map(|c| c * 0.08) };
            g.on(id::SET_VELOCITY, x.e, &vector(v));
            true
        });
        self.flung.retain_mut(|x| {
            x.left -= dt;
            if x.left <= 0.0 || !g.exists(x.e) {
                return false;
            }
            g.on(id::SET_VELOCITY, x.e, &vector(x.v));
            true
        });
        if is(Toggle::SuperPunch) {
            self.punch(g, me, dt, &mine);
        } else {
            self.foe = NONE;
        }
        said
    }

    fn carry(&mut self, g: &Game, sight: Option<Sight>, dt: f32) {
        let Some(h) = self.held.as_mut() else { return };
        let (Some(sight), Some(at)) = (sight, g.exists(h.e).then(|| g.coords(h.e)).flatten()) else {
            self.drop_it(g);
            return;
        };
        let to = along(sight, h.far);
        let v = [0, 1, 2].map(|i| (to[i] - at[i]) * 8.0);
        let len = distance(v, [0.0; 3]);
        let k = if len > 60.0 { 60.0 / len } else { 1.0 };
        h.nudge -= dt;
        if h.nudge <= 0.0 && g.is(id::IS_PED, h.e) && !g.is(id::RAGDOLL, h.e) {
            // Em pé, o jogo segura a pessoa no chão: um empurrão a derruba.
            g.push(h.e, [0.0, 0.0, 5.0]);
            h.nudge = 0.6;
        }
        g.on(id::SET_VELOCITY, h.e, &vector(v.map(|c| c * k)));
    }

    fn punch(&mut self, g: &Game, me: Entity, dt: f32, mine: impl Fn(Entity) -> bool) {
        self.rest -= dt;
        if self.since_shot < 0.5 || !g.is(id::ON_FOOT, me) || !g.is(id::IN_MELEE, me) {
            self.foe = NONE;
            return;
        }
        let foe = g.0.call(id::MELEE_TARGET, &me).unwrap_or(NONE);
        if foe == NONE || foe == me || mine(foe) || !g.exists(foe) {
            self.foe = NONE;
            return;
        }
        if foe != self.foe {
            // Só vale o golpe dado daqui para a frente.
            self.foe = foe;
            g.on(id::FORGET_HURT, foe, &[]);
            return;
        }
        if self.rest > 0.0 || !g.yes(id::HURT_BY, &[foe[0], foe[1], me[0], me[1], 1, 0]) {
            return;
        }
        g.on(id::FORGET_HURT, foe, &[]);
        let (Some(a), Some(b)) = (g.coords(me), g.coords(foe)) else { return };
        let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(0.1);
        let v = [(b[0] - a[0]) / len * PUNCH, (b[1] - a[1]) / len * PUNCH, PUNCH * 0.4];
        g.on(id::CAN_RAGDOLL, foe, &[1]);
        g.push(foe, [v[0], v[1], v[2]]);
        self.fling(foe, v, 0.2);
        self.rest = 0.2;
    }

    /// `safe`: a queda não machuca. A explosão cresce com a altura.
    pub fn landing(&mut self, g: &Game, me: Entity, on: bool, safe: bool) {
        if !on || !safe {
            self.top = None;
            return;
        }
        let Some([x, y, z]) = g.coords(me) else { return };
        if g.is(id::IN_AIR, me) {
            self.top = Some(self.top.map_or(z, |t| t.max(z)));
            return;
        }
        let Some(fall) = self.top.take().map(|t| t - z).filter(|h| *h >= 1.5) else { return };
        g.explode([x, y, z - 1.0], 0.5 + fall / 10.0, (0.5 + fall / 20.0).min(3.0));
        if fall >= 8.0 {
            let n = (3.0 + fall / 10.0).min(8.0) as u32;
            let r = 1.5 + 0.12 * fall;
            for i in 0..n {
                let (sin, cos) = (std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
                let (bx, by) = (x + cos * r, y + sin * r);
                if let Some(bz) = g.ground_z(bx, by, z + 1.5).filter(|bz| (z - 4.0..z + 1.5).contains(bz)) {
                    g.explode([bx, by, bz], (0.5 + fall / 10.0) * 0.6, 0.0);
                }
            }
        }
    }
}
