//! Rever a batida: os últimos segundos do seu carro e dos mais próximos ficam num anel na memória e,
//! depois de uma batida forte, dá para ver de fora, em câmera lenta. Quem aparece são cópias; você e o
//! seu carro ficam parados, escondidos e protegidos, e tudo volta ao fechar, por qualquer caminho.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use pengvin_mod::input::{PAD_A, PAD_ALL_BUTTONS, PAD_B, PAD_MENU, Pad};

use crate::camera::{give_back, in_degrees};
use crate::copias::Copies;
use crate::game::{Entity, Game, NONE, distance, f, id, vector};
use crate::gravador::{Angles, Clock, LANES, Ring, State, read};

/// Milésimos mostrados antes e depois da batida.
const BEFORE: i32 = 4000;
const AFTER: i32 = 1500;
/// Uma batida forte: metros por segundo perdidos em um décimo de segundo.
const HARD: f32 = 9.0;
const WINDOW: i32 = 100;
const RADIUS: f32 = 60.0;
const SCAN: u32 = 45;
const REACH: f32 = 250.0;
const LOADING: f32 = 12.0;
/// A cena nunca passa disto, aconteça o que acontecer.
const LONGEST: f32 = 25.0;
/// A velocidade do jogo em volta.
const SLOW: f32 = 0.3;
const FOV: f32 = 50.0;

/// O que o controle e o teclado precisam saber, sem trava.
#[derive(Default)]
pub struct Stage {
    on: AtomicBool,
    stop: AtomicBool,
    prev: AtomicU32,
}

impl Stage {
    /// Depois do pedido de sair, os comandos já são do jogo.
    pub fn on(&self) -> bool {
        self.on.load(Ordering::Acquire) && !self.stop.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    fn set(&self, on: bool) {
        self.stop.store(false, Ordering::Relaxed);
        self.on.store(on, Ordering::Release);
    }

    /// Os botões que o jogo não deve ver.
    pub fn pad(&self, menu_open: bool, pad: &mut Pad, buttons: u32) -> u32 {
        let pressed = buttons & !self.prev.swap(buttons, Ordering::Relaxed);
        if !menu_open && pressed & (PAD_A | PAD_B) != 0 {
            self.stop();
        }
        (pad.left_x, pad.left_y, pad.right_x, pad.right_y) = (0.0, 0.0, 0.0, 0.0);
        (pad.left_trigger, pad.right_trigger) = (0.0, 0.0);
        PAD_ALL_BUTTONS & !PAD_MENU
    }

    /// O botão que fechou a cena só chega ao jogo depois de solto.
    pub fn leftover(&self, buttons: u32) -> u32 {
        self.prev.fetch_and(buttons, Ordering::Relaxed) & buttons
    }
}

/// Uma batida guardada.
struct Clip {
    ring: Ring,
    hit: i32,
    end: i32,
    cars: [Entity; LANES],
    models: [u64; LANES],
}

struct Show {
    me: Entity,
    car: Entity,
    /// `None` enquanto as cópias são criadas.
    cam: Option<u32>,
    degrees: bool,
    eye: [f32; 3],
    look: [f32; 3],
    time: f32,
    clock: Option<Instant>,
    age: f32,
}

#[derive(Default)]
pub struct Replay {
    pub stage: Arc<Stage>,
    ring: Ring,
    clock: Clock,
    now: i32,
    angles: Angles,
    cars: [Entity; LANES],
    models: [u64; LANES],
    ticks: u32,
    /// Quando bateu, até a gravação fechar.
    hit: Option<i32>,
    calm: i32,
    clip: Option<Clip>,
    show: Option<Show>,
    /// A câmera que sobrou de um carregamento no meio da cena.
    old_cam: Option<u32>,
    started: bool,
}

impl Replay {
    /// A cena está na tela.
    pub fn playing(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.cam.is_some())
    }

    pub fn busy(&self) -> bool {
        self.show.is_some()
    }

    pub fn time(&self) -> Option<f32> {
        self.playing().then_some(SLOW)
    }

    /// Quanta memória o anel usa agora.
    pub fn holds(&self) -> usize {
        self.ring.holds() + self.clip.as_ref().map_or(0, |c| c.ring.holds())
    }

