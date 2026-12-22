//! Voar atravessando tudo. O movimento a pé vem de `noclip.rs` e `state.rs` do Cheat Menu do
//! PengVIn (GPL-3.0-or-later): a figura é movida na memória por uma thread própria, porque a
//! função normal de posição pode travar o jogo quando chamada todo quadro.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pengvin_mod::title::{Figure, Scene, unpack};
use pengvin_mod::{Host, LogLevel};

const POLL: Duration = Duration::from_millis(2);
const LONGEST: Duration = Duration::from_millis(50);
/// Depois de voar a pé, segura o estado de queda até a figura parar.
const LANDED_STEPS: u32 = 30;
const LANDING_MOST: Duration = Duration::from_secs(10);
const SPEED: f32 = 20.0;
const FAST: f32 = 4.0;

/// Eixos de -1 a 1 e o botão de acelerar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub forward: f32,
    pub right: f32,
    pub up: f32,
    pub fast: bool,
}

/// Estado sem trava, visto pelo controle, pela thread de script e pela thread do voo.
#[derive(Default)]
pub struct Fly {
    on: AtomicBool,
    /// A thread de script já congelou o personagem: a do voo pode mover.
    on_foot: AtomicBool,
    /// Um grupo para o teclado e um para o controle.
    axes: [[AtomicU32; 3]; 2],
    fast: [AtomicBool; 2],
    speed: AtomicU32,
    facing: [AtomicU32; 3],
}

impl Fly {
    pub fn on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }
    pub fn set(&self, on: bool, speed: f32) {
        self.speed.store(speed.to_bits(), Ordering::Relaxed);
        self.on.store(on, Ordering::Release);
    }
    pub fn on_foot(&self) -> bool {
        self.on() && self.on_foot.load(Ordering::Acquire)
    }
    pub fn set_on_foot(&self, ready: bool) {
        self.on_foot.store(ready, Ordering::Release);
    }
    /// `source`: 0 é o teclado, 1 é o controle.
    pub fn steer(&self, source: usize, m: Motion) {
        for (cell, v) in self.axes[source].iter().zip([m.forward, m.right, m.up]) {
            cell.store(v.clamp(-1.0, 1.0).to_bits(), Ordering::Relaxed);
        }
        self.fast[source].store(m.fast, Ordering::Relaxed);
    }
    fn motion(&self) -> Motion {
        let axis = |i: usize| {
            let sum: f32 =
                self.axes.iter().map(|a| f32::from_bits(a[i].load(Ordering::Relaxed))).sum();
            sum.clamp(-1.0, 1.0)
        };
        Motion {
            forward: axis(0),
            right: axis(1),
            up: axis(2),
            fast: self.fast.iter().any(|f| f.load(Ordering::Relaxed)),
        }
    }
    fn look(&self, facing: [f32; 3]) {
        for (cell, v) in self.facing.iter().zip(facing) {
            cell.store(v.to_bits(), Ordering::Relaxed);
        }
    }
    pub fn facing(&self) -> [f32; 3] {
        self.facing.each_ref().map(|c| f32::from_bits(c.load(Ordering::Relaxed)))
    }
    /// Metros por segundo para onde a câmera olha, na velocidade escolhida.
    pub fn velocity(&self) -> [f32; 3] {
        velocity(self.motion(), self.facing(), f32::from_bits(self.speed.load(Ordering::Relaxed)))
    }
}

pub fn velocity(m: Motion, facing: [f32; 3], speed: f32) -> [f32; 3] {
    let len = facing.iter().map(|c| c * c).sum::<f32>().sqrt();
    let f = if len > 1e-3 { facing.map(|c| c / len) } else { [0.0, 1.0, 0.0] };
    let level = f[0].hypot(f[1]);
    let (rx, ry) = if level > 1e-3 { (f[1] / level, -f[0] / level) } else { (1.0, 0.0) };
    let v = [
        m.forward * f[0] + m.right * rx,
        m.forward * f[1] + m.right * ry,
        m.forward * f[2] + m.up,
    ];
    let len = v.iter().map(|c| c * c).sum::<f32>().sqrt().max(1.0);
    let k = SPEED * speed * if m.fast { FAST } else { 1.0 } / len;
    v.map(|c| c * k)
}

/// Direção no chão, em radianos (0 é o norte, anti-horário).
pub fn heading(facing: [f32; 3]) -> f32 {
    (-facing[0]).atan2(facing[1])
}

pub fn spawn(
    host: Host,
    fly: Arc<Fly>,
    presents: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    if host.title_base() == 0 {
        return None;
    }
    thread::Builder::new()
        .name("maresia-voo".into())
        .spawn(move || work(host, &fly, &presents, &stop))
        .map_err(|e| host.log(LogLevel::Warn, &format!("voo: a thread não abriu: {e}")))
        .ok()
}

fn work(host: Host, fly: &Fly, presents: &AtomicU64, stop: &AtomicBool) {
    let mem = host.memory();
    let scene = Scene {
        base: host.title_base(),
        read: &|at, bytes| mem.read(at, bytes),
        // SAFETY: `Scene` confere a figura do jogador antes de cada escrita.
        write: &|at, bytes| unsafe { mem.write(at, bytes) },
    };
    let mut target = None::<([f32; 3], Figure)>;
    let mut landing = None::<(Figure, Instant, f32, u32)>;
    let mut last = Instant::now();
    let mut frame = presents.load(Ordering::Relaxed);
    while !stop.load(Ordering::Acquire) {
        // Sem voo e sem pouso, quase não gasta nada.
        let idle = !fly.on() && target.is_none() && landing.is_none();
        thread::sleep(if idle { LONGEST } else { POLL });
        let now = Instant::now();
        if idle {
            last = now;
            continue;
        }
        let current = presents.load(Ordering::Relaxed);
        if current == frame && now.duration_since(last) < LONGEST {
            continue;
        }
        frame = current;
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        fly.look(scene.camera().map_or([0.0, 1.0, 0.0], |pose| pose.rows[1]));
        let Some(figure) = scene.player() else {
            (target, landing) = (None, None);
            continue;
        };
        if !fly.on_foot() {
            if target.take().is_some_and(|(_, owner)| owner == figure) {
                landing = Some((figure, now, f32::NAN, 0));
            }
            if landing.is_some_and(|(owner, ..)| owner != figure) {
                landing = None;
            }
            if let Some((_, since, was, still)) = landing.as_mut() {
                scene.hold_on_ground(figure);
                let z = scene.position(figure).map_or(*was, |b| unpack(&b)[2]);
                *still = if (z - *was).abs() < 0.02 { *still + 1 } else { 0 };
                *was = z;
                if *still >= LANDED_STEPS || now.duration_since(*since) >= LANDING_MOST {
                    landing = None;
                }
            }
            continue;
        }
        landing = None;
        let at = match target.filter(|&(_, owner)| owner == figure) {
            Some((at, _)) => at,
            None => match scene.position(figure) {
                Some(b) => unpack(&b),
                None => continue,
            },
        };
        let v = fly.velocity();
        let next = [0, 1, 2].map(|i| at[i] + v[i] * dt);
        target = scene.place(figure, next).map(|_| (next, figure));
    }
}
