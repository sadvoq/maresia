//! Aplica no jogo o que está ligado no menu. Só roda na thread de script do jogo.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pengvin_mod::vehicles::Vehicle;

use crate::data::{WEAPONS, WEATHERS};
use crate::estudio::Studio;
use crate::fly::{Fly, heading};
use crate::game::{Entity, Game, NONE, Out, distance, f, id, joaat, vector};
use crate::give::{Give, Outcome};
use crate::guards::Guards;
use crate::menu::{CHOICES, Choice, Command, Hud, Menu, TOGGLES, Toggle};
use crate::paint::{Nitro, Paint};
use crate::teleport::{Safe, Teleport};

/// Quadros com o jogador presente antes de mexer em qualquer coisa.
const READY_TICKS: u32 = 60;
const SLOW: u32 = 15;
const JUMPS: [f32; 5] = [0.0, 3.0, 6.0, 12.0, 25.0];
const POWERS: [f32; 4] = [1.0, 2.0, 3.0, 5.0];
const RUNS: [f32; 5] = [1.0, 1.5, 2.0, 3.0, 5.0];
const FLIGHTS: [f32; 4] = [1.0, 2.0, 5.0, 0.3];
/// Força do vento; -1 devolve ao jogo.
const WINDS: [f32; 4] = [-1.0, 0.0, 6.0, 14.0];
/// Metros por segundo e regras de trânsito de cada jeito de dirigir.
const DRIVES: [(f32, u64); 3] = [(17.0, 786_603), (30.0, 786_468), (45.0, 786_468)];
/// Seguir a rota do GPS até o marcador.
const GPS: u64 = 0x400_0000;
const ARRIVED: f32 = 15.0;
const MAP: u64 = 0x3654_8962;
const MAP_X: [i32; 2] = [-10_500, 3_800];
const MAP_Y: [i32; 2] = [-8_700, 9_600];
const MAP_STEP: i32 = 25;
const PEOPLE: [f32; 3] = [1.0, 0.5, 0.0];
const SPEEDS: [f32; 4] = [1.0, 0.5, 0.25, 0.1];
const G: f32 = 9.81;
const LIFT_TIME: f32 = 0.12;
const UNARMED: u32 = 0x5595_784F;
const SPAWN_TIME: Duration = Duration::from_secs(65);

/// Um super pulo, da saída até um segundo depois do pouso.
struct Jump {
    ped: Entity,
    air: f32,
    ground: f32,
    total: f32,
    /// Já pousou e parou de pular: o próximo pulo é novo.
    rested: bool,
}

/// O que estava ligado no quadro anterior.
#[derive(Clone, Copy)]
struct Was([bool; TOGGLES]);

impl Default for Was {
    fn default() -> Self {
        Self([false; TOGGLES])
    }
}

