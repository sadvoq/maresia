//! Aplica no jogo o que está ligado no menu. Só roda na thread de script do jogo.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pengvin_mod::vehicles::Vehicle;

use crate::animacoes::Anims;
use crate::corpo::Body;
use crate::cuidados::{self, Care};
use crate::bancada;
use crate::bagunca::Mayhem;
use crate::cerco::Siege;
use crate::camera::Camera;
use crate::data::{WEAPONS, WEATHERS};
use crate::direcao::{Controls, Driving, Gauges, HOPS};
use crate::estudio::Studio;
use crate::fly::{Fly, heading};
use crate::game::{Entity, Game, NONE, Out, distance, f, id, joaat, vector};
use crate::gente::People;
use crate::give::{Give, Outcome};
use crate::guards::Guards;
use crate::menu::{CHOICES, Choice, Command, Hud, Menu, TOGGLES, Toggle};
use crate::lugares::{Spots, feet};
use crate::objetos::Objects;
use crate::tempo::{self, Sky};
use crate::paint::{Nitro, Paint};
use crate::placar::{Scores, six_stars};
use crate::garagem::{Garage, Saved};
use crate::nascer::{Births, Order, Recipe};
use crate::oficina::{self, Shop};
use crate::pecas::{self, Bench, Goal, Op, Parts};
use crate::rastreador::Trackers;
use crate::versoes::{self, VERSIONS};
use crate::poderes;
use crate::teleport::{Safe, Teleport};
use crate::copias::Copies;
use crate::corrida::{self, Race};
use crate::duble::Stunt;
use crate::reprise::Replay;

#[path = "palco.rs"]
mod palco;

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

/// As escolhas do último quadro.
struct Picked([usize; CHOICES]);

impl Default for Picked {
    fn default() -> Self {
        Self([0; CHOICES])
    }
}

impl std::ops::Deref for Picked {
    type Target = [usize; CHOICES];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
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
    /// Um lugar escolhido no menu, e não o marcador.
    there: bool,
}

#[derive(Default)]
pub struct Engine {
    frame: Option<u32>,
    ready: u32,
    ticks: u32,
    /// O que valeu no último quadro, para desfazer ao desligar.
    toggles: Was,
    choices: Picked,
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
    /// Votos: a câmera responde em graus ou em radianos?
    degrees: u32,
    radians: u32,
    random: u32,
    spots: Spots,
    sky: Sky,
    pub fly: Arc<Fly>,
    fly_ped: Entity,
    /// Quem voava quando o jogo começou a carregar: se o voo foi desligado nesse meio, volta ao normal.
    fly_left: [Entity; 2],
    fly_car: Entity,
    running: bool,
    float: Entity,
    nitro: Nitro,
    paint: Paint,
    trackers: Trackers,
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
    pub senses: crate::clima::Senses,
    pub studio: Studio,
    /// Peças da arma na mão.
    gun: bancada::Bench,
    pub arsenal: crate::arsenal::Arsenal,
    set_asked: Option<(usize, Instant)>,
    powers: poderes::Powers,
    pub tele: Arc<poderes::Grip>,
    pub controls: Controls,
    pub scores: Scores,
    mayhem: Mayhem,
    siege: Siege,
    driving: Driving,
    gauges: Gauges,
    /// Um pedido do menu mexeu no carro neste quadro.
    nudged: bool,
    /// O carro foi ajudado neste quadro, por um pedido ou por uma opção.
    fouled: bool,
    scores_asked: Option<Instant>,
    parts: Parts,
    bench: Bench,
    shop: Shop,
    births: Births,
    cycle: versoes::Cycle,
    pub garage: Garage,
    clear_asked: Option<(usize, Instant)>,
    grip: crate::portas::Grip,
    body: Body,
    anims: Anims,
    care: Care,
    /// A pessoa mexeu para andar.
    pub walked: bool,
    pub camera: Camera,
    people: People,
    pub objects: Objects,
    /// A velocidade do jogo posta por último.
    scale: Option<f32>,
    radar: crate::viaturas::Radar,
    pub director: crate::diretor::Director,
    pub getaway: crate::fuga::Getaway,
    copies: Copies,
    pub race: Race,
    stunt: Stunt,
    pub replay: Replay,
    track_asked: Option<(usize, Instant)>,
    /// O clima escolhido no menu, até a pessoa devolver ao jogo.
    picked: Option<u32>,
    scenes: crate::cenas::Director,
    pub moments: crate::minhas_cenas::Moments,
    alive: crate::perseguicao::Alive,
    pub daily: crate::desafio_dia::Daily,
    /// Dias desde 1970, para o desafio do dia.
    pub day: i64,
}

