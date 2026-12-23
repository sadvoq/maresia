//! Bagunça que mexe com o que está em volta: tornado, chuva de carros, gente voando, ímã, explosão
//! em cadeia, carros leves, fogo e banco ejetor. As contas e os números são os de `sandbox.cpp` do
//! Kerosene (MIT), onde cada uma foi conferida no jogo. Nada aqui cria veículo ou pessoa.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use crate::game::{Entity, Game, NONE, distance, f, id, joaat, vector};
use crate::guards::Guards;
use crate::menu::{TOGGLES, Toggle};
use crate::poderes::Powers;

/// Metros em volta de você e segundos entre uma olhada e outra.
const REACH: f32 = 90.0;
const SCAN: f32 = 0.15;
const MOST_CAUGHT: usize = 40;
const MOST_FLYING: usize = 25;
const MOST_LIGHT: usize = 40;
const MOST_FUSES: usize = 12;
const MOST_FIRES: usize = 20;
const FIRE_LIFE: f32 = 8.0;
/// De quanto em quanto tempo alguém de pé leva outro empurrão para sair do chão.
const KICK: f32 = 0.6;
/// Braços e alturas do tornado: até uns 20 pontos de fumaça o rastro sai inteiro.
const ARMS: usize = 6;
const LEVELS: usize = 3;
const CORE: u64 = joaat("core") as u64;

struct Thing {
    e: Entity,
    at: [f32; 3],
    d: f32,
    ped: bool,
    /// Na mão ou no ar por um dos poderes: a bagunça não mexe.
    busy: bool,
}

struct Caught {
    e: Entity,
    ped: bool,
    kicked: f32,
}

struct Storm {
    foot: [f32; 3],
    to: [f32; 3],
    until: f32,
    caught: Vec<Caught>,
    /// Jogados para fora no alto: caem antes de poder voltar.
    flung: Vec<(Entity, f32)>,
    fx: Vec<u64>,
}

struct Floating {
    e: Entity,
    ground: f32,
    kicked: f32,
}

struct Falling {
    e: Entity,
    from: f32,
    until: f32,
}

struct Fire {
    at: [f32; 3],
    until: f32,
    fx: u64,
}

struct Eject {
    car: Entity,
    since: f32,
    /// Já pode encostar no carro de novo.
    clear: bool,
}

#[derive(Default)]
pub struct Mayhem {
    time: f32,
    next_scan: f32,
    seen: Vec<Thing>,
    storm: Option<Storm>,
    falling: Vec<Falling>,
    dropped: Vec<(Entity, f32)>,
    next_drop: f32,
    dry: bool,
    floating: Vec<Floating>,
    alive: Vec<Entity>,
    fuses: Vec<(Entity, f32)>,
    light: Vec<Entity>,
    path: VecDeque<([f32; 3], f32)>,
    fires: VecDeque<Fire>,
    lit: Vec<(Entity, f32)>,
    eject: Option<Eject>,
    /// Efeitos que ficaram para trás num carregamento.
    old_fx: Vec<u64>,
    random: u32,
}

/// Um efeito contínuo do jogo num ponto; zero quando não deu.
fn start_fx(g: &Game, name: &str, at: [f32; 3], scale: f32) -> u64 {
    if !g.yes(id::FX_READY, &[CORE]) {
        g.run(id::FX_LOAD, &[CORE]);
        return 0;
    }
    g.run(id::FX_USE, &[CORE]);
    let v = vector(at);
    let made = g.0.call(id::FX_AT, &[u64::from(joaat(name)), v[0], v[1], 0, 0, f(scale), 0, 0, 0, 0, 0]);
    made.map_or(0, |r| r[0] & 0xFFFF_FFFF).min(i32::MAX as u64)
}

