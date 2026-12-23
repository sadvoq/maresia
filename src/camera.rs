//! Câmera livre: sai do personagem, voa pelo controle, gira em volta e passa por pontos marcados.
//! As chamadas, a velocidade e a curva do analógico são as de `freecam.cpp` do Kerosene (MIT); a
//! câmera em si nasce do mesmo jeito que a do estúdio.

use std::f32::consts::{PI, TAU};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use pengvin_mod::input::{
    PAD_A, PAD_ALL_BUTTONS, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER,
    PAD_MENU, PAD_RIGHT_SHOULDER, PAD_RIGHT_THUMB, PAD_X, PAD_Y, Pad,
};

use crate::game::{Entity, Game, NONE, distance, f, id, vector};
use crate::menu::{CHOICES, Choice, Command, Menu, TOGGLES, Toggle};

pub const MOST_POINTS: usize = 8;
const SPEED: f32 = 10.0;
/// Na ordem de `Choice::CamSpeed`.
const SPEEDS: [f32; 4] = [1.0, 3.0, 8.0, 0.3];
/// Segundos para a câmera alcançar o que o analógico pede, na ordem de `Choice::CamSmooth`.
const SMOOTH: [f32; 3] = [0.15, 0.55, 0.0];
/// Na ordem de `Choice::CamTime`. 0.01 é o mais lento que o jogo aceita; zero trava.
const TIMES: [f32; 5] = [1.0, 0.5, 0.25, 0.1, 0.01];
pub const STOPPED: usize = TIMES.len() - 1;
const LENGTHS: [f32; 5] = [6.0, 10.0, 20.0, 40.0, 3.0];
/// Radianos por segundo em volta do alvo, na ordem de `Choice::CamOrbit`.
const ORBITS: [f32; 4] = [0.25, 0.6, 0.1, 0.0];
const YAW_RATE: f32 = 150.0 * PI / 180.0;
const PITCH_RATE: f32 = 100.0 * PI / 180.0;
const ROLL_RATE: f32 = 40.0 * PI / 180.0;
const ZOOM_RATE: f32 = 40.0;
const FOV: f32 = 60.0;
const FOVS: (f32, f32) = (10.0, 120.0);
const STEEP: f32 = 89.0 * PI / 180.0;
/// Mais longe que isso o jogo pode tirar o chão de baixo de você: a pé e num veículo.
const LEASH: [f32; 2] = [500.0, 150.0];
const MOUSE: f32 = 0.0025;
const SLOW: u32 = 15;

/// Eixos de -1 a 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticks {
    pub forward: f32,
    pub right: f32,
    pub up: f32,
    /// Para a direita e para cima.
    pub turn: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub roll: f32,
    /// 1 acelera, -1 vai devagar.
    pub pace: f32,
}

/// O que as threads do controle e do teclado contam para a de script, sem trava.
#[derive(Default)]
pub struct Lens {
    on: AtomicBool,
    /// Gravando: nada do Maresia na tela.
    clean: AtomicBool,
    /// Um grupo para o teclado e um para o controle.
    quiet: AtomicBool,
    axes: [[AtomicU32; 8]; 2],
    mouse: [AtomicU32; 2],
    level: AtomicBool,
    prev: AtomicU32,
}

/// Depois da zona morta, começa fino e termina rápido.
fn curve(v: f32) -> f32 {
    let a = v.abs().min(1.0);
    if a < 0.15 {
        return 0.0;
    }
    let k = (a - 0.15) / 0.85;
    (k * (0.35 + 0.65 * k * k)).copysign(v)
}