impl std::ops::Deref for Was {
    type Target = [bool; TOGGLES];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

struct Drive {
    car: Entity,
    to: Option<[f32; 3]>,
    since: Instant,
    style: usize,
}

#[derive(Default)]
pub struct Engine {
    frame: Option<u32>,
    ready: u32,
    ticks: u32,
    /// O que valeu no último quadro, para desfazer ao desligar.
    toggles: Was,
    choices: [usize; CHOICES],
    ped: Entity,
    ped_protected: bool,
    ped_steady: bool,
    jump: Option<Jump>,
    car_god: Entity,
    car_fuel: Entity,
    car_power: Entity,
    teleport: Option<Teleport>,
    safe: Safe,
    give: Option<Give>,
    gives: VecDeque<(u32, &'static str)>,
    spawning: Option<(Instant, &'static str)>,
    next_shot: Option<Instant>,
    next_field: Option<Instant>,
    next_meteor: Option<Instant>,
    next_hop: Option<Instant>,
    /// Votos: a câmera responde em graus ou em radianos?
    degrees: u32,
    radians: u32,
    random: u32,
    spot: Option<[f32; 3]>,
    spot_file: PathBuf,
    pub fly: Arc<Fly>,
    fly_ped: Entity,
    fly_car: Entity,
    running: bool,
    float: Entity,
    nitro: Nitro,
    paint: Paint,
    guards: Guards,
    drive: Option<Drive>,
    /// O jogador mexeu no volante ou nos pedais.
    pub takeover: bool,
    reveal_asked: Option<Instant>,
    reveal: Option<(i32, i32)>,
    next_quake: Option<Instant>,
    next_hole: Option<Instant>,
    next_lift: Option<Instant>,
    hole: Option<[f32; 3]>,
    pub hud: Hud,
    pub studio: Studio,
}

fn direction(rotation: [f32; 3], degrees: bool) -> [f32; 3] {
    let k = if degrees { std::f32::consts::PI / 180.0 } else { 1.0 };
    let (pitch, yaw) = (rotation[0] * k, rotation[2] * k);
    [-yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin()]
}

fn due(at: &mut Option<Instant>, every: Duration) -> bool {
    let now = Instant::now();
    if at.is_some_and(|t| now < t) {
        return false;
    }
    *at = Some(now + every);
    true
}

pub fn parse_spot(text: &str) -> Option<[f32; 3]> {
    let v: Vec<f32> = text.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    <[f32; 3]>::try_from(v).ok().filter(|v| v.iter().all(|c| c.is_finite()))
}

/// Avisos para mostrar ao jogador.
pub type Notes = Vec<String>;

impl Engine {
    pub fn new(spot_file: PathBuf, fly: Arc<Fly>) -> Self {
        let spot = std::fs::read_to_string(&spot_file).ok().and_then(|t| parse_spot(&t));
        Self { spot, spot_file, fly, random: 0x9E37_79B9, ..Self::default() }
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn spawn_result(&mut self, text: &str) -> Option<String> {
        if self.studio.on() {
            self.studio.made(text.trim() == "ok");
            return None;
        }
        let (_, name) = self.spawning.take()?;
        Some(match text.trim() {
            "ok" => format!("{name} na área"),
            other => format!("Não deu para criar: {}", other.trim_start_matches("err:")),
        })
    }

    /// `toggles` e `choices` são cópias do menu; `commands`, o que foi pedido desde o último quadro.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        g: &Game,
        frame: u32,
        dt: f32,
        present: bool,
        mut toggles: [bool; TOGGLES],
        mut choices: [usize; CHOICES],
        commands: Vec<Command>,
    ) -> Notes {
        let mut notes = Notes::new();
        // A tarefa da arma depende da thread de script do momento: roda em toda chamada.
        if present && self.ready >= READY_TICKS {
            self.give_tick(g, &mut notes);
            let me = g.player();
            if me != NONE {
                notes.extend(self.guards.hire_tick(g, me));
            }
        }
        if self.frame == Some(frame) {
            self.run_all(g, commands, choices, &mut notes);
            return notes;
        }
        self.frame = Some(frame);
        if !present {
            self.lost();
            if !commands.is_empty() {
                notes.push("Espere o jogo carregar".into());
            }
            return notes;
        }
        self.ready = self.ready.saturating_add(1);
        if self.ready < READY_TICKS {
            return notes;
        }
        self.ticks = self.ticks.wrapping_add(1);
        let me = g.player();
        if me == NONE {
            return notes;
        }

        self.run_all(g, commands, choices, &mut notes);
        notes.extend(self.studio.tick(g, me, dt));
        if self.studio.on() {
            // Rua vazia, relógio parado e você fora da foto; tudo volta ao que era quando fecha.
            for t in [Toggle::God, Toggle::Invisible, Toggle::IgnoreAll, Toggle::NeverWanted, Toggle::FreezeClock] {
                toggles[t as usize] = true;
            }
            for t in [Toggle::Fly, Toggle::AllFlee, Toggle::ForceField, Toggle::Meteors, Toggle::BlackHole, Toggle::Quake, Toggle::FlyCars] {
                toggles[t as usize] = false;
            }
            choices[Choice::People as usize] = PEOPLE.len() - 1;
            for c in [Choice::Speed, Choice::Gravity, Choice::Wind] {
                choices[c as usize] = 0;
            }
        }
        self.teleport_tick(g, &mut notes);
        self.fly_tick(g, me, &toggles, &choices);
        self.player_tick(g, me, dt, &toggles, &choices);
        self.wanted_tick(g, me, &toggles);
        self.guns_tick(g, me, &toggles);
        self.car_tick(g, me, &toggles, &choices);
        self.world_tick(g, &toggles, &choices);
        self.chaos_tick(g, me, &toggles);
        notes.extend(self.drive_tick(g, me, &choices));
        notes.extend(self.paint.tick(g));
        notes.extend(self.reveal_tick(g));
        if self.ticks.is_multiple_of(30) {
            notes.extend(self.guards.orders(g, me));
        }
        self.hud_tick(g, me, &toggles);
        if self.spawning.is_some_and(|(at, _)| at.elapsed() > SPAWN_TIME) {
            self.spawning = None;
            notes.push("O jogo não criou o veículo".into());
        }
        self.toggles = Was(toggles);
        self.choices = choices;
        notes
    }

    /// Sem jogador (carregando): o que estava em andamento não vale mais. As opções ligadas voltam
    /// a ser aplicadas quando ele aparecer.
    fn lost(&mut self) {
        self.ready = 0;
        self.ped = NONE;
        self.ped_protected = false;
        self.ped_steady = false;
        self.jump = None;
        self.teleport = None;
        self.safe = Safe::default();
        self.spawning = None;
        self.gives.clear();
        // Uma tarefa ainda rodando segue sendo acompanhada quando o jogador voltar.
        if self.give.as_ref().is_some_and(|g| !g.holding()) {
            self.give = None;
        }
        (self.car_god, self.car_fuel, self.car_power) = (NONE, NONE, NONE);
        (self.fly_ped, self.fly_car, self.float) = (NONE, NONE, NONE);
        self.fly.set_on_foot(false);
        self.nitro.forget();
        self.paint.lost();
        self.guards.lost();
        self.studio.lost();
        self.drive = None;
        self.reveal = None;
        self.hole = None;
        self.hud = Hud::default();
    }

    // ---- pedidos do menu ----

    fn run_all(&mut self, g: &Game, commands: Vec<Command>, choices: [usize; CHOICES], notes: &mut Notes) {
        let me = if self.ready >= READY_TICKS { g.player() } else { NONE };
        for c in commands {
            if me == NONE {
                notes.push("Espere o jogo carregar".into());
                return;
            }
            if let Some(text) = self.run(g, me, c, &choices) {
                notes.push(text);
            }
        }
    }

    fn run(&mut self, g: &Game, me: Entity, c: Command, choices: &[usize; CHOICES]) -> Option<String> {
        let car = g.vehicle(me);
        let need_car = matches!(
            c,
            Command::Repair
                | Command::Boost
                | Command::CarJump
                | Command::Flip
                | Command::Stop
                | Command::DriveTo
                | Command::DriveAround
                | Command::Paint(_)
        );
        if need_car && !g.exists(car) {
            return Some("Entre em um veículo primeiro".into());
        }
        let missing = "Esta versão do jogo não tem essa função";
        let said = |ok: bool, text: &str| Some(if ok { text } else { missing }.to_owned());
        match c {
            Command::Cash(amount) => Some(match g.0.wallet(amount) {
                Ok((_, now)) => format!("Carteira: {}", money(now)),
                Err(why) => why.into(),
            }),
            Command::Bank(amount) => Some(match g.0.bank(amount) {
                Ok(paid) if paid < amount => {
                    format!("Depositado {}: foi até o limite", money(paid))
                }
                Ok(paid) => format!("Depositado: {}", money(paid)),
                Err(why) => why.into(),
            }),
            Command::Story(ask) => Some(g.0.story(ask)),
            Command::Armour => {
                g.on(id::ARMOUR_PROFILE, me, &[u64::from(joaat("standard_player_armour"))]);
                let max = g.float(id::VITAL_MAX, &[me[0], me[1], 1]).unwrap_or(0.0);
                if max <= 0.0 {
                    return Some("Vista um colete primeiro; eu encho ele".into());
                }
                said(g.on(id::SET_VITAL, me, &[f(max), 1]), "Colete cheio")
            }
            Command::Unlock => {
                let near = g.around(me, 15.0).into_iter().filter(|n| g.is(id::IS_VEHICLE, n.0));
                let Some((car, ..)) = near.min_by(|a, b| a.2.total_cmp(&b.2)) else {
                    return Some("Nenhum veículo a 15 m".into());
                };
                let ok = g.on(id::CAR_LOCK, car, &[1]);
                for native in id::CAR_IMMOBILE {
                    g.on(native, car, &[0]);
                }
                said(ok, "Destrancado")
            }
            Command::ExplodeCar | Command::DeleteCar => {
                let last = g.0.call(id::LAST_VEHICLE, &[]).unwrap_or(NONE);
                if !g.exists(last) {
                    return Some("Você ainda não usou um veículo".into());
                }
                if last == car {
                    return Some("Saia do veículo antes".into());
                }
                if matches!(c, Command::DeleteCar) {
                    let gone = g.delete(last);
                    return Some(if gone { "Veículo apagado" } else { "O jogo não apagou" }.into());
                }
                if self.car_god == last {
                    shield(g, last, false);
                    self.car_god = NONE;
                }
                said(g.on(id::CAR_EXPLODE, last, &[1, 0, 0, 0]), "Bum!")
            }
            Command::DriveTo | Command::DriveAround => {
                let to = if matches!(c, Command::DriveTo) {
                    if !g.yes(id::WAYPOINT_ACTIVE, &[]) {
                        return Some("Marque um ponto no mapa antes".into());
                    }
                    let Some(at) = g.vec(id::WAYPOINT, &[]) else { return said(false, "") };
                    Some(at)
                } else {
                    None
                };
                let model = g.0.call(id::MODEL, &car).map_or(0, |r| r[0]);
                if g.yes(id::MODEL_IS_BOAT, &[model]) || g.is(id::IN_AIR, car) {
                    return Some("O piloto automático é só para carro e moto".into());
                }
                let style = choices[Choice::DriveSpeed as usize];
                g.on(id::CAR_ENGINE, car, &[1, 1, 0]);
                let ok = steer_car(g, me, car, style, to.is_some());
                self.drive = ok.then(|| Drive { car, to, since: Instant::now(), style });
                self.takeover = false;
                said(ok, if to.is_some() { "Dirigindo até o marcador" } else { "Passeando" })
            }
            Command::DriveStop => {
                if self.drive.take().is_none() {
                    return Some("O piloto automático não está ligado".into());
                }
                said(g.on(id::STOP_TASKS, me, &[0, 0]), "O volante é seu")
            }
            Command::Paint(colour) => {
                let both = self.toggles[Toggle::PaintBoth as usize];
                self.paint.ask(car, colour, both).or_else(|| Some("Pintando...".into()))
            }
            Command::Hire => Some(self.guards.hire(
                choices[Choice::GuardKind as usize],
                choices[Choice::GuardGun as usize],
            )),
            Command::Dismiss => Some(self.guards.dismiss(g)),
            Command::WeatherFree => {
                let ok = id::FREE_WEATHER.map(|native| g.run(native, &[]));
                said(ok.contains(&true), "O clima é do jogo de novo")
            }
            Command::Lightning => said(g.run(id::LIGHTNING, &[]), "Relâmpago!"),
            Command::ClearArea => {
                let Some(at) = g.coords(me).map(vector) else { return said(false, "") };
                g.run(id::STOP_FIRES, &[at[0], at[1], f(60.0)]);
                said(g.run(id::CLEAR_AREA, &[at[0], at[1], f(60.0), 0x0B5C_0583]), "Área limpa")
            }
            Command::Reveal => {
                if self.reveal.is_some() {
                    return Some("Já estou revelando".into());
                }
                let sure = self.reveal_asked.take().is_some_and(|t| t.elapsed().as_secs() < 8);
                if !sure {
                    self.reveal_asked = Some(Instant::now());
                    return Some("Aperte de novo para confirmar: não tem volta".into());
                }
                self.reveal = Some((MAP_X[0], MAP_Y[0]));
                Some("Revelando o mapa...".into())
            }
            Command::SaveGame => Some(
                if g.yes(id::SAVE, &[]) { "Salvando..." } else { "O jogo não deixa salvar agora" }.into(),
            ),
            Command::Riot => {
                let people = self.people(g, me, 40.0);
                for (i, &p) in people.iter().enumerate() {
                    let foe = people[(i + 1) % people.len()];
                    if foe != p {
                        g.on(id::FIGHT, p, &[foe[0], foe[1], 0, 0, 0, 0]);
                    }
                }
                Some(if people.len() < 2 { "Pouca gente por perto" } else { "Porrada!" }.into())
            }
            Command::Burn => {
                let people = self.people(g, me, 25.0);
                for &p in &people {
                    g.on(id::SET_ON_FIRE, p, &[0, 0, 0]);
                }
                Some(if people.is_empty() { "Ninguém por perto" } else { "Pegando fogo" }.into())
            }
            Command::BlowCars => {
                let near = self.near(g, me, 40.0);
                let cars: Vec<_> = near.iter().filter(|n| g.is(id::IS_VEHICLE, n.0)).collect();
                for n in &cars {
                    g.on(id::CAR_EXPLODE, n.0, &[1, 0, 0, 0]);
                }
                Some(if cars.is_empty() { "Nenhum carro por perto" } else { "Bum!" }.into())
            }
            Command::Heal => {
                let max = g
                    .0
                    .call(id::MAX_HEALTH, &[me[0], me[1], 0])
                    .map_or(0, |r| r[0] as i32);
                if max <= 0 {
                    return Some("Não consegui ler a vida".into());
                }
                said(g.on(id::SET_HEALTH, me, &[max as u64, 0, 0, 0, 0]), "Vida cheia")
            }
            Command::ClearWanted => said(g.on(id::CLEAR_WANTED, me, &[]), "Estrelas limpas"),
            Command::RaiseWanted => {
                if self.toggles[Toggle::NeverWanted as usize] {
                    return Some("Desligue o Nunca procurado antes".into());
                }
                let stars = choices[Choice::Stars as usize] as u64 + 1;
                g.run(id::MAX_WANTED, &[stars.max(5)]);
                g.on(id::CLEAR_WANTED, me, &[]);
                if stars == 6 {
                    // O teto normal de pontos para um antes da sexta estrela.
                    g.run(id::STARS_SCORE, &[20_000]);
                }
                said(g.on(id::RAISE_WANTED, me, &[stars]), "Lá vem a polícia")
            }
            Command::RefillAmmo => {
                let mut filled = 0;
                for w in WEAPONS.iter() {
                    if g.yes(id::CARRYING, &[me[0], me[1], u64::from(w.hash)]) {
                        filled += u32::from(fill(g, me, w.hash));
                    }
                }
                g.on(id::REFILL_CLIP, me, &[]);
                Some(if filled > 0 { "Munição cheia" } else { "Nenhuma arma usa munição" }.into())
            }
            Command::GiveWeapon(hash, name) => {
                if self.gives.len() >= 8 {
                    return Some("Calma, ainda estou pegando as outras".into());
                }
                self.gives.push_back((hash, name));
                Some(format!("Pegando {name}..."))
            }
            Command::Spawn(v) => Some(self.spawn(g, me, v)),
            Command::Repair => said(repair(g, car), "Veículo novinho"),
            Command::Boost => {
                let speed = g.float(id::SPEED, &car).unwrap_or(10.0);
                let next = (speed + 25.0).min(120.0);
                said(g.on(id::FORWARD_SPEED, car, &[f(next), 0]), "Turbo!")
            }
            Command::CarJump => {
                if g.is(id::IN_AIR, car) || !due(&mut self.next_hop, Duration::from_secs(1)) {
                    return None;
                }
                let v = vector([0.0, 0.0, (2.0 * G * 3.0f32).sqrt()]);
                said(g.on(id::FORCE_CENTRE, car, &[1, v[0], v[1], 0, 0, 1, 0]), "Pulou!")
            }
            Command::Flip => {
                let Some(r) = g.vec(id::ROTATION, &[car[0], car[1], 2]) else {
                    return said(false, "");
                };
                let v = vector([0.0, 0.0, r[2]]);
                said(g.on(id::SET_ROTATION, car, &[v[0], v[1], 2, 1]), "De pé")
            }
            Command::Stop => said(g.on(id::FORWARD_SPEED, car, &[f(0.0), 0]), "Parou"),
            Command::Waypoint => {
                if !g.yes(id::WAYPOINT_ACTIVE, &[]) {
                    return Some("Marque um ponto no mapa antes".into());
                }
                match g.vec(id::WAYPOINT, &[]) {
                    Some(at) => self.go(g, at, "marcador", false),
                    None => Some("Não consegui ler o marcador".into()),
                }
            }
            Command::Place(at, name) => self.go(g, at, name, false),
            Command::SaveSpot => {
                let Some(mut at) = g.coords(me) else {
                    return Some("Não consegui ler sua posição".into());
                };
                // O teleporte do jogo recebe a altura do chão, um metro abaixo do personagem.
                at[2] -= 0.942;
                self.spot = Some(at);
                let text = format!("{} {} {}\n", at[0], at[1], at[2]);
                Some(match std::fs::write(&self.spot_file, text) {
                    Ok(()) => "Lugar salvo".into(),
                    Err(e) => {
                        g.0.log(&format!("lugar salvo só até fechar o jogo: {e}"));
                        "Lugar salvo só até fechar o jogo".into()
                    }
                })
            }
            Command::GoSpot => match self.spot {
                Some(at) => self.go(g, at, "lugar salvo", true),
                None => Some("Você ainda não salvou um lugar".into()),
            },
            Command::Clock(h) => said(g.run(id::SET_CLOCK, &[u64::from(h), 0, 0, 0]), "Hora mudada"),
            Command::Weather(i) => {
                let (label, name) = WEATHERS[i];
                let ok = g.run(id::WEATHER, &[u64::from(joaat(name)), 1, 1, 0, 0, 0, 0]);
                said(ok, &format!("Clima: {label}"))
            }
            Command::Shockwave => {
                let n = self.blast(g, me, 15.0, 40.0, 0.35);
                Some(if n == 0 { "Ninguém por perto".into() } else { format!("{n} pelos ares") })
            }
            Command::Studio => {
                if g.exists(car) {
                    return Some("Saia do veículo antes".into());
                }
                if self.spawning.is_some() || self.teleport.is_some() || self.fly.on() || g.is(id::IN_AIR, me) {
                    return Some("Fique parado no chão primeiro".into());
                }
                Some(self.studio.start(g, me))
            }
            // As opções já foram zeradas no menu; o próximo quadro desfaz cada uma.
            Command::AllOff => Some("Tudo desligado".into()),
        }
    }

    fn go(&mut self, g: &Game, at: [f32; 3], name: &'static str, exact: bool) -> Option<String> {
        if self.teleport.is_some() {
            return Some("Já estou te levando".into());
        }
        match Teleport::begin(g, &mut self.safe, at, name, exact) {
            Ok(t) => {
                self.teleport = Some(t);
                Some(format!("Indo: {name}"))
            }
            Err(why) => Some(why.into()),
        }
    }

    fn spawn(&mut self, g: &Game, me: Entity, v: &'static Vehicle) -> String {
        if self.spawning.is_some() {
            return "Ainda estou criando o outro veículo".into();
        }
        let (Some([x, y, z]), Some(heading)) = (g.coords(me), g.float(id::HEADING, &me)) else {
            return "Personagem indisponível agora".into();
        };
        let ahead = if v.is_aircraft() { 15.0 } else if v.is_boat() { 8.0 } else { 6.0 };
        let (sin, cos) = heading.sin_cos();
        let mut at = [x - sin * ahead, y + cos * ahead, z];
        if v.is_boat() {
            let mut out = Out::new();
            let from = vector([at[0], at[1], z + 2.0]);
            let found = g.yes(id::WATER_Z, &[from[0], from[1], out.ptr()]);
            let water = f32::from_bits(out.0[0] as u32);
            if !found || !water.is_finite() {
                return "Olhe para a água para criar um barco".into();
            }
            at[2] = water + 0.3;
        }
        let payload = format!("{:#x} {} {} {} {}", v.key, at[0], at[1], at[2], heading);
        if !g.0.spawn_vehicle(&payload) {
            return "O PengVIn não aceitou o pedido".into();
        }
        self.spawning = Some((Instant::now(), v.name));
        format!("Criando {}...", v.name)
    }

    // ---- por quadro ----

    fn give_tick(&mut self, g: &Game, notes: &mut Notes) {
        let me = g.player();
        if me == NONE {
            return;
        }
        if self.give.is_none() {
            self.give = self.gives.pop_front().map(|(hash, name)| Give::new(me, hash, name));
        }
        let Some(give) = self.give.as_mut() else { return };
        let (weapon, name) = (give.weapon, give.name);
        let owned = !give.holding() && g.yes(id::CARRYING, &[me[0], me[1], u64::from(weapon)]);
        match if owned { Outcome::Carried } else { give.tick(g, me) } {
            Outcome::Waiting => return,
            Outcome::Carried => {
                fill(g, me, weapon);
                g.on(id::HOLD_WEAPON, me, &[u64::from(weapon), 1, 0, 0, 0, 0]);
                notes.push(format!("{name} na mão"));
            }
            Outcome::Failed(why) => {
                g.0.log(&format!("arma {weapon:#010x} ({name}): {why}"));
                notes.push(why.into());
            }
        }
        self.give = None;
    }

    fn teleport_tick(&mut self, g: &Game, notes: &mut Notes) {
        if let Some(t) = self.teleport.as_mut()
            && let Some(text) = t.tick(g, &mut self.safe)
        {
            self.teleport = None;
            notes.push(text);
        }
        if self.teleport.is_none() && self.safe.expired() {
            for e in std::mem::take(&mut self.safe).entities {
                // O jogador e o veículo indestrutível têm dono próprio logo abaixo.
                if e != self.ped && e != self.car_god && g.exists(e) {
                    g.protect(e, false);
                }
            }
        }
    }

    fn player_tick(
        &mut self,
        g: &Game,
        me: Entity,
        dt: f32,
        on: &[bool; TOGGLES],
        choices: &[usize; CHOICES],
    ) {
        let is = |t: Toggle| on[t as usize];
        let was = self.toggles;
        let slow = self.ticks.is_multiple_of(SLOW);

        if self.ped != me {
            // Trocou de personagem: o antigo volta ao normal.
            if g.exists(self.ped) {
                if self.ped_protected {
                    g.protect(self.ped, false);
                }
                if self.ped_steady {
                    g.on(id::CAN_RAGDOLL, self.ped, &[1]);
                }
                if was[Toggle::Invisible as usize] {
                    g.on(id::VISIBLE, self.ped, &[1]);
                }
                if was[Toggle::NoReload as usize] {
                    g.on(id::INFINITE_CLIP, self.ped, &[0]);
                }
            }
            self.ped = me;
            self.ped_protected = false;
            self.ped_steady = false;
            self.jump = None;
        }

        self.jump_tick(g, me, dt, JUMPS[choices[Choice::Jump as usize]]);

        let flying = self.fly_ped != NONE;
        let protect = is(Toggle::God) || flying || self.jump.is_some() || self.safe.entities.contains(&me);
        if protect && (slow || !self.ped_protected) {
            g.protect(me, true);
        } else if !protect && self.ped_protected {
            g.protect(me, false);
        }
        self.ped_protected = protect;

        let steady = is(Toggle::NoRagdoll) || flying || self.jump.is_some();
        if steady && (slow || !self.ped_steady) {
            g.on(id::CAN_RAGDOLL, me, &[0]);
        } else if !steady && self.ped_steady {
            g.on(id::CAN_RAGDOLL, me, &[1]);
        }
        self.ped_steady = steady;

        if is(Toggle::Stamina) && slow {
            g.on(id::STAMINA, me, &[f(100.0)]);
        }
        if is(Toggle::Focus) && slow && g.yes(id::FOCUS_ON, &[me[0], me[1], 0]) {
            g.on(id::FOCUS_CHARGE, me, &[0, f(100.0), 1, 0]);
        }
        if is(Toggle::Regen) && slow && !g.is(id::DEAD, me) {
            let read = |native, args: &[u64]| g.0.call(native, args).map_or(0, |r| r[0] as i32);
            let (now, max) = (read(id::HEALTH, &me), read(id::MAX_HEALTH, &[me[0], me[1], 0]));
            if now > 0 && now < max {
                let next = (now + max / 20 + 1).min(max) as u64;
                g.on(id::SET_HEALTH, me, &[next, 0, 0, 0, 0]);
            }
        }
        if is(Toggle::FullWallet) && self.ticks.is_multiple_of(120) {
            // Cheia, a carteira só responde que não cabe mais.
            let _ = g.0.wallet(20_000);
        }
        let run = RUNS[choices[Choice::Run as usize]];
        let run = if flying || self.teleport.is_some() || !g.is(id::ON_FOOT, me) { 1.0 } else { run };
        if run != 1.0 || self.running {
            g.0.run_speed(run);
            self.running = run != 1.0;
        }
        let invisible = is(Toggle::Invisible);
        if invisible != was[Toggle::Invisible as usize] || (invisible && slow) {
            g.on(id::VISIBLE, me, &[u64::from(!invisible)]);
        }
    }

    /// Liga e desliga o voo. A pé, a thread de `fly.rs` move o personagem congelado; no veículo, a
    /// velocidade é posta aqui a cada quadro.
    fn fly_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) {
        let on = on[Toggle::Fly as usize] && self.teleport.is_none();
        let car = if on { g.vehicle(me) } else { NONE };
        let ped = if on && car == NONE { me } else { NONE };
        self.fly.set(on, FLIGHTS[choices[Choice::FlySpeed as usize]]);
        if self.fly_ped != ped {
            let old = std::mem::replace(&mut self.fly_ped, ped);
            if g.exists(old) {
                self.fly.set_on_foot(false);
                g.on(id::NO_COLLISION, old, &[1, 1]);
                g.on(id::HAS_GRAVITY, old, &[1]);
                g.on(id::SET_VELOCITY, old, &[0, 0]);
                g.on(id::FREEZE, old, &[0]);
                // A queda depois do voo não machuca.
                self.safe.add(old);
            }
            if ped != NONE {
                g.protect(ped, true);
                g.on(id::FREEZE, ped, &[1]);
                g.on(id::CAN_RAGDOLL, ped, &[0]);
                g.on(id::HAS_GRAVITY, ped, &[0]);
                g.on(id::NO_COLLISION, ped, &[0, 1]);
            }
        }
        if ped != NONE {
            self.fly.set_on_foot(true);
            g.on(id::SET_VELOCITY, ped, &[0, 0]);
        }
        if self.fly_car != car {
            let old = std::mem::replace(&mut self.fly_car, car);
            if g.exists(old) {
                g.on(id::NO_COLLISION, old, &[1, 1]);
                g.on(id::CAR_GRAVITY, old, &[u64::from(self.float != old)]);
                g.on(id::SET_VELOCITY, old, &[0, 0]);
                g.on(id::SET_SPIN, old, &[0, 0]);
                self.safe.add(old);
                self.safe.add(me);
            }
            if car != NONE {
                g.protect(car, true);
                g.on(id::CAR_GRAVITY, car, &[0]);
                g.on(id::NO_COLLISION, car, &[0, 1]);
            }
        }
        if car != NONE {
            let turn = vector([0.0, 0.0, heading(self.fly.facing())]);
            let v = vector(self.fly.velocity().map(|c| c * 1.5));
            g.on(id::SET_SPIN, car, &[0, 0]);
            g.on(id::SET_ROTATION, car, &[turn[0], turn[1], 2, 1]);
            g.on(id::SET_VELOCITY, car, &v);
        }
    }

    fn jump_tick(&mut self, g: &Game, me: Entity, dt: f32, height: f32) {
        if self.teleport.is_some() || self.fly_ped != NONE || !g.is(id::ON_FOOT, me) {
            self.jump = None;
            return;
        }
        if self.jump.is_none() {
            if height <= 0.0 || !g.is(id::JUMPING, me) {
                return;
            }
            self.jump = Some(Jump { ped: me, air: 0.0, ground: 0.0, total: 0.0, rested: false });
        }
        let Some(j) = self.jump.as_mut() else { return };
        let dt = dt.clamp(0.0, 0.1);
        j.total += dt;
        let air = g.is(id::IN_AIR, me);
        if air {
            j.ground = 0.0;
            if j.air < LIFT_TIME && height > 0.0 {
                let up = (2.0 * G * height).sqrt();
                if let Some(v) = g.vec(id::VELOCITY, &[me[0], me[1], 0])
                    && v[2] < up
                {
                    let v = vector([v[0], v[1], up]);
                    g.on(id::SET_VELOCITY, me, &v);
                }
            }
            j.air += dt;
        } else {
            j.ground += dt;
            let jumping = g.is(id::JUMPING, me);
            if j.rested && jumping && height > 0.0 {
                *j = Jump { ped: me, air: 0.0, ground: 0.0, total: 0.0, rested: false };
            } else if j.air > 0.0 && !jumping {
                j.rested = true;
            }
        }
        // Um segundo no chão, outro personagem, ou preso no ar: acabou a proteção.
        if j.ground >= 1.0 || j.ped != me || j.total > 30.0 {
            self.jump = None;
        }
    }

    fn wanted_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES]) {
        let slow = self.ticks.is_multiple_of(SLOW);
        let never = on[Toggle::NeverWanted as usize];
        if never && slow {
            g.run(id::MAX_WANTED, &[0]);
            g.on(id::CLEAR_WANTED, me, &[]);
        } else if !never && self.toggles[Toggle::NeverWanted as usize] {
            g.run(id::MAX_WANTED, &[5]);
        }
        for (t, native) in
            [(Toggle::IgnoreAll, id::IGNORE_ALL), (Toggle::PoliceIgnore, id::IGNORE_POLICE)]
        {
            let (now, was) = (on[t as usize], self.toggles[t as usize]);
            if now != was || (now && slow) {
                // As duas formas que o Kerosene usa: pelo personagem e pelo número do jogador.
                g.on(native, me, &[u64::from(now)]);
                if let Some([index, _]) = g.0.call(id::PLAYER_INDEX, &[]) {
                    g.run(native, &[index & 0xFFFF_FFFF, u64::from(now)]);
                }
            }
        }
        let (now, was) = (on[Toggle::NoCops as usize], self.toggles[Toggle::NoCops as usize]);
        if now != was || (now && slow) {
            g.run(id::RANDOM_COPS, &[u64::from(!now)]);
        }
    }