    pub fn ask(&mut self, g: &Game, me: Entity, copies: &mut Copies) -> String {
        let Some(clip) = &self.clip else { return "Nenhuma batida gravada ainda".into() };
        let car = g.vehicle(me);
        let who = if car == NONE { me } else { car };
        if g.is(id::DEAD, me) || g.is(id::IN_AIR, who) || g.float(id::SPEED, &who).is_some_and(|v| v > 2.0) {
            return "Fique parado no chão primeiro".into();
        }
        let (Some(at), Some(there)) = (g.coords(me), clip.ring.at(0, clip.hit)) else {
            return "Personagem indisponível agora".into();
        };
        if distance(at, there.at) > REACH {
            return "A batida ficou longe: volte para perto".into();
        }
        for lane in 0..LANES {
            if clip.models[lane] != 0 && clip.ring.at(lane, clip.hit).is_some() {
                copies.solid(lane, clip.models[lane]);
            }
        }
        self.show = Some(Show {
            me,
            car,
            cam: None,
            degrees: false,
            eye: [0.0; 3],
            look: there.at,
            time: (clip.hit - BEFORE) as f32,
            clock: None,
            age: 0.0,
        });
        "Preparando a cena...".into()
    }

    /// Fecha a cena e devolve tudo. `unseen`: a opção de ficar invisível está ligada.
    pub fn close(&mut self, g: &Game, copies: &mut Copies, unseen: bool) {
        let Some(show) = self.show.take() else { return };
        self.stage.set(false);
        if let Some(cam) = show.cam {
            give_back(g);
            drop_cam(g, cam);
        }
        free(g, copies, if unseen { show.me } else { NONE });
        copies.clear(g);
        self.restart();
    }

    fn restart(&mut self) {
        self.ring.clear();
        (self.hit, self.clock, self.ticks) = (None, Clock::default(), 0);
    }

    /// Desligou tudo: esquece até a batida guardada.
    pub fn off(&mut self, g: &Game, copies: &mut Copies, unseen: bool) {
        self.close(g, copies, unseen);
        self.clip = None;
        self.ring.free();
    }

    /// Carregando: devolve já o que é do jogo inteiro. Quem ficou parado ou escondido volta depois.
    pub fn lost(&mut self, g: &Game) {
        if let Some(show) = self.show.take() {
            self.stage.set(false);
            if show.cam.is_some() {
                give_back(g);
                g.run(id::TIME_SCALE, &[f(1.0)]);
                self.old_cam = show.cam;
            }
            self.started = false;
        }
        if self.clip.is_some() || self.now != 0 {
            (self.clip, self.now) = (None, 0);
            self.restart();
        }
    }