impl Lens {
    pub fn on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }
    pub fn clean(&self) -> bool {
        self.on() && self.clean.load(Ordering::Relaxed)
    }
    /// Num giro ou trajeto, nem os avisos aparecem.
    pub fn quiet(&self) -> bool {
        self.clean() && self.quiet.load(Ordering::Relaxed)
    }
    fn set(&self, on: bool) {
        if !on {
            for source in 0..2 {
                self.steer(source, Sticks::default());
            }
            self.mouse.iter().for_each(|m| m.store(0, Ordering::Relaxed));
            self.level.store(false, Ordering::Relaxed);
            self.clean.store(false, Ordering::Relaxed);
        }
        self.on.store(on, Ordering::Release);
    }
    /// `source`: 0 é o teclado, 1 é o controle.
    pub fn steer(&self, source: usize, s: Sticks) {
        let all = [s.forward, s.right, s.up, s.turn, s.tilt, s.zoom, s.roll, s.pace];
        for (cell, v) in self.axes[source].iter().zip(all) {
            cell.store(v.clamp(-1.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }
    pub fn mouse(&self, dx: i32, dy: i32) {
        for (cell, d) in self.mouse.iter().zip([dx, dy]) {
            cell.fetch_add(d as u32, Ordering::Relaxed);
        }
    }
    /// O botão que fechou a câmera só chega ao jogo depois de solto.
    pub fn leftover(&self, buttons: u32) -> u32 {
        self.prev.fetch_and(buttons, Ordering::Relaxed) & buttons
    }
    fn sticks(&self) -> Sticks {
        let axis = |i: usize| {
            let sum: f32 = self.axes.iter().map(|a| f32::from_bits(a[i].load(Ordering::Relaxed))).sum();
            sum.clamp(-1.0, 1.0)
        };
        Sticks {
            forward: axis(0),
            right: axis(1),
            up: axis(2),
            turn: axis(3),
            tilt: axis(4),
            zoom: axis(5),
            roll: axis(6),
            pace: axis(7),
        }
    }

    /// Com a câmera ligada o controle inteiro é dela. Devolve os botões que o jogo não deve ver.
    pub fn pad(&self, menu: &mut Menu, pad: &mut Pad, buttons: u32) -> u32 {
        let pressed = buttons & !self.prev.swap(buttons, Ordering::Relaxed);
        // Com o menu aberto os botões são dele, e os analógicos seguem movendo a câmera.
        let held = if menu.open { 0 } else { buttons };
        let axis = |up: u32, down: u32| f32::from(u8::from(held & up != 0)) - f32::from(u8::from(held & down != 0));
        self.steer(1, Sticks {
            forward: curve(pad.left_y),
            right: curve(pad.left_x),
            up: pad.right_trigger - pad.left_trigger,
            turn: curve(pad.right_x),
            tilt: curve(pad.right_y),
            zoom: axis(PAD_DPAD_UP, PAD_DPAD_DOWN),
            roll: axis(PAD_DPAD_RIGHT, PAD_DPAD_LEFT),
            pace: axis(PAD_RIGHT_SHOULDER, PAD_LEFT_SHOULDER),
        });
        if !menu.open {
            if pressed & PAD_B != 0 {
                menu.toggles[Toggle::FreeCam as usize] = false;
            }
            if pressed & PAD_A != 0 {
                menu.push(Command::CamMark);
            }
            if pressed & PAD_X != 0 {
                menu.push(Command::CamPlay);
            }
            if pressed & PAD_Y != 0 {
                let time = &mut menu.choices[Choice::CamTime as usize];
                *time = if *time == STOPPED { 0 } else { STOPPED };
            }
            if pressed & PAD_RIGHT_THUMB != 0 {
                self.level.store(true, Ordering::Relaxed);
            }
        }
        (pad.left_x, pad.left_y, pad.right_x, pad.right_y) = (0.0, 0.0, 0.0, 0.0);
        (pad.left_trigger, pad.right_trigger) = (0.0, 0.0);
        PAD_ALL_BUTTONS & !PAD_MENU
    }
}

/// Onde a câmera está e para onde olha. Ângulos em radianos, abertura em graus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

pub(crate) fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// A volta curta de `from` até `to`.
fn near(from: f32, to: f32) -> f32 {
    from + wrap(to - from)
}

impl Pose {
    fn forward(&self) -> [f32; 3] {
        let (level, up) = (self.pitch.cos(), self.pitch.sin());
        [-self.yaw.sin() * level, self.yaw.cos() * level, up]
    }
    pub(crate) fn towards(&mut self, to: [f32; 3], k: f32) {
        let d = [0, 1, 2].map(|i| to[i] - self.at[i]);
        let flat = d[0].hypot(d[1]);
        if flat.max(d[2].abs()) < 0.05 {
            return;
        }
        self.yaw = wrap(self.yaw + wrap((-d[0]).atan2(d[1]) - self.yaw) * k);
        self.pitch += (d[2].atan2(flat).clamp(-STEEP, STEEP) - self.pitch) * k;
    }
    fn line(&self) -> [f32; 7] {
        [self.at[0], self.at[1], self.at[2], self.yaw, self.pitch, self.roll, self.fov]
    }
}

/// A curva que passa por todos os pontos; `t` de 0 a 1. Trechos longos levam mais tempo, e a
/// velocidade não dá saltos de um para o outro.
pub fn along(points: &[Pose], t: f32) -> Option<Pose> {
    let (first, last) = (*points.first()?, points.len() - 1);
    if last == 0 {
        return Some(first);
    }
    let mut lines: Vec<[f32; 7]> = points.iter().map(Pose::line).collect();
    let mut knots = vec![0.0f32];
    for i in 1..lines.len() {
        for angle in [3, 5] {
            lines[i][angle] = near(lines[i - 1][angle], lines[i][angle]);
        }
        let (a, b) = (lines[i - 1], lines[i]);
        // Virar também leva tempo: 1 radiano conta como 4 metros.
        let turn = (b[3] - a[3]).abs() + (b[4] - a[4]).abs() + (b[5] - a[5]).abs();
        let step = distance([a[0], a[1], a[2]], [b[0], b[1], b[2]]) + 4.0 * turn + (b[6] - a[6]).abs() * 0.1;
        knots.push(knots[i - 1] + step.max(0.05));
    }
    let t = t.clamp(0.0, 1.0);
    // Sai e chega devagar.
    let at = t * t * (3.0 - 2.0 * t) * knots[last];
    let i = knots.iter().rposition(|k| *k <= at).unwrap_or(0).min(last - 1);
    let (h, s) = (knots[i + 1] - knots[i], (at - knots[i]) / (knots[i + 1] - knots[i]));
    let slope = |i: usize, c: usize| {
        let (a, b) = (i.saturating_sub(1), (i + 1).min(last));
        (lines[b][c] - lines[a][c]) / (knots[b] - knots[a])
    };
    let v: [f32; 7] = std::array::from_fn(|c| {
        let (s2, s3) = (s * s, s * s * s);
        (2.0 * s3 - 3.0 * s2 + 1.0) * lines[i][c]
            + (s3 - 2.0 * s2 + s) * h * slope(i, c)
            + (3.0 * s2 - 2.0 * s3) * lines[i + 1][c]
            + (s3 - s2) * h * slope(i + 1, c)
    });
    Some(Pose {
        at: [v[0], v[1], v[2]],
        yaw: wrap(v[3]),
        pitch: v[4].clamp(-STEEP, STEEP),
        roll: wrap(v[5]),
        fov: v[6].clamp(FOVS.0, FOVS.1),
    })
}

enum Shot {
    Free,
    /// Em volta de você ou do seu carro.
    Orbit { angle: f32, away: f32, high: f32 },
    Path { t: f32 },
}

pub struct Camera {
    pub lens: Arc<Lens>,
    cam: Option<u32>,
    pose: Pose,
    /// Velocidades já suavizadas: três de mover, virar, inclinar, zoom e rolagem.
    speed: [f32; 7],
    shot: Shot,
    points: Vec<Pose>,
    me: Entity,
    frozen: Entity,
    degrees: bool,
    /// Fechou sozinha, ou nem abriu: só tenta de novo depois de desligar e ligar.
    refused: bool,
    /// O menu precisa desligar a opção.
    close: bool,
    clock: Option<Instant>,
    hand: f32,
    ticks: u32,
    /// Existe enquanto a câmera está fora do lugar: serve para devolver se o mod for recarregado.
    mark: PathBuf,
    leftover: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            lens: Arc::default(),
            cam: None,
            pose: Pose { at: [0.0; 3], yaw: 0.0, pitch: 0.0, roll: 0.0, fov: FOV },
            speed: [0.0; 7],
            shot: Shot::Free,
            points: Vec::new(),
            me: NONE,
            frozen: NONE,
            degrees: false,
            refused: false,
            close: false,
            clock: None,
            hand: 0.0,
            ticks: 0,
            mark: PathBuf::new(),
            leftover: false,
        }
    }
}