    fn guns_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES]) {
        let slow = self.ticks.is_multiple_of(SLOW);
        if on[Toggle::InfAmmo as usize] && slow {
            let mut out = Out::new();
            g.on(id::WEAPON_IN_HAND, me, &[out.ptr(), 0, 0]);
            let hand = out.0[0] as u32;
            if hand != 0 && hand != UNARMED {
                fill(g, me, hand);
            }
        }
        let (now, was) = (on[Toggle::NoReload as usize], self.toggles[Toggle::NoReload as usize]);
        if now != was || (now && slow) {
            g.on(id::INFINITE_CLIP, me, &[u64::from(now)]);
        }
        let (kill, blow) = (on[Toggle::OneHit as usize], on[Toggle::Explosive as usize]);
        let shove = on[Toggle::Shove as usize];
        if !kill && !blow && !shove && self.guards.is_empty() {
            return;
        }
        if self.ticks.is_multiple_of(5) {
            self.learn_camera(g, me);
        }
        if g.is(id::SHOOTING, me) && due(&mut self.next_shot, Duration::from_millis(80)) {
            self.shot(g, me, kill, blow, shove);
        }
    }

    /// Atrás do personagem, a câmera olha para ele: isso diz a unidade dos ângulos.
    fn learn_camera(&mut self, g: &Game, me: Entity) {
        if self.degrees.abs_diff(self.radians) >= 12 {
            return;
        }
        let (Some(cam), Some(rot), Some(mut at)) = (
            g.vec(id::CAM_COORD, &[]),
            g.vec(id::CAM_ROTATION, &[2]),
            g.coords(me),
        ) else {
            return;
        };
        at[2] += 0.4;
        let len = crate::game::distance(at, cam);
        if len < 1.0 {
            return;
        }
        let dot = |d: [f32; 3]| (0..3).map(|i| d[i] * (at[i] - cam[i]) / len).sum::<f32>();
        let (deg, rad) = (dot(direction(rot, true)), dot(direction(rot, false)));
        if (deg - rad).abs() < 0.4 {
            return;
        }
        if deg > 0.8 && deg > rad {
            self.degrees += 1;
        } else if rad > 0.8 {
            self.radians += 1;
        }
    }

    fn shot(&mut self, g: &Game, me: Entity, kill: bool, blow: bool, shove: bool) {
        let (Some(cam), Some(rot), Some(here)) = (
            g.vec(id::CAM_COORD, &[]),
            g.vec(id::CAM_ROTATION, &[2]),
            g.coords(me),
        ) else {
            return;
        };
        let d = direction(rot, self.degrees >= self.radians);
        let (from, to) = (vector(cam), vector([0, 1, 2].map(|i| cam[i] + d[i] * 1000.0)));
        let all = u64::from(u32::MAX);
        let Some([ray, _]) =
            g.0.call(id::RAY, &[from[0], from[1], to[0], to[1], all, me[0], me[1], 7])
        else {
            return;
        };
        let (mut hit, mut end, mut normal, mut entity) =
            (Out::new(), Out::new(), Out::new(), Out::new());
        let state = g.0.call(
            id::RAY_RESULT,
            &[ray & 0xFFFF_FFFF, hit.ptr(), end.ptr(), normal.ptr(), entity.ptr(), 0],
        );
        if state.is_none_or(|r| r[0] as u32 != 2) || hit.0[0] & 0xFF == 0 {
            return;
        }
        let at = [
            f32::from_bits(end.0[0] as u32),
            f32::from_bits((end.0[0] >> 32) as u32),
            f32::from_bits(end.0[1] as u32),
        ];
        let e = [entity.0[0], entity.0[1]];
        if e != NONE && e != me && !self.guards.has(e) && g.exists(e) {
            let ped = g.is(id::IS_PED, e);
            if shove && (ped || g.is(id::IS_VEHICLE, e)) {
                g.push(e, [d[0] * 45.0, d[1] * 45.0, d[2].max(0.0) * 45.0 + 9.0]);
            }
            if ped && !g.is(id::IS_PLAYER, e) {
                if kill {
                    g.on(id::SET_HEALTH, e, &[0, me[0], me[1], 0, 0]);
                } else {
                    self.guards.attack(g, e);
                }
            }
        }
        if blow && at.iter().all(|c| c.is_finite()) && crate::game::distance(at, here) > 4.0 {
            g.explode(at, 1.0, 1.0);
        }
    }

    fn car_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) {
        let car = g.vehicle(me);
        let slow = self.ticks.is_multiple_of(SLOW);

        // Protegido mesmo depois de você descer; volta ao normal ao desligar ou trocar de veículo.
        let god = on[Toggle::CarGod as usize];
        let next = if !god { NONE } else if car != NONE { car } else { self.car_god };
        if self.car_god != next && g.exists(self.car_god) {
            shield(g, self.car_god, false);
        }
        if next != NONE && (slow || self.car_god != next) && g.exists(next) {
            shield(g, next, true);
        }
        self.car_god = next;

        let next = if on[Toggle::Fuel as usize] { car } else { NONE };
        if self.car_fuel != next && g.exists(self.car_fuel) {
            g.on(id::MIN_FUEL, self.car_fuel, &[f(0.0)]);
        }
        if next != NONE && (self.car_fuel != next || self.ticks.is_multiple_of(300)) {
            g.on(id::MIN_FUEL, next, &[f(1.0)]);
        }
        self.car_fuel = next;

        let power = POWERS[choices[Choice::Power as usize]];
        let tune = |car: Entity, power: f32| {
            g.on(id::POWER, car, &[f(power)]);
            g.on(id::TOP_SPEED, car, &[f((power - 1.0) * 100.0)]);
        };
        let next = if power > 1.0 { car } else { NONE };
        if self.car_power != next && g.exists(self.car_power) {
            tune(self.car_power, 1.0);
        }
        if next != NONE && (slow || self.car_power != next) {
            tune(next, power);
        }
        self.car_power = next;

        let is = |t: Toggle| on[t as usize];
        if is(Toggle::CarRepair) && car != NONE && self.ticks.is_multiple_of(30) {
            let hurt = |native| g.float(native, &car).is_some_and(|h| h < 980.0);
            if hurt(id::GET_ENGINE_HEALTH) || hurt(id::GET_BODY_HEALTH) {
                repair(g, car);
            }
        }
        let next = if is(Toggle::CarFloat) { car } else { NONE };
        if self.float != next && self.fly_car != self.float && g.exists(self.float) {
            g.on(id::CAR_GRAVITY, self.float, &[1]);
        }
        if next != NONE && (slow || self.float != next) {
            g.on(id::CAR_GRAVITY, next, &[0]);
        }
        self.float = next;
        if slow {
            self.nitro.tick(g, if is(Toggle::Nitro) { car } else { NONE });
        }
    }

    fn drive_tick(&mut self, g: &Game, me: Entity, choices: &[usize; CHOICES]) -> Option<String> {
        let drive = self.drive.as_mut()?;
        // O botão que ligou o piloto ainda pode estar apertado.
        if drive.since.elapsed() < Duration::from_millis(1500) {
            self.takeover = false;
        }
        let stop = |text: &str| {
            g.on(id::STOP_TASKS, me, &[0, 0]);
            Some(text.to_owned())
        };
        if std::mem::take(&mut self.takeover) {
            self.drive = None;
            return stop("O volante é seu");
        }
        if !self.ticks.is_multiple_of(SLOW) {
            return None;
        }
        if g.vehicle(me) != drive.car {
            self.drive = None;
            return Some("Piloto automático desligado".into());
        }
        let style = choices[Choice::DriveSpeed as usize];
        if style != drive.style {
            drive.style = style;
            steer_car(g, me, drive.car, style, drive.to.is_some());
        }
        if let (Some(to), Some(at)) = (drive.to, g.coords(me)) {
            if (to[0] - at[0]).hypot(to[1] - at[1]) < ARRIVED {
                self.drive = None;
                g.on(id::STOP_TASKS, me, &[0, 0]);
                g.on(id::FORWARD_SPEED, g.vehicle(me), &[f(0.0), 0]);
                return Some("Chegamos".into());
            }
            if !g.yes(id::WAYPOINT_ACTIVE, &[]) {
                self.drive = None;
                return stop("O marcador sumiu; o volante é seu");
            }
        }
        None
    }

    /// Tira a névoa do mapa em pedaços, sem passar de 3 ms por quadro.
    fn reveal_tick(&mut self, g: &Game) -> Option<String> {
        let (mut x, mut y) = self.reveal?;
        let start = Instant::now();
        loop {
            for _ in 0..64 {
                let v = vector([x as f32, y as f32, 0.0]);
                if !g.run(id::REVEAL, &[v[0], v[1], MAP]) {
                    self.reveal = None;
                    return Some("Esta versão do jogo não tem essa função".into());
                }
                x += MAP_STEP;
                if x > MAP_X[1] {
                    (x, y) = (MAP_X[0], y + MAP_STEP);
                }
                if y > MAP_Y[1] {
                    self.reveal = None;
                    g.run(id::REVEAL_DONE, &[1, MAP]);
                    return Some("Mapa revelado".into());
                }
            }
            if start.elapsed() > Duration::from_millis(3) {
                self.reveal = Some((x, y));
                return None;
            }
        }
    }

    fn hud_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES]) {
        let car = if on[Toggle::ShowSpeed as usize] { g.vehicle(me) } else { NONE };
        self.hud.speed = (car != NONE).then(|| g.float(id::SPEED, &car)).flatten();
        // A hora escolhe as cores do menu no tema "Hora do jogo".
        if self.ticks.is_multiple_of(120) {
            self.hud.hour = g.0.call(id::HOURS, &[]).map(|r| r[0] as u32).filter(|h| *h < 24);
        }
        if !on[Toggle::ShowInfo as usize] {
            (self.hud.at, self.hud.clock) = (None, None);
        } else if self.ticks.is_multiple_of(10) {
            self.hud.at = g.coords(me);
            let read = |native| g.0.call(native, &[]).map(|r| r[0] as u32);
            self.hud.clock = read(id::HOURS).zip(read(id::MINUTES)).filter(|c| c.0 < 24 && c.1 < 60);
        }
    }

    /// Quem está em volta, menos os seus guarda-costas.
    fn near(&self, g: &Game, me: Entity, radius: f32) -> Vec<(Entity, [f32; 3], f32)> {
        let mut near = g.around(me, radius);
        near.retain(|n| !self.guards.has(n.0));
        near
    }

    fn people(&self, g: &Game, me: Entity, radius: f32) -> Vec<Entity> {
        let near = self.near(g, me, radius);
        near.into_iter().map(|n| n.0).filter(|&e| g.is(id::IS_PED, e) && !g.is(id::DEAD, e)).collect()
    }

    fn world_tick(&mut self, g: &Game, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) {
        let slow = self.ticks.is_multiple_of(SLOW);
        let (now, was) =
            (on[Toggle::FreezeClock as usize], self.toggles[Toggle::FreezeClock as usize]);
        if now != was || (now && slow) {
            g.run(id::PAUSE_CLOCK, &[u64::from(now), 0]);
        }
        let people = choices[Choice::People as usize];
        if people != 0 {
            for native in id::DENSITY {
                g.run(native, &[f(PEOPLE[people])]);
            }
        }
        let (now, was) = (choices[Choice::Speed as usize], self.choices[Choice::Speed as usize]);
        if now != was || (now != 0 && slow) {
            g.run(id::TIME_SCALE, &[f(SPEEDS[now])]);
        }
        let (now, was) = (choices[Choice::Gravity as usize], self.choices[Choice::Gravity as usize]);
        if now != was || (now != 0 && slow) {
            g.run(id::GRAVITY, &[now as u64]);
        }
        let (now, was) = (choices[Choice::Wind as usize], self.choices[Choice::Wind as usize]);
        if now != was || (now != 0 && slow) {
            g.run(id::WIND, &[f(WINDS[now])]);
        }
    }

    fn chaos_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES]) {
        if on[Toggle::AllFlee as usize] {
            g.on(id::ALL_FLEE, me, &[]);
        }
        if !on[Toggle::BlackHole as usize] {
            self.hole = None;
        } else if due(&mut self.next_hole, Duration::from_millis(100)) {
            self.hole_tick(g, me);
        }
        if on[Toggle::Quake as usize] && due(&mut self.next_quake, Duration::from_millis(180)) {
            g.run(id::SHAKE_CAM, &[u64::from(joaat("JOLT_SHAKE")), f(0.4)]);
            for (e, ..) in self.near(g, me, 60.0) {
                let (a, b, c) = (self.random(), self.random(), self.random());
                // Um em cada quatro pula de cada vez: parece um tremor, não uma explosão.
                if c < 0.25 {
                    g.push(e, [(a - 0.5) * 3.0, (b - 0.5) * 3.0, 1.5 + c * 8.0]);
                }
            }
        }
        if on[Toggle::FlyCars as usize] && due(&mut self.next_lift, Duration::from_millis(150)) {
            for (e, at, _) in self.near(g, me, 60.0) {
                if g.is(id::IS_VEHICLE, e) {
                    let low = g.coords(me).is_none_or(|h| at[2] < h[2] + 25.0);
                    g.steer(e, [0.0, 0.0, if low { 4.0 } else { 0.0 }], 5.0);
                }
            }
        }
        if on[Toggle::ForceField as usize] && due(&mut self.next_field, Duration::from_millis(100)) {
            self.blast(g, me, 6.0, 12.0, 0.15);
        }
        if on[Toggle::Meteors as usize] && due(&mut self.next_meteor, Duration::from_millis(700)) {
            let Some([x, y, z]) = g.coords(me) else { return };
            let angle = self.random() * std::f32::consts::TAU;
            let away = 20.0 + 40.0 * self.random().sqrt();
            let (mx, my) = (x + angle.cos() * away, y + angle.sin() * away);
            let ground = g.ground_z(mx, my, z + 30.0).filter(|gz| (gz - z).abs() < 40.0);
            g.explode([mx, my, ground.unwrap_or(z)], 1.0, 0.4);
        }
    }

    /// O buraco fica onde nasceu: 25 m à sua frente, 12 m acima.
    fn hole_tick(&mut self, g: &Game, me: Entity) {
        if self.hole.is_none() {
            let (Some([x, y, z]), Some(h)) = (g.coords(me), g.float(id::HEADING, &me)) else { return };
            self.hole = Some([x - h.sin() * 25.0, y + h.cos() * 25.0, z + 12.0]);
        }
        let Some(hole) = self.hole else { return };
        for (e, at, _) in self.near(g, me, 80.0) {
            let d = [0, 1, 2].map(|i| hole[i] - at[i]);
            let len = distance(hole, at).max(1.0);
            if len > 55.0 {
                continue;
            }
            // Mais rápido perto do centro, com um giro em volta.
            let pull = if len < 3.0 { 2.0 } else { 9.0 + 9.0 * (1.0 - len / 55.0) };
            let u = d.map(|c| c / len);
            let to = [(u[0] - u[1] * 0.6) * pull, (u[1] + u[0] * 0.6) * pull, u[2] * pull + 1.0];
            g.steer(e, to, 6.0);
        }
    }

    /// Empurra para longe quem está em volta; devolve quantos.
    fn blast(&self, g: &Game, me: Entity, radius: f32, strength: f32, up: f32) -> usize {
        let Some(c) = g.coords(me) else { return 0 };
        let near = self.near(g, me, radius);
        for &(e, at, d) in &near {
            let (dx, dy) = (at[0] - c[0], at[1] - c[1]);
            let len = dx.hypot(dy);
            let (dx, dy) = if len < 0.05 { (0.0, 1.0) } else { (dx / len, dy / len) };
            let k = strength * (1.0 - 0.5 * (d / radius).min(1.0));
            g.push(e, [dx * k, dy * k, k * up]);
        }
        near.len()
    }
}

