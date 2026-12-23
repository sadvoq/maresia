//! O diretor de cinema: filma você sozinho, trocando de plano, e devolve a câmera entre um trecho e
//! outro para dar para dirigir. A câmera é a mesma de `camera.rs`; a conferência de paredes usa o
//! raio que o Kerosene (MIT) conferiu no jogo. Na dúvida, a câmera volta para você.

use std::f32::consts::PI;
use std::path::PathBuf;
use std::time::Instant;

use crate::camera::{Pose, in_degrees, put, wrap};
use crate::game::{Entity, Game, NONE, Out, distance, id, vector};
use crate::menu::{CHOICES, Choice};
use crate::viaturas::{Radar, crashed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Plan {
    /// Baixo, de lado, colado na roda.
    Wheel,
    /// À frente, olhando para trás.
    Front,
    /// Alto, como de um helicóptero.
    High,
    /// Parado na beira da estrada, vendo você passar.
    Road,
    /// De longe, com muito zoom.
    Far,
    /// Baixo, vendo o carro no ar.
    Leap,
}

const PLANS: [Plan; 6] = [Plan::Wheel, Plan::Front, Plan::High, Plan::Road, Plan::Far, Plan::Leap];

/// Quanto filma e quanto devolve, em segundos, na ordem de `Choice::Cuts`: na média, dois terços do
/// tempo são da câmera normal.
struct Pace {
    shot: f32,
    shots: u32,
    rest: f32,
}
const PACES: [Pace; 2] = [Pace { shot: 6.0, shots: 1, rest: 11.0 }, Pace { shot: 3.4, shots: 2, rest: 9.0 }];
/// Com o piloto automático ninguém precisa enxergar a rua: filma quase direto.
const AUTO_SHOTS: u32 = 4;
const AUTO_REST: f32 = 3.0;
/// Do ligar até o primeiro plano, entre tentativas, depois de mirar e depois de pedir a câmera.
const START: f32 = 2.0;
const RETRY: f32 = 0.25;
const NO_ROOM: f32 = 1.5;
const AFTER_AIM: f32 = 5.0;
const ASKED: f32 = 6.0;
const AFTER_BACK: f32 = 20.0;
/// Um trecho nunca passa disto, aconteça o que acontecer.
const LONGEST: f32 = 30.0;
/// Quanto tempo à frente a conferência de paredes olha.
const AHEAD: f32 = 0.45;
/// Um carro ou uma pessoa na frente da lente por mais que isto encerra o plano.
const COVERED: f32 = 0.4;
const SLOW_MOTION: f32 = 0.35;
const SLOW_TIME: f32 = 0.7;
const SLOW_AGAIN: f32 = 12.0;
const HUD_EVERY: u32 = 15;
/// Altura mínima da câmera sobre o chão.
const CLEARANCE: f32 = 0.4;

/// O que o motor sabe e o diretor precisa saber neste quadro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cue {
    pub menu: bool,
    /// Outra coisa do mod está com a câmera ou movendo você.
    pub busy: bool,
    pub autopilot: bool,
    pub steer: f32,
    /// Mirando a pé: o gatilho esquerdo.
    pub trigger: bool,
}

/// Quem está sendo filmado, já sem os trancos da física.
#[derive(Clone, Copy, Debug)]
pub struct Subject {
    pub who: Entity,
    pub car: bool,
    pub at: [f32; 3],
    pub vel: [f32; 3],
    /// Para onde vai, em radianos.
    pub yaw: f32,
    /// Meia largura e meio comprimento.
    pub half: [f32; 2],
}