/// Raio e alcance de cada `Choice::Mayhem`.
const SIZES: [f32; 3] = [1.0, 0.6, 1.5];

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
        let camera = Camera::new(spot_file.with_extension("camera"));
        let body = Body::new(spot_file.with_file_name("corpo.txt"));
        let director = crate::diretor::Director::new(spot_file.with_extension("diretor"));
        let copies = Copies::new(spot_file.with_extension("copias"));
        let sky = Sky::new(spot_file.with_extension("relogio"));
        Self { copies, sky, camera, director, spots: Spots::new(spot_file), fly, body, random: 0x9E37_79B9, ..Self::default() }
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
        self.trackers.made(text.trim() == "ok");
        if text.trim() != "ok" {
            self.births.failed();
        }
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
                notes.extend(self.body.make_tick(g, me));
                notes.extend(self.people.make_tick(g, me));
                notes.extend(self.objects.make_tick(g, me));
                self.scenes.make_tick(g, me, &mut self.births);
                self.powers.load_tick(g, me, self.toggles[Toggle::CarGun as usize]);
                self.copies.make_tick(g, me);
            }
        }
        if self.frame == Some(frame) {
            self.run_all(g, commands, choices, &mut notes);
            return notes;
        }
        self.frame = Some(frame);
        if !present {
            self.camera.lost(g);
            self.director.lost(g);
            self.replay.lost(g);
            self.lost();
            if commands.iter().any(|c| !matches!(c, Command::LookGun)) {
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
            self.director.lost(g);
            return notes;
        }

        self.guards.spare = self.body.hidden();
        self.run_all(g, commands, choices, &mut notes);
        notes.extend(self.studio.tick(g, me, dt));
        if self.studio.on() {
            // Rua vazia, relógio parado e você fora da foto; tudo volta ao que era quando fecha.
            for t in [Toggle::God, Toggle::Invisible, Toggle::IgnoreAll, Toggle::NeverWanted, Toggle::FreezeClock] {
                toggles[t as usize] = true;
            }
            for t in [Toggle::Fly, Toggle::AllFlee, Toggle::ForceField, Toggle::Meteors, Toggle::BlackHole, Toggle::Quake, Toggle::FlyCars, Toggle::FreeCam,
                Toggle::GravityGun, Toggle::CarGun, Toggle::TeleShot, Toggle::SuperPunch, Toggle::Telekinesis, Toggle::BlastLanding] {
                toggles[t as usize] = false;
            }
            for t in Toggle::ALL.iter().filter(|t| t.is_wild()) {
                toggles[*t as usize] = false;
            }
            choices[Choice::People as usize] = PEOPLE.len() - 1;
            for c in [Choice::Speed, Choice::Gravity, Choice::Wind] {
                choices[c as usize] = 0;
            }
        }
        if self.body.busy() {
            // Nada pode mover você enquanto o controle passa.
            toggles[Toggle::TeleShot as usize] = false;
            toggles[Toggle::Fly as usize] = false;
        }
        // Um teleporte em andamento move o personagem: a câmera espera ele acabar.
        toggles[Toggle::FreeCam as usize] &= self.camera.on() || self.teleport.is_none();
        if self.replay.playing() {
            // A cena é da câmera dela: voo e câmera livre esperam.
            toggles[Toggle::God as usize] = true;
            toggles[Toggle::Fly as usize] = false;
            toggles[Toggle::FreeCam as usize] = false;
        }
        let flying = toggles[Toggle::Fly as usize];
        // Antes da câmera livre: as duas nunca ficam ligadas juntas.
        notes.extend(self.film_tick(g, me, dt, &toggles, &choices));
        notes.extend(self.camera.tick(g, me, dt, &toggles, &choices, flying));
        toggles[Toggle::God as usize] |= self.camera.on();
        notes.extend(self.objects.tick(g, me, dt));
        notes.extend(self.sky.tick(g, self.ticks.is_multiple_of(SLOW), &toggles, &choices));
        self.teleport_tick(g, &mut notes);
        self.fly_tick(g, me, &toggles, &choices);
        self.player_tick(g, me, dt, &toggles, &choices);
        self.wanted_tick(g, me, &toggles);
        self.guns_tick(g, me, &toggles);
        notes.extend(self.gun.tick(g, me, dt));
        let free = self.gives.is_empty() && self.give.is_none();
        notes.extend(self.arsenal.tick(g, me, &mut self.gun, free, dt));
        notes.extend(self.steady_tick(g, me, &toggles));
        notes.extend(self.powers_tick(g, me, dt, &toggles));
        self.car_tick(g, me, &toggles, &choices);
        notes.extend(self.replay_tick(g, me, dt, &toggles));
        self.world_tick(g, &toggles, &choices);
        self.chaos_tick(g, me, &toggles);
        notes.extend(self.fun_tick(g, me, dt, &toggles, &choices));
        notes.extend(self.drive_tick(g, me, &choices));
        notes.extend(self.paint.tick(g));
        notes.extend(self.trackers.tick(g, me, dt));
        notes.extend(self.parts_tick(g, me, dt));
        notes.extend(self.scene_tick(g, me, dt, &toggles, &choices));
        let level = if self.fly.on() || self.teleport.is_some() { 0 } else { choices[Choice::Grip as usize] };
        self.grip.tick(g, me, level);
        notes.extend(self.reveal_tick(g));
        if self.ticks.is_multiple_of(30) {
            notes.extend(self.guards.orders(g, me));
            self.people.orders(g, me);
        }
        self.hud_tick(g, me, &toggles);
        self.senses.tick(g, me, &mut self.hud);
        self.hud.bars = self.director.on() && choices[Choice::Bars as usize] == 0;
        if self.director.hides() {
            (self.hud.speed, self.hud.at, self.hud.clock) = (None, None, None);
        }
        (self.hud.race, self.hud.finish, self.hud.stunt) = (self.race.live(), self.race.card(), self.stunt.tally());
        if self.spawning.is_some_and(|(at, _)| at.elapsed() > SPAWN_TIME) {
            self.spawning = None;
            notes.push("O jogo não criou o veículo".into());
        }
        self.toggles = Was(toggles);
        self.choices = Picked(choices);
        let care = [Toggle::StayOn, Toggle::Breathe].map(|t| toggles[t as usize]);
        self.care.tick(g, me, care, self.ticks.is_multiple_of(120));
        let walked = std::mem::take(&mut self.walked);
        notes.extend(self.anims.tick(g, me, dt, walked));
        // Por último: a proteção de cima ainda mexe em quem você era no quadro passado.
        if self.teleport.is_none() {
            notes.extend(self.body.tick(g, g.player(), dt, toggles[Toggle::Invisible as usize]));
        } else {
            self.body.let_go();
        }
        notes
    }

    /// Sem jogador (carregando): o que estava em andamento não vale mais. As opções ligadas voltam
    /// a ser aplicadas quando ele aparecer.
    fn lost(&mut self) {
        self.ready = 0;
        // A proteção que ficou ligada sai na volta, se for a mesma pessoa e nada mais pedir.
        self.ped = NONE;
        self.jump = None;
        // Continua, ou solta quem ficou parado, quando o jogador voltar.
        if let Some(t) = &mut self.teleport {
            t.lost();
        }
        self.spawning = None;
        self.gives.clear();
        // Uma tarefa ainda rodando segue sendo acompanhada quando o jogador voltar.
        if self.give.as_ref().is_some_and(|g| !g.holding()) {
            self.give = None;
        }
        // O carro mudado (indestrutível, potência, sem peso) segue lembrado: se ainda existir na
        // volta, desligar a opção ou estar em outro o devolve ao normal.
        if self.fly_ped != NONE || self.fly_car != NONE {
            self.fly_left = [self.fly_ped, self.fly_car];
        }
        (self.fly_ped, self.fly_car) = (NONE, NONE);
        self.fly.set_on_foot(false);
        self.nitro.forget();
        self.paint.lost();
        self.trackers.lost();
        self.bench.lost();
        self.shop.lost();
        self.gun.lost();
        self.arsenal.lost();
        self.powers.lost();
        self.births.lost();
        self.cycle = versoes::Cycle::default();
        self.guards.lost();
        self.people.lost();
        self.objects.lost();
        self.scenes.lost();
        self.alive.lost();
        self.daily.stop();
        self.studio.lost();
        self.body.lost();
        self.anims.lost();
        self.care.lost();
        self.mayhem.lost();
        self.siege.lost();
        self.driving.lost();
        self.scores.lost();
        self.getaway.lost();
        self.radar.lost();
        self.drive = None;
        self.reveal = None;
        self.hole = None;
        self.hud = Hud::default();
        self.race.lost();
        self.stunt.lost();
        self.copies.lost();
    }

    // ---- pedidos do menu ----

    fn run_all(&mut self, g: &Game, commands: Vec<Command>, choices: [usize; CHOICES], notes: &mut Notes) {
        if commands.is_empty() {
            return;
        }
        let me = if self.ready >= READY_TICKS { g.player() } else { NONE };
        for c in commands {
            if me == NONE && matches!(c, Command::LookGun) {
                continue;
            }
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
        if let Some(why) = self.body_refuses(&c) {
            return Some(why.into());
        }
        if self.replay.busy() && !matches!(c, Command::LookGun | Command::LookParts | Command::AllOff) {
            // Qualquer pedido fecha a cena antes; pedir para rever de novo só fecha.
            let unseen = self.toggles[Toggle::Invisible as usize];
            self.replay.close(g, &mut self.copies, unseen);
            if matches!(c, Command::Rewatch) {
                return Some("Cena encerrada".into());
            }
        }
        let car = g.vehicle(me);
        let need_car = matches!(
            c,
            Command::Repair
                | Command::Untrack
                | Command::Boost
                | Command::CarJump
                | Command::Flip
                | Command::Stop
                | Command::DriveTo
                | Command::DriveAround
                | Command::Paint(_)
                | Command::Eject
                | Command::ReadParts
                | Command::Fit(..)
                | Command::Original
                | Command::MaxTune
                | Command::Shield(_)
                | Command::NextVersion
                | Command::Version(_)
                | Command::Park
                | Command::OpenDoors
                | Command::ShutDoors
                | Command::Hood
                | Command::Trunk
                | Command::LockCar
                | Command::UnlockCar
                | Command::RaceStart
                | Command::RaceFinish
                | Command::Race(_)
                | Command::RaceAgain
                | Command::StuntMark
                | Command::StuntAgain
                | Command::DriveSpot(..)
        );
        if need_car && !g.exists(car) {
            return Some("Entre em um veículo primeiro".into());
        }
        if matches!(c, Command::ClearWanted | Command::SixStars | Command::AllOff | Command::Scene(_) | Command::SceneUndo | Command::MyScene(_) | Command::DayRun) {
            self.getaway.cancel();
        }
        self.nudged |= matches!(
            c,
            Command::Boost | Command::CarJump | Command::Flip | Command::Stop | Command::Waypoint | Command::Place(..)
                | Command::GoSpot | Command::Eject | Command::Race(_) | Command::RaceAgain | Command::StuntAgain
        );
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
                self.drive = ok.then(|| Drive { car, to, since: Instant::now(), style, there: false });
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
                self.picked = None;
                self.alive.yield_weather();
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
            Command::Spawn(v) => Some(self.spawn(g, me, v, Recipe::Plain, NONE)),
            Command::OpenDoors | Command::ShutDoors | Command::Hood | Command::Trunk | Command::LockCar | Command::UnlockCar => {
                Some(crate::portas::doors(g, car, c))
            }
            Command::BringLast => Some(crate::portas::bring(g, me).into()),
            Command::LookGun => {
                self.gun.want();
                None
            }
            Command::Pack(n) | Command::TakeSet(n) => {
                if !self.gives.is_empty() || self.give.is_some() {
                    return Some("Calma, ainda estou pegando as outras".into());
                }
                let pack = matches!(c, Command::Pack(_));
                let all = if pack { self.arsenal.pack(n) } else { self.arsenal.take(n) };
                if all.is_empty() {
                    return Some("Este conjunto está vazio".into());
                }
                self.gives.extend(all);
                Some("Pegando as armas...".into())
            }
            Command::SaveSet(n) => {
                let sure = self.set_asked.take().is_some_and(|(i, t)| i == n && t.elapsed().as_secs() < 8);
                if self.arsenal.full(n) && !sure {
                    self.set_asked = Some((n, Instant::now()));
                    return Some("Já tem um conjunto aqui. Aperte de novo para trocar".into());
                }
                self.gun.renew(me);
                Some(self.arsenal.save(n))
            }
            Command::Grab => {
                if !self.toggles[Toggle::Telekinesis as usize] {
                    return Some("Ligue a telecinese primeiro".into());
                }
                let sight = self.sight(g);
                let guards = &self.guards;
                Some(self.powers.grab(g, me, sight, false, |e| guards.has(e)).into())
            }
            Command::LetGo => Some(if self.powers.drop_it(g) { "Largado" } else { "Nada na mão" }.into()),
            Command::GunPart(slot, item) => Some(self.gun.part(g, me, slot, item)),
            Command::BestGun => Some(self.gun.build(g, me, true)),
            Command::StockGun => Some(self.gun.build(g, me, false)),
            Command::LookParts => {
                if car != NONE && self.shop.show.car != car && !self.shop.measuring(car) {
                    self.shop.measure(car, false);
                }
                None
            }
            Command::ReadParts | Command::Fit(..) | Command::Original | Command::MaxTune | Command::Shield(_)
            | Command::NextVersion | Command::Version(_) | Command::Park
            | Command::SpawnVersion(_) | Command::SpawnParked(_) | Command::ClearSpace(_) => self.workshop(g, me, car, c),
            Command::Untrack => self.trackers.ask(g, car),
            Command::Repair => said(repair(g, car), "Veículo novinho"),
            Command::Boost => {
                let speed = g.float(id::SPEED, &car).unwrap_or(10.0);
                let next = (speed + 25.0).min(120.0);
                said(g.on(id::FORWARD_SPEED, car, &[f(next), 0]), "Turbo!")
            }
            Command::CarJump => {
                let height = HOPS[choices[Choice::HopHeight as usize]];
                said(self.driving.hop(g, car, height)?, "Pulou!")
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
            Command::SaveSpot => Some(self.spots.save(g, me)),
            Command::GoSpot => match self.spots.last().copied() {
                Some(s) => self.go(g, s.at, s.name, true),
                None => Some("Você ainda não salvou um lugar".into()),
            },
            Command::Spot(at, name) => self.go(g, at, name, true),
            Command::ForgetSpot(at, _) => Some(self.spots.forget(g, at)),
            Command::TeleBack => match self.spots.origin() {
                Some(at) => {
                    let before = self.teleport.is_some();
                    let said = self.jump(g, at, "onde você estava", true);
                    if !before && self.teleport.is_some() {
                        self.spots.returned();
                    }
                    said
                }
                None => Some("Você ainda não usou o teleporte".into()),
            },
            Command::ClockStep(hours) => {
                self.alive.yield_clock();
                Some(tempo::step(g, hours))
            }
            Command::Clock(h) => {
                self.alive.yield_clock();
                said(g.run(id::SET_CLOCK, &[u64::from(h), 0, 0, 0]), "Hora mudada")
            }
            Command::Weather(i) => {
                let (label, name) = WEATHERS[i];
                let ok = g.run(id::WEATHER, &[u64::from(joaat(name)), 1, 1, 0, 0, 0, 0]);
                self.picked = ok.then(|| joaat(name));
                self.alive.yield_weather();
                said(ok, &format!("Clima: {label}"))
            }
            Command::Shockwave => {
                let n = self.blast(g, me, 15.0, 40.0, 0.35);
                Some(if n == 0 { "Ninguém por perto".into() } else { format!("{n} pelos ares") })
            }
            Command::Studio => {
                if self.camera.on() {
                    return Some("Saia da câmera livre primeiro".into());
                }
                if g.exists(car) {
                    return Some("Saia do veículo antes".into());
                }
                if self.spawning.is_some() || self.teleport.is_some() || self.fly.on() || self.scenes.working() || g.is(id::IN_AIR, me) {
                    return Some("Fique parado no chão primeiro".into());
                }
                Some(self.studio.start(g, me))
            }
            Command::CamMark | Command::CamUndo | Command::CamClear | Command::CamPlay | Command::CamOrbit => {
                if self.teleport.is_some() || self.studio.on() {
                    return Some("Espere um pouco e tente de novo".into());
                }
                Some(self.camera.command(g, me, c))
            }
            Command::Person(group) => {
                let [kind, mood] = [Choice::Kind, Choice::Mood].map(|c| choices[c as usize]);
                Some(self.people.person(g, me, kind, mood, self.toggles[Toggle::Armed as usize], group))
            }
            Command::Animal(i) => Some(self.people.animal(g, me, i, choices[Choice::Mood as usize])),
            Command::PeopleUndo => Some(self.people.undo(g)),
            Command::PeopleClear => Some(self.people.clear(g)),
            Command::Object(i) => Some(self.objects.object(g, me, i, self.toggles[Toggle::Loose as usize])),
            Command::Ramp => Some(self.objects.ramp(g, me)),
            Command::Looping => Some(self.objects.looping(g, me)),
            Command::PutDown => Some(self.objects.put_down(g)),
            Command::ObjectUndo => Some(self.objects.undo(g)),
            Command::ObjectClear => Some(self.objects.clear(g)),
            // As opções já foram zeradas no menu; o próximo quadro desfaz cada uma.
            Command::AllOff => {
                self.race.off(g, &mut self.copies);
                self.stunt.clear();
                self.replay.off(g, &mut self.copies, false);
                self.body.off();
                self.anims.stop(g, me);
                self.objects.drop_it(g);
                self.scene_off(g, me);
                if self.drive.take().is_some() {
                    g.on(id::STOP_TASKS, me, &[0, 0]);
                }
                if self.scores.chasing() {
                    self.scores.finish(g);
                    g.on(id::CLEAR_WANTED, me, &[]);
                }
                Some("Tudo desligado".into())
            }
            Command::Become(who) => Some(self.body.become_one(g, me, who)),
            Command::BecomeRandom => Some(self.body.become_random(g, me)),
            Command::BecomeAgain => Some(self.body.become_again(g, me)),
            Command::BackToYou => Some(self.body.back(g, me)),
            Command::Remake => Some(self.body.remake(g, me)),
            Command::SwapLead => Some(self.body.swap(g, me)),
            Command::Animate(hash) => Some(self.anims.play(g, me, hash).into()),
            Command::Wash => Some(cuidados::wash(g, me).into()),
            Command::AnimAgain => Some(self.anims.again(g, me).into()),
            Command::AnimStop => Some(self.anims.stop(g, me).into()),
            Command::Eject => said(self.mayhem.eject(g, me, car), "Ejetado!"),
            Command::SixStars => {
                if self.scores.chasing() {
                    g.on(id::CLEAR_WANTED, me, &[]);
                    return self.scores.finish(g);
                }
                if self.toggles[Toggle::NeverWanted as usize] {
                    return Some("Desligue o Nunca procurado antes".into());
                }
                let ok = six_stars(g, me);
                if ok {
                    self.scores.chase(true);
                }
                said(ok, "Valendo! Escolha de novo para desistir")
            }
            Command::Score(r) => Some(match self.scores.best()[r as usize] {
                Some(v) => format!("{}: {}", r.label(), r.show(v)),
                None => "Ainda sem recorde".into(),
            }),
            Command::ClearScores => {
                let sure = self.scores_asked.take().is_some_and(|t| t.elapsed().as_secs() < 8);
                if !sure {
                    self.scores_asked = Some(Instant::now());
                    return Some("Aperte de novo para confirmar: não tem volta".into());
                }
                self.scores.clear(g);
                self.getaway.clear(g);
                Some("Recordes apagados".into())
            }
            Command::Film => self.director.film(choices[Choice::Director as usize], self.senses.open),
            Command::CameraBack => Some(self.director.back(g)),
            Command::BestGetaway => Some(self.getaway.tell()),
            Command::RaceStart => Some(self.race.mark_start(g, car)),
            Command::RaceFinish => Some(self.race.mark_finish(g, car)),
            Command::Race(space) => self.race_to(g, me, car, space),
            Command::RaceAgain => match self.race.again() {
                Some(space) => self.race_to(g, me, car, space),
                None => Some("Escolha uma pista primeiro".into()),
            },
            Command::RaceStop => {
                Some(if self.race.stop(g, &mut self.copies) { "Corrida encerrada" } else { "Nenhuma corrida agora" }.into())
            }
            Command::ForgetTrack(space) => {
                let sure = self.track_asked.take().is_some_and(|(s, t)| s == space && t.elapsed().as_secs() < 8);
                if !sure {
                    self.track_asked = Some((space, Instant::now()));
                    return Some("Aperte de novo para confirmar: não tem volta".into());
                }
                self.race.stop(g, &mut self.copies);
                Some(self.race.forget(space))
            }
            Command::StuntMark => Some(self.taken().map_or_else(|| self.stunt.mark(g, me, car), String::from)),
            Command::StuntAgain => {
                if let Some(why) = self.taken() {
                    return Some(why.into());
                }
                Some(self.stunt.again(g, me, car, repair).1)
            }
            Command::StuntClear => Some(if self.stunt.clear() { "Ponto apagado" } else { "Nenhum ponto marcado" }.into()),
            Command::Rewatch => {
                if let Some(why) = self.taken() {
                    return Some(why.into());
                }
                if self.race.on() {
                    return Some("Pare a corrida primeiro".into());
                }
                Some(self.replay.ask(g, me, &mut self.copies))
            }
            Command::Scene(_) | Command::SceneUndo | Command::MyScene(_) | Command::KeepScene | Command::ForgetScene(_)
            | Command::DayRun | Command::DayBest | Command::DriveSpot(..) => Some(self.scene_run(g, me, c)),
        }
    }

    /// Outra coisa do Maresia está com você ou com o carro.
    fn taken(&self) -> Option<&'static str> {
        if self.camera.on() {
            return Some("Saia da câmera livre primeiro");
        }
        if self.scenes.working() {
            return Some("Ainda estou montando a outra cena");
        }
        let busy = self.teleport.is_some() || self.fly.on() || self.fly_car != NONE || self.studio.on() || self.body.busy();
        busy.then_some("Espere um pouco e tente de novo")
    }

    fn race_to(&mut self, g: &Game, me: Entity, car: Entity, space: usize) -> Option<String> {
        if let Some(why) = self.taken() {
            return Some(why.into());
        }
        self.daily.stop();
        // O piloto automático não larga o volante sozinho.
        if self.drive.take().is_some() {
            g.on(id::STOP_TASKS, me, &[0, 0]);
        }
        match self.race.ask(g, me, car, space, &mut self.copies) {
            Err(why) => Some(why.into()),
            Ok(corrida::Ask::Go(text)) => Some(text),
            Ok(corrida::Ask::Far(at, name)) => {
                let said = self.go(g, at, name, true);
                if self.teleport.is_none() {
                    self.race.stop(g, &mut self.copies);
                }
                said
            }
        }
    }

    /// Antes do tempo do jogo, que segue a cena.
    fn replay_tick(&mut self, g: &Game, me: Entity, dt: f32, on: &[bool; TOGGLES]) -> Option<String> {
        let free = self.taken().is_none();
        let foul = self.nudged || self.teleport.is_some() || self.fly_car != NONE;
        let (record, unseen) = (on[Toggle::Replay as usize] && !self.studio.on(), on[Toggle::Invisible as usize]);
        self.replay.tick(g, me, dt, record, foul, free, unseen, &mut self.copies)
    }

    fn go(&mut self, g: &Game, at: [f32; 3], name: &'static str, exact: bool) -> Option<String> {
        let (from, busy) = (feet(g, g.player()), self.teleport.is_some());
        let said = self.jump(g, at, name, exact);
        if let Some(from) = from.filter(|_| !busy && self.teleport.is_some()) {
            self.spots.leave(from);
        }
        said
    }

    fn jump(&mut self, g: &Game, at: [f32; 3], name: &'static str, exact: bool) -> Option<String> {
        if self.teleport.is_some() {
            return Some("Já estou te levando".into());
        }
        if self.camera.on() {
            return Some("Saia da câmera livre primeiro".into());
        }
        match Teleport::begin(g, &mut self.safe, at, name, exact) {
            Ok(t) => {
                self.teleport = Some(t);
                Some(format!("Indo: {name}"))
            }
            Err(why) => Some(why.into()),
        }
    }

    /// O que não combina com estar, ou estar virando, outra pessoa.
    fn body_refuses(&self, c: &Command) -> Option<&'static str> {
        match c {
            Command::Cash(_) | Command::Bank(_) | Command::Story(_) | Command::SaveGame | Command::Studio
                if self.body.astray() => Some("Volte a ser você antes"),
            // Mover alguém enquanto o controle passa derruba o jogo.
            Command::Place(..) | Command::GoSpot | Command::Waypoint | Command::Spot(..) | Command::TeleBack
            | Command::Spawn(_) | Command::SpawnVersion(_) | Command::SpawnParked(_) | Command::NextVersion
            | Command::Version(_) | Command::Eject | Command::Race(_) | Command::RaceAgain | Command::StuntAgain
                if self.body.busy() =>
            {
                Some("Espere a mudança de agora acabar")
            }
            Command::Become(_) | Command::BecomeRandom | Command::BecomeAgain | Command::BackToYou
            | Command::Remake | Command::SwapLead
                if self.fly.on() || self.teleport.is_some() || self.studio.on() || self.spawning.is_some() =>
            {
                Some("Fique parado no chão primeiro")
            }
            Command::Become(_) | Command::BecomeRandom | Command::BecomeAgain | Command::BackToYou
            | Command::Remake | Command::SwapLead
                if self.scenes.working() => Some("Ainda estou montando a outra cena"),
            Command::Animate(_) | Command::AnimAgain if self.body.busy() => Some("Espere a mudança de agora acabar"),
            Command::Animate(_) | Command::AnimAgain
                if self.fly.on() || self.teleport.is_some() || self.studio.on() =>
            {
                Some("Fique parado no chão primeiro")
            }
            _ => None,
        }
    }

    /// Oficina, versões e garagem.
    fn workshop(&mut self, g: &Game, me: Entity, car: Entity, c: Command) -> Option<String> {
        const WAIT: &str = "Calma, ainda estou trocando as outras peças";
        let ask = |bench: &mut Bench, ops: Vec<Op>, said: &'static str| {
            if bench.ask(car, Goal::Ops(ops), said, true) { "Trocando peças..." } else { WAIT }
        };
        let model = |e: Entity| g.0.call(id::MODEL, &e).map_or(0, |r| r[0]);
        let text = match c {
            Command::ReadParts => {
                if !self.shop.measuring(car) {
                    self.shop.measure(car, false);
                }
                "Lendo as peças do veículo..."
            }
            Command::MaxTune => {
                self.shop.measure(car, true);
                "Tunando..."
            }
            Command::Fit(slot, 0) => {
                if self.bench.restore_slot(g, &self.parts, car, slot) { "Trocando peças..." } else { WAIT }
            }
            Command::Fit(_, item) => ask(&mut self.bench, vec![Op::Put(item)], "Peça no lugar"),
            Command::Original => {
                if self.bench.busy(car) || self.shop.measuring(car) {
                    WAIT
                } else if self.bench.restore(car) {
                    "Voltando ao original..."
                } else {
                    "A oficina não mudou este veículo"
                }
            }
            Command::Shield(kind) => {
                let item = [oficina::GLASS, oficina::TYRES, oficina::BODY];
                let items = if kind < 3 { &item[kind..=kind] } else { &item[..] };
                if kind >= 3 {
                    for native in id::TANK_SAFE {
                        g.on(native, car, &[u64::from(kind == 3)]);
                    }
                }
                if kind == 4 {
                    if self.bench.unshield(car) { "Trocando peças..." } else { WAIT }
                } else {
                    ask(&mut self.bench, items.iter().map(|&i| Op::Put(i)).collect(), "Blindado")
                }
            }
            Command::NextVersion => {
                let (preset, at, of) = match self.cycle.next(g, car) {
                    Ok(next) => next,
                    Err(why) => return Some(why.into()),
                };
                self.bench.remember(g, &self.parts, car, true);
                if !g.on(id::PRESET_APPLY, car, &[u64::from(preset)]) {
                    return Some("Esta versão do jogo não tem essa função".into());
                }
                self.trackers.follow(car);
                self.bench.changed.push(car);
                return Some(format!("Variação {at} de {of}"));
            }
            Command::Version(i) => {
                let v = &VERSIONS[i];
                if model(car) != v.car.key {
                    return Some("Esta versão é de outro modelo".into());
                }
                let kit = self.parts.rack(g, car).map(|r| self.parts.kit(g, r));
                // Sem saber o conjunto, trocar de carro à toa apagaria o seu.
                let Some(kit) = kit else { return Some("Não consegui ler as peças deste veículo".into()) };
                if kit == v.kit {
                    self.bench.remember(g, &self.parts, car, true);
                    g.on(id::PRESET_APPLY, car, &[u64::from(v.preset())]);
                    self.trackers.follow(car);
                    self.bench.changed.push(car);
                    return Some(format!("Versão: {}", v.name));
                }
                // Outro conjunto de fábrica só entra direito num carro novo.
                return Some(self.spawn(g, me, v.car, Recipe::Version(v.preset()), car));
            }
            Command::SpawnVersion(i) => {
                let v = &VERSIONS[i];
                return Some(self.spawn(g, me, v.car, Recipe::Version(v.preset()), NONE));
            }
            Command::Park => {
                let key = model(car);
                let Some(v) = pengvin_mod::vehicles::VEHICLES.iter().find(|v| v.key == key) else {
                    return Some("Este veículo não dá para guardar".into());
                };
                if self.bench.busy(car) {
                    return Some(WAIT.into());
                }
                let (Some(rack), Some(on)) = (self.parts.rack(g, car), self.parts.on(g, car)) else {
                    return Some("Não consegui ler as peças deste veículo".into());
                };
                let saved = Saved { car: v, kit: self.parts.kit(g, rack), parts: pecas::kept(&self.parts, on) };
                match self.garage.park(saved) {
                    Ok(space) => return Some(format!("{} guardado na vaga {}", v.name, space + 1)),
                    Err(why) => why,
                }
            }
            Command::SpawnParked(space) => {
                let Some(s) = self.garage.cars.get(space).cloned().flatten() else { return Some("Esta vaga está vazia".into()) };
                let preset = versoes::of_kit(s.car.key, s.kit);
                return Some(self.spawn(g, me, s.car, Recipe::Saved(preset, s.parts), NONE));
            }
            Command::ClearSpace(space) => {
                if self.garage.cars.get(space).is_none_or(Option::is_none) {
                    "Esta vaga está vazia"
                } else if !self.clear_asked.take().is_some_and(|(s, t)| s == space && t.elapsed().as_secs() < 8) {
                    self.clear_asked = Some((space, Instant::now()));
                    "Aperte de novo para apagar da garagem"
                } else {
                    match self.garage.clear(space) {
                        Ok(()) => "Vaga liberada",
                        Err(why) => why,
                    }
                }
            }
            _ => return None,
        };
        Some(text.into())
    }

    fn parts_tick(&mut self, g: &Game, me: Entity, dt: f32) -> Notes {
        if let Some(car) = self.trackers.born.take() {
            self.births.born(car);
        }
        self.births.tick(g, me, dt, &self.parts, &mut self.bench, &mut self.shop);
        let mut notes = Notes::new();
        notes.extend(self.bench.tick(g, &mut self.parts, dt));
        let mine = if self.shop.idle() { NONE } else { g.vehicle(me) };
        notes.extend(self.shop.tick(g, &mut self.parts, &mut self.bench, mine));
        notes
    }

    /// Entrega ao menu o carro medido e a garagem.
    pub fn display(&mut self, menu: &mut Menu) {
        if let Some(spots) = self.spots.news() {
            menu.set_spots(spots);
        }
        if let Some(moments) = self.moments.news() {
            menu.set_moments(moments);
        }
        menu.display(&self.shop.show, &self.garage);
        menu.show_gun(&self.gun.look);
        if let Some(card) = self.getaway.take_card() {
            menu.show_getaway(card);
        }
        if let Some(tracks) = self.race.tracks.news() {
            menu.set_tracks(tracks);
        }
    }

    fn spawn(&mut self, g: &Game, me: Entity, v: &'static Vehicle, recipe: Recipe, replaces: Entity) -> String {
        if self.spawning.is_some() || self.studio.on() {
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
        self.trackers.expect(g, me, v.key, at);
        let on = |t: Toggle| self.toggles[t as usize];
        // Trocar a versão depois desfaria a escolha ou as peças da garagem.
        self.trackers.keep = !matches!(recipe, Recipe::Plain);
        let still = !self.fly.on() && self.teleport.is_none();
        let enter = (on(Toggle::SpawnEnter) || replaces != NONE) && still;
        // Trocar o seu carro só vale se você puder passar para o novo.
        let old = match replaces {
            NONE if on(Toggle::SpawnReplace) => self.births.last,
            car => if still { car } else { NONE },
        };
        // O carro da garagem volta como foi guardado.
        let tune = on(Toggle::SpawnTuned) && !matches!(recipe, Recipe::Saved(..));
        self.births.expect(Order { recipe, enter, tune, old });
        if !g.0.spawn_vehicle(&payload) {
            return "O PengVIn não aceitou o pedido".into();
        }
        self.spawning = Some((Instant::now(), v.name));
        format!("Criando {}...", v.name)
    }

    // ---- por quadro ----

    /// A polícia em volta, que o diretor e a fuga com nota dividem, e o diretor.
    fn film_tick(&mut self, g: &Game, me: Entity, dt: f32, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) -> Option<String> {
        let filming = choices[Choice::Director as usize] != 0;
        self.radar.tick(g, me, filming || on[Toggle::Getaway as usize]);
        let taken = [Toggle::Fly, Toggle::FreeCam, Toggle::Telekinesis].into_iter().any(|t| on[t as usize]);
        let cue = crate::diretor::Cue {
            menu: self.senses.open,
            busy: taken || self.replay.busy() || self.camera.on() || self.studio.on() || self.teleport.is_some() || self.body.busy() || self.objects.hand.on(),
            autopilot: self.drive.is_some(),
            steer: self.controls.steer,
            trigger: self.controls.brake > 0.4,
        };
        self.director.tick(g, me, dt, choices, &self.radar, cue)
    }

    /// Bagunça, direção e desafios, que têm módulos próprios.
    fn fun_tick(&mut self, g: &Game, me: Entity, dt: f32, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) -> Notes {
        let is = |t: Toggle| on[t as usize];
        let size = SIZES[choices[Choice::Mayhem as usize]];
        let mut notes = self.mayhem.tick(g, me, dt, on, size, &self.guards, &self.powers);
        let helped = [
            Toggle::God, Toggle::Regen, Toggle::Fly, Toggle::Invisible, Toggle::IgnoreAll, Toggle::PoliceIgnore,
            Toggle::NeverWanted, Toggle::NoCops,
        ]
        .into_iter()
        .any(is);
        notes.extend(self.siege.tick(g, me, dt, is(Toggle::Siege), helped, &self.guards, &mut self.scores));

        let driving = [Toggle::Cruise, Toggle::WaterDrive, Toggle::Glide, Toggle::Measure].into_iter().any(is)
            || [Choice::Drift, Choice::Brake, Choice::Horn].into_iter().any(|c| choices[c as usize] > 0)
            || self.nudged;
        let car = if driving { g.vehicle(me) } else { NONE };
        let busy = self.teleport.is_some() || self.fly_car != NONE || self.drive.is_some();
        let pushed = self.driving.tick(g, me, car, dt, on, choices, self.controls, busy);
        let odd = [Choice::Speed, Choice::Gravity].into_iter().any(|c| choices[c as usize] != 0);
        let foul = std::mem::take(&mut self.nudged) || pushed || busy || odd || is(Toggle::CarFloat);
        self.fouled = foul;
        notes.extend(self.scores.tick(g, me, car, dt, is(Toggle::Measure), foul, helped));
        let aided = foul || helped || !self.guards.is_empty() || crate::fuga::helped(on, choices);
        self.getaway.tick(g, me, dt, is(Toggle::Getaway), &self.radar, aided, is(Toggle::NeverWanted));
        let faster = choices[Choice::Power as usize] != 0 || is(Toggle::Nitro) || self.camera.time(choices).is_some();
        notes.extend(self.race.tick(g, me, dt, self.teleport.is_some() || self.fly_car != NONE || self.body.busy(), foul || faster, &mut self.copies));
        notes.extend(self.stunt.tick(g, me, dt, foul || faster));
        self.copies.tick(g);
        self.gauges.read(g, if is(Toggle::ShowSpeed) { g.vehicle(me) } else { NONE }, self.ticks);
        // No painel, a ré é zero.
        let Gauges { gear, rpm, health, nitro } = self.gauges;
        self.hud.gear = gear.map(|n| n.clamp(0, 16) as u8);
        (self.hud.rpm, self.hud.health, self.hud.nitro) = (rpm, health, nitro);
        notes
    }

    fn give_tick(&mut self, g: &Game, notes: &mut Notes) {
        if self.give.is_none() && self.gives.is_empty() {
            return;
        }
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
            let me = g.player();
            for e in std::mem::take(&mut self.safe).entities {
                // O jogador e o veículo indestrutível têm dono próprio logo abaixo.
                if e != self.ped && e != me && e != self.car_god && g.exists(e) {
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
            let back = self.ped == NONE;
            self.ped = me;
            self.ped_protected &= back;
            self.ped_steady &= back;
            self.jump = None;
        }

        self.jump_tick(g, me, dt, JUMPS[choices[Choice::Jump as usize]]);

        let flying = self.fly_ped != NONE;
        let protect = is(Toggle::God) || flying || self.jump.is_some() || self.mayhem.ejected() || self.safe.entities.contains(&me);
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
        if is(Toggle::FullWallet) && !self.body.astray() && self.ticks.is_multiple_of(120) {
            // Cheia, a carteira só responde que não cabe mais.
            let _ = g.0.wallet(20_000);
        }
        let run = RUNS[choices[Choice::Run as usize]];
        let run = if run == 1.0 || flying || self.teleport.is_some() || !g.is(id::ON_FOOT, me) { 1.0 } else { run };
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
        let left = std::mem::take(&mut self.fly_left);
        if left != [NONE; 2] {
            // Quem segue voando é preparado outra vez; quem ficou para trás é solto.
            self.fly_ped = if left[0] == ped { NONE } else { left[0] };
            self.fly_car = if left[1] == car { NONE } else { left[1] };
        }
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
        if self.jump.is_none() && height <= 0.0 {
            return;
        }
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
        let shots = [Toggle::AimHelp, Toggle::Incendiary, Toggle::GravityGun, Toggle::CarGun, Toggle::TeleShot, Toggle::SuperPunch];
        let special = shots.iter().any(|t| on[*t as usize]);
        if !kill && !blow && !shove && !special && !on[Toggle::Telekinesis as usize] && self.guards.is_empty() {
            return;
        }
        if self.ticks.is_multiple_of(5) {
            self.learn_camera(g, me);
        }
        if g.is(id::SHOOTING, me) && due(&mut self.next_shot, Duration::from_millis(80)) {
            self.shot(g, me, kill, blow, shove);
            if special {
                self.special_shot(g, me, on);
            }
        }
    }

    fn sight(&self, g: &Game) -> Option<poderes::Sight> {
        let (cam, rot) = (g.vec(id::CAM_COORD, &[])?, g.vec(id::CAM_ROTATION, &[2])?);
        Some((cam, direction(rot, self.degrees >= self.radians)))
    }

    fn special_shot(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES]) {
        self.powers.shot();
        let Some(sight) = self.sight(g) else { return };
        if on[Toggle::CarGun as usize] {
            self.powers.fire_car(g, sight);
        }
        let found = poderes::ray(g, me, sight.0, poderes::along(sight, 1000.0));
        if on[Toggle::AimHelp as usize] && found.is_none_or(|(_, e)| e == NONE || !g.is(id::IS_PED, e)) {
            self.aim_help(g, me, sight);
        }
        if let Some((at, e)) = found {
            let e = if e == me || self.guards.has(e) || !g.exists(e) { NONE } else { e };
            self.powers.hit(g, me, at, e, on);
        }
    }

    /// O tiro passou a menos de 5 graus de quem te ataca, sem nada na frente: conta como acerto.
    fn aim_help(&self, g: &Game, me: Entity, (cam, dir): poderes::Sight) {
        let near = self.near(g, me, 100.0).into_iter().filter_map(|(e, at, _)| {
            let d = [0, 1, 2].map(|i| at[i] - cam[i]);
            let cos = (0..3).map(|i| d[i] * dir[i]).sum::<f32>() / distance(at, cam).max(0.1);
            (cos > 0.9962).then_some((e, at, cos))
        });
        let foe = near
            .filter(|n| g.is(id::IS_PED, n.0) && !g.is(id::DEAD, n.0))
            .filter(|n| g.yes(id::FIGHTING, &[n.0[0], n.0[1], me[0], me[1]]))
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let Some((e, at, _)) = foe else { return };
        let past = [0, 1, 2].map(|i| at[i] + (at[i] - cam[i]) * 0.05);
        if poderes::ray(g, me, cam, past).is_none_or(|hit| hit.1 != e) {
            return;
        }
        let health = g.0.call(id::HEALTH, &e).map_or(0, |r| r[0] as i32);
        if health > 0 {
            g.on(id::SET_HEALTH, e, &[(health - 40).max(0) as u64, me[0], me[1], 0, 0]);
        }
    }

    fn steady_tick(&mut self, g: &Game, me: Entity, on: &[bool; TOGGLES]) -> Option<String> {
        let (spread, recoil) = (Toggle::NoSpread as usize, Toggle::NoRecoil as usize);
        let changed = on[spread] != self.toggles[spread] || on[recoil] != self.toggles[recoil];
        if !changed && !((on[spread] || on[recoil]) && self.ticks.is_multiple_of(SLOW)) {
            return None;
        }
        let hand = if on[spread] || on[recoil] { bancada::in_hand(g, me) } else { 0 };
        let ok = g.0.steady(if hand == UNARMED { 0 } else { hand }, on[spread], on[recoil]);
        (changed && !ok && (on[spread] || on[recoil])).then(|| "Só funciona na versão 1.0.2.1 do jogo".into())
    }

    fn powers_tick(&mut self, g: &Game, me: Entity, dt: f32, on: &[bool; TOGGLES]) -> Option<String> {
        let safe = self.jump.is_some() || on[Toggle::God as usize];
        let landing = on[Toggle::BlastLanding as usize] && self.fly_ped == NONE && self.teleport.is_none();
        self.powers.landing(g, me, landing, safe);
        let sight = on[Toggle::Telekinesis as usize].then(|| self.sight(g)).flatten();
        let guards = &self.guards;
        self.powers.tick(g, me, dt.clamp(0.0, 0.1), on, sight, &self.tele, |e| guards.has(e))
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
        // Com tudo desligado, o veículo não importa: o que houver para desfazer está guardado.
        let any = [Toggle::CarGod, Toggle::Fuel, Toggle::CarRepair, Toggle::CarFloat, Toggle::Nitro].into_iter().any(|t| on[t as usize])
            || choices[Choice::Power as usize] != 0;
        let car = if any { g.vehicle(me) } else { NONE };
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
            if crate::direcao::health(g, car).is_some_and(|h| h < 0.975) {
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
            match drive.to.filter(|_| drive.there) {
                Some(to) => palco::drive_to(g, me, drive.car, style, to),
                None => steer_car(g, me, drive.car, style, drive.to.is_some()),
            };
        }
        if let (Some(to), Some(at)) = (drive.to, g.coords(me)) {
            if (to[0] - at[0]).hypot(to[1] - at[1]) < ARRIVED {
                self.drive = None;
                g.on(id::STOP_TASKS, me, &[0, 0]);
                g.on(id::FORWARD_SPEED, g.vehicle(me), &[f(0.0), 0]);
                return Some("Chegamos".into());
            }
            if !drive.there && !g.yes(id::WAYPOINT_ACTIVE, &[]) {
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

    /// Sem o que os poderes seguram: ali só um move de cada vez.
    fn loose(&self, g: &Game, me: Entity, radius: f32) -> Vec<(Entity, [f32; 3], f32)> {
        let mut near = self.near(g, me, radius);
        near.retain(|n| !self.powers.holds(n.0) && !self.powers.hides(n.0));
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
        let speed = choices[Choice::Speed as usize];
        let crash = self.director.time().filter(|_| speed == 0 && !self.race.on());
        let now = self.camera.time(choices).or(self.replay.time()).or(crash).unwrap_or(SPEEDS[speed]);
        // Na primeira vez escreve sempre: um mod recarregado pode ter deixado o jogo devagar.
        if self.scale != Some(now) || (now != 1.0 && slow) {
            g.run(id::TIME_SCALE, &[f(now)]);
        }
        self.scale = Some(now);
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
            for (e, ..) in self.loose(g, me, 60.0) {
                let (a, b, c) = (self.random(), self.random(), self.random());
                // Um em cada quatro pula de cada vez: parece um tremor, não uma explosão.
                if c < 0.25 {
                    g.push(e, [(a - 0.5) * 3.0, (b - 0.5) * 3.0, 1.5 + c * 8.0]);
                }
            }
        }
        if on[Toggle::FlyCars as usize] && due(&mut self.next_lift, Duration::from_millis(150)) {
            for (e, at, _) in self.loose(g, me, 60.0) {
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
        for (e, at, _) in self.loose(g, me, 80.0) {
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
    let mut commands = commands;
    if menu.wants_parts() {
        commands.push(Command::LookParts);
    }
    if menu.wants_gun() {
        commands.push(Command::LookGun);
    }
    // O menu aberto apareceria na foto; abrir de novo é o jeito de parar.
    if commands.iter().any(|c| matches!(c, Command::Studio)) {
        menu.open = false;
    }
    if commands.iter().any(|c| matches!(c, Command::CamMark | Command::CamPlay | Command::CamOrbit)) {
        menu.toggles[Toggle::FreeCam as usize] = true;
    }
    (menu.toggles, menu.choices, commands)
}
