//! Gravador de movimento: onde o carro estava, para onde virava e a que velocidade ia, em amostras de
//! 24 bytes num compasso fixo. Entre duas amostras, uma curva suave. É a base da corrida contra você,
//! do dublê e da reprise da batida.

use std::f32::consts::{PI, TAU};

use crate::game::{Entity, Game, distance, id, vector};

pub type Quat = [f32; 4];

/// Um carro num instante. A rotação é um quaternion: não dá pulo ao passar por meia-volta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub at: [f32; 3],
    pub turn: Quat,
    pub vel: [f32; 3],
}

pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Inclinar, rolar e virar, em radianos, na ordem 2 do jogo.
pub fn quat([pitch, roll, yaw]: [f32; 3]) -> Quat {
    let ((sx, cx), (sy, cy), (sz, cz)) = ((pitch * 0.5).sin_cos(), (roll * 0.5).sin_cos(), (yaw * 0.5).sin_cos());
    [sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz + sx * sy * cz, cx * cy * cz - sx * sy * sz]
}

pub fn angles([x, y, z, w]: Quat) -> [f32; 3] {
    let pitch = (2.0 * (y * z + w * x)).clamp(-1.0, 1.0).asin();
    let roll = (2.0 * (w * y - x * z)).atan2(1.0 - 2.0 * (x * x + y * y));
    let yaw = (2.0 * (w * z - x * y)).atan2(1.0 - 2.0 * (x * x + z * z));
    [pitch, roll, yaw]
}

fn between(a: Quat, b: Quat, s: f32) -> Quat {
    let same = (0..4).map(|i| a[i] * b[i]).sum::<f32>() >= 0.0;
    let q: Quat = std::array::from_fn(|i| a[i] + (if same { b[i] } else { -b[i] } - a[i]) * s);
    let len = q.iter().map(|c| c * c).sum::<f32>().sqrt();
    if len < 1e-4 { a } else { q.map(|c| c / len) }
}

/// A unidade dos ângulos do jogo: tudo indica radianos, e a direção do carro confirma.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Angles {
    pub degrees: bool,
}

impl Angles {
    fn learn(&mut self, turn: [f32; 3], heading: f32) {
        if turn[2].abs() > 6.4 || turn[0].abs() > 3.3 {
            self.degrees = true;
        } else if heading.abs() > 0.1 && wrap(turn[2] - heading).abs() < 0.03 {
            self.degrees = false;
        }
    }
}

pub fn read(g: &Game, e: Entity, a: &mut Angles) -> Option<State> {
    let at = g.coords(e)?;
    let turn = g.vec(id::ROTATION, &[e[0], e[1], 2])?;
    a.learn(turn, g.float(id::HEADING, &e).unwrap_or(0.0));
    let turn = if a.degrees { turn.map(f32::to_radians) } else { turn };
    let vel = g.vec(id::VELOCITY, &[e[0], e[1], 0]).unwrap_or([0.0; 3]);
    Some(State { at, turn: quat(turn), vel })
}

/// Põe no lugar, sem mexer na velocidade.
pub fn put(g: &Game, e: Entity, s: &State, a: Angles) -> bool {
    let turn = angles(s.turn);
    let (at, turn) = (vector(s.at), vector(if a.degrees { turn.map(f32::to_degrees) } else { turn }));
    let there = g.run(id::PLACE, &[e[0], e[1], at[0], at[1], 0, 0, 0, 0]);
    g.run(id::SET_ROTATION, &[e[0], e[1], turn[0], turn[1], 2, 1]) && there
}

pub fn push(g: &Game, e: Entity, vel: [f32; 3]) -> bool {
    let v = vector(vel);
    g.run(id::SET_VELOCITY, &[e[0], e[1], v[0], v[1]])
}