    /// `on`: gravar; `foul`: algo do Maresia mexeu no carro; `free`: nada mais está usando você.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, on: bool, foul: bool, free_now: bool, unseen: bool, copies: &mut Copies) -> Option<String> {
        if !std::mem::replace(&mut self.started, true) {
            // Um carregamento, ou o mod recarregado, no meio de uma cena.
            if copies.holding() {
                give_back(g);
                g.run(id::TIME_SCALE, &[f(1.0)]);
                free(g, copies, if unseen { me } else { NONE });
            }
            if let Some(cam) = self.old_cam.take() {
                drop_cam(g, cam);
            }
        }
        if self.show.is_some() {
            let end = self.play(g, me, dt, free_now, copies);
            return end.map(|why| {
                self.close(g, copies, unseen);
                why.to_owned()
            });
        }
        if !on {
            if self.ring.holds() > 0 || self.clip.is_some() {
                self.ring.free();
                self.clip = None;
                self.restart();
            }
            return None;
        }
        self.record(g, me, dt, foul, copies)
    }

    fn record(&mut self, g: &Game, me: Entity, dt: f32, foul: bool, copies: &Copies) -> Option<String> {
        let car = g.vehicle(me);
        if car == NONE && self.hit.is_none() {
            if self.cars[0] != NONE {
                (self.cars, self.models) = Default::default();
                self.restart();
            }
            return None;
        }
        // Jogado para fora na batida, a gravação ainda fecha com o mesmo carro.
        if car != self.cars[0] && self.hit.is_none() {
            (self.cars, self.models) = Default::default();
            (self.cars[0], self.models[0]) = (car, model(g, car));
            self.restart();
        }
        let Some(gone) = self.clock.step(g, dt) else {
            self.ring.clear();
            self.hit = None;
            return None;
        };
        self.now += gone;
        self.calm = (self.calm - gone).max(0);
        if foul {
            self.calm = 1000;
        }
        if !self.ring.due(self.now) {
            return None;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if self.hit.is_none() && self.ticks % SCAN == 1 {
            self.scan(g, me, copies);
        }
        let mut row: [Option<State>; LANES] = [None; LANES];
        for (cell, &e) in row.iter_mut().zip(&self.cars) {
            if g.exists(e) {
                *cell = read(g, e, &mut self.angles);
            }
        }
        let vel = row[0].map(|s| s.vel);
        self.ring.feed(self.now, row);
        if let Some(hit) = self.hit {
            if self.now - hit < AFTER {
                return None;
            }
            self.hit = None;
            self.calm = 3000;
            // O anel cheio vira a batida guardada, e o da batida velha volta a gravar.
            let old = self.clip.take().map(|c| c.ring).unwrap_or_default();
            let ring = std::mem::replace(&mut self.ring, old);
            self.clip = Some(Clip { ring, hit, end: self.now, cars: self.cars, models: self.models });
            self.restart();
            return Some("Batida gravada: escolha Rever a batida".into());
        }
        let (now, was) = (vel?, self.ring.speed(0, WINDOW)?);
        let lost = distance(was, [0.0; 3]) - distance(now, [0.0; 3]);
        if self.calm == 0 && (lost > HARD || distance(was, now) > HARD * 1.5) {
            self.hit = Some(self.now);
        }
        None
    }

    /// Os quatro veículos mais próximos, cada um sempre na mesma faixa. Só uma vez por segundo e meio.
    fn scan(&mut self, g: &Game, me: Entity, copies: &Copies) {
        let mut near = g.around(me, RADIUS);
        near.retain(|n| n.0 != self.cars[0] && g.is(id::IS_VEHICLE, n.0) && !copies.has(n.0));
        near.sort_by(|a, b| a.2.total_cmp(&b.2));
        near.truncate(LANES - 1);
        for lane in 1..LANES {
            if self.cars[lane] != NONE && !near.iter().any(|n| n.0 == self.cars[lane]) {
                (self.cars[lane], self.models[lane]) = (NONE, 0);
                self.ring.forget(lane);
            }
        }
        for (e, ..) in near {
            if self.cars.contains(&e) {
                continue;
            }
            if let Some(lane) = self.cars.iter().skip(1).position(|c| *c == NONE).map(|i| i + 1) {
                (self.cars[lane], self.models[lane]) = (e, model(g, e));
            }
        }
    }

    /// `Some(motivo)` quando a cena acabou.
    fn play(&mut self, g: &Game, me: Entity, dt: f32, free_now: bool, copies: &mut Copies) -> Option<&'static str> {
        let (Some(show), Some(clip)) = (self.show.as_mut(), self.clip.as_ref()) else { return Some("Cena encerrada") };
        const BACK: &str = "Cena encerrada";
        if !free_now || me != show.me || g.is(id::DEAD, me) || g.vehicle(me) != show.car {
            return Some(BACK);
        }
        // O jogo está em câmera lenta: a cena anda no tempo de verdade.
        let real = show.clock.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
        let dt = dt.max(real).clamp(0.0, 0.1);
        show.age += dt;
        if show.cam.is_none() {
            if (0..LANES).any(|i| !copies.settled(i)) && show.age < LOADING {
                return None;
            }
            if !copies.ready(0) {
                return Some("Não consegui criar a cópia do carro");
            }
            let who = if show.car == NONE { me } else { show.car };
            if g.is(id::IN_AIR, who) || g.float(id::SPEED, &who).is_some_and(|v| v > 2.0) {
                return Some("Fique parado no chão primeiro");
            }
            return open(g, show, clip, &self.stage, copies).err();
        }
        if self.stage.stop.load(Ordering::Relaxed) || show.age > LONGEST {
            return Some(BACK);
        }
        // Devagar perto da batida, quase normal no resto.
        let near = 1.0 - ((show.time - clip.hit as f32).abs() / 1000.0 - 0.5).clamp(0.0, 0.6) / 0.6;
        show.time += dt * 1000.0 * (0.75 - 0.5 * near);
        if show.time >= clip.end as f32 {
            return Some(BACK);
        }
        for lane in 0..LANES {
            match clip.ring.at(lane, show.time as i32) {
                Some(s) => copies.pose(g, lane, &s, self.angles),
                None => copies.hide(g, lane),
            }
        }
        if let Some(s) = clip.ring.at(0, show.time as i32) {
            let k = 1.0 - (-dt / 0.12).exp();
            (0..3).for_each(|i| show.look[i] += (s.at[i] - show.look[i]) * k);
        }
        aim(g, show);
        None
    }
}

fn model(g: &Game, e: Entity) -> u64 {
    g.0.call(id::MODEL, &e).map_or(0, |r| r[0])
}