impl Camera {
    pub fn new(mark: PathBuf) -> Self {
        // O mesmo processo: o mod saiu e voltou com a câmera ainda presa.
        let mine = crate::data::read_text(&mark).is_some_and(|t| t.trim() == std::process::id().to_string());
        if !mine {
            let _ = std::fs::remove_file(&mark);
        }
        Self { mark, leftover: mine, ..Self::default() }
    }

    pub fn on(&self) -> bool {
        self.cam.is_some() && !self.refused
    }

    /// Verdadeiro uma vez, quando a câmera fechou sem ninguém desligar a opção.
    pub fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.close)
    }

    /// A velocidade do jogo enquanto a câmera está ligada, se ela pediu outra.
    pub fn time(&self, choices: &[usize; CHOICES]) -> Option<f32> {
        let pick = choices[Choice::CamTime as usize];
        (self.on() && pick != 0).then(|| TIMES[pick])
    }

    /// Carregando: devolve já o que é do jogo inteiro. A câmera e o personagem ficam para depois.
    pub fn lost(&mut self, g: &Game) {
        if self.cam.is_none() || self.refused {
            return;
        }
        (self.refused, self.close) = (true, true);
        self.lens.set(false);
        give_back(g);
        g.run(id::TIME_SCALE, &[f(1.0)]);
    }

    fn open(&mut self, g: &Game, me: Entity) -> Result<(), &'static str> {
        let (Some(at), Some(rot), Some(here)) =
            (g.vec(id::CAM_COORD, &[]), g.vec(id::CAM_ROTATION, &[2]), g.coords(me))
        else {
            return Err("Personagem indisponível agora");
        };
        let Some(cam) = g.0.camera() else { return Err("O jogo não liberou a câmera") };
        self.degrees = in_degrees(rot, at, here);
        let k = if self.degrees { PI / 180.0 } else { 1.0 };
        self.pose = Pose {
            at,
            yaw: wrap(rot[2] * k),
            pitch: (rot[0] * k).clamp(-STEEP, STEEP),
            roll: 0.0,
            fov: FOV,
        };
        (self.cam, self.me, self.shot, self.speed) = (Some(cam), me, Shot::Free, [0.0; 7]);
        (self.clock, self.ticks, self.hand) = (None, 0, 0.0);
        self.lens.set(true);
        if let Err(e) = std::fs::write(&self.mark, std::process::id().to_string()) {
            g.0.log(&format!("câmera: sem marca para recuperar: {e}"));
        }
        self.apply(g, self.pose);
        g.run(id::CAM_ACTIVE, &[u64::from(cam), 1]);
        g.run(id::RENDER_CAMS, &[1, 0, 0, 1, 0, 0]);
        Ok(())
    }

    fn release(&mut self, g: &Game) {
        self.lens.set(false);
        give_back(g);
        if let Some(cam) = self.cam.take() {
            g.run(id::CAM_ACTIVE, &[u64::from(cam), 0]);
            g.run(id::CAM_DESTROY, &[u64::from(cam), 1]);
        }
        let frozen = std::mem::replace(&mut self.frozen, NONE);
        if g.exists(frozen) {
            g.on(id::FREEZE, frozen, &[0]);
        }
        let _ = std::fs::remove_file(&self.mark);
    }

    /// Os pedidos do menu e do controle. `take` já ligou a opção para os que precisam da câmera.
    pub fn command(&mut self, g: &Game, me: Entity, c: Command) -> String {
        if matches!(c, Command::CamClear) {
            self.stop_path();
            self.points.clear();
            return "Pontos apagados".into();
        }
        if matches!(c, Command::CamUndo) {
            self.stop_path();
            return match self.points.pop() {
                Some(_) => format!("Pontos marcados: {}", self.points.len()),
                None => "Nenhum ponto marcado".into(),
            };
        }
        if matches!(c, Command::CamPlay) && self.points.len() < 2 {
            return "Marque pelo menos dois pontos".into();
        }
        if !self.on() {
            self.refused = false;
            if self.cam.is_some() {
                self.release(g);
            }
            if let Err(why) = self.open(g, me) {
                (self.refused, self.close) = (true, true);
                return why.into();
            }
        }
        match c {
            Command::CamMark => {
                if self.points.len() >= MOST_POINTS {
                    return format!("São no máximo {MOST_POINTS} pontos");
                }
                self.points.push(self.pose);
                format!("Ponto {} marcado", self.points.len())
            }
            Command::CamPlay => {
                if self.stop_path() {
                    return "Trajeto parado".into();
                }
                self.shot = Shot::Path { t: 0.0 };
                "Passando pelos pontos".into()
            }
            _ => {
                if matches!(self.shot, Shot::Orbit { .. }) {
                    self.shot = Shot::Free;
                    return "Parou de girar".into();
                }
                let Some((at, size)) = target(g, me) else { return "Personagem indisponível agora".into() };
                let (dx, dy) = (self.pose.at[0] - at[0], self.pose.at[1] - at[1]);
                self.shot = Shot::Orbit { angle: dy.atan2(dx), away: size, high: size * 0.3 };
                "Girando em volta".into()
            }
        }
    }

    fn stop_path(&mut self) -> bool {
        let playing = matches!(self.shot, Shot::Path { .. });
        if playing {
            (self.shot, self.speed) = (Shot::Free, [0.0; 7]);
        }
        playing
    }

    pub fn tick(
        &mut self,
        g: &Game,
        me: Entity,
        dt: f32,
        on: &[bool; TOGGLES],
        choices: &[usize; CHOICES],
        flying: bool,
    ) -> Option<String> {
        if std::mem::take(&mut self.leftover) {
            give_back(g);
            g.run(id::TIME_SCALE, &[f(1.0)]);
            g.on(id::FREEZE, me, &[0]);
            let _ = std::fs::remove_file(&self.mark);
        }
        let is = |t: Toggle| on[t as usize];
        if self.refused {
            if self.cam.is_some() {
                self.release(g);
            }
            self.refused = is(Toggle::FreeCam);
            return None;
        }
        if !is(Toggle::FreeCam) {
            self.cam?;
            self.release(g);
            return Some("Câmera de volta ao normal".into());
        }
        let mut note = None;
        if self.cam.is_none() {
            if let Err(why) = self.open(g, me) {
                (self.refused, self.close) = (true, true);
                return Some(why.into());
            }
            note = Some("Câmera livre: B sai, A marca ponto, X passa por eles, Y para o tempo".into());
        } else if self.me != me {
            self.release(g);
            (self.refused, self.close) = (true, true);
            return Some("Câmera de volta ao normal".into());
        }
        // Com o jogo em câmera lenta, a câmera segue no tempo de verdade.
        let real = self.clock.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
        let dt = dt.max(real).clamp(0.0, 0.1);
        self.ticks = self.ticks.wrapping_add(1);
        self.hold(g, me, flying);
        self.fly(g, me, dt, is(Toggle::CamAim), choices);

        let mut shown = self.pose;
        if is(Toggle::CamHand) {
            self.hand += dt;
            shake(&mut shown, self.hand);
        }
        self.apply(g, shown);
        let clean = is(Toggle::CamClean);
        self.lens.clean.store(clean, Ordering::Relaxed);
        self.lens.quiet.store(!matches!(self.shot, Shot::Free), Ordering::Relaxed);
        if self.ticks == 1 || self.ticks.is_multiple_of(SLOW) {
            g.run(id::HUD_ON, &[u64::from(!clean)]);
        }
        note
    }

    /// Você fica parado onde está. Voando, quem segura o personagem é o voo; no carro, ele segue.
    fn hold(&mut self, g: &Game, me: Entity, flying: bool) {
        if !self.ticks.is_multiple_of(SLOW) && self.ticks != 1 {
            return;
        }
        let still = !flying && g.is(id::ON_FOOT, me) && (self.frozen == me || !g.is(id::IN_AIR, me));
        if still {
            self.frozen = me;
            g.on(id::FREEZE, me, &[1]);
        } else if self.frozen != NONE {
            let old = std::mem::replace(&mut self.frozen, NONE);
            if !flying && g.exists(old) {
                g.on(id::FREEZE, old, &[0]);
            }
        }
    }

    fn fly(&mut self, g: &Game, me: Entity, dt: f32, aim: bool, choices: &[usize; CHOICES]) {
        let s = self.lens.sticks();
        let mouse = self.lens.mouse.each_ref().map(|m| m.swap(0, Ordering::Relaxed) as i32 as f32 * MOUSE);
        if self.lens.level.swap(false, Ordering::Relaxed) {
            (self.pose.roll, self.pose.fov) = (0.0, FOV);
        }
        if let Shot::Path { t } = &mut self.shot {
            *t += dt / LENGTHS[choices[Choice::CamLength as usize]];
            let t = *t;
            if let Some(pose) = along(&self.points, t) {
                self.pose = pose;
            }
            if t >= 1.0 {
                self.stop_path();
            }
            return;
        }
        let tau = SMOOTH[choices[Choice::CamSmooth as usize]];
        let ease = |tau: f32| if tau > 0.0 { 1.0 - (-dt / tau).exp() } else { 1.0 };
        let pace = if s.pace > 0.0 { 4.0 } else if s.pace < 0.0 { 0.25 } else { 1.0 };
        let v = SPEED * SPEEDS[choices[Choice::CamSpeed as usize]] * pace;
        // Com zoom, a câmera vira mais devagar: a mira fica firme.
        let wide = self.pose.fov / FOV;
        let want = [
            s.forward * v, s.right * v, s.up * v,
            -s.turn * YAW_RATE * wide, s.tilt * PITCH_RATE * wide,
            -s.zoom * ZOOM_RATE, s.roll * ROLL_RATE,
        ];
        for (now, want) in self.speed.iter_mut().zip(want) {
            *now += (want - *now) * ease(tau);
        }
        let [forward, right, up, turn, tilt, zoom, roll] = self.speed.map(|c| c * dt);
        let p = &mut self.pose;
        p.fov = (p.fov + zoom).clamp(FOVS.0, FOVS.1);
        p.roll = wrap(p.roll + roll);
        let Some((centre, _)) = target(g, me) else { return };
        if let Shot::Orbit { angle, away, high } = &mut self.shot {
            // O analógico esquerdo chega perto e gira; os gatilhos mudam a altura.
            *angle += ORBITS[choices[Choice::CamOrbit as usize]] * dt + right / away.max(1.0);
            *away = (*away - forward).clamp(1.5, 80.0);
            *high = (*high + up).clamp(-5.0, 60.0);
            let to = [centre[0] + angle.cos() * *away, centre[1] + angle.sin() * *away, centre[2] + *high];
            let k = ease(tau.max(0.12));
            (0..3).for_each(|i| p.at[i] += (to[i] - p.at[i]) * k);
            // Com pressa o suficiente para não perder um carro rápido.
            if distance(p.at, to) > 30.0 {
                p.at = to;
            }
            p.towards(centre, 1.0);
            return;
        }
        p.yaw = wrap(p.yaw + turn - mouse[0] * wide);
        p.pitch = (p.pitch + tilt - mouse[1] * wide).clamp(-STEEP, STEEP);
        let (ahead, side) = (p.forward(), [p.yaw.cos(), p.yaw.sin(), 0.0]);
        (0..3).for_each(|i| p.at[i] += ahead[i] * forward + side[i] * right);
        p.at[2] += up;
        let far = distance(p.at, centre);
        let most = LEASH[usize::from(g.vehicle(me) != NONE)];
        if far > most {
            (0..3).for_each(|i| p.at[i] = centre[i] + (p.at[i] - centre[i]) * most / far);
        }
        if aim {
            p.towards(centre, ease(tau));
        }
    }

    fn apply(&self, g: &Game, p: Pose) {
        let Some(cam) = self.cam else { return };
        put(g, cam, self.degrees, p);
        let at = vector(p.at);
        // O jogo carrega o mundo em volta da câmera.
        g.run(id::FOCUS_AT, &[at[0], at[1], 0, 0]);
    }
}

