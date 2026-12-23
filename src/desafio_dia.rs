//! "Desafio do dia": a data escolhe carro, partida, chegada, hora e clima, iguais para todo mundo e sem
//! internet. O tempo corre no relógio do jogo e o melhor de cada dia fica num arquivo de texto.

use std::path::PathBuf;

use pengvin_mod::vehicles::VEHICLES;

use crate::cenas::{Face, Job, Plan, bearing, road};
use crate::data::WEATHERS;
use crate::game::{Entity, Game, NONE, id, joaat};

pub const NAME: &str = "Desafio do dia";

/// Uma volta tem partida e chegada nesta lista; os nomes e as posições são de `data/lugares.txt`.
pub const STOPS: [(&str, [f32; 2]); 14] = [
    ("Panos Plaza", [-242.5, 687.0]), ("Star Island Bridge", [677.2, 186.1]), ("Vice City Shopping Plaza", [-424.0, 1593.3]),
    ("Excavator Parking Lot", [-912.9, -247.6]), ("New Quay Plaza", [-474.7, -167.7]), ("Bus Parking Lot", [-1575.5, -653.0]),
    ("Catalan Boulevard Bridge", [-505.7, -675.1]), ("Synergy Plaza", [-1190.2, 989.5]), ("Gator Plaza", [-1828.7, -2443.2]),
    ("Fenestra Plaza", [-628.7, -929.9]), ("Boardwalk", [1935.0, 564.9]), ("Sandeep Plaza", [1771.0, 1370.2]),
    ("Firefly Plaza", [1698.8, 1672.9]), ("Tequesta Retreat Bridge", [-459.8, -1097.4]),
];
pub const CARS: [&str; 14] = [
    "cheetah2", "infernus2", "banshee", "comet7", "elegy", "dominator", "gauntlet4", "sultan", "coquette4", "stallion", "emerus",
    "outlaw", "sandkingxt", "growler",
];
/// Em `WEATHERS`: nada que deixe a corrida às cegas.
const SKIES: [&str; 8] = ["am_sunny", "am_clear", "am_scattered_clouds", "am_overcast", "am_misty", "am_drizzle", "am_rain", "am_thunder_storm"];
/// Distância em linha reta entre partida e chegada, em metros.
const LONG: std::ops::Range<f32> = 1200.0..3600.0;
const ARRIVED: f32 = 45.0;
const STARTED: f32 = 4.0;
/// Quantos dias o arquivo guarda.
const DAYS: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    pub car: &'static str,
    pub from: usize,
    pub to: usize,
    pub minutes: u32,
    pub weather: &'static str,
}

/// O percurso de um dia, contado em dias desde 1970. O mesmo número dá sempre o mesmo percurso.
pub fn course(day: i64) -> Course {
    let mut x = (day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x4D61_7265_7369_61;
    let mut pick = |n: usize| {
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    };
    let car = CARS[pick(CARS.len())];
    let from = pick(STOPS.len());
    let far = |to: usize| {
        let (a, b) = (STOPS[from].1, STOPS[to].1);
        LONG.contains(&(a[0] - b[0]).hypot(a[1] - b[1]))
    };
    let fits: Vec<usize> = (0..STOPS.len()).filter(|&i| far(i)).collect();
    let to = if fits.is_empty() { (from + 1) % STOPS.len() } else { fits[pick(fits.len())] };
    Course { car, from, to, minutes: pick(48) as u32 * 30, weather: SKIES[pick(SKIES.len())] }
}

impl Course {
    pub fn plan(&self) -> Plan {
        let (place, [x, y]) = STOPS[self.from];
        let car = VEHICLES.iter().find(|v| v.model == self.car);
        Plan {
            name: NAME,
            at: [x, y, 0.0],
            exact: false,
            place,
            face: Face::Road,
            minutes: self.minutes,
            weather: joaat(self.weather),
            car: car.map(|v| (v.key, None, Vec::new())),
            ahead: 3.0,
            stars: 0,
            cast: &[],
        }
    }

    pub fn goal(&self) -> (&'static str, [f32; 3]) {
        let (name, [x, y]) = STOPS[self.to];
        (name, [x, y, 0.0])
    }

    /// Carro, hora e clima, para o recado da largada.
    pub fn sky(&self) -> &'static str {
        WEATHERS.iter().find(|w| w.1 == self.weather).map_or("", |w| w.0)
    }
}

