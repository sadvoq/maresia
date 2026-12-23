//! Cenas prontas: lugar, hora, clima, carro, gente, objetos e estrelas montados com um botão, uma peça
//! por vez. Só junta o que o mod já faz; os nomes são os das listas de `gente.rs`, `objetos.rs` e
//! `data/lugares.txt`. "Desfazer" devolve o que valia antes e apaga o que nasceu aqui, e só isso.

use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

use pengvin_mod::vehicles::VEHICLES;

use crate::ceu::{self, Sky};
use crate::criar::{Maker, Order, erase, show};
use crate::game::{Entity, Game, NONE, Out, distance, f, id, joaat, model_key, vector};
use crate::gente::{ANIMALS, KINDS, Mood, command, prepare};
use crate::lugares::feet;
use crate::nascer::{self, Births, Recipe};
use crate::objetos::{OBJECTS, PLATE, Size, put, ramp};
use crate::teleport::{Safe, Teleport};

/// Para onde a cena olha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    /// O lado com a água mais perto.
    Sea,
    /// O lado com mais chão plano.
    Flat,
    /// Em cima da rua mais perto, no sentido dela.
    Road,
    Turn(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Still,
    Wander,
    Friend,
    Foe,
    /// Uma animação do jogo, pelo número.
    Play(u32),
}

const HIPHOP: Act = Act::Play(0xA922_7024);
const LATIN: Act = Act::Play(0x562C_B17D);
const RAVE: Act = Act::Play(0xAF92_DD46);
const HANDS: Act = Act::Play(0xC3ED_327F);
const CHEER: Act = Act::Play(0x739E_C644);
const FILM: Act = Act::Play(0xF735_6024);