/// Põe a câmera numa pose, com os ângulos na unidade do jogo.
pub(crate) fn put(g: &Game, cam: u32, degrees: bool, p: Pose) {
    let (cam, k) = (u64::from(cam), if degrees { 180.0 / PI } else { 1.0 });
    let (at, rot) = (vector(p.at), vector([p.pitch * k, p.roll * k, p.yaw * k]));
    g.run(id::CAM_PLACE, &[cam, at[0], at[1], 0]);
    g.run(id::CAM_ROT, &[cam, rot[0], rot[1], 2, 0]);
    g.run(id::CAM_FOV, &[cam, f(p.fov)]);
}

/// O que é do jogo inteiro: a câmera normal, o carregamento em volta de você e a tela.
pub(crate) fn give_back(g: &Game) {
    g.run(id::RENDER_CAMS, &[0, 0, 0, 1, 0, 0]);
    g.run(id::FOCUS_CLEAR, &[]);
    g.run(id::HUD_ON, &[1]);
}

/// O centro do que a câmera acompanha e a distância boa para começar.
fn target(g: &Game, me: Entity) -> Option<([f32; 3], f32)> {
    let car = g.vehicle(me);
    let (who, up, away) = if car == NONE { (me, 0.4, 4.0) } else { (car, 0.3, 8.0) };
    let at = g.coords(who)?;
    Some(([at[0], at[1], at[2] + up], away))
}