impl Subject {
    fn speed(&self) -> f32 {
        self.vel[0].hypot(self.vel[1])
    }
    fn local(&self, forward: f32, right: f32, up: f32) -> [f32; 3] {
        let (sin, cos) = self.yaw.sin_cos();
        [self.at[0] - sin * forward + cos * right, self.at[1] + cos * forward + sin * right, self.at[2] + up]
    }
    /// Onde estará daqui a `t` segundos.
    fn later(&self, t: f32) -> Self {
        Self { at: [0, 1, 2].map(|i| self.at[i] + self.vel[i] * t), ..*self }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A composição de um plano: onde fica a câmera, para onde olha e a abertura. `u` vai de 0 a 1.
pub fn frame(plan: Plan, s: &Subject, side: f32, u: f32, spot: [f32; 3]) -> ([f32; 3], [f32; 3], f32) {
    let ([w, l], u) = (s.half, u.clamp(0.0, 1.0));
    let small = if s.car { 1.0 } else { 0.5 };
    match plan {
        // Passa devagar da roda de trás para a da frente.
        Plan::Wheel => (
            s.local(lerp(-l * 0.75, l * 0.45, u), side * (w + 1.8), if s.car { -0.05 } else { -0.3 }),
            s.local(l * 0.35, side * w * 0.3, 0.12),
            58.0,
        ),
        Plan::Front => (
            s.local(l + lerp(6.0, 4.6, u) * small, side * lerp(1.9, 1.3, u) * small, 0.75 * small),
            s.local(0.0, 0.0, 0.35),
            46.0,
        ),
        Plan::High => {
            let lead = (s.speed() * 0.45).min(13.0);
            (s.local(lerp(-15.0, -11.0, u) * small, side * lerp(7.0, 3.0, u) * small, 17.0 * small), s.local(lead, 0.0, 0.0), 44.0)
        }
        Plan::Road => {
            let look = s.later(0.1).local(0.0, 0.0, 0.2);
            // O zoom segura o carro do mesmo tamanho enquanto ele vem e vai.
            let fov = 2.0 * (4.6 / distance(spot, look).max(1.0)).atan().to_degrees();
            (spot, look, fov.clamp(15.0, 62.0))
        }
        Plan::Far => (
            s.local(lerp(-40.0, -34.0, u) * small, side * lerp(13.0, 17.0, u) * small, 8.0 * small),
            s.local(0.0, 0.0, 0.3),
            lerp(17.0, 13.0, u),
        ),
        Plan::Leap => (s.local(l + 3.0, side * (w + 6.5), -0.9), s.local(0.0, 0.0, 0.3), 52.0),
    }
}

/// O que há entre a câmera e quem ela filma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Clear,
    /// Um carro ou uma pessoa: costuma passar.
    Passing,
    Wall,
    /// O jogo não respondeu: não dá para filmar sem saber.
    Unknown,
}

/// O raio para antes do carro, para não achar quem está dentro dele. `back` manda o raio de lá para cá.
fn way(g: &Game, s: &Subject, cam: [f32; 3], back: bool) -> Way {
    let near = if s.car { s.half[1] + 0.6 } else { 0.9 };
    let k = (near / distance(cam, s.at).max(0.1)).min(0.5);
    let edge = [0, 1, 2].map(|i| lerp(s.at[i], cam[i], k) + if i == 2 { 0.25 * (1.0 - k) } else { 0.0 });
    let (from, to) = if back { (vector(edge), vector(cam)) } else { (vector(cam), vector(edge)) };
    let args = [from[0], from[1], to[0], to[1], u64::from(u32::MAX), s.who[0], s.who[1], 7];
    let Some([ray, _]) = g.0.call(id::RAY, &args) else { return Way::Unknown };
    if ray as i32 <= 0 {
        return Way::Unknown;
    }
    let (mut hit, mut end, mut normal, mut e) = (Out::new(), Out::new(), Out::new(), Out::new());
    let state = g.0.call(id::RAY_RESULT, &[ray & 0xFFFF_FFFF, hit.ptr(), end.ptr(), normal.ptr(), e.ptr(), 0]);
    if state.is_none_or(|r| r[0] as u32 != 2) {
        return Way::Unknown;
    }
    let e = [e.0[0], e.0[1]];
    if hit.0[0] & 0xFF == 0 {
        Way::Clear
    } else if e != NONE && (g.is(id::IS_VEHICLE, e) || g.is(id::IS_PED, e)) {
        Way::Passing
    } else {
        Way::Wall
    }
}

#[derive(Clone, Copy)]
struct Shot {
    plan: Plan,
    side: f32,
    t: f32,
    length: f32,
    spot: [f32; 3],
    /// O mais baixo que a câmera pode ficar aqui.
    floor: f32,
    /// Segundos com alguém na frente da lente.
    covered: f32,
    /// A menor distância até agora, na beira da estrada.
    closest: f32,
    /// Segundos no chão depois do salto.
    landed: f32,
}

#[derive(Default)]
pub struct Director {
    /// LB no carro ou o botão direito do mouse; quem chama o motor conta.
    pub aim: bool,
    cam: Option<u32>,
    /// A câmera ficou para trás num carregamento: apagar na volta.
    stale: Option<u32>,
    degrees: bool,
    awake: bool,
    refused: bool,
    wait: f32,
    /// "Filmar agora": vale sem polícia e parado, por um trecho.
    asked: bool,
    /// Quanto o pedido ainda espera por um lugar para a câmera.
    asking: f32,
    /// O próprio atalho pode usar LB: por um instante ele não conta como mira.
    grace: f32,
    shot: Option<Shot>,
    last: Option<Plan>,
    left: u32,
    total: f32,
    subject: Option<Subject>,
    me: Entity,
    pose: Option<Pose>,
    /// Quanto a viatura puxa o olhar, e para onde.
    pull: f32,
    cop: [f32; 3],
    speed: f32,
    air: f32,
    still: f32,
    slow: f32,
    slow_wait: f32,
    clock: Option<Instant>,
    timer: Option<i32>,
    paused: f32,
    unknown: u32,
    hidden: bool,
    ticks: u32,
    random: u32,
    mark: PathBuf,
    leftover: bool,
}

impl Director {
    /// `mark` existe enquanto o diretor pode estar com a câmera: se o mod for recarregado no meio, ela volta.
    pub fn new(mark: PathBuf) -> Self {
        let mine = crate::data::read_text(&mark).is_some_and(|t| t.trim() == std::process::id().to_string());
        let _ = std::fs::remove_file(&mark);
        Self { mark, leftover: mine, random: 0x5D1E_C70F, ..Self::default() }
    }