/// Devolve o carro inteiro ao instante: sem giro que sobrou, no lugar e na velocidade.
pub fn restore(g: &Game, e: Entity, s: &State, a: Angles) -> bool {
    g.run(id::SET_SPIN, &[e[0], e[1], 0, 0]);
    let there = put(g, e, s, a);
    push(g, e, s.vel) && there
}

/// O relógio do jogo: para na pausa e anda devagar na câmera lenta.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock(Option<i32>);

impl Clock {
    /// Milésimos desde a última vez. `None`: primeira vez ou um salto que não foi jogado.
    pub fn step(&mut self, g: &Game, dt: f32) -> Option<i32> {
        let Some([now, _]) = g.0.call(id::GAME_TIMER, &[]) else {
            return Some((dt.clamp(0.0, 0.25) * 1000.0) as i32);
        };
        let now = now as u32 as i32;
        let gone = now.wrapping_sub(self.0.replace(now)?);
        (0..=250).contains(&gone).then_some(gone)
    }
}

/// Uma amostra como fica na memória e no disco.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    at: [f32; 3],
    turn: u32,
    /// Centímetros por segundo.
    vel: [i16; 3],
    /// Quanto passou do compasso, em milésimos.
    late: i16,
}

pub const BYTES: usize = 24;
const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Os três menores valores em 10 bits cada; o maior se calcula.
fn pack(q: Quat) -> u32 {
    let big = (0..4).max_by(|&a, &b| q[a].abs().total_cmp(&q[b].abs())).unwrap_or(3);
    let sign = if q[big] < 0.0 { -1.0 } else { 1.0 };
    let small = (0..4).filter(|&i| i != big).map(|i| ((q[i] * sign / HALF + 1.0) * 511.5).round().clamp(0.0, 1023.0) as u32);
    small.fold(big as u32, |all, v| (all << 10) | v)
}

fn unpack(p: u32) -> Quat {
    let big = (p >> 30) as usize;
    let mut q = [0.0; 4];
    let mut sum = 0.0;
    for (n, i) in (0..4).filter(|&i| i != big).enumerate() {
        q[i] = (((p >> (20 - 10 * n)) & 1023) as f32 / 511.5 - 1.0) * HALF;
        sum += q[i] * q[i];
    }
    q[big] = (1.0f32 - sum).max(0.0).sqrt();
    q
}

impl Sample {
    pub fn new(s: &State, late: i32) -> Self {
        let vel = s.vel.map(|v| (v * 100.0).round().clamp(-32_767.0, 32_767.0) as i16);
        Self { at: s.at, turn: pack(s.turn), vel, late: late.clamp(0, 32_767) as i16 }
    }

    pub fn state(&self) -> State {
        State { at: self.at, turn: unpack(self.turn), vel: self.vel.map(|v| f32::from(v) / 100.0) }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        self.at.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(self.turn.to_le_bytes());
        self.vel.iter().chain([&self.late]).for_each(|v| out.extend(v.to_le_bytes()));
    }

    /// `None` se os números não fazem sentido.
    pub fn read(b: &[u8; BYTES]) -> Option<Self> {
        let word = |i: usize| [b[i], b[i + 1], b[i + 2], b[i + 3]];
        let half = |i: usize| i16::from_le_bytes([b[i], b[i + 1]]);
        let at = [0, 4, 8].map(|i| f32::from_le_bytes(word(i)));
        let s = Self { at, turn: u32::from_le_bytes(word(12)), vel: [16, 18, 20].map(half), late: half(22) };
        (s.late >= 0 && at.iter().all(|c| c.is_finite() && c.abs() < 50_000.0)).then_some(s)
    }
}