/// A unidade dos ângulos: valores grandes só existem em graus; na dúvida, a câmera normal olha para
/// você, e o resto do jogo usa radianos.
pub(crate) fn in_degrees(rot: [f32; 3], cam: [f32; 3], me: [f32; 3]) -> bool {
    if rot[0].abs() > 3.2 || rot[2].abs() > 6.4 {
        return true;
    }
    let len = distance(cam, me);
    if len < 1.0 {
        return false;
    }
    let dot = |k: f32| {
        let p = Pose { at: cam, yaw: rot[2] * k, pitch: rot[0] * k, roll: 0.0, fov: FOV };
        p.forward().iter().enumerate().map(|(i, d)| d * (me[i] - cam[i]) / len).sum::<f32>()
    };
    let (deg, rad) = (dot(PI / 180.0), dot(1.0));
    deg > 0.8 && deg - rad > 0.4
}

/// O balanço de quem segura a câmera na mão: somas de ondas lentas que nunca se repetem juntas.
fn shake(p: &mut Pose, t: f32) {
    let wave = |a: f32, b: f32, c: f32| (t * a).sin() * 0.5 + (t * b + 1.3).sin() * 0.3 + (t * c + 4.1).sin() * 0.2;
    let k = p.fov / FOV;
    p.yaw += wave(0.9, 2.3, 5.1) * 0.014 * k;
    p.pitch = (p.pitch + wave(1.1, 2.9, 6.3) * 0.012 * k).clamp(-STEEP, STEEP);
    p.roll += wave(0.7, 1.7, 3.9) * 0.010;
    p.at[2] += wave(1.3, 3.1, 4.7) * 0.02;
}