fn stop_fx(g: &Game, fx: u64) {
    if fx != 0 {
        g.run(id::FX_STOP, &[fx, 0]);
        g.run(id::FX_REMOVE, &[fx, 0]);
    }
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Quem está de pé precisa cair primeiro; depois a velocidade vale a cada quadro.
fn carry(g: &Game, e: Entity, ped: bool, kicked: &mut f32, now: f32, v: [f32; 3]) {
    if ped && !g.is(id::RAGDOLL, e) {
        if now - *kicked > KICK {
            g.push(e, [v[0] * 0.3, v[1] * 0.3, 6.0]);
            *kicked = now;
        }
        return;
    }
    g.on(id::SET_VELOCITY, e, &vector(v));
}

impl Mayhem {
    fn random(&mut self) -> f32 {
        if self.random == 0 {
            self.random = 0x2545_F491;
        }
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Um ponto por acaso em volta de `c`, entre `near` e `far` metros.
    fn somewhere(&mut self, c: [f32; 3], near: f32, far: f32) -> [f32; 3] {
        let (a, r) = (self.random() * TAU, near + (far - near) * self.random().sqrt());
        [c[0] + a.cos() * r, c[1] + a.sin() * r, c[2]]
    }

    /// Voando do banco ejetor: a queda não machuca.
    pub fn ejected(&self) -> bool {
        self.eject.is_some()
    }

    /// Sem jogador: o que estava no ar some com o mundo antigo. Fogos, efeitos e gravidade são
    /// devolvidos quando ele voltar.
    pub fn lost(&mut self) {
        if let Some(s) = self.storm.take() {
            self.old_fx.extend(s.fx);
        }
        self.seen.clear();
        self.falling.clear();
        self.dropped.clear();
        self.floating.clear();
        self.alive.clear();
        self.fuses.clear();
        self.path.clear();
        self.lit.clear();
        self.eject = None;
    }

    /// Para cima, para fora do carro. A sequência é a do Kerosene.
    pub fn eject(&mut self, g: &Game, me: Entity, car: Entity) -> bool {
        let Some(seat) = g.coords(me) else { return false };
        if !g.on(id::STOP_NOW, me, &[0, 0]) {
            return false;
        }
        g.on(id::PASS_THROUGH, me, &[car[0], car[1], 1]);
        g.on(id::PASS_THROUGH, car, &[me[0], me[1], 1]);
        g.protect(me, true);
        g.place(me, seat);
        self.eject = Some(Eject { car, since: self.time, clear: false });
        true
    }

    /// Solta, com o peso de volta, o que um poder acabou de pegar.
    fn yield_to(&mut self, g: &Game, powers: &Powers) {
        for t in &mut self.seen {
            t.busy = powers.holds(t.e);
        }
        if let Some(s) = self.storm.as_mut() {
            s.caught.retain(|c| !powers.holds(c.e));
        }
        self.falling.retain(|d| !powers.holds(d.e));
        self.floating.retain(|p| !powers.holds(p.e));
        self.light.retain(|e| {
            let taken = powers.holds(*e);
            if taken && g.exists(*e) {
                g.on(id::HAS_GRAVITY, *e, &[1]);
            }
            !taken
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        g: &Game,
        me: Entity,
        dt: f32,
        on: &[bool; TOGGLES],
        size: f32,
        guards: &Guards,
        powers: &Powers,
    ) -> Vec<String> {
        let is = |t: Toggle| on[t as usize];
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        for fx in self.old_fx.drain(..) {
            stop_fx(g, fx);
        }
        let wild = [
            Toggle::Tornado, Toggle::CarRain, Toggle::FloatPeople, Toggle::Magnet, Toggle::Chain, Toggle::LightCars,
            Toggle::FireTouch,
        ];
        let mut fresh = false;
        if !wild.into_iter().any(is) {
            self.seen.clear();
        } else if self.time >= self.next_scan {
            self.next_scan = self.time + SCAN;
            self.scan(g, me, guards, powers);
            fresh = true;
        }
        self.yield_to(g, powers);
        self.eject_tick(g, me);
        self.storm_tick(g, me, dt, is(Toggle::Tornado), size, fresh);
        let note = self.rain_tick(g, me, is(Toggle::CarRain), size);
        self.float_tick(g, is(Toggle::FloatPeople), size, fresh);
        if fresh && is(Toggle::Magnet) {
            self.magnet(g, me, size);
        }
        self.chain_tick(g, is(Toggle::Chain), size, fresh);
        self.light_tick(g, dt, is(Toggle::LightCars), fresh);
        self.trail_tick(g, me, is(Toggle::FireTrail));
        self.touch_tick(g, me, is(Toggle::FireTouch), fresh);
        note.into_iter().collect()
    }

    /// Pessoas a pé e veículos em volta, sem você, seu carro, o último que você usou e os guardas.
    fn scan(&mut self, g: &Game, me: Entity, guards: &Guards, powers: &Powers) {
        let last = g.0.call(id::LAST_VEHICLE, &[]).unwrap_or(NONE);
        self.seen = g
            .around(me, REACH)
            .into_iter()
            .filter(|(e, ..)| *e != last && !guards.has(*e) && !powers.hides(*e))
            .filter_map(|(e, at, d)| {
                let ped = !g.is(id::IS_VEHICLE, e);
                (!ped || g.vehicle(e) == NONE).then_some(Thing { e, at, d, ped, busy: false })
            })
            .collect();
    }

    fn storm_tick(&mut self, g: &Game, me: Entity, dt: f32, on: bool, size: f32, fresh: bool) {
        if !on {
            if let Some(s) = self.storm.take() {
                s.fx.into_iter().for_each(|fx| stop_fx(g, fx));
            }
            return;
        }
        let Some(here) = g.coords(me) else { return };
        let now = self.time;
        let (radius, height, spin, lift) = (18.0 * size, 45.0 * size, 25.0, 12.0);
        if self.storm.is_none() {
            // Nasce 40 m à sua frente e passeia em volta de você.
            let h = g.float(id::HEADING, &me).unwrap_or(0.0);
            let foot = [here[0] - h.sin() * 40.0, here[1] + h.cos() * 40.0, here[2]];
            self.storm = Some(Storm { foot, to: foot, until: now + 3.0, caught: Vec::new(), flung: Vec::new(), fx: Vec::new() });
        }
        let next = self.somewhere(here, 15.0, 55.0);
        let Some(s) = self.storm.as_mut() else { return };
        if now >= s.until || flat(s.foot, s.to) < 3.0 && now + 5.0 < s.until {
            (s.to, s.until) = (next, now + 8.0);
        }
        let (dx, dy) = (s.to[0] - s.foot[0], s.to[1] - s.foot[1]);
        let far = dx.hypot(dy);
        // Se você fugir de carro, ele acelera para não ficar para trás.
        let pace = if flat(s.foot, here) > 90.0 { 30.0 } else { 6.0 };
        let go = if far > 1.0 { [dx / far * pace, dy / far * pace] } else { [0.0; 2] };
        s.foot[0] += go[0] * dt;
        s.foot[1] += go[1] * dt;
        if fresh {
            if let Some(z) = g.ground_z(s.foot[0], s.foot[1], s.foot[2] + 30.0).filter(|z| (z - s.foot[2]).abs() < 60.0) {
                s.foot[2] = z;
            }
            s.flung.retain(|(_, until)| now < *until);
            for t in self.seen.iter().filter(|t| !t.busy) {
                let up = t.at[2] - s.foot[2];
                if s.caught.len() < MOST_CAUGHT
                    && flat(t.at, s.foot) <= radius
                    && (-5.0..height).contains(&up)
                    && !s.caught.iter().any(|c| c.e == t.e)
                    && !s.flung.iter().any(|x| x.0 == t.e)
                {
                    s.caught.push(Caught { e: t.e, ped: t.ped, kicked: f32::MIN });
                }
            }
        }
        let (foot, flung) = (s.foot, &mut s.flung);
        s.caught.retain_mut(|c| {
            let Some(at) = g.exists(c.e).then(|| g.coords(c.e)).flatten() else { return false };
            let (x, y) = (at[0] - foot[0], at[1] - foot[1]);
            let l = x.hypot(y);
            let (x, y) = if l < 0.3 { (1.0, 0.0) } else { (x / l, y / l) };
            let h = at[2] - foot[2];
            if h > height {
                g.on(id::SET_VELOCITY, c.e, &vector([x * spin * 0.8, y * spin * 0.8, 4.0]));
                flung.push((c.e, now + 4.0));
                return false;
            }
            if l > radius * 1.6 {
                return false;
            }
            // Fino embaixo, largo em cima.
            let ring = radius * (0.25 + 0.6 * (h / height).clamp(0.0, 1.0));
            let pull = ((ring - l) * 1.5).clamp(-spin * 0.5, spin * 0.5);
            let v = [-y * spin + x * pull + go[0], x * spin + y * pull + go[1], lift];
            carry(g, c.e, c.ped, &mut c.kicked, now, v);
            true
        });
        // A fumaça: pontos que giram e deixam rastro, e a terra levantada no pé.
        let spots: Vec<[f32; 3]> = (0..ARMS * LEVELS)
            .map(|i| {
                let (arm, level) = ((i / LEVELS) as f32, (i % LEVELS) as f32);
                let share = 0.04 + 0.86 * level / (LEVELS - 1) as f32;
                let ring = radius * (0.25 + 0.6 * share);
                let a = now * spin / ring.max(1.0) + arm * TAU / ARMS as f32 + share * 2.0;
                let bob = (now * 1.3 + arm * 2.4 + level * 1.1).sin() * height * 0.2;
                [foot[0] + a.cos() * ring, foot[1] + a.sin() * ring, foot[2] + (share * height + bob).max(1.0)]
            })
            .chain([[foot[0], foot[1], foot[2] + 0.5]])
            .collect();
        if s.fx.is_empty() {
            if !fresh {
                return;
            }
            for (i, at) in spots.iter().enumerate() {
                let (name, scale) = if i < ARMS * LEVELS {
                    ("veh_engine_smoke_plane", 2.0 + 1.5 * (i % LEVELS) as f32 / LEVELS as f32)
                } else {
                    ("veh_air_downwash_dirt", (radius / 8.0).max(1.0))
                };
                let fx = start_fx(g, name, *at, scale);
                if fx == 0 && i == 0 {
                    return;
                }
                s.fx.push(fx);
            }
        } else {
            for (fx, at) in s.fx.iter().zip(&spots).filter(|x| *x.0 != 0) {
                let v = vector(*at);
                g.run(id::FX_MOVE, &[*fx, v[0], v[1], 0, 0]);
            }
        }
    }

    /// Os carros que já estão na rua sobem de uma vez e caem: nada é criado.
    fn rain_tick(&mut self, g: &Game, me: Entity, on: bool, size: f32) -> Option<String> {
        let now = self.time;
        self.falling.retain(|d| {
            if now > d.until || !g.exists(d.e) || g.coords(d.e).is_none_or(|at| at[2] < d.from - 2.0) {
                return false;
            }
            // Parado no ar, o jogo às vezes não acorda o carro.
            g.on(id::FREEZE, d.e, &[0]);
            g.on(id::DYNAMIC, d.e, &[1]);
            g.on(id::WAKE, d.e, &[]);
            g.on(id::SET_VELOCITY, d.e, &vector([0.0, 0.0, -12.0]));
            true
        });
        if !on {
            self.falling.clear();
            self.dropped.clear();
            self.dry = false;
            return None;
        }
        if now < self.next_drop {
            return None;
        }
        self.next_drop = now + 0.7;
        self.dropped.retain(|(_, until)| now < *until);
        let here = g.coords(me)?;
        let free: Vec<Entity> = self
            .seen
            .iter()
            .filter(|t| !t.ped && !t.busy && t.d > 8.0 && !self.dropped.iter().any(|d| d.0 == t.e))
            .map(|t| t.e)
            .collect();
        if free.is_empty() {
            let first = self.dropped.is_empty() && !std::mem::replace(&mut self.dry, true);
            return first.then(|| "Nenhum carro por perto".into());
        }
        let car = free[(self.random() * free.len() as f32) as usize % free.len()];
        let mut at = self.somewhere(here, 10.0, 25.0 + 20.0 * size);
        at[2] += 35.0;
        g.place(car, at);
        self.falling.push(Falling { e: car, from: at[2], until: now + 5.0 });
        self.dropped.push((car, now + 12.0));
        None
    }

    fn float_tick(&mut self, g: &Game, on: bool, size: f32, fresh: bool) {
        if !on {
            // Sem a mão que segura, a gravidade do jogo derruba todos.
            self.floating.clear();
            return;
        }
        let now = self.time;
        if fresh {
            for t in self.seen.iter().filter(|t| t.ped && !t.busy && t.d < 30.0 * size) {
                if self.floating.len() < MOST_FLYING && !self.floating.iter().any(|p| p.e == t.e) {
                    self.floating.push(Floating { e: t.e, ground: t.at[2], kicked: f32::MIN });
                }
            }
        }
        let n = self.floating.len().max(1) as f32;
        let mut i = 0.0;
        self.floating.retain_mut(|p| {
            i += 1.0;
            let Some(at) = g.exists(p.e).then(|| g.coords(p.e)).flatten() else { return false };
            // Lá em cima, uma ciranda: sobe e desce fora de compasso com o vizinho.
            let a = now * 1.6 + i / n * TAU;
            let target = p.ground + 8.0 + (now * 2.0 + i).sin() * 2.0;
            let v = [a.cos() * 3.0, a.sin() * 3.0, (target - at[2]).clamp(-3.0, 5.0)];
            carry(g, p.e, true, &mut p.kicked, now, v);
            true
        });
    }

    /// Os carros vêm até uns 9 m de você e te acompanham.
    fn magnet(&self, g: &Game, me: Entity, size: f32) {
        let Some(here) = g.coords(me) else { return };
        let mine = g.vec(id::VELOCITY, &[me[0], me[1], 0]).unwrap_or([0.0; 3]);
        for t in self.seen.iter().filter(|t| !t.ped && !t.busy && t.d < 60.0 * size).take(MOST_CAUGHT) {
            let gap = flat(t.at, here);
            if gap < 9.0 {
                continue;
            }
            let k = ((gap - 9.0) * 1.5).min(18.0) / gap;
            let up = if here[2] > t.at[2] + 1.0 { 3.0 } else { 0.5 };
            g.steer(t.e, [(here[0] - t.at[0]) * k + mine[0], (here[1] - t.at[1]) * k + mine[1], up], 6.0);
        }
    }

    /// Um carro destruído acende os vizinhos, que acendem os deles.
    fn chain_tick(&mut self, g: &Game, on: bool, size: f32, fresh: bool) {
        if !on {
            self.alive.clear();
            self.fuses.clear();
            return;
        }
        let now = self.time;
        self.fuses.retain(|(car, at)| {
            if now < *at {
                return true;
            }
            if g.exists(*car) && !g.is(id::DEAD, *car) {
                g.on(id::CAR_EXPLODE, *car, &[1, 0, 0, 0]);
            }
            false
        });
        if !fresh {
            return;
        }
        let (mut alive, mut blasts) = (Vec::new(), Vec::new());
        for t in self.seen.iter().filter(|t| !t.ped) {
            if !g.is(id::DEAD, t.e) {
                alive.push((t.e, t.at));
            } else if self.alive.contains(&t.e) {
                blasts.push(t.at);
            }
        }
        for b in blasts {
            for (car, at) in &alive {
                if self.fuses.len() < MOST_FUSES && distance(*at, b) < 9.0 * size && !self.fuses.iter().any(|x| x.0 == *car) {
                    let wait = 0.3 + 0.4 * self.random();
                    self.fuses.push((*car, now + wait));
                }
            }
        }
        self.alive = alive.into_iter().map(|a| a.0).collect();
    }

    /// Um quarto da gravidade nos carros em volta (não no seu).
    fn light_tick(&mut self, g: &Game, dt: f32, on: bool, fresh: bool) {
        if !on || fresh {
            let want: Vec<Entity> =
                self.seen.iter().filter(|t| on && !t.ped && !t.busy).map(|t| t.e).take(MOST_LIGHT).collect();
            for e in self.light.iter().filter(|e| !want.contains(e) && g.exists(**e)) {
                g.on(id::HAS_GRAVITY, *e, &[1]);
            }
            for e in want.iter().filter(|e| !self.light.contains(e)) {
                g.on(id::HAS_GRAVITY, *e, &[0]);
            }
            self.light = want;
        }
        for e in self.light.iter().filter(|e| dt > 0.0 && g.exists(**e)) {
            g.push(*e, [0.0, 0.0, -9.8 * 0.25 * dt]);
        }
    }

    fn put_out(g: &Game, fire: &Fire) {
        let v = vector(fire.at);
        g.run(id::STOP_FIRES, &[v[0], v[1], f(1.2)]);
        stop_fx(g, fire.fx);
    }

    /// Fogo por onde você passou, nunca embaixo de você.
    fn trail_tick(&mut self, g: &Game, me: Entity, on: bool) {
        let now = self.time;
        while self.fires.front().is_some_and(|x| !on || now > x.until || self.fires.len() > MOST_FIRES) {
            if let Some(old) = self.fires.pop_front() {
                Self::put_out(g, &old);
            }
        }
        if !on {
            self.path.clear();
            return;
        }
        if self.path.back().is_some_and(|p| now - p.1 < 0.05) {
            return;
        }
        let Some(here) = g.coords(me) else { return };
        self.path.push_back((here, now));
        while self.path.front().is_some_and(|p| now - p.1 > 1.0) {
            self.path.pop_front();
        }
        let clear = if g.vehicle(me) == NONE { 2.5 } else { 5.0 };
        let Some(mut at) = self.path.iter().rev().map(|p| p.0).find(|p| distance(*p, here) >= clear) else { return };
        // Um teleporte não é um caminho.
        if distance(at, here) > 40.0 {
            self.path.clear();
            return;
        }
        if self.fires.back().is_some_and(|x| flat(x.at, at) < 2.5) {
            return;
        }
        at[2] = g.ground_z(at[0], at[1], at[2] + 1.0).filter(|z| (z - at[2]).abs() < 5.0).unwrap_or(at[2] - 1.0);
        let v = vector(at);
        g.run(id::SCRIPT_FIRE, &[v[0], v[1], f(25.0), 0, f(1.0), 0]);
        // O fogo do jogo começa pequeno; a fogueira aparece inteira na hora.
        let fx = start_fx(g, "ent_amb_fire_bonfire", at, 0.6);
        self.fires.push_back(Fire { at, until: now + FIRE_LIFE, fx });
    }

    fn touch_tick(&mut self, g: &Game, me: Entity, on: bool, fresh: bool) {
        if !on {
            self.lit.clear();
            return;
        }
        if !fresh {
            return;
        }
        let now = self.time;
        self.lit.retain(|l| now < l.1);
        if g.is(id::BURNING, me) {
            g.on(id::PUT_OUT, me, &[1, 1]);
        }
        let car = g.vehicle(me);
        let reach = match car {
            NONE => 1.8,
            car if g.float(id::SPEED, &car).is_some_and(|s| s > 3.0) => 3.5,
            _ => return,
        };
        for t in self.seen.iter().filter(|t| t.ped && t.d < reach) {
            if !self.lit.iter().any(|l| l.0 == t.e) {
                g.on(id::SET_ON_FIRE, t.e, &[0, 0, 0]);
                self.lit.push((t.e, now + 15.0));
            }
        }
    }

    fn eject_tick(&mut self, g: &Game, me: Entity) {
        let Some(x) = self.eject.as_mut() else { return };
        let t = self.time - x.since;
        if t < 0.4 {
            let speed = 35.0 * (0.4 + t * 6.0).min(1.0);
            g.on(id::SET_VELOCITY, me, &vector([0.0, 0.0, speed]));
        } else if t > 1.0 {
            if !std::mem::replace(&mut x.clear, true) && g.exists(x.car) {
                g.on(id::PASS_THROUGH, me, &[x.car[0], x.car[1], 0]);
                g.on(id::PASS_THROUGH, x.car, &[me[0], me[1], 0]);
            }
            if !g.is(id::IN_AIR, me) || t > 20.0 {
                self.eject = None;
            }
        }
    }
}