/// Uma peça e onde ela fica: metros à frente e à direita. Os nomes são os das listas do mod.
#[derive(Clone, Copy, Debug)]
pub enum Piece {
    /// Modelo, frente, lado e quanto vira, em graus.
    Car(&'static str, f32, f32, f32),
    /// Tipo, na ordem de `Choice::Kind`.
    Person(usize, f32, f32, Act),
    Animal(&'static str, f32, f32, Act),
    Thing(&'static str, f32, f32, f32),
    Ramp(f32, f32),
}

use Piece::{Animal, Car, Person, Ramp, Thing};

pub struct Scene {
    pub name: &'static str,
    pub help: &'static str,
    pub place: &'static str,
    pub at: [f32; 2],
    pub face: Face,
    pub hour: u32,
    pub minute: u32,
    pub weather: &'static str,
    pub car: &'static str,
    pub stars: u32,
    pub cast: &'static [Piece],
}

const STREET: usize = 0;
const PARTY: usize = 1;
const SPORT: usize = 2;
const ZOMBIE: usize = 9;

pub static SCENES: [Scene; 10] = [
    Scene {
        name: "Pôr do sol na praia",
        help: "Um clássico na areia, fogueira, música e gente dançando.",
        place: "Beach Party Site", at: [-5909.9, -6169.3], face: Face::Sea,
        hour: 18, minute: 40, weather: "am_scattered_clouds", car: "devanity", stars: 0,
        cast: &[
            Thing("Fogueira de praia", 4.0, -7.0, 0.0), Thing("Guarda-sol", 8.0, -11.0, 0.0),
            Thing("Cadeira de salva-vidas", 9.0, 9.0, 0.0), Thing("Caixa de som", 1.0, -10.0, 0.0),
            Thing("Flamingo inflável", 7.0, 6.0, 30.0),
            Person(PARTY, 5.5, -8.5, LATIN), Person(PARTY, 2.5, -8.5, LATIN), Person(PARTY, 4.0, -9.2, HANDS),
            Person(STREET, 8.0, -9.5, FILM), Animal("Cachorro caramelo", 3.0, 3.5, Act::Friend),
        ],
    },
    Scene {
        name: "Fuga na tempestade",
        help: "Um superesportivo na ponte, raios e quatro estrelas.",
        place: "Star Island Bridge", at: [677.2, 186.1], face: Face::Road,
        hour: 22, minute: 30, weather: "am_thunder_storm", car: "cheetah2", stars: 4,
        cast: &[],
    },
    Scene {
        name: "Corrida na chuva",
        help: "Grid de largada à noite, com rivais parados e torcida.",
        place: "Gellhorn International Raceway", at: [-6733.3, 2325.4], face: Face::Flat,
        hour: 22, minute: 0, weather: "am_rain", car: "zorrusso", stars: 0,
        cast: &[
            Car("emerus", 6.0, 4.0, 0.0), Car("tempesta", 6.0, -4.0, 0.0), Car("furia", -1.0, 4.0, 0.0),
            Thing("Barreira de corrida", 14.0, -9.0, 90.0), Thing("Barreira de corrida", 14.0, 9.0, 90.0),
            Thing("Refletor de palco", 10.0, -10.0, 0.0), Thing("Refletor de palco", 10.0, 10.0, 0.0),
            Person(SPORT, 9.0, -8.5, CHEER), Person(PARTY, 7.0, -8.5, HANDS), Person(STREET, 5.0, -8.5, FILM),
            Person(SPORT, 9.0, 8.5, CHEER), Person(PARTY, 7.0, 8.5, HANDS),
        ],
    },
    Scene {
        name: "Pista de saltos",
        help: "Três rampas em linha reta, com carros para pular por cima.",
        place: "Wild Hog Airfield", at: [-7335.1, 3252.5], face: Face::Flat,
        hour: 10, minute: 0, weather: "am_clear", car: "dominator", stars: 0,
        cast: &[
            Ramp(70.0, 0.0), Car("stanier", 84.0, 0.0, 90.0), Car("sultan", 87.0, 0.0, 90.0), Car("primo", 90.0, 0.0, 90.0),
            Ramp(150.0, 0.0), Car("bus2", 165.0, 0.0, 90.0), Ramp(235.0, 0.0),
            Thing("Cone", 62.0, -3.0, 0.0), Thing("Cone", 62.0, 3.0, 0.0),
            Person(SPORT, 60.0, -9.0, CHEER), Person(STREET, 63.0, -9.0, FILM),
        ],
    },
    Scene {
        name: "Apocalipse de animais",
        help: "Tigre, urso e jacarés soltos no centro. Os bravos vão te atacar.",
        place: "Panos Plaza", at: [-242.5, 687.0], face: Face::Road,
        hour: 17, minute: 30, weather: "am_fog", car: "marshall", stars: 0,
        cast: &[
            Animal("Tigre", 22.0, -4.0, Act::Foe), Animal("Urso", 24.0, 3.0, Act::Foe), Animal("Pantera negra", 20.0, 6.0, Act::Foe),
            Animal("Jacaré", 16.0, -6.0, Act::Foe), Animal("Jacaré de duas cabeças", 18.0, 0.0, Act::Foe), Animal("Javali", 26.0, 0.0, Act::Foe),
            Animal("Dodô", 12.0, 5.0, Act::Wander), Animal("Pavão", 12.0, -5.0, Act::Wander), Animal("Chimpanzé", 14.0, 7.0, Act::Wander),
        ],
    },
    Scene {
        name: "Noite dos zumbis",
        help: "Uma igreja abandonada, neblina e dez zumbis atrás de você.",
        place: "Abandoned Church", at: [-5508.7, 6866.8], face: Face::Flat,
        hour: 3, minute: 0, weather: "am_fog", car: "outlaw", stars: 0,
        cast: &[
            Thing("Tambor com fogo", 9.0, -5.0, 0.0), Thing("Tambor com fogo", 9.0, 5.0, 0.0),
            Person(ZOMBIE, 20.0, -6.0, Act::Foe), Person(ZOMBIE, 22.0, -2.0, Act::Foe), Person(ZOMBIE, 20.0, 2.0, Act::Foe),
            Person(ZOMBIE, 22.0, 6.0, Act::Foe), Person(ZOMBIE, 26.0, -4.0, Act::Foe), Person(ZOMBIE, 26.0, 4.0, Act::Foe),
            Person(ZOMBIE, 28.0, 0.0, Act::Foe), Person(ZOMBIE, -16.0, -4.0, Act::Foe), Person(ZOMBIE, -18.0, 0.0, Act::Foe),
            Person(ZOMBIE, -16.0, 4.0, Act::Foe),
        ],
    },
    Scene {
        name: "Baile na praia",
        help: "Mesa de DJ, luzes, caixas de som e uma pista de dança.",
        place: "Muscle Sands", at: [2021.7, 388.1], face: Face::Sea,
        hour: 23, minute: 0, weather: "am_clear", car: "mambagt", stars: 0,
        cast: &[
            Thing("Mesa de DJ", 9.0, -12.0, 0.0), Thing("Caixa de som", 9.0, -15.0, 0.0), Thing("Caixa de som", 9.0, -9.0, 0.0),
            Thing("Luz de DJ", 8.0, -14.0, 0.0), Thing("Luz de DJ", 8.0, -10.0, 0.0), Thing("Tocha", 2.0, -16.0, 0.0),
            Thing("Tocha", 2.0, -8.0, 0.0),
            Person(PARTY, 10.2, -12.0, HANDS), Person(PARTY, 6.0, -14.0, RAVE), Person(PARTY, 6.0, -12.0, HIPHOP),
            Person(PARTY, 6.0, -10.0, RAVE), Person(PARTY, 4.0, -13.0, HANDS), Person(PARTY, 4.0, -11.0, RAVE),
            Person(STREET, 2.5, -12.0, FILM),
        ],
    },
    Scene {
        name: "Encontro de carros",
        help: "Fila de esportivos num estacionamento, com som e curiosos.",
        place: "Bus Parking Lot", at: [-1575.5, -653.0], face: Face::Flat,
        hour: 21, minute: 0, weather: "am_clear", car: "elegy", stars: 0,
        cast: &[
            Car("growler", 6.0, 4.0, 0.0), Car("banshee", 6.0, 8.0, 0.0), Car("comet7", 6.0, -4.0, 0.0), Car("coquette4", 6.0, -8.0, 0.0),
            Thing("Caixa de som", 12.0, -6.0, 0.0), Thing("Caixa de som", 12.0, 6.0, 0.0), Thing("Luz de DJ", 12.0, 0.0, 0.0),
            Person(PARTY, 10.5, -4.0, HIPHOP), Person(PARTY, 10.5, 4.0, HIPHOP), Person(STREET, 11.0, 2.0, FILM),
            Person(STREET, 11.0, -2.0, Act::Still), Person(PARTY, 11.5, 8.0, Act::Wander),
        ],
    },
    Scene {
        name: "No olho do furacão",
        help: "A praia de Vice Beach no clima de furacão, numa picape alta.",
        place: "Beach Volleyball", at: [2023.9, 337.8], face: Face::Sea,
        hour: 16, minute: 0, weather: "am_hurricane", car: "sandkingxt", stars: 0,
        cast: &[
            Thing("Cadeira de salva-vidas", 10.0, 7.0, 0.0), Thing("Barreira de plástico", 11.0, -5.0, 0.0),
            Thing("Barreira de plástico", 11.0, -2.0, 0.0), Thing("Saco de areia", 9.0, -8.0, 0.0),
        ],
    },
    Scene {
        name: "Manhã no pântano",
        help: "Acampamento na névoa, com jacarés e flamingos em volta.",
        place: "Buckskin Swamp", at: [-3845.4, 1432.1], face: Face::Flat,
        hour: 6, minute: 20, weather: "am_misty", car: "swamp", stars: 0,
        cast: &[
            Thing("Barraca", 7.0, -8.0, 0.0), Thing("Fogueira de praia", 4.0, -7.0, 0.0), Thing("Lenha", 3.0, -10.0, 0.0),
            Person(STREET, 5.5, -7.5, Act::Still),
            Animal("Jacaré", 14.0, 6.0, Act::Wander), Animal("Jacaré", 18.0, -3.0, Act::Wander), Animal("Flamingo", 12.0, 9.0, Act::Wander),
            Animal("Flamingo", 13.0, 10.0, Act::Wander), Animal("Veado", 22.0, 2.0, Act::Wander), Animal("Guaxinim", 6.0, -4.0, Act::Wander),
        ],
    },
];

/// O que montar. Também serve para as cenas guardadas e para o desafio do dia.
#[derive(Clone)]
pub struct Plan {
    pub name: &'static str,
    /// Com `exact`, a altura é a dos pés.
    pub at: [f32; 3],
    pub exact: bool,
    pub place: &'static str,
    pub face: Face,
    pub minutes: u32,
    pub weather: u32,
    /// Modelo, versão e peças; onde ele fica à frente.
    pub car: Option<(u64, Option<u32>, Vec<u32>)>,
    pub ahead: f32,
    pub stars: u32,
    pub cast: &'static [Piece],
}

fn car_key(model: &str) -> u64 {
    VEHICLES.iter().find(|v| v.model == model).map_or_else(|| model_key(model), |v| v.key)
}

impl Plan {
    pub fn of(s: &'static Scene) -> Self {
        Self {
            name: s.name,
            at: [s.at[0], s.at[1], 0.0],
            exact: false,
            place: s.place,
            face: s.face,
            minutes: s.hour * 60 + s.minute,
            weather: joaat(s.weather),
            car: Some((car_key(s.car), None, Vec::new())),
            ahead: 6.0,
            stars: s.stars,
            cast: s.cast,
        }
    }
}

/// O que a tela mostra enquanto há algo em andamento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    /// Nome da cena e quanto já foi, de 0 a 100.
    Build(&'static str, u8),
    /// Segundos, dezenas de metros até a chegada e para que lado, em 16 partes de volta.
    Race { secs: u32, tens: u32, turn: u8 },
}

/// Como tudo estava antes da primeira cena.
#[derive(Clone, Copy)]
struct Before {
    feet: [f32; 3],
    minutes: Option<u32>,
    sky: Sky,
    stars: u32,
    car: Entity,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    /// Saindo do carro da cena, ou do seu.
    Leave,
    Travel,
    /// Procura para onde olhar, um lado por quadro.
    Look(usize),
    Build,
    On,
    /// Voltando para onde a pessoa estava; verdadeiro depois que o teleporte começou.
    Return(bool),
}

struct Show {
    plan: Plan,
    step: Step,
    time: f32,
    base: [f32; 3],
    turn: f32,
    /// O melhor lado até agora e quanto ele vale.
    best: (f32, f32),
    total: usize,
    missing: usize,
    car: Entity,
    /// Quem começa a agir quando tudo estiver pronto.
    actors: Vec<(Entity, Act, Instant)>,
    dressed: bool,
    stars: bool,
}

/// Fora da lista de peças: o carro de quem joga.
const MINE: usize = usize::MAX;
/// Segundos depois de chegar, para o chão em volta carregar.
const SETTLE: f32 = 1.0;
const SIDES: usize = 16;
/// Uma peça que não nasce não segura as outras para sempre.
const BUILD_TIME: f32 = 90.0;
const AGAIN: Duration = Duration::from_secs(5);
const WATCH: u32 = 30;

#[derive(Default)]
pub struct Director {
    show: Option<Show>,
    before: Option<Before>,
    maker: Maker,
    things: Vec<Entity>,
    cars: Vec<Entity>,
    /// O carro da cena em que a pessoa ainda está: some quando ela descer.
    later: Vec<Entity>,
    next: Option<Plan>,
    broken: bool,
    /// A escolha de clima que voltou a valer, para o motor saber.
    pub given: Option<Option<u32>>,
}

/// O que o diretor usa do motor.
pub struct Stage<'a> {
    pub teleport: &'a mut Option<Teleport>,
    pub safe: &'a mut Safe,
    pub births: &'a mut Births,
    /// O clima escolhido no menu.
    pub picked: Option<u32>,
    /// "Nunca procurado" ligado.
    pub never: bool,
    /// O controle está passando para outro corpo: mover alguém agora derruba o jogo.
    pub busy: bool,
}

/// O nó de rua perto de um ponto; a mesma chamada do piloto automático do Kerosene.
pub fn road(g: &Game, at: [f32; 3]) -> Option<[f32; 3]> {
    let (mut node, mut turn) = (Out::new(), Out::new());
    let v = vector(at);
    if !g.yes(id::NEAR_ROAD, &[v[0], v[1], node.ptr(), turn.ptr(), 1, f(3.0), 0]) {
        return None;
    }
    let node = [node.0[0] as u32, (node.0[0] >> 32) as u32, node.0[1] as u32].map(f32::from_bits);
    node.iter().all(|c| c.is_finite()).then_some(node)
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Um ponto a tantos metros à frente e à direita.
pub fn along(base: [f32; 3], turn: f32, ahead: f32, side: f32) -> [f32; 3] {
    let (sin, cos) = turn.sin_cos();
    [base[0] - sin * ahead + cos * side, base[1] + cos * ahead + sin * side, base[2]]
}

/// O chão perto da altura da cena; um telhado ou um buraco não vale.
fn floor(g: &Game, at: [f32; 3]) -> f32 {
    g.ground_z(at[0], at[1], at[2] + 4.0).filter(|z| (z - at[2]).abs() < 4.0).unwrap_or(at[2])
}

fn wet(g: &Game, at: [f32; 3], ground: f32) -> bool {
    g.water_z(at[0], at[1]).is_some_and(|w| w > ground + 0.2 && w < at[2] + 3.0)
}

/// Onde a pessoa pisa: do banco de um carro, a altura dos pés não é a do chão.
pub fn stand(g: &Game, me: Entity, car: Entity) -> Option<[f32; 3]> {
    if car == NONE {
        return feet(g, me);
    }
    let [x, y, z] = g.coords(car)?;
    let ground = g.ground_z(x, y, z + 1.0).filter(|low| (z - low).abs() < 4.0);
    Some([x, y, ground.unwrap_or(z - 0.6)])
}

fn get_out(g: &Game, me: Entity) {
    if g.vehicle(me) != NONE {
        g.on(id::STOP_NOW, me, &[0, 0]);
    }
}

fn order(g: &Game, s: &Show, piece: Piece, tag: usize) -> Option<Order> {
    let (key, ped, ahead, side, turn) = match piece {
        Car(model, a, b, t) => (car_key(model), false, a, b, t),
        Person(kind, a, b, _) => {
            let all = KINDS[kind];
            (model_key(all[tag % all.len()]), true, a, b, 180.0)
        }
        Animal(name, a, b, _) => (model_key(ANIMALS.iter().find(|n| n.0 == name)?.1), true, a, b, 180.0),
        Thing(name, a, b, t) => (model_key(OBJECTS.iter().find(|n| n.1 == name)?.2), false, a, b, 180.0 + t),
        Ramp(a, b) => (model_key(PLATE), false, a, b, 0.0),
    };
    let mut at = along(s.base, s.turn, ahead, side);
    let mut ground = floor(g, at);
    if s.plan.face == Face::Sea && wet(g, at, ground) {
        // A água chegou perto: a peça vai para trás do carro.
        at = along(s.base, s.turn, -ahead, side);
        ground = floor(g, at);
        if wet(g, at, ground) {
            return None;
        }
    }
    let heading = s.turn + turn.to_radians();
    Some(Order { key, ped, at: [at[0], at[1], ground + 1.0], heading, loose: false, tag })
}

fn park(g: &Game, car: Entity, at: [f32; 3], heading: f32) {
    show(g, car);
    g.place(car, at);
    let v = vector([0.0, 0.0, heading]);
    g.on(id::SET_ROTATION, car, &[v[0], v[1], 2, 1]);
}

fn act(g: &Game, me: Entity, e: Entity, what: Act) {
    match what {
        Act::Still => command(g, me, e, Mood::Still),
        Act::Wander => command(g, me, e, Mood::Wander),
        Act::Friend => command(g, me, e, Mood::Friend),
        Act::Foe => command(g, me, e, Mood::Foe),
        Act::Play(hash) => {
            g.on(crate::animacoes::PLAY, e, &[u64::from(hash), u64::from(u32::MAX), 1, 0, f(-1.0), 0]);
        }
    }
}

/// Põe as estrelas do jeito do menu; zero só limpa.
fn set_stars(g: &Game, me: Entity, stars: u32) {
    g.on(id::CLEAR_WANTED, me, &[]);
    if stars > 0 {
        g.run(id::MAX_WANTED, &[u64::from(stars.max(5))]);
        g.on(id::RAISE_WANTED, me, &[u64::from(stars)]);
    }
}

fn stars(g: &Game, me: Entity) -> u32 {
    g.0.call(id::WANTED, &me).map_or(0, |r| r[0] as u32).min(6)
}

impl Show {
    fn new(plan: Plan) -> Self {
        Self {
            plan, step: Step::Leave, time: 0.0, base: [0.0; 3], turn: 0.0, best: (0.0, 0.0), total: 0, missing: 0,
            car: NONE, actors: Vec::new(), dressed: false, stars: false,
        }
    }

    fn go(&mut self, step: Step) {
        (self.step, self.time) = (step, 0.0);
    }

    /// Mede um lado. Verdadeiro quando já sabe para onde olhar.
    fn look(&mut self, g: &Game, n: usize) -> bool {
        let turn = n as f32 / SIDES as f32 * TAU;
        match self.plan.face {
            Face::Turn(h) => {
                self.turn = h;
                return true;
            }
            Face::Road => {
                if n == 0 {
                    match road(g, self.base).filter(|r| flat(*r, self.base) < 80.0 && (r[2] - self.base[2]).abs() < 12.0) {
                        Some(node) => self.base = node,
                        None => {
                            self.plan.face = Face::Flat;
                            return false;
                        }
                    }
                }
                // A direção sai do próximo nó da rua: o ângulo que a função devolve não foi conferido.
                if let Some(next) = road(g, along(self.base, turn, 25.0, 0.0)) {
                    let d = flat(next, self.base);
                    if (8.0..45.0).contains(&d) && (next[2] - self.base[2]).abs() < 6.0 && d > self.best.0 {
                        self.best = (d, (self.base[0] - next[0]).atan2(next[1] - self.base[1]));
                    }
                }
            }
            Face::Flat => {
                let clear = (1..=9).map(|i| i as f32 * 20.0).take_while(|&away| {
                    let at = along(self.base, turn, away, 0.0);
                    g.ground_z(at[0], at[1], at[2] + 30.0).is_some_and(|z| (z - at[2]).abs() < 1.2)
                });
                let far = clear.count() as f32;
                if far > self.best.0 {
                    self.best = (far, turn);
                }
            }
            Face::Sea => {
                let near = (1..=8).map(|i| i as f32 * 15.0).find(|&away| {
                    let at = along(self.base, turn, away, 0.0);
                    wet(g, at, g.ground_z(at[0], at[1], at[2] + 4.0).unwrap_or(-50.0))
                });
                if let Some(value) = near.map(|d| 1.0 / d).filter(|v| *v > self.best.0) {
                    self.best = (value, turn);
                }
            }
        }
        self.turn = self.best.1;
        n + 1 >= SIDES
    }
}

impl Director {
    pub fn on(&self) -> bool {
        self.show.is_some() || self.next.is_some()
    }

    /// A cena com este nome está montada e a pessoa pode jogar.
    pub fn ready(&self, name: &str) -> Option<Entity> {
        self.show.as_ref().filter(|s| s.step == Step::On && s.plan.name == name).map(|s| s.car)
    }

    /// Pedida e ainda não começada.
    pub fn waiting(&self) -> bool {
        self.next.is_some()
    }

    /// Pedida, em montagem ou sendo desfeita: a pessoa vai ser movida.
    pub fn working(&self) -> bool {
        self.next.is_some() || self.show.as_ref().is_some_and(|s| s.step != Step::On)
    }

    /// Marca a cena para começar; quando não dá, o recado diz por quê.
    pub fn start(&mut self, g: &Game, me: Entity, plan: Plan, stage: &Stage) -> String {
        if let Some(why) = ceu::story(g) {
            return why.into();
        }
        if self.show.as_ref().is_some_and(|s| s.step != Step::On) {
            return "Ainda estou montando a outra cena".into();
        }
        if g.is(id::DEAD, me) || g.is(id::IN_AIR, me) || g.is(id::IN_WATER, me) {
            return "Fique parado no chão primeiro".into();
        }
        let car = g.vehicle(me);
        if car != NONE && g.float(id::SPEED, &car).is_some_and(|v| v > 3.0) {
            return "Pare o veículo primeiro".into();
        }
        let Some(feet) = stand(g, me, car) else { return "Personagem indisponível agora".into() };
        if self.before.is_none() {
            let car = if self.cars.contains(&car) || self.later.contains(&car) { NONE } else { car };
            self.before = Some(Before { feet, minutes: ceu::minutes(g), sky: ceu::read(g, stage.picked), stars: stars(g, me), car });
        }
        let said = format!("Montando: {}", plan.name);
        self.next = Some(plan);
        said
    }

    /// De onde a pessoa saiu, para "Voltar para onde eu estava".
    pub fn home(&self) -> Option<[f32; 3]> {
        self.before.map(|b| b.feet)
    }

    pub fn undo(&mut self, g: &Game, me: Entity, stage: &mut Stage) -> String {
        let Some(show) = self.show.as_mut() else { return "Nenhuma cena montada".into() };
        if matches!(show.step, Step::Return(_)) {
            return "Já estou te levando".into();
        }
        if g.vehicle(me) == NONE && g.is(id::IN_AIR, me) {
            return "Fique parado no chão primeiro".into();
        }
        self.next = None;
        get_out(g, me);
        // A queda, se o carro estava andando, não machuca.
        stage.safe.add(me);
        g.protect(me, true);
        show.go(Step::Return(false));
        self.sweep(g, me);
        self.restore(g, me, true);
        "Desfazendo a cena...".into()
    }

    /// Fecha sem levar a pessoa a lugar nenhum: "Desligar tudo", missão ou carregamento.
    pub fn close(&mut self, g: &Game, me: Entity, clock: bool) -> bool {
        self.next = None;
        // Depois de uma morte ou no começo de uma missão, as estrelas de antes seriam um castigo.
        if let Some(b) = &mut self.before {
            b.stars = 0;
        }
        let was = self.show.is_some();
        self.sweep(g, me);
        self.restore(g, me, clock);
        self.show = None;
        self.before = None;
        was
    }

    /// Apaga o que nasceu aqui. O carro com a pessoa dentro espera ela descer.
    fn sweep(&mut self, g: &Game, me: Entity) {
        self.maker.cancel();
        for e in self.things.drain(..) {
            erase(g, e);
        }
        let mine = g.vehicle(me);
        for car in self.cars.drain(..) {
            if car == mine || (g.exists(car) && !g.delete(car)) {
                self.later.push(car);
            }
        }
    }

    fn restore(&mut self, g: &Game, me: Entity, clock: bool) {
        let (Some(b), Some(s)) = (self.before, self.show.as_mut()) else { return };
        if std::mem::take(&mut s.dressed) {
            ceu::give_back(g, b.sky);
            self.given = Some(b.sky.picked);
            if let Some(m) = b.minutes.filter(|_| clock) {
                ceu::set_minutes(g, m);
            }
        }
        if std::mem::take(&mut s.stars) {
            set_stars(g, me, b.stars);
        }
    }

    /// Sem jogador: o mundo antigo foi embora. O resto é arrumado quando ele voltar.
    pub fn lost(&mut self) {
        self.maker.cancel();
        self.next = None;
        self.broken |= self.show.is_some() || !self.things.is_empty() || !self.cars.is_empty();
    }

    /// Em toda chamada da thread de script: criar depende do programa do momento.
    pub fn make_tick(&mut self, g: &Game, me: Entity, births: &mut Births) {
        let Some((order, made)) = self.maker.tick(g) else { return };
        let Some(s) = self.show.as_mut().filter(|s| s.step == Step::Build) else {
            if let Ok(e) = made {
                erase(g, e);
            }
            return;
        };
        let Ok(e) = made else {
            s.missing += 1;
            return;
        };
        if order.tag == MINE {
            self.cars.push(e);
            s.car = e;
            park(g, e, order.at, order.heading);
            g.on(id::CAR_ENGINE, e, &[1, 1, 0]);
            let (preset, parts) = s.plan.car.as_mut().map_or((None, Vec::new()), |c| (c.1, std::mem::take(&mut c.2)));
            births.adopt(e, if preset.is_some() || !parts.is_empty() { Recipe::Saved(preset, parts) } else { Recipe::Plain });
            return;
        }
        match s.plan.cast[order.tag] {
            Car(..) => {
                self.cars.push(e);
                park(g, e, order.at, order.heading);
                nascer::unlock(g, e);
                if flat(order.at, s.base) > 50.0 {
                    // Longe, o chão pode ainda não ter carregado: parado, não cai.
                    g.on(id::FREEZE, e, &[1]);
                }
            }
            Person(.., what) | Animal(.., what) => {
                show(g, e);
                self.things.push(e);
                let mood = match what {
                    Act::Friend => Mood::Friend,
                    Act::Foe => Mood::Foe,
                    Act::Wander => Mood::Wander,
                    Act::Still | Act::Play(_) => Mood::Still,
                };
                prepare(g, me, e, mood, false);
                s.actors.push((e, what, Instant::now()));
            }
            piece @ (Thing(..) | Ramp(..)) => {
                show(g, e);
                g.on(id::FREEZE, e, &[1]);
                self.things.push(e);
                let ground = [order.at[0], order.at[1], order.at[2] - 1.0];
                if let Some(size) = Size::of(g, order.key) {
                    let (at, turn) = if matches!(piece, Ramp(..)) {
                        ramp(&size, ground, order.heading)
                    } else {
                        ([ground[0], ground[1], ground[2] - size.lo[2]], [0.0, 0.0, order.heading])
                    };
                    put(g, e, at, turn);
                }
                g.on(id::COLLISION, e, &[1, 1, 0]);
            }
        }
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, ticks: u32, stage: &mut Stage) -> Option<String> {
        if self.show.is_none() && self.next.is_none() && self.later.is_empty() && !self.broken {
            return None;
        }
        if std::mem::take(&mut self.broken) {
            let was = self.close(g, me, false);
            return was.then(|| "O carregamento encerrou a cena".into());
        }
        let watch = ticks.is_multiple_of(WATCH);
        if watch && !self.later.is_empty() {
            let mine = g.vehicle(me);
            self.later.retain(|&car| car == mine || (g.exists(car) && !g.delete(car)));
        }
        if let Some(plan) = self.next.take() {
            // A cena de antes sai primeiro; o que valia antes dela continua guardado.
            get_out(g, me);
            self.sweep(g, me);
            let old = self.show.replace(Show::new(plan));
            if let (Some(old), Some(new)) = (old, self.show.as_mut()) {
                (new.dressed, new.stars) = (old.dressed, old.stars);
                if old.stars {
                    set_stars(g, me, 0);
                }
            }
        }
        let s = self.show.as_mut()?;
        s.time += dt.clamp(0.0, 0.1);
        if watch && matches!(s.step, Step::On | Step::Build) && ceu::playing(g).is_some() {
            self.close(g, me, true);
            return Some("O jogo começou outra coisa: desfiz a cena".into());
        }
        match s.step {
            Step::Leave => {
                let seated = g.vehicle(me) != NONE;
                if s.time < 0.3 || (seated && s.time < 1.5) || stage.teleport.is_some() || stage.busy {
                    return None;
                }
                if seated {
                    self.close(g, me, true);
                    return Some("Saia do veículo antes".into());
                }
                match Teleport::begin(g, stage.safe, s.plan.at, s.plan.place, s.plan.exact) {
                    Ok(t) => *stage.teleport = Some(t),
                    Err(why) => {
                        self.close(g, me, true);
                        return Some(why.into());
                    }
                }
                s.go(Step::Travel);
            }
            Step::Travel => {
                if stage.teleport.is_some() {
                    s.time = 0.0;
                    return None;
                }
                let here = feet(g, me).filter(|at| flat(*at, s.plan.at) < 40.0);
                let Some(at) = here else {
                    // Não chegou: o teleporte já trouxe de volta e contou por quê.
                    self.close(g, me, true);
                    return None;
                };
                if s.time < SETTLE {
                    return None;
                }
                s.base = [at[0], at[1], g.ground_z(at[0], at[1], at[2] + 2.0).filter(|z| (z - at[2]).abs() < 3.0).unwrap_or(at[2])];
                s.dressed = true;
                ceu::set_minutes(g, s.plan.minutes);
                if s.plan.weather != 0 {
                    ceu::force(g, s.plan.weather);
                }
                s.go(Step::Look(0));
            }
            Step::Look(n) => {
                if !s.look(g, n) {
                    s.step = Step::Look(n + 1);
                    return None;
                }
                if let Some((key, ..)) = s.plan.car {
                    let at = along(s.base, s.turn, s.plan.ahead, 0.0);
                    let at = [at[0], at[1], floor(g, at) + 1.0];
                    self.maker.push(Order { key, ped: false, at, heading: s.turn, loose: false, tag: MINE });
                }
                for (tag, piece) in s.plan.cast.iter().enumerate() {
                    match order(g, s, *piece, tag) {
                        Some(o) => self.maker.push(o),
                        None => s.missing += 1,
                    }
                }
                s.total = self.maker.waiting().max(1);
                s.go(Step::Build);
            }
            Step::Build => {
                let left = self.maker.waiting();
                if left > 0 && s.time < BUILD_TIME {
                    return None;
                }
                self.maker.cancel();
                s.missing += left;
                s.go(Step::On);
                for (e, what, at) in &mut s.actors {
                    act(g, me, *e, *what);
                    *at = Instant::now();
                }
                if s.plan.stars > 0 && !stage.never {
                    s.stars = true;
                    set_stars(g, me, s.plan.stars);
                }
                return Some(match s.missing {
                    0 => format!("Cena pronta: {}", s.plan.name),
                    1 => "Cena pronta, mas faltou 1 peça".into(),
                    n => format!("Cena pronta, mas faltaram {n} peças"),
                });
            }
            Step::On => {
                if !watch {
                    return None;
                }
                // Quem segue e quem ataca precisa ser lembrado.
                let here = g.coords(me)?;
                for (e, what, at) in &mut s.actors {
                    let near = |away: f32| g.coords(*e).is_none_or(|p| distance(p, here) < away);
                    if !matches!(what, Act::Friend | Act::Foe) || at.elapsed() < AGAIN || !g.exists(*e) || g.is(id::DEAD, *e) {
                        continue;
                    }
                    if *what == Act::Friend && near(5.0) {
                        continue;
                    }
                    *at = Instant::now();
                    act(g, me, *e, *what);
                }
            }
            Step::Return(begun) => {
                let Some(b) = self.before else {
                    self.show = None;
                    return None;
                };
                if stage.teleport.is_some() || stage.busy || s.time < 0.3 {
                    return None;
                }
                if !begun {
                    s.go(Step::Return(true));
                    if let Ok(t) = Teleport::begin(g, stage.safe, b.feet, "onde você estava", true) {
                        *stage.teleport = Some(t);
                        return None;
                    }
                }
                let near = g.exists(b.car) && g.coords(b.car).zip(g.coords(me)).is_some_and(|(a, c)| distance(a, c) < 15.0);
                if near && g.yes(id::SEAT_FREE, &[b.car[0], b.car[1], 0xFFFF_FFFF]) {
                    g.on(id::PUT_IN_CAR, me, &[b.car[0], b.car[1], 0xFFFF_FFFF]);
                }
                (self.show, self.before) = (None, None);
                return Some("Cena desfeita".into());
            }
        }
        None
    }

    pub fn job(&self) -> Option<Job> {
        let s = self.show.as_ref()?;
        let done = match s.step {
            Step::Leave => 0.0,
            Step::Travel => 0.05,
            Step::Look(n) => 0.1 + n as f32 / SIDES as f32 * 0.1,
            Step::Build => 0.2 + 0.8 * (1.0 - self.maker.waiting() as f32 / s.total as f32),
            Step::On | Step::Return(_) => return None,
        };
        Some(Job::Build(s.plan.name, (done.clamp(0.0, 1.0) * 20.0) as u8 * 5))
    }
}

/// Para que lado fica `to`, em 16 partes de volta: 0 à frente, 4 à direita, 8 atrás.
pub fn bearing(from: [f32; 3], turn: f32, to: [f32; 3]) -> u8 {
    let way = (from[0] - to[0]).atan2(to[1] - from[1]);
    let right = (turn - way).rem_euclid(TAU);
    ((right / PI * 8.0).round() as u8) % 16
}