pub fn clock(secs: f32) -> String {
    let tenths = (secs * 10.0).round() as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

struct Race {
    day: i64,
    goal: [f32; 3],
    /// A chegada já foi trocada pela rua mais perto dela.
    snapped: bool,
    car: Entity,
    from: Option<[f32; 3]>,
    going: bool,
    time: f32,
    fair: bool,
    stamp: Option<i32>,
    left: f32,
    turn: u8,
}

#[derive(Default)]
pub struct Daily {
    best: Vec<(i64, f32)>,
    file: Option<PathBuf>,
    /// O dia pedido, enquanto a cena é montada.
    waiting: Option<i64>,
    race: Option<Race>,
}

impl Daily {
    pub fn open(&mut self, file: PathBuf) {
        for line in crate::data::read_text(&file).unwrap_or_default().lines() {
            let Some((day, time)) = line.split_once('=') else { continue };
            if let (Ok(day), Ok(time)) = (day.trim().parse::<i64>(), time.trim().parse::<f32>())
                && time.is_finite()
                && time > 0.0
                && self.of(day).is_none()
            {
                self.best.push((day, time));
            }
        }
        self.trim();
        self.file = Some(file);
    }

    fn trim(&mut self) {
        self.best.sort_by_key(|b| std::cmp::Reverse(b.0));
        self.best.truncate(DAYS);
    }

    pub fn of(&self, day: i64) -> Option<f32> {
        self.best.iter().find(|b| b.0 == day).map(|b| b.1)
    }

    /// Montando ou correndo.
    pub fn on(&self) -> bool {
        self.waiting.is_some() || self.race.is_some()
    }

    pub fn expect(&mut self, day: i64) {
        (self.waiting, self.race) = (Some(day), None);
    }

    pub fn stop(&mut self) {
        (self.waiting, self.race) = (None, None);
    }

    fn beat(&mut self, g: &Game, day: i64, time: f32) -> bool {
        if self.of(day).is_some_and(|old| time >= old) {
            return false;
        }
        self.best.retain(|b| b.0 != day);
        self.best.push((day, time));
        self.trim();
        if let Some(file) = &self.file {
            let text: String = self.best.iter().map(|b| format!("{} = {:.2}\n", b.0, b.1)).collect();
            let part = file.with_extension("novo");
            if let Err(e) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file)) {
                g.0.log(&format!("tempo do dia só até fechar o jogo: {e}"));
            }
        }
        true
    }

    /// `ready`: o carro da largada, quando a cena está montada; `built`: a cena ainda existe.
    /// `helped`: alguma opção está ajudando.
    pub fn tick(&mut self, g: &Game, me: Entity, ticks: u32, ready: Option<Entity>, built: bool, helped: bool) -> Option<String> {
        if !self.on() {
            return None;
        }
        if !built {
            self.stop();
            return None;
        }
        if let Some(day) = self.waiting {
            let car = ready?;
            self.waiting = None;
            if car == NONE {
                return Some("Sem o carro do dia, não dá para correr".into());
            }
            let c = course(day);
            let (name, goal) = c.goal();
            self.race = Some(Race {
                day, goal, snapped: false, car, from: None, going: false, time: 0.0, fair: true, stamp: None, left: 0.0, turn: 0,
            });
            return Some(format!("Até {name}. O tempo começa quando você arrancar"));
        }
        let r = self.race.as_mut()?;
        if !g.exists(r.car) || g.is(id::DEAD, me) {
            self.stop();
            return Some("Fim do desafio: o carro se foi".into());
        }
        let now = g.0.call(id::GAME_TIMER, &[]).map(|t| t[0] as u32 as i32)?;
        let step = r.stamp.replace(now).map_or(0, |was| now.wrapping_sub(was));
        let at = g.coords(r.car)?;
        let inside = g.vehicle(me) == r.car;
        let from = *r.from.get_or_insert(at);
        if !r.going {
            if !inside || (at[0] - from[0]).hypot(at[1] - from[1]) < STARTED {
                return None;
            }
            r.going = true;
        }
        // Na pausa o relógio do jogo para; um salto é carregamento.
        if (0..=1000).contains(&step) {
            r.time += step as f32 / 1000.0;
        }
        r.fair &= !helped;
        r.left = (r.goal[0] - at[0]).hypot(r.goal[1] - at[1]);
        if ticks.is_multiple_of(10) {
            r.turn = bearing(at, g.float(id::HEADING, &r.car).unwrap_or(0.0), r.goal);
            if !r.snapped && r.left < 400.0 {
                // Só de perto o jogo conhece as ruas de lá.
                r.snapped = true;
                let near = |n: &[f32; 3]| (n[0] - r.goal[0]).hypot(n[1] - r.goal[1]) < 120.0;
                if let Some(node) = road(g, [r.goal[0], r.goal[1], at[2]]).filter(near) {
                    r.goal = node;
                }
            }
        }
        if !inside || r.left > ARRIVED {
            return None;
        }
        let (day, time, fair) = (r.day, r.time, r.fair);
        self.race = None;
        Some(if !fair {
            format!("Chegou em {} (com ajuda, não vale)", clock(time))
        } else if self.beat(g, day, time) {
            format!("Melhor tempo de hoje: {}", clock(time))
        } else {
            format!("Chegou em {}. O melhor de hoje é {}", clock(time), clock(self.of(day).unwrap_or(time)))
        })
    }

    pub fn job(&self) -> Option<Job> {
        let r = self.race.as_ref().filter(|r| r.going)?;
        Some(Job::Race { secs: r.time as u32, tens: (r.left / 10.0).round() as u32, turn: r.turn })
    }
}