fn drop_cam(g: &Game, cam: u32) {
    g.run(id::CAM_ACTIVE, &[u64::from(cam), 0]);
    g.run(id::CAM_DESTROY, &[u64::from(cam), 1]);
}

/// Solta e mostra quem a cena parou. `unseen` continua invisível, porque outra opção pede.
fn free(g: &Game, copies: &mut Copies, unseen: Entity) {
    for e in copies.leftover() {
        if g.exists(e) {
            g.run(id::FREEZE, &[e[0], e[1], 0]);
            g.run(id::VISIBLE, &[e[0], e[1], u64::from(e != unseen)]);
        }
    }
}

fn open(g: &Game, show: &mut Show, clip: &Clip, stage: &Stage, copies: &mut Copies) -> Result<(), &'static str> {
    let (Some(at), Some(rot), Some(here), Some(hit)) =
        (g.vec(id::CAM_COORD, &[]), g.vec(id::CAM_ROTATION, &[2]), g.coords(show.me), clip.ring.at(0, clip.hit))
    else {
        return Err("Personagem indisponível agora");
    };
    let Some(cam) = g.0.camera() else { return Err("O jogo não liberou a câmera") };
    show.degrees = in_degrees(rot, at, here);
    show.eye = eye(g, clip, &hit);
    show.look = clip.ring.at(0, show.time as i32).map_or(hit.at, |s| s.at);
    // Anotado antes de mexer: se o mod sair no meio, a volta conserta.
    let mut held: Vec<Entity> = vec![show.me];
    if show.car != NONE {
        held.push(show.car);
        let seats = [0u32, 1, 2, u32::MAX];
        let riders = seats.iter().filter_map(|&s| g.0.call(id::IN_SEAT, &[show.car[0], show.car[1], u64::from(s)]));
        held.extend(riders.filter(|&p| p != show.me && g.exists(p)));
    }
    let others = clip.cars.iter().zip(0..).filter(|(e, lane)| **e != show.car && copies.ready(*lane) && g.exists(**e));
    held.extend(others.map(|(e, _)| *e));
    copies.hold(&held);
    for &e in &held {
        g.run(id::VISIBLE, &[e[0], e[1], 0]);
    }
    let who = if show.car == NONE { show.me } else { show.car };
    g.run(id::FREEZE, &[who[0], who[1], 1]);
    show.cam = Some(cam);
    show.age = 0.0;
    stage.set(true);
    aim(g, show);
    g.run(id::CAM_ACTIVE, &[u64::from(cam), 1]);
    g.run(id::RENDER_CAMS, &[1, 0, 0, 1, 0, 0]);
    Ok(())
}

/// De lado para o caminho do carro, do lado em que o chão é mais plano.
fn eye(g: &Game, clip: &Clip, hit: &State) -> [f32; 3] {
    let from = clip.ring.at(0, clip.hit - 600).map_or(hit.at, |s| s.at);
    let (dx, dy) = (hit.at[0] - from[0], hit.at[1] - from[1]);
    let len = dx.hypot(dy);
    let (dx, dy) = if len < 0.5 { (0.0, 1.0) } else { (dx / len, dy / len) };
    let spot = |side: f32| {
        let (x, y) = (hit.at[0] - dx * 4.0 - dy * 9.0 * side, hit.at[1] - dy * 4.0 + dx * 9.0 * side);
        let ground = g.ground_z(x, y, hit.at[2] + 6.0).unwrap_or(hit.at[2]);
        ([x, y, (hit.at[2] + 2.8).max(ground + 1.6)], (ground - hit.at[2]).abs())
    };
    let (a, b) = (spot(1.0), spot(-1.0));
    if b.1 + 0.5 < a.1 { b.0 } else { a.0 }
}

fn aim(g: &Game, show: &Show) {
    let Some(cam) = show.cam.map(u64::from) else { return };
    let d: [f32; 3] = std::array::from_fn(|i| show.look[i] - show.eye[i]);
    let k = if show.degrees { 180.0 / std::f32::consts::PI } else { 1.0 };
    let (yaw, pitch) = ((-d[0]).atan2(d[1]), d[2].atan2(d[0].hypot(d[1]).max(0.1)));
    let (at, rot) = (vector(show.eye), vector([pitch * k, 0.0, yaw * k]));
    g.run(id::CAM_PLACE, &[cam, at[0], at[1], 0]);
    g.run(id::CAM_ROT, &[cam, rot[0], rot[1], 2, 0]);
    g.run(id::CAM_FOV, &[cam, f(FOV)]);
    g.run(id::FOCUS_AT, &[at[0], at[1], 0, 0]);
}
