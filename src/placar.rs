//! Desafios medidos enquanto você joga, com recordes num arquivo de texto. O tempo é o do relógio
//! do jogo, que para na pausa e anda devagar na câmera lenta. Qualquer ajuda (teleporte, turbo,
//! voo, gravidade mudada) anula o que está em andamento.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::path::PathBuf;

use crate::direcao::{at_wheel, road};
use crate::game::{Entity, Game, NONE, distance, id};

macro_rules! records {
    ($($item:ident: $key:literal, $label:literal);* $(;)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(usize)]
        pub enum Record { $($item),* }
        impl Record {
            pub const ALL: &[Self] = &[$(Self::$item),*];
            /// O nome no arquivo.
            const fn key(self) -> &'static str { match self { $(Self::$item => $key),* } }
            pub const fn label(self) -> &'static str { match self { $(Self::$item => $label),* } }
        }
        pub const RECORDS: usize = Record::ALL.len();
    };
}

records!(
    Sprint100: "de_0_a_100", "0 a 100 km/h";
    Sprint200: "de_0_a_200", "0 a 200 km/h";
    TopSpeed: "velocidade_maxima", "Velocidade máxima";
    JumpLength: "salto_distancia", "Salto mais longo";
    JumpTime: "salto_tempo_no_ar", "Mais tempo no ar";
    Drift: "derrapagem", "Melhor derrapagem";
    Stars: "seis_estrelas", "Tempo com 6 estrelas";
    Rounds: "todos_contra_voce", "Rodadas vencidas";
);

pub type Table = [Option<f32>; RECORDS];

impl Record {
    const fn less_is_better(self) -> bool {
        matches!(self, Self::Sprint100 | Self::Sprint200)
    }

    pub fn show(self, v: f32) -> String {
        match self {
            Self::Sprint100 | Self::Sprint200 => format!("{v:.2} s"),
            Self::JumpTime => format!("{v:.1} s"),
            Self::TopSpeed => format!("{v:.0} km/h"),
            Self::JumpLength => format!("{v:.1} m"),
            Self::Drift => format!("{v:.0} pts"),
            Self::Stars => format!("{}:{:02}", v as u32 / 60, v as u32 % 60),
            Self::Rounds => format!("{v:.0}"),
        }
    }
}

/// Segundos sem contar nada depois de uma ajuda.
const FOUL: f32 = 3.0;
const KMH: f32 = 3.6;

struct Sprint {
    time: f32,
    done: bool,
}

struct Leap {
    from: [f32; 3],
    last: [f32; 3],
    time: f32,
    down: f32,
    top: f32,
}

/// Um salto medido: metros em linha reta no chão, segundos no ar e metros acima da saída.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub far: f32,
    pub time: f32,
    pub high: f32,
}

/// Mede os saltos, um de cada vez.
#[derive(Default)]
pub struct Air(Option<Leap>);

impl Air {
    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// O salto de agora, enquanto as rodas estão no ar.
    pub fn now(&self) -> Option<Flight> {
        self.0.as_ref().map(Leap::flight)
    }

    /// Devolve o salto quando ele acaba.
    pub fn step(&mut self, at: [f32; 3], dt: f32, speed: f32, air: bool) -> Option<Flight> {
        let Some(l) = self.0.as_mut() else {
            if air && speed > 5.0 {
                self.0 = Some(Leap { from: at, last: at, time: dt, down: 0.0, top: at[2] });
            }
            return None;
        };
        if air {
            // Um quique curto não encerra o salto, e o tempo no chão não conta.
            (l.time, l.last, l.down, l.top) = (l.time + dt, at, 0.0, l.top.max(at[2]));
            if l.time > 30.0 {
                self.0 = None;
            }
            return None;
        }
        l.down += dt;
        if l.down < 0.15 {
            return None;
        }
        self.0.take().map(|l| l.flight())
    }
}

impl Leap {
    fn flight(&self) -> Flight {
        let far = (self.last[0] - self.from[0]).hypot(self.last[1] - self.from[1]);
        Flight { far, time: self.time, high: self.top - self.from[2] }
    }
}

struct Slide {
    points: f32,
    time: f32,
    straight: f32,
}