/// Entre duas amostras, `s` de 0 a 1 em `h` segundos: a curva respeita as duas velocidades.
fn blend(a: &State, b: &State, h: f32, s: f32) -> State {
    let mid: [f32; 3] = std::array::from_fn(|i| a.at[i] + (a.vel[i] + b.vel[i]) * 0.5 * h);
    // Uma batida ou um salto entre as duas: a reta não inventa caminho.
    let smooth = distance(mid, b.at) < 1.5;
    let (s2, s3) = (s * s, s * s * s);
    let at = std::array::from_fn(|i| {
        if !smooth {
            return a.at[i] + (b.at[i] - a.at[i]) * s;
        }
        (2.0 * s3 - 3.0 * s2 + 1.0) * a.at[i]
            + (s3 - 2.0 * s2 + s) * h * a.vel[i]
            + (3.0 * s2 - 2.0 * s3) * b.at[i]
            + (s3 - s2) * h * b.vel[i]
    });
    State { at, turn: between(a.turn, b.turn, s), vel: std::array::from_fn(|i| a.vel[i] + (b.vel[i] - a.vel[i]) * s) }
}

/// Uma gravação do começo ao fim, com tamanho máximo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tape {
    samples: Vec<Sample>,
}

/// Dez por segundo: com a curva, basta para um carro.
pub const STEP: i32 = 100;
/// Seis minutos.
pub const MOST: usize = 3600;

impl Tape {
    /// Com todo o espaço já pronto: gravar não pede memória no meio da corrida.
    pub fn ready() -> Self {
        Self { samples: Vec::with_capacity(MOST) }
    }

    pub fn from(samples: Vec<Sample>) -> Self {
        Self { samples }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// Uma cópia só com o que foi usado.
    pub fn trimmed(&self) -> Self {
        Self { samples: self.samples.as_slice().to_vec() }
    }

    fn time(&self, i: usize) -> i32 {
        i as i32 * STEP + i32::from(self.samples[i].late)
    }

    pub fn length(&self) -> i32 {
        self.samples.len().checked_sub(1).map_or(0, |i| self.time(i))
    }

    /// `now` em milésimos desde a largada. Falso quando acabou o espaço.
    pub fn feed(&mut self, now: i32, s: &State) -> bool {
        while self.samples.len() as i32 * STEP <= now {
            if self.samples.len() >= MOST {
                return false;
            }
            self.samples.push(Sample::new(s, now - self.samples.len() as i32 * STEP));
        }
        true
    }

    /// A amostra que vale em `now`.
    pub fn index(&self, now: i32) -> usize {
        let last = self.samples.len().saturating_sub(1);
        let mut i = ((now / STEP).max(0) as usize).min(last);
        while i > 0 && self.time(i) > now {
            i -= 1;
        }
        while i < last && self.time(i + 1) <= now {
            i += 1;
        }
        i
    }

    pub fn at(&self, now: i32) -> Option<State> {
        let i = self.index(now);
        let a = self.samples.get(i)?.state();
        let Some(b) = self.samples.get(i + 1) else { return Some(a) };
        let (from, to) = (self.time(i), self.time(i + 1));
        if now <= from || to <= from {
            return Some(a);
        }
        Some(blend(&a, &b.state(), (to - from) as f32 / 1000.0, (now - from) as f32 / (to - from) as f32))
    }

    /// Quando a gravação passou mais perto de `p`, só no trecho entre as amostras `from` e `to`:
    /// milésimos, distância e amostra.
    pub fn passed(&self, p: [f32; 3], from: usize, to: usize) -> Option<(i32, f32, usize)> {
        let to = to.min(self.samples.len().saturating_sub(1));
        let mut best: Option<(i32, f32, usize)> = None;
        for i in from..to {
            let (a, b) = (self.samples[i].at, self.samples[i + 1].at);
            let d: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
            let len = d.iter().map(|c| c * c).sum::<f32>();
            let s = if len < 1e-4 { 0.0 } else { ((0..3).map(|k| (p[k] - a[k]) * d[k]).sum::<f32>() / len).clamp(0.0, 1.0) };
            let far = distance(p, std::array::from_fn(|k| a[k] + d[k] * s));
            if best.is_none_or(|b| far < b.1) {
                let (t0, t1) = (self.time(i), self.time(i + 1));
                best = Some((t0 + ((t1 - t0) as f32 * s) as i32, far, i));
            }
        }
        best
    }
}

/// Os carros de um anel.
pub const LANES: usize = 5;
/// Trinta por segundo, por uns oito segundos.
const FAST: i32 = 33;
const ROWS: usize = 245;

/// Um instante de todos os carros.
#[derive(Clone, Copy, Debug)]
struct Row {
    time: i32,
    cars: [Option<Sample>; LANES],
}

/// Os últimos segundos, sempre no mesmo espaço: o mais novo cobre o mais velho.
#[derive(Clone, Debug, Default)]
pub struct Ring {
    rows: Vec<Row>,
    next: usize,
}

impl Ring {
    pub fn clear(&mut self) {
        self.rows.clear();
        self.next = 0;
    }