    pub fn on(&self) -> bool {
        self.cam.is_some()
    }

    pub fn plan(&self) -> Option<Plan> {
        self.shot.filter(|_| self.on()).map(|s| s.plan)
    }

    /// Os painéis estão escondidos agora.
    pub fn hides(&self) -> bool {
        self.on() && self.hidden
    }

    /// A câmera lenta da batida, enquanto dura.
    pub fn time(&self) -> Option<f32> {
        (self.on() && self.slow > 0.0).then_some(SLOW_MOTION)
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Filma já, se der. `None`: nada a dizer, a imagem fala por si.
    pub fn film(&mut self, mode: usize, menu: bool) -> Option<String> {
        if mode == 0 {
            return Some("Escolha antes quando o diretor filma".into());
        }
        if self.refused {
            return Some("O jogo não liberou a câmera".into());
        }
        (self.asked, self.asking, self.awake, self.wait, self.grace) = (true, ASKED, true, 0.0, 1.0);
        if let Some(s) = &mut self.shot {
            // Já filmando, troca de plano.
            s.t = s.length + 2.0;
            self.left = self.left.max(2);
        }
        menu.then(|| "Feche o menu: o diretor vai filmar".into())
    }

    pub fn back(&mut self, g: &Game) -> String {
        self.release(g);
        self.wait = AFTER_BACK;
        "Câmera de volta ao normal".into()
    }

    /// Carregando, ou sem personagem: devolve já o que é do jogo inteiro.
    pub fn lost(&mut self, g: &Game) {
        if self.on() {
            self.give_back(g);
            if self.slow > 0.0 {
                g.run(id::TIME_SCALE, &[crate::game::f(1.0)]);
            }
            self.stale = self.cam.take();
            self.forget();
        }
        self.wait = self.wait.max(START);
    }

    fn give_back(&mut self, g: &Game) {
        g.run(id::RENDER_CAMS, &[0, 0, 0, 1, 0, 0]);
        if std::mem::take(&mut self.hidden) {
            g.run(id::HUD_ON, &[1]);
        }
    }

    fn forget(&mut self) {
        (self.shot, self.subject, self.pose, self.me) = (None, None, None, NONE);
        (self.asked, self.slow, self.pull) = (false, 0.0, 0.0);
        (self.clock, self.timer, self.paused) = (None, None, 0.0);
        (self.air, self.still, self.total) = (0.0, 0.0, 0.0);
    }

    fn release(&mut self, g: &Game) {
        let Some(cam) = self.cam.take() else { return };
        self.give_back(g);
        destroy(g, cam);
        self.forget();
    }

    fn sleep(&mut self) {
        if std::mem::take(&mut self.awake) {
            let _ = std::fs::remove_file(&self.mark);
        }
        (self.refused, self.asked, self.unknown, self.last) = (false, false, 0, None);
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, choices: &[usize; CHOICES], radar: &Radar, cue: Cue) -> Option<String> {
        if std::mem::take(&mut self.leftover) {
            g.run(id::RENDER_CAMS, &[0, 0, 0, 1, 0, 0]);
            g.run(id::HUD_ON, &[1]);
            g.run(id::TIME_SCALE, &[crate::game::f(1.0)]);
        }
        if let Some(cam) = self.stale.take() {
            destroy(g, cam);
        }
        let mode = choices[Choice::Director as usize];
        if mode == 0 {
            self.release(g);
            self.sleep();
            return None;
        }
        if self.refused {
            return None;
        }
        if !std::mem::replace(&mut self.awake, true) {
            self.wait = START;
        }
        self.grace = (self.grace - dt).max(0.0);
        self.slow_wait = (self.slow_wait - dt).max(0.0);
        if self.on() {
            let real = self.clock.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
            let dt = dt.max(real).clamp(0.0, 0.1);
            if let Some(rest) = self.film_tick(g, me, dt, mode, choices, radar, cue) {
                self.release(g);
                self.wait = rest;
            }
        } else if !cue.menu && !cue.busy {
            self.wait -= dt;
            self.asking -= dt;
            self.asked &= self.asking > 0.0;
            if self.wait <= 0.0 {
                self.wait = RETRY;
                return self.start(g, me, mode, choices, radar, cue);
            }
        }
        None
    }

    /// O que nunca deixa filmar, com a câmera ligada ou não: quantos segundos esperar depois.
    fn stopped(&self, g: &Game, me: Entity, who: Entity, mode: usize, radar: &Radar, cue: Cue) -> Option<f32> {
        if cue.menu || cue.busy {
            return Some(START);
        }
        let car = who != me;
        if !self.asked && (!car && mode == 2 || mode == 1 && radar.stars == 0) {
            return Some(START);
        }
        let aiming = self.aim && self.grace <= 0.0 || cue.trigger && !car || g.is(id::SHOOTING, me) || !car && g.is(id::IN_MELEE, me);
        let index = || g.0.call(id::PLAYER_INDEX, &[]).map_or(0, |r| r[0] & 0xFFFF_FFFF);
        if aiming || g.yes(id::FREE_AIM, &[index()]) {
            return Some(AFTER_AIM);
        }
        let gone = g.is(id::DEAD, me)
            || g.yes(id::ARRESTED, &[me[0], me[1], 1])
            || [id::CUTSCENE, id::FADING_OUT, id::FADED_OUT].into_iter().any(|n| g.yes(n, &[]));
        gone.then_some(AFTER_AIM)
    }

    fn start(&mut self, g: &Game, me: Entity, mode: usize, choices: &[usize; CHOICES], radar: &Radar, cue: Cue) -> Option<String> {
        let car = g.vehicle(me);
        let who = if car == NONE { me } else { car };
        if let Some(rest) = self.stopped(g, me, who, mode, radar, cue) {
            self.wait = if self.asked { RETRY } else { rest.min(START) };
            return None;
        }
        // Uma missão com câmera própria fica com ela.
        if g.0.call(id::GAME_CAM, &[]).is_some_and(|r| r[0] & 0xFF == 0) {
            self.wait = START;
            return None;
        }
        let mut s = read(g, who, car != NONE)?;
        let ahead = s.vel[1] * s.yaw.cos() - s.vel[0] * s.yaw.sin();
        // Parado, de ré ou no meio de uma curva, a câmera de fora só atrapalharia.
        if !self.asked && (ahead < if s.car { 5.0 } else { 1.0 } || cue.steer.abs() > 0.5 && !cue.autopilot) {
            return None;
        }
        s.half = size(g, who, s.car);
        if s.speed() > 3.0 {
            s.yaw = (-s.vel[0]).atan2(s.vel[1]);
        }
        (self.subject, self.me, self.speed) = (Some(s), me, s.speed());
        let pace = &PACES[choices[Choice::Cuts as usize]];
        self.left = if cue.autopilot { AUTO_SHOTS } else { pace.shots };
        if !self.cut(g, pace.shot, radar) {
            self.wait = NO_ROOM;
            self.subject = None;
            if self.unknown >= 30 {
                self.refused = true;
                return Some("Não dá para conferir as paredes: o diretor não vai filmar".into());
            }
            return None;
        }
        self.unknown = 0;
        let refuse = |d: &mut Self| {
            d.forget();
            d.refused = true;
            Some("O jogo não liberou a câmera".into())
        };
        let (Some(at), Some(rot)) = (g.vec(id::CAM_COORD, &[]), g.vec(id::CAM_ROTATION, &[2])) else { return refuse(self) };
        self.degrees = in_degrees(rot, at, s.at);
        let Some(cam) = g.0.camera() else { return refuse(self) };
        if !self.mark.exists()
            && let Err(e) = std::fs::write(&self.mark, std::process::id().to_string())
        {
            g.0.log(&format!("diretor: sem marca para recuperar: {e}"));
        }
        self.cam = Some(cam);
        self.ticks = 0;
        // Sem isto o primeiro quadro ficaria parado enquanto o carro anda.
        self.timer = g.0.call(id::GAME_TIMER, &[]).map(|r| r[0] as u32 as i32);
        self.clock = Some(Instant::now());
        self.show(g, 0.0, choices);
        g.run(id::CAM_ACTIVE, &[u64::from(cam), 1]);
        if !g.run(id::RENDER_CAMS, &[1, 0, 0, 1, 0, 0]) {
            self.release(g);
            return refuse(self);
        }
        None
    }

    /// Um quadro de filme. Responde quanto esperar quando a câmera tem que voltar.
    #[allow(clippy::too_many_arguments)]
    fn film_tick(&mut self, g: &Game, me: Entity, dt: f32, mode: usize, choices: &[usize; CHOICES], radar: &Radar, cue: Cue) -> Option<f32> {
        let pace = &PACES[choices[Choice::Cuts as usize]];
        let rest = if cue.autopilot { AUTO_REST } else { pace.rest };
        let old = self.subject?;
        let car = g.vehicle(me);
        let who = if car == NONE { me } else { car };
        // Saiu do carro, trocou de carro ou de personagem.
        if me != self.me || who != old.who {
            return Some(rest);
        }
        if let Some(rest) = self.stopped(g, me, who, mode, radar, cue) {
            return Some(rest);
        }
        self.total += dt;
        // O relógio do jogo parou: pausa ou carregamento.
        let step = match g.0.call(id::GAME_TIMER, &[]) {
            Some([now, _]) => {
                let now = now as u32 as i32;
                let gone = self.timer.replace(now).map_or(0, |t| now.wrapping_sub(t));
                self.paused = if gone == 0 { self.paused + dt } else { 0.0 };
                if !(0..=500).contains(&gone) || self.paused > 0.4 {
                    return Some(START);
                }
                gone as f32 / 1000.0
            }
            None => dt,
        };
        let Some(now) = read(g, who, old.car) else { return Some(rest) };
        if self.total > LONGEST || distance(now.at, old.at) > 15.0 + old.speed() * 0.6 {
            return Some(rest);
        }
        let s = steady(&old, &now, step);
        self.subject = Some(s);
        let speed = now.speed();
        let was = std::mem::replace(&mut self.speed, speed);
        let ahead = now.vel[1] * now.yaw.cos() - now.vel[0] * now.yaw.sin();
        self.still = if speed < 1.0 { self.still + dt } else { 0.0 };
        if self.still > 2.5 || s.car && ahead < -1.5 {
            return Some(rest);
        }
        self.slow = (self.slow - dt).max(0.0);
        if s.car && step > 0.0 && self.slow_wait <= 0.0 && crashed(was, speed, step) {
            (self.slow, self.slow_wait) = (SLOW_TIME, SLOW_AGAIN);
        }
        self.air = if s.car && g.is(id::IN_AIR, who) { self.air + step } else { 0.0 };
        self.watch(g, dt, radar);

        self.ticks = self.ticks.wrapping_add(1);
        let shot = self.shot.as_mut()?;
        shot.t += dt;
        let (t, plan) = (shot.t, shot.plan);
        let far = distance(shot.spot, s.at);
        shot.closest = shot.closest.min(far);
        shot.landed = if self.air > 0.0 { 0.0 } else { shot.landed + dt };
        let over = match plan {
            // Passou e sumiu na distância, ou tomou outro caminho.
            Plan::Road => t >= shot.length + 2.0 || far > shot.closest + 45.0 || far > 130.0,
            Plan::Leap => t >= shot.length || shot.landed > 0.9,
            _ => t >= shot.length,
        };
        // A batida em câmera lenta não é cortada pelo relógio; por parede, sim.
        let over = over && self.slow <= 0.0;
        // O carro decolou: o salto tem plano próprio, uma vez.
        let leap = plan != Plan::Leap && t > 1.0 && (0.25..1.0).contains(&self.air) && s.speed() > 9.0;
        let blocked = self.check(g, &s, dt);
        if blocked == Way::Wall && t < 0.8 || blocked == Way::Unknown {
            // Dois cortes seguidos são pior que a câmera de sempre.
            return Some(rest);
        }
        if leap && blocked == Way::Clear {
            let kept = self.shot;
            if !self.try_plan(g, &s, Plan::Leap, 4.0) {
                self.shot = kept;
            }
        } else if over || blocked == Way::Wall {
            self.left = self.left.saturating_sub(u32::from(over));
            if self.left == 0 || !self.cut(g, pace.shot, radar) {
                return Some(rest);
            }
        }
        self.show(g, dt, choices);
        None
    }

    /// Paredes, chão e o que passa na frente: uma pergunta por quadro, em rodízio.
    fn check(&mut self, g: &Game, s: &Subject, dt: f32) -> Way {
        let (Some(shot), Some(pose)) = (self.shot.as_mut(), self.pose) else { return Way::Unknown };
        let found = match self.ticks % 3 {
            0 => way(g, s, pose.at, false),
            1 => {
                let next = s.later(AHEAD);
                let u = (shot.t + AHEAD) / shot.length;
                let (mut at, ..) = frame(shot.plan, &next, shot.side, u, shot.spot);
                at[2] = at[2].max(shot.floor);
                // Lá na frente só parede importa: o trânsito terá andado.
                match way(g, &next, at, true) {
                    Way::Passing => return Way::Clear,
                    other => other,
                }
            }
            _ => {
                if shot.plan != Plan::Road && shot.plan != Plan::High {
                    let to = [0, 1].map(|i| pose.at[i] + s.vel[i] * 0.1);
                    if let Some(z) = g.ground_z(to[0], to[1], pose.at[2] + 1.2) {
                        let k = 1.0 - (-dt * 3.0 / if z + CLEARANCE > shot.floor { 0.08 } else { 0.5 }).exp();
                        shot.floor += (z + CLEARANCE - shot.floor) * k;
                    }
                }
                return Way::Clear;
            }
        };
        match found {
            Way::Passing => {
                shot.covered += dt * 3.0;
                if shot.covered >= COVERED { Way::Wall } else { Way::Clear }
            }
            Way::Clear => {
                if self.ticks.is_multiple_of(3) {
                    shot.covered = 0.0;
                }
                Way::Clear
            }
            other => other,
        }
    }

    /// O olhar escorrega um pouco para a viatura mais perto.
    fn watch(&mut self, g: &Game, dt: f32, radar: &Radar) {
        let front = self.shot.is_some_and(|s| s.plan == Plan::Front);
        let cop = radar.closest().filter(|p| front && g.exists(p.car)).and_then(|p| g.coords(p.car));
        if let Some(at) = cop {
            self.cop = at;
        }
        self.pull += (f32::from(u8::from(cop.is_some())) - self.pull) * (1.0 - (-dt / 0.6).exp());
    }

    /// Escolhe o próximo plano que cabe aqui; falso se nenhum cabe.
    fn cut(&mut self, g: &Game, length: f32, radar: &Radar) -> bool {
        let Some(s) = self.subject else { return false };
        let speed = s.speed();
        let cop = radar.closest().is_some_and(|p| p.far < 45.0);
        let action = length < 5.0;
        let mut odds = PLANS.map(|p| match p {
            Plan::Wheel => if speed < 45.0 { 1.5 + f32::from(u8::from(action)) } else { 0.6 },
            Plan::Front => if cop { 4.0 } else { 1.0 },
            Plan::High => 1.0 + 1.2 * f32::from(u8::from(radar.stars >= 3)) + 0.6 * f32::from(u8::from(speed > 35.0)),
            Plan::Road => if s.car && speed > 12.0 && self.air <= 0.0 { 2.0 } else { 0.0 },
            Plan::Far => 1.0 + 0.6 * f32::from(u8::from(!action)),
            Plan::Leap => if (0.25..2.0).contains(&self.air) && speed > 9.0 { 20.0 } else { 0.0 },
        });
        if let Some(last) = self.last {
            odds[last as usize] = 0.0;
        }
        for _ in 0..3 {
            let total: f32 = odds.iter().sum();
            if total <= 0.0 {
                return false;
            }
            let mut at = self.random() * total;
            let pick = PLANS.into_iter().find(|p| {
                at -= odds[*p as usize];
                at < 0.0 && odds[*p as usize] > 0.0
            });
            let Some(plan) = pick else { continue };
            if self.try_plan(g, &s, plan, length) {
                return true;
            }
            odds[plan as usize] = 0.0;
        }
        false
    }

    /// Só entra em cena com o caminho livre agora e logo à frente, dos dois lados do raio.
    fn try_plan(&mut self, g: &Game, s: &Subject, plan: Plan, length: f32) -> bool {
        let first = if self.random() < 0.5 { -1.0 } else { 1.0 };
        for side in [first, -first] {
            let Some(shot) = self.set_up(g, s, plan, side, length) else { continue };
            (self.shot, self.pose, self.last) = (Some(shot), None, Some(plan));
            self.pull = 0.0;
            return true;
        }
        false
    }

    fn set_up(&mut self, g: &Game, s: &Subject, plan: Plan, side: f32, length: f32) -> Option<Shot> {
        let mut spot = [0.0; 3];
        if plan == Plan::Road {
            spot = s.local((s.speed() * 1.9).clamp(24.0, 80.0), side * (s.half[0] + 4.5), 0.0);
            // Longe do nível da rua seria um viaduto ou um barranco.
            let z = surface(g, spot, s.at[2] + 4.0).filter(|z| (z - s.at[2]).abs() < 5.0)?;
            spot[2] = z + 0.9;
        }
        let (mut at, ..) = frame(plan, s, side, 0.0, spot);
        let mut floor = f32::MIN;
        if !matches!(plan, Plan::Road | Plan::High) {
            // Sem chão embaixo, a câmera estaria enterrada.
            floor = surface(g, at, at[2].max(s.at[2]) + 1.5)? + CLEARANCE;
            // Um barranco alto não é lugar para um plano baixo.
            if floor > at[2] + 2.5 {
                return None;
            }
            at[2] = at[2].max(floor);
        }
        let next = s.later(AHEAD);
        let (mut then, ..) = frame(plan, &next, side, AHEAD / length, spot);
        then[2] = then[2].max(floor);
        for (s, at, back) in [(s, at, false), (s, at, true), (&next, then, true)] {
            match way(g, s, at, back) {
                Way::Clear => {}
                Way::Unknown => {
                    self.unknown += 1;
                    return None;
                }
                _ => return None,
            }
        }
        Some(Shot { plan, side, t: 0.0, length, spot, floor, covered: 0.0, closest: f32::MAX, landed: 0.0 })
    }

    fn show(&mut self, g: &Game, dt: f32, choices: &[usize; CHOICES]) {
        let (Some(cam), Some(shot), Some(s)) = (self.cam, self.shot, self.subject) else { return };
        let (mut at, mut look, fov) = frame(shot.plan, &s, shot.side, shot.t / shot.length, shot.spot);
        at[2] = at[2].max(shot.floor);
        if shot.plan == Plan::Front && self.pull > 0.01 {
            // No máximo uns metros, ou o seu carro sairia do quadro.
            let away = distance(self.cop, look).max(0.1);
            let k = self.pull * (away * 0.25).min(4.0) / away;
            look = [0, 1, 2].map(|i| lerp(look[i], self.cop[i], k));
        }
        let mut pose = Pose { at, yaw: 0.0, pitch: 0.0, roll: 0.0, fov };
        let mut turn = 1.0;
        if let Some(old) = self.pose {
            (pose.yaw, pose.pitch) = (old.yaw, old.pitch);
            pose.fov = old.fov + (fov - old.fov) * (1.0 - (-dt / 0.2).exp());
            // Só a câmera parada gira devagar, como quem acompanha com a mão.
            if shot.plan == Plan::Road {
                turn = 1.0 - (-dt / 0.06).exp();
            }
        }
        pose.towards(look, turn);
        self.pose = Some(pose);
        put(g, cam, self.degrees, pose);
        let hide = choices[Choice::FilmHud as usize] == 0;
        if hide != self.hidden || hide && self.ticks.is_multiple_of(HUD_EVERY) {
            g.run(id::HUD_ON, &[u64::from(!hide)]);
            self.hidden = hide;
        }
    }
}

fn destroy(g: &Game, cam: u32) {
    g.run(id::CAM_ACTIVE, &[u64::from(cam), 0]);
    g.run(id::CAM_DESTROY, &[u64::from(cam), 1]);
}

/// Chão ou água, o que estiver mais alto.
fn surface(g: &Game, at: [f32; 3], from: f32) -> Option<f32> {
    let ground = g.ground_z(at[0], at[1], from);
    let water = g.water_z(at[0], at[1]).filter(|w| *w < from);
    ground.into_iter().chain(water).reduce(f32::max)
}

fn read(g: &Game, who: Entity, car: bool) -> Option<Subject> {
    let at = g.coords(who)?;
    let vel = g.vec(id::VELOCITY, &[who[0], who[1], 0])?;
    let yaw = g.float(id::HEADING, &who)?;
    Some(Subject { who, car, at, vel, yaw, half: [1.0, 2.4] })
}

/// Meia largura e meio comprimento do modelo.
fn size(g: &Game, who: Entity, car: bool) -> [f32; 2] {
    if !car {
        return [0.3, 0.3];
    }
    let (mut lo, mut hi) = (Out::new(), Out::new());
    let model = g.0.call(id::MODEL, &who).map_or(0, |r| r[0]);
    g.run(id::MODEL_SIZE, &[model, lo.ptr(), hi.ptr()]);
    let side = |shift: u32| {
        let read = |o: &Out| f32::from_bits((o.0[0] >> shift) as u32);
        read(&lo).abs().max(read(&hi).abs())
    };
    let (w, l) = (side(0), side(32));
    if !(w.is_finite() && l.is_finite()) || w < 0.2 || l < 0.4 {
        return [1.0, 2.4];
    }
    [w.clamp(0.4, 4.0), l.clamp(0.9, 9.0)]
}

/// Anda com a velocidade e corrige aos poucos: segue sem atraso e sem os trancos da suspensão.
fn steady(old: &Subject, now: &Subject, dt: f32) -> Subject {
    let ease = |tau: f32| 1.0 - (-dt / tau).exp();
    let mut s = *old;
    for i in 0..3 {
        s.vel[i] += (now.vel[i] - s.vel[i]) * ease(if i == 2 { 0.25 } else { 0.12 });
        s.at[i] += s.vel[i] * dt;
        s.at[i] += (now.at[i] - s.at[i]) * ease(if i == 2 { 0.16 } else { 0.10 });
    }
    // Andando, vale para onde vai; quase parado, para onde aponta.
    let way = if now.speed() > 3.0 { (-now.vel[0]).atan2(now.vel[1]) } else { now.yaw };
    s.yaw = wrap(s.yaw + wrap(way - s.yaw) * ease(if s.car { 0.35 } else { 0.6 })).clamp(-PI, PI);
    s
}