struct Chase {
    time: f32,
    wait: f32,
    /// O jogo leva um instante para mostrar as seis.
    seen: bool,
    fair: bool,
}

#[derive(Default)]
pub struct Scores {
    best: Table,
    file: Option<PathBuf>,
    clock: Option<i32>,
    car: Entity,
    road: bool,
    ticks: u32,
    foul: f32,
    /// Segundos neste carro com as rodas no chão.
    settled: f32,
    speed: f32,
    at: Option<[f32; 3]>,
    sprint: Option<Sprint>,
    recent: VecDeque<(f32, f32)>,
    now: f32,
    peak: f32,
    leap: Air,
    slide: Option<Slide>,
    chase: Option<Chase>,
    /// Carregou no meio: fecha a contagem quando o jogador voltar.
    ended: bool,
}

impl Scores {
    pub fn open(&mut self, file: PathBuf) {
        if let Some(text) = crate::data::read_text(&file) {
            for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
                let value = value.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0);
                if let Some(r) = Record::ALL.iter().find(|r| r.key() == key.trim()) {
                    self.best[*r as usize] = value;
                }
            }
        }
        self.file = Some(file);
    }

    pub fn best(&self) -> Table {
        self.best
    }

    fn save(&self, g: &Game) {
        let Some(file) = &self.file else { return };
        let text: String = Record::ALL
            .iter()
            .filter_map(|r| Some(format!("{} = {:.3}\n", r.key(), self.best[*r as usize]?)))
            .collect();
        let part = file.with_extension("novo");
        if let Err(e) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file)) {
            g.0.log(&format!("recorde só até fechar o jogo: {e}"));
        }
    }

    pub fn clear(&mut self, g: &Game) {
        self.best = Table::default();
        self.peak = 0.0;
        self.save(g);
    }

    /// Guarda se for o melhor até hoje.
    pub fn beat(&mut self, g: &Game, r: Record, v: f32) -> bool {
        let better = |old: f32| if r.less_is_better() { v < old - 0.005 } else { v > old + 0.05 };
        if !v.is_finite() || v <= 0.0 || self.best[r as usize].is_some_and(|old| !better(old)) {
            return false;
        }
        self.best[r as usize] = Some(v);
        self.save(g);
        true
    }

    /// O que está em andamento não vale, nem o que vier nos próximos segundos.
    pub fn foul(&mut self) {
        self.foul = FOUL;
        self.drop_all();
    }

    fn drop_all(&mut self) {
        (self.sprint, self.slide, self.peak, self.at) = (None, None, 0.0, None);
        self.leap.clear();
        self.recent.clear();
    }

    pub fn lost(&mut self) {
        self.drop_all();
        (self.car, self.clock, self.settled) = (NONE, None, 0.0);
        // Morrer ou ser preso também carrega: o tempo até ali vale.
        self.ended = self.chase.is_some();
    }

    // ---- 6 estrelas ----

    pub fn chasing(&self) -> bool {
        self.chase.is_some()
    }

    pub fn chase(&mut self, fair: bool) {
        self.chase = Some(Chase { time: 0.0, wait: 1.0, seen: false, fair });
    }

    /// Fecha a contagem e diz o resultado.
    pub fn finish(&mut self, g: &Game) -> Option<String> {
        let c = self.chase.take()?;
        g.run(id::MAX_WANTED, &[5]);
        let time = Record::Stars.show(c.time);
        Some(if !c.fair {
            format!("6 estrelas: {time} (com ajuda, não vale)")
        } else if c.time >= 1.0 && self.beat(g, Record::Stars, c.time) {
            format!("Recorde! {time} com 6 estrelas")
        } else {
            format!("6 estrelas: {time}")
        })
    }

    fn chase_tick(&mut self, g: &Game, me: Entity, dt: f32, helped: bool) -> Option<String> {
        let c = self.chase.as_mut()?;
        c.fair &= !helped;
        if std::mem::take(&mut self.ended) || g.is(id::DEAD, me) {
            return self.finish(g);
        }
        let stars = g.0.call(id::WANTED, &me).map_or(0, |r| r[0] as u32);
        if stars >= 6 {
            c.seen = true;
            c.time += dt;
            return None;
        }
        c.wait -= dt;
        if c.wait <= 0.0 {
            // Você sumiu do radar: a polícia volta, e o tempo sem as seis não conta.
            c.wait = 3.0;
            six_stars(g, me);
        }
        None
    }

    // ---- por quadro ----

    /// Segundos do jogo desde o último quadro; nenhum na pausa ou depois de um salto no relógio.
    fn step(&mut self, g: &Game, dt: f32) -> Option<f32> {
        let Some([now, _]) = g.0.call(id::GAME_TIMER, &[]) else { return Some(dt).filter(|d| *d > 0.0 && *d < 0.25) };
        let now = now as u32 as i32;
        let gone = now.wrapping_sub(self.clock.replace(now)?);
        if !(0..=250).contains(&gone) {
            self.foul();
        }
        (1..=250).contains(&gone).then_some(gone as f32 / 1000.0)
    }

    /// `foul`: alguma opção está ajudando o carro; `helped`: alguma opção está te protegendo.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, g: &Game, me: Entity, car: Entity, dt: f32, on: bool, foul: bool, helped: bool) -> Vec<String> {
        let mut notes: Vec<String> = Vec::new();
        if !on && self.chase.is_none() {
            if self.car != NONE || self.clock.is_some() {
                self.drop_all();
                (self.car, self.clock, self.settled) = (NONE, None, 0.0);
            }
            return notes;
        }
        let Some(dt) = self.step(g, dt) else { return notes };
        notes.extend(self.chase_tick(g, me, dt, helped));
        if on {
            self.measure(g, me, car, dt, foul, &mut notes);
        }
        notes
    }

    fn measure(&mut self, g: &Game, me: Entity, car: Entity, dt: f32, foul: bool, notes: &mut Vec<String>) {
        if car != self.car {
            self.drop_all();
            (self.car, self.settled, self.speed, self.ticks) = (car, 0.0, 0.0, 0);
        }
        if car == NONE {
            return;
        }
        if self.ticks.is_multiple_of(30) {
            self.road = road(g, car) && at_wheel(g, me, car);
        }
        self.ticks = self.ticks.wrapping_add(1);
        if foul {
            self.foul();
        }
        let (Some(speed), Some(at)) = (g.float(id::SPEED, &car), g.coords(car)) else { return };
        let was = std::mem::replace(&mut self.speed, speed);
        let moved = self.at.replace(at).map(|old| distance(old, at));
        // Andou mais do que a velocidade explica, ou ganhou velocidade de uma vez: não foi o motor.
        if moved.is_some_and(|m| m > was.max(speed) * dt * 2.0 + 3.0) || speed - was > 60.0 * dt + 2.0 {
            self.foul();
        }
        if self.foul > 0.0 || !self.road {
            self.foul = (self.foul - dt).max(0.0);
            self.settled = 0.0;
            return;
        }
        self.now += dt;
        let air = g.is(id::IN_AIR, car);
        if !air {
            self.settled += dt;
        }
        // Um carro criado no ar ou que acabou de cair ainda não vale.
        if self.settled < 1.0 {
            return;
        }
        let v = g.vec(id::VELOCITY, &[car[0], car[1], 0]).unwrap_or([0.0; 3]);
        let heading = g.float(id::HEADING, &car).unwrap_or(0.0);
        let forward = v[1] * heading.cos() - v[0] * heading.sin();
        self.sprint_tick(g, dt, was, speed, forward, air, notes);
        self.top_tick(g, speed, air, notes);
        self.leap_tick(g, at, dt, speed, air, notes);
        self.slide_tick(g, dt, was, speed, v, heading, air, notes);
    }

    #[allow(clippy::too_many_arguments)]
    fn sprint_tick(&mut self, g: &Game, dt: f32, was: f32, speed: f32, forward: f32, air: bool, notes: &mut Vec<String>) {
        const START: f32 = 0.3;
        if speed < START {
            self.sprint = Some(Sprint { time: 0.0, done: false });
            return;
        }
        let Some(s) = self.sprint.as_mut() else { return };
        // De ré, voando ou desistiu.
        if forward < 0.0 || air || s.time > 90.0 || speed < was - 15.0 * dt {
            self.sprint = None;
            return;
        }
        // A parte deste quadro até (ou desde) passar por `mark`.
        let part = |mark: f32| if speed > was { ((mark - was) / (speed - was)).clamp(0.0, 1.0) * dt } else { 0.0 };
        let before = s.time;
        s.time += if was < START { dt - part(START) } else { dt };
        let crossed = |kmh: f32| {
            let mark = kmh / KMH;
            (was < mark && speed >= mark).then(|| before + part(mark))
        };
        let (hundred, two) = (crossed(100.0).filter(|_| !s.done), crossed(200.0));
        s.done |= hundred.is_some();
        if two.is_some() {
            self.sprint = None;
        }
        for (r, time) in [(Record::Sprint100, hundred), (Record::Sprint200, two)] {
            if let Some(time) = time.filter(|t| *t > 0.3)
                && self.beat(g, r, time)
            {
                notes.push(format!("Recorde! {} em {}", r.label(), r.show(time)));
            }
        }
    }

    /// A máxima é a que durou meio segundo no chão; o aviso sai quando você tira o pé.
    fn top_tick(&mut self, g: &Game, speed: f32, air: bool, notes: &mut Vec<String>) {
        if air {
            self.recent.clear();
        } else {
            self.recent.push_back((self.now, speed));
            while self.recent.get(1).is_some_and(|r| self.now - r.0 >= 0.5) {
                self.recent.pop_front();
            }
            if self.recent.front().is_some_and(|r| self.now - r.0 >= 0.5) {
                let held = self.recent.iter().map(|r| r.1).fold(f32::MAX, f32::min);
                self.peak = self.peak.max(held);
            }
        }
        if speed < self.peak * 0.9 {
            let kmh = std::mem::take(&mut self.peak) * KMH;
            let old = self.best[Record::TopSpeed as usize].unwrap_or(60.0);
            if kmh >= old + 1.0 && self.beat(g, Record::TopSpeed, kmh) {
                notes.push(format!("Recorde! Velocidade: {}", Record::TopSpeed.show(kmh)));
            }
        }
    }

    fn leap_tick(&mut self, g: &Game, at: [f32; 3], dt: f32, speed: f32, air: bool, notes: &mut Vec<String>) {
        let Some(Flight { far, time, .. }) = self.leap.step(at, dt, speed, air) else { return };
        if time < 0.6 || far < 8.0 {
            return;
        }
        let long = self.beat(g, Record::JumpLength, far);
        if self.beat(g, Record::JumpTime, time) || long {
            notes.push(format!("Recorde! Salto de {far:.1} m, {time:.1} s no ar"));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn slide_tick(&mut self, g: &Game, dt: f32, was: f32, speed: f32, v: [f32; 3], heading: f32, air: bool, notes: &mut Vec<String>) {
        let way = (-v[0]).atan2(v[1]);
        let angle = ((way - heading + PI).rem_euclid(TAU) - PI).abs().to_degrees();
        let sliding = !air && speed > 8.0 && (12.0..110.0).contains(&angle);
        if sliding && self.slide.is_none() {
            self.slide = Some(Slide { points: 0.0, time: 0.0, straight: 0.0 });
        }
        let Some(s) = self.slide.as_mut() else { return };
        // Bateu ou rodou: perde os pontos.
        if was - speed > 40.0 * dt + 3.0 || (speed > 4.0 && angle >= 110.0) {
            self.slide = None;
            return;
        }
        if sliding {
            (s.time, s.straight) = (s.time + dt, 0.0);
            // Quanto mais tempo sem parar, mais vale cada metro de lado.
            s.points += speed * angle.to_radians().sin() * 10.0 * dt * (1.0 + s.time / 5.0).min(4.0);
            return;
        }
        // Dá para emendar uma curva na outra.
        s.straight += dt;
        if s.straight < 1.0 {
            return;
        }
        let points = s.points.round();
        self.slide = None;
        if points >= 200.0 && self.beat(g, Record::Drift, points) {
            notes.push(format!("Recorde! Derrapagem: {}", Record::Drift.show(points)));
        }
    }
}

/// O teto normal de pontos para um antes da sexta estrela.
pub fn six_stars(g: &Game, me: Entity) -> bool {
    g.run(id::MAX_WANTED, &[6]);
    g.run(id::STARS_SCORE, &[20_000]);
    g.on(id::RAISE_WANTED, me, &[6])
}