    /// Devolve a memória ao desligar.
    pub fn free(&mut self) {
        *self = Self::default();
    }

    pub fn holds(&self) -> usize {
        self.rows.capacity() * size_of::<Row>()
    }

    /// Já é hora de outra linha?
    pub fn due(&self, now: i32) -> bool {
        self.last().is_none_or(|r| now - r.time >= FAST)
    }

    pub fn feed(&mut self, now: i32, cars: [Option<State>; LANES]) {
        let row = Row { time: now, cars: cars.map(|s| s.map(|s| Sample::new(&s, 0))) };
        if self.rows.capacity() < ROWS {
            self.rows.reserve_exact(ROWS);
        }
        if self.rows.len() < ROWS {
            self.rows.push(row);
        } else {
            self.rows[self.next] = row;
            self.next = (self.next + 1) % ROWS;
        }
    }

    /// Outro carro passa a usar esta faixa.
    pub fn forget(&mut self, lane: usize) {
        self.rows.iter_mut().for_each(|r| r.cars[lane] = None);
    }

    /// `i` conta do mais velho.
    fn row(&self, i: usize) -> Option<&Row> {
        (i < self.rows.len()).then(|| &self.rows[(self.next + i) % self.rows.len()])
    }

    fn last(&self) -> Option<&Row> {
        self.rows.len().checked_sub(1).and_then(|i| self.row(i))
    }

    pub fn span(&self) -> Option<(i32, i32)> {
        Some((self.row(0)?.time, self.last()?.time))
    }

    /// A velocidade de um carro há `ago` milésimos.
    pub fn speed(&self, lane: usize, ago: i32) -> Option<[f32; 3]> {
        let now = self.last()?.time;
        let rows = (0..self.rows.len()).rev().filter_map(|i| self.row(i));
        let row = rows.take(30).find(|r| now - r.time >= ago)?;
        row.cars[lane].map(|s| s.state().vel)
    }

    pub fn at(&self, lane: usize, now: i32) -> Option<State> {
        let n = self.rows.len();
        // O primeiro depois de `now`; as linhas estão em ordem de tempo.
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.row(mid)?.time <= now { lo = mid + 1 } else { hi = mid }
        }
        let (a, b) = (lo.checked_sub(1).and_then(|i| self.row(i)), self.row(lo));
        let car = |r: Option<&Row>| r.and_then(|r| Some((r.time, r.cars[lane]?.state())));
        match (car(a), car(b)) {
            (Some((t0, a)), Some((t1, b))) if t1 > t0 => Some(blend(&a, &b, (t1 - t0) as f32 / 1000.0, (now - t0) as f32 / (t1 - t0) as f32)),
            (Some((_, s)), _) | (None, Some((_, s))) => Some(s),
            _ => None,
        }
    }

    /// Quantos metros o carro andou, em linha reta, entre o começo e o fim do que foi gravado dele.
    pub fn moved(&self, lane: usize) -> f32 {
        let mut all = (0..self.rows.len()).filter_map(|i| self.row(i)?.cars[lane]).map(|s| s.at);
        all.next().map_or(0.0, |first| all.map(|p| distance(p, first)).fold(0.0, f32::max))
    }
}