/// Munição máxima para uma arma; falso quando ela não usa munição.
fn fill(g: &Game, me: Entity, weapon: u32) -> bool {
    let weapon = u64::from(weapon);
    let kind = g
        .0
        .call(id::AMMO_TYPE, &[me[0], me[1], weapon])
        .map_or(0, |r| r[0] as u32);
    if kind == 0 {
        return false;
    }
    let mut max = Out::new();
    g.on(id::MAX_AMMO, me, &[max.ptr(), weapon]);
    let max = match max.0[0] as u32 as i32 {
        n if n > 0 => n as u64,
        _ => 9999,
    };
    g.on(id::SET_AMMO, me, &[u64::from(kind), max, 0])
}

fn repair(g: &Game, car: Entity) -> bool {
    let ok = g.on(id::FIX, car, &[]);
    for native in [id::ENGINE_HEALTH, id::BODY_HEALTH, id::TANK_HEALTH] {
        g.on(native, car, &[f(1000.0)]);
    }
    g.on(id::DIRT, car, &[f(0.0)]);
    ok
}

/// Entrega o volante ao jogo: pela rota do GPS, ou sem destino.
fn steer_car(g: &Game, me: Entity, car: Entity, style: usize, route: bool) -> bool {
    let (speed, rules) = DRIVES[style];
    let rules = if route { rules | GPS } else { rules };
    let ok = g.on(id::DRIVE, me, &[car[0], car[1], f(speed), rules, u64::from(route)]);
    g.on(id::DRIVE_STYLE, me, &[rules]);
    g.on(id::DRIVE_SPEED, me, &[f(speed)]);
    ok
}

/// 1234567 vira "$1.234.567".
pub fn money(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-$" } else { "$" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn shield(g: &Game, car: Entity, on: bool) {
    g.on(id::INVINCIBLE, car, &[u64::from(on)]);
    for native in [id::VISIBLE_DAMAGE, id::CAN_BREAK, id::TYRES_BURST] {
        g.on(native, car, &[u64::from(!on)]);
    }
}

/// Tira do menu o que o motor precisa neste quadro.
pub fn take(menu: &mut Menu) -> ([bool; TOGGLES], [usize; CHOICES], Vec<Command>) {
    let commands: Vec<Command> = menu.queue.drain(..).collect();
    if commands.iter().any(|c| matches!(c, Command::AllOff)) {
        menu.all_off();
    }
    // O menu aberto apareceria na foto; abrir de novo é o jeito de parar.
    if commands.iter().any(|c| matches!(c, Command::Studio)) {
        menu.open = false;
    }
    (menu.toggles, menu.choices, commands)
}
