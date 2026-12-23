//! Páginas, opções e navegação do menu. Nada aqui chama o jogo: as escolhas viram [`Command`]s
//! e estados que `engine.rs` aplica na thread de script.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pengvin_mod::vehicles::{VEHICLE_CATEGORIES, Vehicle, VehicleCategory, vehicles_in};

use crate::busca::Typing;
use crate::data::{REGIONS, WEAPON_CATS, WEAPONS, WEATHERS};
use crate::icones::{self, Icon, Mood};
use crate::gente::ANIMALS;
use crate::idioma::Lang;
use crate::meu::Mine;
use crate::objetos::{KINDS, OBJECTS};
use crate::paint::COLOURS;
use crate::animacoes::{For, SCENES};
use crate::placar::{Record, Table};
use crate::pessoal::{Buzz, Capture, leap};
use crate::pessoas::{HUMANS, PEOPLE, Person};
use crate::story::{Ask, LEADS, PROFILES};

macro_rules! options {
    ($name:ident, $count:ident: $($item:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(usize)]
        pub enum $name { $($item),* }
        impl $name {
            pub const ALL: &[Self] = &[$(Self::$item),*];
        }
        pub const $count: usize = $name::ALL.len();
    };
}

options!(Toggle, TOGGLES:
    God, Stamina, NoRagdoll, Invisible, IgnoreAll, Fly, Focus, Regen,
    FullWallet,
    NeverWanted, PoliceIgnore, NoCops,
    InfAmmo, NoReload, OneHit, Explosive, Shove,
    CarGod, Fuel, CarRepair, CarFloat, Nitro, PaintBoth,
    FreezeClock, AllFlee,
    ForceField, Meteors, BlackHole, Quake, FlyCars,
    ShowSpeed, ShowInfo, Remember,
    Tornado, CarRain, FloatPeople, Magnet, Chain, LightCars, FireTrail, FireTouch, Siege,
    Cruise, WaterDrive, Glide, Measure,
    SpawnEnter, SpawnReplace, SpawnTuned,
    StayOn, Breathe,
    FreeCam, CamAim, CamHand, CamClean,
    Armed, Loose,
    HoldWeather, FarDark,
    NoRecoil, NoSpread, AimHelp, Incendiary, GravityGun, CarGun, TeleShot, SuperPunch, Telekinesis, BlastLanding,
    Getaway,
    Replay,
    LiveChase,
);

options!(Choice, CHOICES:
    Jump, Run, FlySpeed, Power, DriveSpeed, People, Speed, Gravity, Wind, Stars,
    GuardKind, GuardGun, Theme, Side, Size, Language,
    Mayhem, Drift, Brake, Horn, HopHeight,
    Grip,
    Buzz,
    Glass, Motion, Unit,
    CamSpeed, CamSmooth, CamTime, CamLength, CamOrbit,
    Kind, Mood,
    ClockSpeed, Sea,
    Director, Cuts, Bars, FilmHud,
);

impl Toggle {
    /// Gosto do jogador, não trapaça: "Desligar tudo" não mexe e fica sempre guardado.
    pub const fn is_taste(self) -> bool {
        matches!(self, Self::PaintBoth | Self::ShowSpeed | Self::ShowInfo | Self::Remember
            | Self::SpawnEnter | Self::SpawnReplace | Self::SpawnTuned | Self::Measure
            | Self::CamAim | Self::CamHand | Self::CamClean | Self::Armed | Self::Loose
            | Self::Getaway)
    }
    /// Nunca volta ligado sozinho quando o jogo abre.
    pub const fn is_wild(self) -> bool {
        matches!(
            self,
            Self::Fly | Self::AllFlee | Self::ForceField | Self::Meteors | Self::BlackHole
                | Self::Quake | Self::FlyCars | Self::Incendiary | Self::GravityGun | Self::CarGun | Self::TeleShot
                | Self::SuperPunch | Self::Telekinesis | Self::BlastLanding
                | Self::Tornado | Self::CarRain | Self::FloatPeople | Self::Magnet
                | Self::Chain | Self::LightCars | Self::FireTrail | Self::FireTouch | Self::Siege
                | Self::FreeCam | Self::HoldWeather
        )
    }
}

impl Choice {
    pub const fn labels(self) -> &'static [&'static str] {
        match self {
            Self::Jump => &["Normal", "3 m", "6 m", "12 m", "25 m"],
            Self::Run => &["Normal", "1.5x", "2x", "3x", "5x"],
            Self::FlySpeed => &["Normal", "2x", "5x", "Lenta"],
            Self::Power => &["Normal", "2x", "3x", "5x"],
            Self::DriveSpeed => &["Calmo", "Rápido", "Voando baixo"],
            Self::People => &["Normal", "Metade", "Vazio"],
            Self::Speed => &["Normal", "0.5x", "0.25x", "0.1x"],
            Self::Gravity => &["Normal", "Baixa", "Bem baixa", "Zero"],
            Self::Wind => &["Normal", "Parado", "Forte", "Ventania"],
            Self::Stars => &["1", "2", "3", "4", "5", "6"],
            Self::GuardKind => &["Seguranças", "Mulheres", "Porteiros", "Matadores"],
            Self::GuardGun => &["Básicas", "Pistoleiro", "Pesadas"],
            Self::Theme => &["Pôr do sol", "Oceano", "Neon", "Grafite", "Hora do jogo", "Miami à noite", "Pantanal", "Praia de manhã", "Preto OLED", "Natal"],
            Self::Side => &["Esquerda", "Direita"],
            Self::Size => &["Normal", "Grande", "Pequeno"],
            Self::Language => &["Português", "English"],
            Self::Mayhem => &["Normal", "Pequena", "Grande"],
            Self::Drift => &["Normal", "Leve", "Médio", "Sabão"],
            Self::Brake => &["Normal", "2x", "3x", "5x", "Na hora"],
            Self::Horn => &["Só buzina", "Pulo", "Turbo"],
            Self::HopHeight => &["3 m", "6 m", "10 m", "1 m"],
            Self::Grip => &["Normal", "Mais", "Muita", "Colado"],
            Self::Buzz => &["Leve", "Forte", "Desligada"],
            Self::Glass => &["Normal", "Mais", "Bastante", "Nenhuma"],
            Self::Motion => &["Completas", "Reduzidas"],
            Self::Unit => &["km/h", "mph"],
            Self::CamSpeed => &["Normal", "Rápida", "Muito rápida", "Lenta"],
            Self::CamSmooth => &["Suave", "Cinema", "Direta"],
            Self::CamTime => &["Normal", "0.5x", "0.25x", "0.1x", "Parado"],
            Self::CamLength => &["6 s", "10 s", "20 s", "40 s", "3 s"],
            Self::CamOrbit => &["Normal", "Rápida", "Devagar", "Sem girar"],
            Self::Kind => &["Da rua", "Festa", "Esporte", "Polícia", "Equipe tática", "Bombeiros", "Socorristas", "Militares", "Gangue", "Zumbis", "Jimmy"],
            Self::Mood => &["Parar", "Passear", "Seguir você", "Atacar você"],
            Self::ClockSpeed => &["Normal", "2x", "5x", "20x", "0.5x"],
            Self::Sea => &["Normal", "Liso", "Agitado", "Bravo", "Furacão"],
            Self::Director => &["Desligado", "Em perseguição", "Sempre no carro"],
            Self::Cuts => &["Calmo", "Ação"],
            Self::Bars => &["Finas", "Nenhuma"],
            Self::FilmHud => &["Escondida", "À mostra"],
        }
    }
    pub const fn is_taste(self) -> bool {
        matches!(
            self,
            Self::FlySpeed | Self::DriveSpeed | Self::Stars | Self::GuardKind | Self::GuardGun
                | Self::Theme | Self::Side | Self::Size | Self::Language
                | Self::Glass | Self::Motion | Self::Unit | Self::Buzz | Self::Mayhem | Self::HopHeight
                | Self::CamSpeed | Self::CamSmooth | Self::CamLength | Self::CamOrbit
                | Self::Kind | Self::Mood
                | Self::Cuts | Self::Bars | Self::FilmHud
        )
    }
    const fn is_wild(self) -> bool {
        matches!(self, Self::Speed | Self::Gravity | Self::Wind | Self::CamTime | Self::ClockSpeed | Self::Sea | Self::Director)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Command {
    Cash(i64),
    Bank(i64),
    Story(Ask),
    Heal,
    Armour,
    ClearWanted,
    RaiseWanted,
    RefillAmmo,
    GiveWeapon(u32, &'static str),
    Spawn(&'static Vehicle),
    Repair,
    Untrack,
    Boost,
    CarJump,
    Flip,
    Stop,
    Unlock,
    DeleteCar,
    ExplodeCar,
    DriveTo,
    DriveAround,
    DriveStop,
    Paint(usize),
    Hire,
    Dismiss,
    Waypoint,
    Place([f32; 3], &'static str),
    SaveSpot,
    GoSpot,
    Clock(u32),
    Weather(usize),
    WeatherFree,
    Lightning,
    ClearArea,
    Reveal,
    SaveGame,
    Shockwave,
    Riot,
    Burn,
    BlowCars,
    Studio,
    AllOff,
    Eject,
    SixStars,
    Score(Record),
    ClearScores,
    /// Pedido pelo próprio menu quando uma página precisa do carro medido.
    LookParts,
    ReadParts,
    /// Encaixe e peça; zero é a original.
    Fit(u32, u32),
    Original,
    MaxTune,
    /// Vidros, pneus, lataria, tudo ou nada.
    Shield(usize),
    NextVersion,
    Version(usize),
    SpawnVersion(usize),
    Park,
    SpawnParked(usize),
    ClearSpace(usize),
    OpenDoors,
    ShutDoors,
    Hood,
    Trunk,
    LockCar,
    UnlockCar,
    BringLast,
    Become(&'static Person),
    BecomeRandom,
    BecomeAgain,
    BackToYou,
    Remake,
    SwapLead,
    Animate(u32),
    AnimAgain,
    AnimStop,
    Wash,
    CamMark,
    CamUndo,
    CamClear,
    CamPlay,
    CamOrbit,
    Person(bool),
    Animal(usize),
    PeopleUndo,
    PeopleClear,
    Object(usize),
    Ramp,
    Looping,
    PutDown,
    ObjectUndo,
    ObjectClear,
    Spot([f32; 3], &'static str),
    ForgetSpot([f32; 3], &'static str),
    TeleBack,
    ClockStep(i32),
    /// Encaixe e peça da arma na mão.
    GunPart(u32, u32),
    BestGun,
    StockGun,
    LookGun,
    Pack(usize),
    SaveSet(usize),
    TakeSet(usize),
    Grab,
    LetGo,
    Film,
    CameraBack,
    BestGetaway,
    RaceStart,
    RaceFinish,
    /// A vaga da pista.
    Race(usize),
    RaceAgain,
    RaceStop,
    ForgetTrack(usize),
    StuntMark,
    StuntAgain,
    StuntClear,
    Rewatch,
    Scene(usize),
    SceneUndo,
    /// O número de `Moment::id`.
    MyScene(u32),
    KeepScene,
    ForgetScene(u32),
    DayRun,
    DayBest,
    DriveSpot([f32; 3], &'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Root,
    Money,
    Bank,
    Player,
    Story,
    Profile(usize),
    Wanted,
    Guns,
    GunCats,
    GunList(u8),
    Cars,
    CarCats,
    CarList(VehicleCategory),
    Drive,
    Paint,
    Guards,
    Teleport,
    Region(usize),
    Places(usize, usize),
    World,
    Clock,
    Weather,
    Chaos,
    Look,
    Mayhem,
    Challenges,
    Records,
    Handling,
    Workshop,
    PartGroup(usize),
    PartSlot(u32),
    Shield,
    Versions,
    SpecialCars,
    Garage,
    Space(usize),
    SpawnOptions,
    Doors,
    CarTricks,
    LastCar,
    Favorites,
    Search,
    Recent,
    Active,
    Presets,
    Shortcuts,
    Pick,
    Capture,
    People,
    PeopleList(usize),
    Anims,
    AnimList(usize),
    Camera,
    Crowd,
    Animals,
    Objects,
    ObjectList(usize),
    Spots,
    ForgetSpots,
    GunBench,
    GunFinishes,
    /// Tipo e encaixe.
    GunSlot(u8, u32),
    GunPacks,
    GunSets,
    Shots,
    Powers,
    Director,
    Race,
    ForgetTracks,
    Stunt,
    Scenes,
    MyScenes,
    ForgetScenes,
    DriveTo,
    Highlights,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Link(Page),
    Toggle(Toggle),
    Choice(Choice),
    Run(Command),
    Own(Own),
}

/// O que só mexe no próprio menu; quem resolve é `pessoal.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// Só um recado.
    Text,
    /// O texto da busca e as linhas do teclado.
    Field,
    Keys(u8),
    ClearRecent,
    Preset(usize),
    NewBind,
    Bind(usize),
    OpenPad,
    OpenKey,
    OpenReset,
    /// Os botões apertados enquanto se espera um atalho.
    Held,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
}

const fn link(label: &'static str, help: &'static str, page: Page) -> Item {
    Item { label, help, kind: Kind::Link(page) }
}
const fn toggle(label: &'static str, help: &'static str, t: Toggle) -> Item {
    Item { label, help, kind: Kind::Toggle(t) }
}
const fn choice(label: &'static str, help: &'static str, c: Choice) -> Item {
    Item { label, help, kind: Kind::Choice(c) }
}
const fn run(label: &'static str, help: &'static str, c: Command) -> Item {
    Item { label, help, kind: Kind::Run(c) }
}

const fn own(label: &'static str, help: &'static str, o: Own) -> Item {
    Item { label, help, kind: Kind::Own(o) }
}

const DRIVE_HELP: &str = "O carro vai pela rua até perto. Acelerar ou virar devolve o volante.";

const PEOPLE_HELP: [&str; 10] = [
    "Gente que aparece nas missões.",
    "Rua, praia, SWAT, marinha e guarda costeira.",
    "Bombeiros, socorro, obra, táxi, avião.",
    "Grife, DJ, rock, hip hop, ricaços.",
    "Basquete, tênis, golfe, mergulho.",
    "Presidiários, máfia, pântano e fliperama.",
    "Doze companheiros de quatro patas.",
    "Ursos, panteras, tigre, jacarés e mais.",
    "Da vaca ao pombo. As aves só andam.",
    "Entre na água antes de escolher.",
];

pub fn car_category(c: VehicleCategory) -> &'static str {
    match c {
        VehicleCategory::Super => "Super esportivos",
        VehicleCategory::Sports => "Esportivos",
        VehicleCategory::SportsClassics => "Clássicos",
        VehicleCategory::Muscle => "Muscle",
        VehicleCategory::CoupesSedans => "Cupês e sedãs",
        VehicleCategory::SuvsPickups => "SUVs e picapes",
        VehicleCategory::OffRoad => "Off-road",
        VehicleCategory::VansBuses => "Vans e ônibus",
        VehicleCategory::Motorcycles => "Motos",
        VehicleCategory::Bicycles => "Bicicletas",
        VehicleCategory::Boats => "Barcos",
        VehicleCategory::Helicopters => "Helicópteros",
        VehicleCategory::Planes => "Aviões",
        VehicleCategory::EmergencyMilitary => "Polícia e militar",
        VehicleCategory::IndustrialUtility => "Trabalho e indústria",
        VehicleCategory::TrailersTrains => "Reboques e trens",
    }
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Root => "Menu principal",
            Self::Money => "Dinheiro",
            Self::Bank => "Banco",
            Self::Story => "Personagem",
            Self::Profile(who) => LEADS[who],
            Self::Drive => "Piloto automático",
            Self::Paint => "Pintura",
            Self::Guards => "Guarda-costas",
            Self::Look => "Aparência",
            Self::Player => "Jogador",
            Self::Wanted => "Polícia",
            Self::Guns => "Armas",
            Self::GunCats => "Pegar arma",
            Self::GunList(c) => WEAPON_CATS[usize::from(c)],
            Self::Cars => "Veículos",
            Self::CarCats => "Criar veículo",
            Self::CarList(c) => car_category(c),
            Self::Teleport => "Teleporte",
            Self::Region(r) => REGIONS[r].label,
            Self::Places(r, g) => REGIONS[r].groups[g].label,
            Self::World => "Mundo",
            Self::Clock => "Hora do dia",
            Self::Weather => "Clima",
            Self::Chaos => "Bagunça",
            Self::Mayhem => "Mais bagunça",
            Self::Challenges => "Desafios",
            Self::Records => "Recordes",
            Self::Handling => "Dirigir",
            Self::Workshop => "Oficina",
            Self::PartGroup(g) => crate::oficina::GROUPS[g],
            Self::PartSlot(slot) => crate::oficina::slot_name(slot),
            Self::Shield => "Blindagem",
            Self::Versions => "Versões de fábrica",
            Self::SpecialCars => "Polícia, táxi e outros",
            Self::Garage => "Garagem",
            Self::Space(i) => crate::oficina::fixed(format!("{}", i + 1)),
            Self::SpawnOptions => "Ao criar",
            Self::Doors => "Portas e trancas",
            Self::CarTricks => "Truques",
            Self::LastCar => "Último veículo",
            Self::Favorites => "Favoritos",
            Self::Search => "Buscar em tudo",
            Self::Recent => "Recentes",
            Self::Active => "Ligado agora",
            Self::Presets => "Perfis",
            Self::Shortcuts => "Atalhos",
            Self::Pick => "Escolher a linha",
            Self::Capture => "Novo atalho",
            Self::People => "Virar outra pessoa",
            Self::PeopleList(i) => PEOPLE[i].0,
            Self::Anims => "Animações",
            Self::AnimList(i) => SCENES[i].name,
            Self::Camera => "Câmera",
            Self::Crowd => "Pessoas e animais",
            Self::Animals => "Animais",
            Self::Objects => "Objetos e rampas",
            Self::ObjectList(kind) => KINDS[kind],
            Self::Spots => "Lugares salvos",
            Self::ForgetSpots => "Apagar um lugar",
            Self::Scenes => "Cenas prontas",
            Self::MyScenes => "Minhas cenas",
            Self::ForgetScenes => "Apagar uma cena",
            Self::DriveTo => "Ir até um lugar",
            Self::GunBench => "Personalizar",
            Self::GunFinishes => "Cores e camuflagem",
            Self::GunSlot(kind, _) => crate::arma::kind_name(kind),
            Self::GunPacks => "Pacotes de armas",
            Self::GunSets => "Meus conjuntos",
            Self::Shots => "Tiros especiais",
            Self::Powers => "Poderes",
            Self::Director => "Diretor de cinema",
            Self::Race => "Corrida contra você",
            Self::ForgetTracks => "Apagar uma pista",
            Self::Stunt => "Dublê: tentar de novo",
            Self::Highlights => "Destaques",
        }
    }

    pub fn items(self) -> Vec<Item> {
        use Command as C;
        use Toggle as T;
        match self {
            Self::Root => vec![
                link("Favoritos", "O que você marcou com Y, busca, recentes, perfis e atalhos.", Self::Favorites),
                link("Destaques", "Cenas prontas, diretor de cinema, corrida, fuga e desafios.", Self::Highlights),
                link("Dinheiro", "Carteira cheia e milhões no banco.", Self::Money),
                link("Jogador", "Imortal, voar, super pulo, correr mais.", Self::Player),
                link("Personagem", "Virar outra pessoa ou bicho, Jason e Lucia, treino.", Self::Story),
                link("Polícia", "Estrelas e a atenção dos policiais.", Self::Wanted),
                link("Armas", "Munição, tiro explosivo e todas as armas.", Self::Guns),
                link("Veículos", "Criar, pintar, turbinar, piloto automático.", Self::Cars),
                link("Guarda-costas", "Até quatro seguranças armados com você.", Self::Guards),
                link("Teleporte", "Marcador do mapa e mais de 1300 lugares.", Self::Teleport),
                link("Mundo", "Hora, clima, trânsito, mapa e salvar.", Self::World),
                link("Bagunça", "Buraco negro, terremoto, tornado, meteoros, briga geral.", Self::Chaos),
                link("Aparência", "Cores, lado, tamanho, idioma e velocímetro.", Self::Look),
                run("Desligar tudo", "Volta todas as opções do Maresia para o normal.", C::AllOff),
            ],
            Self::Money => vec![
                run("Encher a carteira", "Vai até 20 mil, o máximo que o jogo deixa carregar.", C::Cash(20_000)),
                run("Pôr 1 mil na carteira", "Dinheiro vivo para o personagem de agora.", C::Cash(1_000)),
                run("Pôr 5 mil na carteira", "Dinheiro vivo para o personagem de agora.", C::Cash(5_000)),
                toggle("Carteira sempre cheia", "Gastou, volta para 20 mil.", T::FullWallet),
                link("Depositar no banco", "De 10 mil até o máximo.", Self::Bank),
                run("Esvaziar a carteira", "Tira todo o dinheiro vivo. O banco não muda.", C::Cash(-20_000)),
            ],
            Self::Bank => vec![
                run("Depositar 10 mil", BANK_HELP, C::Bank(10_000)),
                run("Depositar 100 mil", BANK_HELP, C::Bank(100_000)),
                run("Depositar 1 milhão", BANK_HELP, C::Bank(1_000_000)),
                run("Depositar 10 milhões", BANK_HELP, C::Bank(10_000_000)),
                run("Depositar 100 milhões", BANK_HELP, C::Bank(100_000_000)),
                run("Depositar o máximo", BANK_HELP, C::Bank(999_999_999)),
            ],
            Self::Story => vec![
                link("Virar outra pessoa ou bicho", "Famosos da história, polícia, cachorros, ursos, tubarões...", Self::People),
                run("Voltar a ser você", "Jason ou Lucia de volta, onde você está.", C::BackToYou),
                run("Trocar Jason e Lucia", "Passa a jogar com quem não está em cena.", C::SwapLead),
                link("Dançar e outras animações", "Dançar, posar, sentar, trabalhar e outras.", Self::Anims),
                run("Treino máximo: Jason", "Força, fôlego e foco no topo. Fica salvo no jogo.", C::Story(Ask::Train(0))),
                run("Treino máximo: Lucia", "Força, fôlego e foco no topo. Fica salvo no jogo.", C::Story(Ask::Train(1))),
                link("Perfil criminal: Jason", "Como o jogo enxerga o jeito dele agir.", Self::Profile(0)),
                link("Perfil criminal: Lucia", "Como o jogo enxerga o jeito dela agir.", Self::Profile(1)),
                run("Relação no máximo", "Jason e Lucia em 100 de 100. Fica salvo no jogo.", C::Story(Ask::Relationship(100))),
                run("Relação no meio", "Jason e Lucia em 50 de 100. Fica salvo no jogo.", C::Story(Ask::Relationship(50))),
                run("Relação no zero", "Pode mudar cenas da história. Fica salvo no jogo.", C::Story(Ask::Relationship(0))),
            ],
            Self::Profile(who) => PROFILES
                .iter()
                .enumerate()
                .map(|(i, &label)| {
                    let help = "Muda na hora e fica salvo no jogo.";
                    run(label, help, C::Story(Ask::Profile(who, i)))
                })
                .collect(),
            Self::Anims => {
                let mut items = vec![
                    run("Parar animação", "Andar também para.", C::AnimStop),
                    run("Repetir a última", "Faz de novo a última animação escolhida.", C::AnimAgain),
                ];
                items.extend(SCENES.iter().enumerate().map(|(i, s)| link(s.name, s.help, Self::AnimList(i))));
                items
            }
            Self::AnimList(i) => {
                let help = |fits| match fits {
                    For::All => "Ande para parar.",
                    For::Men => "Só com homens, como Jason. Ande para parar.",
                    For::Women => "Só com mulheres, como Lucia. Ande para parar.",
                };
                SCENES[i].scenes.iter().map(|s| run(s.name, help(s.fits), C::Animate(s.hash))).collect()
            }
            Self::People => {
                let mut items = vec![
                    run("Voltar a ser você", "Faça isto antes de salvar pelo menu do jogo.", C::BackToYou),
                    run("Pessoa aleatória", "Alguém das listas de gente, por sorteio.", C::BecomeRandom),
                    run("De novo, com outra roupa", "A mesma pessoa outra vez; muitas mudam de roupa.", C::BecomeAgain),
                ];
                items.extend(PEOPLE.iter().zip(PEOPLE_HELP).enumerate().map(|(i, (p, help))| link(p.0, help, Self::PeopleList(i))));
                items.push(run("Refazer seu personagem", "Para quando ele carregar sem rosto ou invisível.", C::Remake));
                items
            }
            Self::PeopleList(i) => {
                let help = if i < HUMANS {
                    "Começa sem armas: use Pegar arma. Volte a ser você antes de salvar."
                } else if PEOPLE[i].1[0].water {
                    "Só dentro d'água. Volte a ser você antes de salvar."
                } else {
                    "Só anda e corre: não ataca nem voa. Volte a ser você antes de salvar."
                };
                PEOPLE[i].1.iter().map(|p| run(p.name, help, C::Become(p))).collect()
            }
            Self::Player => vec![
                toggle("Imortal", "Você não toma dano.", T::God),
                run("Curar", "Enche a vida na hora.", C::Heal),
                run("Colete", "Enche o colete que você está usando.", C::Armour),
                toggle("Regenerar vida", "A vida volta sozinha, bem rápido.", T::Regen),
                toggle("Voar", "Analógico anda, RT sobe, LT desce, RB acelera. Atravessa parede.", T::Fly),
                choice("Velocidade do voo", "Usado pela opção de cima.", Choice::FlySpeed),
                choice("Correr mais", "Velocidade a pé.", Choice::Run),
                toggle("Fôlego infinito", "Corre sem cansar.", T::Stamina),
                toggle("Foco infinito", "A habilidade especial não acaba.", T::Focus),
                toggle("Não cair", "Você não desaba quando leva pancada.", T::NoRagdoll),
                choice("Super pulo", "Altura do pulo. A queda não machuca.", Choice::Jump),
                toggle("Invisível", "Esconde seu personagem.", T::Invisible),
                toggle("Ninguém te nota", "As pessoas não reagem a você.", T::IgnoreAll),
                toggle("Não cair do veículo", "Nada de voar da moto ou pelo para-brisa.", T::StayOn),
                toggle("Respirar embaixo d'água", "Você não se afoga.", T::Breathe),
                run("Limpar sangue e sujeira", "Também seca a roupa.", C::Wash),
            ],
            Self::Wanted => vec![
                toggle("Nunca procurado", "Segura as estrelas em zero.", T::NeverWanted),
                run("Limpar estrelas", "Tira o nível de procurado de agora.", C::ClearWanted),
                choice("Quantas estrelas", "Usado pela opção de baixo.", Choice::Stars),
                run("Chamar a polícia", "Dá as estrelas escolhidas acima.", C::RaiseWanted),
                toggle("Polícia te ignora", "Os policiais não reagem a você.", T::PoliceIgnore),
                toggle("Sem viaturas na rua", "Para de criar policiais por acaso.", T::NoCops),
                toggle("Fuga com nota", FLEE_HELP, T::Getaway),
                toggle("Perseguição viva", CHASE_HELP, T::LiveChase),
            ],
            Self::GunBench => crate::arma::bench_basics(),
            Self::GunFinishes | Self::GunSlot(..) => vec![run("Esta arma não tem isto", "Pegue outra arma ou volte.", C::LookGun)],
            Self::Guns => vec![
                link("Personalizar a arma", "Mira, silenciador, pente, cano e cores da arma na mão.", Self::GunBench),
                link("Pegar arma", "Todas as armas, por tipo.", Self::GunCats),
                link("Pacotes de armas", "Um toque e você está com tudo.", Self::GunPacks),
                link("Meus conjuntos", "Guarda as armas de agora, com as peças. Ao pegar, pode ficar no save.", Self::GunSets),
                run("Encher munição", "Munição máxima nas armas que você carrega.", C::RefillAmmo),
                toggle("Munição infinita", "A arma na mão fica sempre cheia.", T::InfAmmo),
                toggle("Sem recarregar", "O pente não acaba.", T::NoReload),
                toggle("Matar com um tiro", "Quem você acertar cai na hora.", T::OneHit),
                toggle("Sem recuo", "A arma não sobe. Vale para todos que usam uma igual.", T::NoRecoil),
                toggle("Sem espalhar", "O tiro vai onde a mira aponta. Vale para todos com uma igual.", T::NoSpread),
                toggle("Mira assistida", "Errou por pouco quem te ataca? O tiro acerta. Até 100 m.", T::AimHelp),
                link("Tiros especiais", "Explosivo, fogo, gravidade, carros e teleporte.", Self::Shots),
                link("Poderes", "Superforça, telecinese e pouso explosivo.", Self::Powers),
            ],
            Self::Shots => vec![
                toggle("Tiro explosivo", "Explode onde a mira aponta, a mais de 4 m.", T::Explosive),
                toggle("Tiro incendiário", "Põe fogo onde a mira aponta, a mais de 4 m.", T::Incendiary),
                toggle("Tiro que arremessa", "Quem você acertar sai voando. Carro também.", T::Shove),
                toggle("Arma de gravidade", "Quem você acertar flutua por uns segundos. Carro também.", T::GravityGun),
                toggle("Arma que atira carros", "Cada tiro lança um carro. Ficam até seis no mundo.", T::CarGun),
                toggle("Tiro que teleporta", "Leva você até onde a mira aponta, a pé, até 150 m.", T::TeleShot),
            ],
            Self::Powers => vec![
                toggle("Superforça", "Seu soco joga a pessoa longe.", T::SuperPunch),
                toggle("Telecinese", "LT na mira e RB pega pessoa ou carro. RB joga, soltar LT larga.", T::Telekinesis),
                run("Pegar ou jogar", "O mesmo que RB. Bom para um atalho no teclado.", C::Grab),
                run("Largar", "Solta o que a telecinese está segurando.", C::LetGo),
                toggle("Pouso explosivo", "Precisa do super pulo. Quanto mais alto, maior a explosão.", T::BlastLanding),
                choice("Super pulo", "Altura do pulo. A queda não machuca.", Choice::Jump),
            ],
            Self::GunPacks => (0..).zip(crate::arsenal::PACKS).map(|(i, p)| run(p.0, p.1, C::Pack(i))).collect(),
            Self::GunSets => vec![
                run("Pegar o conjunto 1", TAKE_HELP, C::TakeSet(0)),
                run("Pegar o conjunto 2", TAKE_HELP, C::TakeSet(1)),
                run("Pegar o conjunto 3", TAKE_HELP, C::TakeSet(2)),
                run("Guardar no conjunto 1", KEEP_HELP, C::SaveSet(0)),
                run("Guardar no conjunto 2", KEEP_HELP, C::SaveSet(1)),
                run("Guardar no conjunto 3", KEEP_HELP, C::SaveSet(2)),
            ],
            Self::GunCats => WEAPON_CATS
                .iter()
                .enumerate()
                .filter(|(i, _)| WEAPONS.iter().any(|w| usize::from(w.cat) == *i))
                .map(|(i, &label)| link(label, "Escolha uma e ela vem para a sua mão.", Self::GunList(i as u8)))
                .collect(),
            Self::GunList(cat) => WEAPONS
                .iter()
                .filter(|w| w.cat == cat)
                .map(|w| {
                    run(
                        w.name,
                        "Se não couber, entra no lugar de uma do mesmo tipo.",
                        C::GiveWeapon(w.hash, w.name),
                    )
                })
                .collect(),
            Self::Cars => vec![
                link("Criar veículo", "Aparece na sua frente.", Self::CarCats),
                link("Garagem", "Guarda o seu carro com cor e peças.", Self::Garage),
                link("Oficina", "Tunar, rodas, neon, película, blindagem e mais.", Self::Workshop),
                link("Dirigir", "Potência, aderência, drift, freio, cruzeiro e água.", Self::Handling),
                run("Consertar", "Arruma e limpa o veículo.", C::Repair),
                toggle("Indestrutível", "O veículo que você usa não estraga.", T::CarGod),
                toggle("Conserto automático", "Amassou, arruma sozinho.", T::CarRepair),
                toggle("Nitro infinito", "Põe nitro no carro e não deixa acabar.", T::Nitro),
                link("Pintura", "Troca a cor na hora.", Self::Paint),
                link("Versões de fábrica", "Polícia, táxi e outras variações do seu carro.", Self::Versions),
                link("Truques", "Turbo, pulo, desvirar, parar e o último veículo.", Self::CarTricks),
                link("Piloto automático", "O carro dirige sozinho.", Self::Drive),
                link("Portas e trancas", "Abrir, fechar, trancar e destrancar.", Self::Doors),
                run("Tirar rastreador", "Os carros que você cria já vêm sem.", C::Untrack),
            ],
            Self::CarTricks => vec![
                run("Turbo", "Empurrão para a frente. Atalho: F7.", C::Boost),
                run("Pulo do carro", "O carro salta. Atalho: F8.", C::CarJump),
                run("Desvirar", "Põe o veículo de pé.", C::Flip),
                run("Parar na hora", "Zera a velocidade.", C::Stop),
                toggle("Sem gravidade", "O veículo flutua quando sai do chão.", T::CarFloat),
                link("Último veículo", "Trazer, explodir ou apagar.", Self::LastCar),
            ],
            Self::Doors => vec![
                run("Abrir tudo", "Portas, capô e porta-malas.", C::OpenDoors),
                run("Fechar tudo", "Portas, capô e porta-malas.", C::ShutDoors),
                run("Capô", "Abre ou fecha.", C::Hood),
                run("Porta-malas", "Abre ou fecha.", C::Trunk),
                run("Trancar", "Ninguém de fora entra. Destranque para você mesmo entrar depois.", C::LockCar),
                run("Destrancar", "Libera as portas do veículo em que você está.", C::UnlockCar),
                run("Destrancar o mais perto", "Abre o veículo mais próximo, até 15 m.", C::Unlock),
            ],
            Self::LastCar => vec![
                run("Trazer meu último carro", "Põe na sua frente o último veículo que você usou.", C::BringLast),
                run("Explodir o último", "O último veículo que você usou. Saia dele antes.", C::ExplodeCar),
                run("Apagar o último", "Some com o último veículo que você usou.", C::DeleteCar),
            ],
            Self::CarCats => VEHICLE_CATEGORIES
                .iter()
                .filter(|&&c| vehicles_in(c).next().is_some())
                .map(|&c| link(car_category(c), "Escolha um e ele aparece na sua frente.", Self::CarList(c)))
                .chain([
                    link("Polícia, táxi e outros", "Versões prontas que não estão nas listas.", Self::SpecialCars),
                    link("Ao criar", "Já entrar, já tunado, apagar o anterior e fotos.", Self::SpawnOptions),
                ])
                .collect(),
            Self::SpawnOptions => vec![
                toggle("Já entrar", "Você já aparece no volante.", T::SpawnEnter),
                toggle("Apagar o anterior", "Criou outro, some o último que você criou.", T::SpawnReplace),
                toggle("Já no máximo", "Vem com as melhores peças de desempenho.", T::SpawnTuned),
                run("Fotografar os que faltam", "Só os veículos sem foto no jogo. Num lugar aberto e plano, a pé. Demora; abra o menu para parar.", C::Studio),
            ],
            Self::Workshop | Self::PartGroup(_) | Self::PartSlot(_) | Self::Shield | Self::Versions | Self::SpecialCars
            | Self::Garage | Self::Space(_) => crate::vitrine::fixed_items(self),
            Self::CarList(c) => vehicles_in(c)
                .map(|v| run(v.name, "Cria na sua frente. Barco: olhe para a água.", C::Spawn(v)))
                .collect(),
            Self::Drive => vec![
                run("Ir até o marcador", "Segue a rota do GPS. Marque um ponto no mapa antes.", C::DriveTo),
                run("Passear sem destino", "Fica rodando pela cidade.", C::DriveAround),
                choice("Jeito de dirigir", "Calmo respeita o sinal. Os outros não.", Choice::DriveSpeed),
                run("Assumir o volante", "Acelerar, frear ou virar também devolve o controle.", C::DriveStop),
                link("Ir até um lugar", "Seus lugares salvos e alguns pontos conhecidos.", Self::DriveTo),
            ],
            Self::Paint => {
                let mut items =
                    vec![toggle("Pintar as duas cores", "Desligado, muda só a cor principal.", T::PaintBoth)];
                items.extend(COLOURS.iter().enumerate().map(|(i, c)| {
                    run(c.0, "Usa a tinta mais parecida. A primeira vez demora um pouco.", C::Paint(i))
                }));
                items
            }
            Self::Guards => vec![
                run("Chamar guarda-costas", "Anda com você, entra no carro e atira em quem te ataca.", C::Hire),
                choice("Quem chamar", "Vale para o próximo.", Choice::GuardKind),
                choice("Armas deles", "Vale para o próximo.", Choice::GuardGun),
                run("Dispensar todos", "Eles somem.", C::Dismiss),
            ],
            Self::Teleport => {
                let mut items = vec![
                    run("Ir ao marcador", "Marque um ponto no mapa antes.", C::Waypoint),
                    run("Salvar este lugar", "Guarda onde você está, com o nome do lugar e a hora. Até 12.", C::SaveSpot),
                    link("Lugares salvos", "Os que você guardou.", Self::Spots),
                    run("Voltar para onde eu estava", "Desfaz o último teleporte. Vale para os 10 últimos.", C::TeleBack),
                ];
                items.extend(REGIONS.iter().enumerate().map(|(i, r)| {
                    link(r.label, "Posições aproximadas, feitas pela comunidade.", Self::Region(i))
                }));
                items
            }
            Self::Region(r) => REGIONS[r]
                .groups
                .iter()
                .enumerate()
                .map(|(g, group)| link(group.label, "Escolha um lugar e você vai na hora.", Self::Places(r, g)))
                .collect(),
            Self::Places(r, g) => REGIONS[r].groups[g]
                .places
                .iter()
                .map(|p| run(p.name, "O carro vai junto se você estiver nele.", C::Place(p.at, p.name)))
                .collect(),
            Self::World => vec![
                link("Câmera", "Câmera livre, giro e trajeto para gravar vídeos.", Self::Camera),
                link("Pessoas e animais", "Cria quem você quiser na sua frente.", Self::Crowd),
                link("Objetos e rampas", "Rampas, barreiras, fogueiras, palco e mais.", Self::Objects),
                link("Hora do dia", "Escolhe a hora, acelera ou para o relógio.", Self::Clock),
                link("Clima", "Muda, trava, vento e relâmpago.", Self::Weather),
                choice("Mar", "O tamanho das ondas. Ainda em teste.", Choice::Sea),
                choice("Carros e pessoas", "Quanta gente o jogo cria na rua.", Choice::People),
                choice("Velocidade do jogo", "Câmera lenta.", Choice::Speed),
                choice("Gravidade", "O peso das coisas no mundo.", Choice::Gravity),
                toggle("Apagar luzes distantes", "Some com as luzes da cidade vistas de longe. Ainda em teste.", T::FarDark),
                toggle("Todo mundo foge", "As pessoas em volta saem correndo.", T::AllFlee),
                run("Limpar a área", "Tira carros, pessoas e fogo num raio de 60 m.", C::ClearArea),
                run("Revelar o mapa inteiro", "Não dá para desfazer. Aperte duas vezes.", C::Reveal),
                run("Salvar o jogo", "Pede ao jogo para salvar agora.", C::SaveGame),
            ],
            Self::Clock => vec![
                toggle("Parar o relógio", "A hora não passa.", T::FreezeClock),
                choice("Velocidade do relógio", "O dia passa mais rápido ou mais devagar.", Choice::ClockSpeed),
                run("Adiantar uma hora", "Muda na hora.", C::ClockStep(1)),
                run("Atrasar uma hora", "Muda na hora.", C::ClockStep(-1)),
                run("Madrugada, 03:00", "Muda na hora.", C::Clock(3)),
                run("Amanhecer, 06:00", "Muda na hora.", C::Clock(6)),
                run("Manhã, 09:00", "Muda na hora.", C::Clock(9)),
                run("Meio-dia, 12:00", "Muda na hora.", C::Clock(12)),
                run("Tarde, 16:00", "Muda na hora.", C::Clock(16)),
                run("Pôr do sol, 19:00", "Muda na hora.", C::Clock(19)),
                run("Noite, 22:00", "Muda na hora.", C::Clock(22)),
                run("Meia-noite, 00:00", "Muda na hora.", C::Clock(0)),
            ],
            Self::Weather => {
                let free = run("Deixar com o jogo", "O clima volta a mudar sozinho.", C::WeatherFree);
                let all = WEATHERS.iter().enumerate();
                let more = [
                    toggle("Travar o clima", "O jogo não troca o clima sozinho.", T::HoldWeather),
                    choice("Vento", "Força do vento.", Choice::Wind),
                    run("Relâmpago", "Um clarão no céu.", C::Lightning),
                ];
                [free].into_iter().chain(more).chain(all.map(|(i, w)| run(w.0, "Depois o jogo troca sozinho. Travar o clima segura este.", C::Weather(i)))).collect()
            }
            Self::Chaos => vec![
                run("Onda de choque", "Joga longe tudo num raio de 15 m.", C::Shockwave),
                toggle("Campo de força", "Empurra quem chega a 6 m de você.", T::ForceField),
                toggle("Chuva de meteoros", "Explosões em volta, longe de você.", T::Meteors),
                toggle("Buraco negro", "Suga tudo para um ponto na sua frente.", T::BlackHole),
                toggle("Terremoto", "O chão treme e tudo pula.", T::Quake),
                toggle("Carros voadores", "Os carros em volta sobem.", T::FlyCars),
                run("Briga geral", "As pessoas em volta brigam entre si.", C::Riot),
                run("Pôr fogo em todos", "Quem estiver a 25 m pega fogo.", C::Burn),
                run("Explodir os carros", "Todos num raio de 40 m, menos o seu.", C::BlowCars),
                link("Mais bagunça", "Tornado, chuva de carros, gente voando, ímã e fogo.", Self::Mayhem),
            ],
            Self::Highlights => vec![
                link("Cenas prontas", "Lugar, hora, clima, carro e gente num botão só.", Self::Scenes),
                link("Diretor de cinema", FILM_HELP, Self::Director),
                toggle("Perseguição viva", CHASE_HELP, T::LiveChase),
                toggle("Fuga com nota", FLEE_HELP, T::Getaway),
                link("Corrida contra você", "Crie uma pista e corra contra a sua melhor volta.", Self::Race),
                run("Desafio do dia", "Carro, percurso, hora e clima iguais para todos hoje. De novo para desistir.", C::DayRun),
                link("Dublê: tentar de novo", "Volta o carro ao mesmo ponto, na mesma velocidade.", Self::Stunt),
                toggle("Gravar batidas", "Guarda na memória os últimos segundos do seu carro.", T::Replay),
                run("Rever a batida", "A última batida forte, de fora e em câmera lenta. B sai.", C::Rewatch),
                link("Desafios e recordes", "Todos contra você, 6 estrelas e as suas melhores marcas.", Self::Challenges),
            ],
            Self::Mayhem => vec![
                toggle("Tornado", "Passeia em volta de você e leva tudo. Você fica de fora.", T::Tornado),
                toggle("Chuva de carros", "Os carros da rua sobem e caem em volta de você.", T::CarRain),
                toggle("Gente voando", "As pessoas a pé sobem e giram no ar. Desligou, caem.", T::FloatPeople),
                toggle("Ímã de carros", "Os carros vêm até você e te acompanham.", T::Magnet),
                toggle("Explosão em cadeia", "Um carro que explode leva os vizinhos junto.", T::Chain),
                toggle("Carros na lua", "Os carros em volta quase não pesam. O seu não muda.", T::LightCars),
                toggle("Rastro de fogo", "Fogo por onde você passa. Apaga em 8 segundos.", T::FireTrail),
                toggle("Toque de fogo", "Quem você encosta pega fogo. Você, não.", T::FireTouch),
                choice("Tamanho da bagunça", "Tornado, chuva, ímã, voo e cadeia.", Choice::Mayhem),
                run("Banco ejetor", "Você sai voando do veículo. A queda não machuca.", C::Eject),
            ],
            Self::Challenges => vec![
                toggle("Todos contra você", "As pessoas em volta te atacam no soco, em rodadas cada vez maiores.", T::Siege),
                run("Sobreviver com 6 estrelas", "Conta o tempo até você cair. Escolha de novo para desistir.", C::SixStars),
                toggle("Medir ao volante", "Arrancada, máxima, salto e drift. Avisa quando bate recorde.", T::Measure),
                link("Recordes", "Suas melhores marcas.", Self::Records),
                run("Melhor fuga", "A maior nota até hoje.", C::BestGetaway),
                run("Melhor tempo de hoje", "O percurso do dia muda às 21h de Brasília.", C::DayBest),
            ],
            // As pistas da pessoa entram antes disto, em `page_items`.
            Self::Race => vec![
                run("Marcar a largada", "Onde o carro está, virado para onde ele aponta.", C::RaceStart),
                run("Marcar a chegada", "Onde o carro está. No mesmo lugar da largada, vira uma volta.", C::RaceFinish),
                run("Recomeçar", "Volta à largada da última pista. Bom para um atalho.", C::RaceAgain),
                run("Parar a corrida", "Sem contar o tempo.", C::RaceStop),
                link("Apagar uma pista", "Escolha qual sai da lista.", Self::ForgetTracks),
            ],
            Self::ForgetTracks => vec![own("Nenhuma pista ainda", "Marque uma largada e uma chegada.", Own::Text)],
            Self::Stunt => vec![
                run("Marcar o ponto", "Antes da rampa, em movimento: guarda lugar e velocidade.", C::StuntMark),
                run("Tentar de novo", "Volta ao ponto com o carro consertado. Bom para um atalho.", C::StuntAgain),
                run("Apagar o ponto", "Tira o mostrador da tela.", C::StuntClear),
            ],
            Self::Records => {
                let help = "Turbo, voo, teleporte e gravidade ou câmera lenta não contam.";
                let mut items: Vec<Item> = Record::ALL
                    .iter()
                    .map(|&r| {
                        let own = matches!(r, Record::Stars | Record::Rounds);
                        run(r.label(), if own { "Com imortal ou outra proteção não conta." } else { help }, C::Score(r))
                    })
                    .collect();
                items.push(run("Apagar recordes", "Não dá para desfazer. Aperte duas vezes.", C::ClearScores));
                items
            }
            Self::Handling => vec![
                choice("Potência", "Motor e velocidade máxima.", Choice::Power),
                choice("Aderência", "Gruda mais no chão em velocidade.", Choice::Grip),
                choice("Drift", "O carro escorrega de lado nas curvas.", Choice::Drift),
                choice("Freio", "Freia mais forte que o de fábrica.", Choice::Brake),
                choice("Ao buzinar", "Aperte o analógico esquerdo, ou E. Turbo vale enquanto segura.", Choice::Horn),
                choice("Altura do pulo do carro", "Vale para a buzina e para o Pulo do carro.", Choice::HopHeight),
                toggle("Velocidade de cruzeiro", "Mantém a velocidade em que você soltou o acelerador. Freou, desliga.", T::Cruise),
                toggle("Andar sobre a água", "O carro ou a moto desliza por cima da água.", T::WaterDrive),
                toggle("Planar", "Caindo, o carro desce devagar e vira com o analógico.", T::Glide),
                toggle("Gasolina infinita", "O tanque fica cheio.", T::Fuel),
            ],
            Self::Look => vec![
                choice("Idioma / Language", "Português ou inglês. Muda na hora. / Portuguese or English.", Choice::Language),
                choice("Cores", "O visual do menu. Hora do jogo muda sozinho: manhã, dia, pôr do sol e noite.", Choice::Theme),
                choice("Lado da tela", "Onde o menu aparece.", Choice::Side),
                choice("Tamanho", "Letra e painel.", Choice::Size),
                choice("Transparência", "Quanto do jogo aparece atrás do menu.", Choice::Glass),
                choice("Animações", "Reduzidas: a cena do topo fica parada e nada desliza.", Choice::Motion),
                toggle("Velocímetro", "Mostra a velocidade quando você dirige.", T::ShowSpeed),
                choice("Unidade", "Do velocímetro.", Choice::Unit),
                toggle("Posição e hora", "Mostra a hora do jogo e onde você está.", T::ShowInfo),
                toggle("Lembrar opções", "Liga de novo o que estava ligado. Bagunça e voo não voltam.", T::Remember),
                choice("Vibração do menu", "O controle treme de leve quando você escolhe.", Choice::Buzz),
            ],
            // O que é da pessoa entra antes disto, em `pessoal.rs`.
            Self::Favorites => vec![
                link("Buscar em tudo", "Carro, arma, lugar ou opção. X faz isso em quase toda página.", Self::Search),
                link("Recentes", "Os últimos carros, armas, lugares e ações.", Self::Recent),
                link("Ligado agora", "Só o que está ativo, para desligar rápido.", Self::Active),
                link("Perfis", "Conjuntos de opções para trocar com um toque.", Self::Presets),
                link("Atalhos", "Botões e teclas para usar sem abrir o menu.", Self::Shortcuts),
            ],
            Self::Recent => vec![own("Limpar recentes", "Esvazia esta lista.", Own::ClearRecent)],
            Self::Active => vec![run("Desligar tudo", "Volta todas as opções do Maresia para o normal.", C::AllOff)],
            Self::Presets => vec![
                own("Passeio", "Imortal, sem polícia, carro inteiro e tanque cheio. X grava o que está ligado agora.", Own::Preset(0)),
                own("Caos", "Imortal, tiro explosivo, super pulo e carro forte. X grava o que está ligado agora.", Own::Preset(1)),
                own("Foto", "Ninguém te vê, sem polícia e relógio parado. X grava o que está ligado agora.", Own::Preset(2)),
                own("Meu perfil 1", "Ligue o que quiser e aperte X aqui para gravar.", Own::Preset(3)),
                own("Meu perfil 2", "Ligue o que quiser e aperte X aqui para gravar.", Own::Preset(4)),
            ],
            Self::Shortcuts => vec![
                own("Novo atalho", "Escolha um favorito ou recente. Ou segure Y em qualquer linha do menu.", Own::NewBind),
                own("Abrir pelo controle", "Troca os botões. Segurar RB + View por 2 segundos sempre abre.", Own::OpenPad),
                own("Abrir pelo teclado", "Uma tecla a mais. A F6 continua valendo.", Own::OpenKey),
                own("Voltar ao de fábrica", "Só os botões e a tecla que abrem o menu.", Own::OpenReset),
            ],
            // Montadas inteiras em `pessoal.rs`.
            Self::Search | Self::Pick | Self::Capture => vec![own("Nada encontrado", "Tente menos letras. Vale em português e em inglês.", Own::Text)],
            Self::Camera => vec![
                toggle("Câmera livre", "Analógicos voam e viram, RT e LT sobem e descem, RB acelera. B sai.", T::FreeCam),
                choice("Tempo na câmera", "Só enquanto ela está ligada. Y para e solta o tempo.", Choice::CamTime),
                run("Girar em volta", "De você ou do seu carro. De novo, para.", C::CamOrbit),
                choice("Velocidade do giro", "Sem girar, a câmera só acompanha.", Choice::CamOrbit),
                run("Marcar ponto", "Guarda onde a câmera está, até 8. No controle: A.", C::CamMark),
                run("Passar pelos pontos", "Um voo suave por todos eles. No controle: X.", C::CamPlay),
                choice("Duração do trajeto", "Do primeiro ao último ponto.", Choice::CamLength),
                run("Tirar o último ponto", "Desfaz a última marca.", C::CamUndo),
                run("Apagar os pontos", "Começa um trajeto novo.", C::CamClear),
                toggle("Olhar sempre para você", "A câmera acompanha você ou o seu carro.", T::CamAim),
                choice("Velocidade da câmera", "RB acelera e LB vai devagar.", Choice::CamSpeed),
                choice("Suavidade", "Quanto a câmera demora para partir e parar.", Choice::CamSmooth),
                toggle("Câmera na mão", "Um balanço leve, como quem filma andando.", T::CamHand),
                toggle("Esconder a tela", "Tira os painéis do Maresia e pede ao jogo para tirar os dele.", T::CamClean),
                link("Diretor de cinema", FILM_HELP, Self::Director),
            ],
            Self::Director => vec![
                choice("Quando filmar", "Filma você sozinho e devolve a câmera entre um trecho e outro.", Choice::Director),
                choice("Ritmo dos cortes", "Calmo: planos longos, um por vez. Ação: curtos, dois seguidos.", Choice::Cuts),
                run("Filmar agora", "Começa já, ou troca de plano. Bom para um atalho.", C::Film),
                run("Devolver a câmera", "Volta na hora e espera 20 s. Bom para um atalho. Mirar também devolve.", C::CameraBack),
                choice("Barras de cinema", "Faixas pretas em cima e embaixo enquanto filma.", Choice::Bars),
                choice("Tela do jogo", "Mapa, vida e o velocímetro enquanto filma.", Choice::FilmHud),
            ],
            Self::Crowd => vec![
                run("Criar uma pessoa", "Aparece na sua frente. Até 20, com os animais.", C::Person(false)),
                run("Criar um grupo", "Cinco pessoas lado a lado.", C::Person(true)),
                choice("Quem criar", "Vale para os próximos.", Choice::Kind),
                choice("O que vão fazer", "Pessoas e animais. Vale para os próximos.", Choice::Mood),
                toggle("Pessoas armadas", "Vale para os próximos.", T::Armed),
                link("Animais", "Da rua, da mata e do mar.", Self::Animals),
                run("Apagar o último", "Some com o último que você criou.", C::PeopleUndo),
                run("Apagar todos", "Some com todos que você criou aqui.", C::PeopleClear),
            ],
            Self::Objects => {
                let mut items = vec![
                    run("Rampa para carro", "Um contêiner inclinado. Ajuste com as setinhas e solte com A.", C::Ramp),
                    run("Looping (experimental)", "49 peças, 45 m à frente. Pede um lugar plano, bem grande e aberto.", C::Looping),
                ];
                items.extend(KINDS.iter().enumerate().map(|(i, k)| link(k, "Aparece na sua frente, para você ajustar.", Self::ObjectList(i))));
                items.extend([
                    toggle("Soltar com peso", "O próximo objeto cai e pode ser empurrado. Desligado, fica fixo.", T::Loose),
                    run("Soltar aqui", "O mesmo que apertar A com o menu fechado.", C::PutDown),
                    run("Desfazer o último", "Apaga o último objeto, ou o looping inteiro.", C::ObjectUndo),
                    run("Apagar os objetos", "Some com todos que você criou aqui.", C::ObjectClear),
                ]);
                items
            }
            // Os lugares da pessoa entram antes disto, em `page_items`.
            Self::Spots => vec![
                run("Ir ao último lugar salvo", "Bom para um atalho.", C::GoSpot),
                link("Apagar um lugar", "Escolha qual sai da lista.", Self::ForgetSpots),
            ],
            Self::Scenes => {
                let mut items: Vec<Item> = crate::cenas::SCENES.iter().enumerate().map(|(i, s)| run(s.name, s.help, C::Scene(i))).collect();
                items.push(link("Minhas cenas", "Momentos que você guardou, com lugar, hora, clima e carro.", Self::MyScenes));
                items.push(run("Desfazer a cena", "Apaga o que ela criou e te leva de volta, com a hora e o clima de antes.", C::SceneUndo));
                items
            }
            Self::MyScenes => vec![
                run("Guardar este momento", "Lugar, hora, clima e o carro com as cores dele. Até 8.", C::KeepScene),
                link("Apagar uma cena", "Escolha qual sai da lista.", Self::ForgetScenes),
            ],
            Self::ForgetScenes => vec![own("Nenhuma cena guardada ainda", "Use Guardar este momento, em Minhas cenas.", Own::Text)],
            Self::DriveTo => crate::desafio_dia::STOPS
                .iter()
                .take(8)
                .map(|s| run(s.0, DRIVE_HELP, C::DriveSpot([s.1[0], s.1[1], 0.0], s.0)))
                .collect(),
            Self::ForgetSpots => vec![own("Nenhum lugar salvo ainda", "Use Salvar este lugar, em Teleporte.", Own::Text)],
            Self::ObjectList(kind) => OBJECTS
                .iter()
                .enumerate()
                .filter(|(_, o)| o.0 == kind)
                .map(|(i, o)| run(o.1, "Depois, feche o menu: setinhas ajustam, RB e LB mudam a altura, A solta.", C::Object(i)))
                .collect(),
            Self::Animals => ANIMALS
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let help = if a.2 { "Olhe para a água, bem perto dela." } else { "Aparece na sua frente." };
                    run(a.0, help, C::Animal(i))
                })
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
    PrevTab,
    NextTab,
}

const CHASE_HELP: &str = "Vento, chuva, noite e raios a cada estrela. Despistou, o tempo abre.";
const FLEE_HELP: &str = "Perdeu a polícia? Um cartão dá a nota da fuga, de D a S. Ajudas não valem recorde.";
const FILM_HELP: &str = "Filma você dirigindo, com cortes, e devolve a câmera sozinho.";
const TAKE_HELP: &str = "As armas e as peças que você guardou aqui. Pode ficar no save.";
const KEEP_HELP: &str = "As armas com você agora. Se já tiver algo aqui, aperte duas vezes.";
const BANK_HELP: &str = "O jogo aceita até o limite da sua parte da história.";

/// Quantas linhas aparecem de uma vez.
pub const VISIBLE: usize = 12;
const STATUS_TIME: Duration = Duration::from_secs(4);
const QUEUE_MAX: usize = 32;
/// Segundos do cartão de boas-vindas na tela.
pub const WELCOME_TIME: f32 = 11.0;

pub(crate) struct Level {
    pub page: Page,
    pub selected: usize,
    pub top: usize,
}

pub struct Menu {
    pub open: bool,
    pub(crate) levels: Vec<Level>,
    pub(crate) items: Vec<Item>,
    pub toggles: [bool; TOGGLES],
    pub choices: [usize; CHOICES],
    pub queue: VecDeque<Command>,
    status: Option<(String, Instant)>,
    toasts: VecDeque<(String, Instant, f32)>,
    welcome: Option<Instant>,
    pressed: Option<Instant>,
    pub hud: Hud,
    pub records: Table,
    show: std::sync::Arc<crate::oficina::Show>,
    garage: Vec<(usize, &'static Vehicle)>,
    gun: crate::arma::Look,
    pub(crate) mine: Mine,
    pub(crate) typing: Typing,
    /// Favorito e atalho de cada linha de `items`.
    pub(crate) marks: Vec<(bool, Option<&'static str>)>,
    /// Linhas que o motor montou e não estão no catálogo, para favoritos e busca acharem.
    pub(crate) loose: Vec<(String, Item, &'static str)>,
    pub(crate) spots: Vec<crate::lugares::Spot>,
    /// Nome e número das cenas guardadas.
    pub(crate) moments: Vec<(&'static str, u32)>,
    /// Onde cada página estava.
    pub(crate) seen: Vec<(Page, usize, usize)>,
    pub(crate) sure: Option<(String, Instant)>,
    pub(crate) capture: Option<Capture>,
    pub(crate) captures: u32,
    pub(crate) buzz: Option<Buzz>,
    pub(crate) season: crate::natal::Season,
    getaway: Option<(crate::fuga::Card, Instant)>,
    pub(crate) tracks: Vec<crate::pistas::Line>,
}

/// Aviso na tela com o menu fechado. Tempos em segundos.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    pub icon: Icon,
    pub mood: Mood,
    pub age: f32,
    pub length: f32,
}

/// Os números do painel na tela, medidos na thread de script.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hud {
    pub speed: Option<f32>,
    pub at: Option<[f32; 3]>,
    pub clock: Option<(u32, u32)>,
    pub hour: Option<u32>,
    /// Marcha (0 é ré) e rotação de 0 a 1, só com o velocímetro ligado e na versão conhecida do jogo.
    pub gear: Option<u8>,
    pub rpm: Option<f32>,
    /// Vida do veículo de 0 a 1; nitro só quando ele tem, e verdadeiro enquanto queima.
    pub health: Option<f32>,
    pub nitro: Option<bool>,
    /// Para a cena do menu: quanto chove, de 0 a 1, e se a polícia está atrás.
    pub rain: f32,
    pub chase: bool,
    /// As faixas pretas do diretor.
    pub bars: bool,
    pub race: Option<crate::corrida::Live>,
    pub finish: Option<crate::corrida::Card>,
    pub stunt: Option<crate::duble::Tally>,
    /// Uma cena sendo montada ou o desafio do dia correndo.
    pub job: Option<crate::cenas::Job>,
}

/// O que o desenho precisa de um quadro do menu.
#[derive(PartialEq)]
pub struct View {
    pub title: String,
    pub root: bool,
    /// Categoria aberta e quantas páginas para dentro.
    pub tab: usize,
    /// Primeira categoria à vista na página principal.
    pub rail: usize,
    pub depth: usize,
    /// Segundos desde a última escolha.
    pub pressed: f32,
    pub look: Look,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub top: usize,
    pub total: usize,
    pub help: &'static str,
    pub status: Option<String>,
    /// O ícone e o tom do último aviso.
    pub mood: (Icon, Mood),
    pub lang: Lang,
    /// O veículo da linha escolhida, para mostrar a foto.
    pub car: Option<&'static Vehicle>,
    /// O que X e Y fazem nesta linha; vazio, nada.
    pub hints: [&'static str; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub theme: usize,
    pub right: bool,
    pub size: usize,
    /// Transparência do painel, animações reduzidas e milhas no velocímetro.
    pub glass: usize,
    pub calm: bool,
    pub miles: bool,
}

#[derive(PartialEq)]
pub struct Row {
    pub label: &'static str,
    pub value: Value,
    /// Amostra de cor, na pintura.
    pub swatch: Option<[u8; 3]>,
    pub icon: Option<Icon>,
    pub favorite: bool,
    /// Linha do teclado da busca, no lugar do rótulo.
    pub keys: Option<Keys>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keys {
    Field(String),
    /// Qual linha de `busca::KEYS`, e a tecla escolhida.
    Line(usize, Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    None,
    /// Quantas opções estão ligadas lá dentro.
    Link(usize),
    Switch(bool),
    /// O nome da escolha, se saiu do normal, e qual é de quantas.
    Choice { label: &'static str, changed: bool, at: usize, of: usize },
    /// Uma marca, se já houver.
    Record(Record, Option<f32>),
    /// Um texto só para ler: o atalho da linha, a categoria de um resultado.
    Note(&'static str),
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            open: false,
            levels: vec![Level { page: Page::Root, selected: 0, top: 0 }],
            items: Page::Root.items(),
            toggles: [false; TOGGLES],
            choices: [0; CHOICES],
            queue: VecDeque::new(),
            status: None,
            toasts: VecDeque::new(),
            welcome: None,
            pressed: None,
            hud: Hud::default(),
            records: Table::default(),
            show: std::sync::Arc::default(),
            garage: Vec::new(),
            mine: Mine::default(),
            typing: Typing::default(),
            gun: crate::arma::Look::default(),
            marks: Vec::new(),
            loose: Vec::new(),
            spots: Vec::new(),
            moments: Vec::new(),
            seen: Vec::new(),
            sure: None,
            capture: None,
            captures: 0,
            buzz: None,
            season: crate::natal::Season::default(),
            getaway: None,
            tracks: Vec::new(),
        }
    }
}

impl Menu {
    pub fn on(&self, t: Toggle) -> bool {
        self.toggles[t as usize]
    }

    pub fn pick(&self, c: Choice) -> usize {
        self.choices[c as usize]
    }

    pub fn push(&mut self, c: Command) {
        if self.queue.len() < QUEUE_MAX {
            self.queue.push_back(c);
        }
    }

    pub fn say(&mut self, text: String) {
        self.status = Some((text, Instant::now()));
    }

    /// Aviso solto na tela, para quando o menu está fechado. Ficam no máximo três; repetido, só renova.
    pub fn notify(&mut self, text: String, length: f32) {
        const MOST: usize = 3;
        self.toasts.retain(|t| t.0 != text && t.1.elapsed().as_secs_f32() < t.2);
        while self.toasts.len() >= MOST {
            self.toasts.pop_front();
        }
        self.toasts.push_back((text, Instant::now(), length));
    }

    /// Os avisos na tela, do mais antigo para o mais novo.
    pub fn toasts(&self) -> Vec<Toast> {
        let alive = |t: &&(String, Instant, f32)| !self.open && t.1.elapsed().as_secs_f32() < t.2;
        self.toasts.iter().filter(alive).map(|(text, at, length)| {
            let (icon, mood) = icones::of_message(text);
            Toast { text: self.lang().message(text), icon, mood, age: at.elapsed().as_secs_f32(), length: *length }
        }).collect()
    }

    /// Mostra o cartão de boas-vindas; ele some sozinho ou quando o menu abre.
    pub fn greet(&mut self) {
        self.welcome = Some(Instant::now());
    }

    /// Há quantos segundos o cartão está na tela.
    pub fn welcome(&self) -> Option<f32> {
        let age = self.welcome.filter(|_| !self.open)?.elapsed().as_secs_f32();
        (age < WELCOME_TIME).then_some(age)
    }

    /// O cartão da fuga; ele some sozinho ou quando o menu abre.
    pub fn show_getaway(&mut self, card: crate::fuga::Card) {
        self.getaway = Some((card, Instant::now()));
    }

    /// O cartão na tela e há quantos segundos.
    pub fn getaway(&self) -> Option<(crate::fuga::Card, f32)> {
        let (card, at) = self.getaway.filter(|_| !self.open)?;
        let age = at.elapsed().as_secs_f32();
        (age < crate::cartao_fuga::TIME).then_some((card, age))
    }

    /// Passa para a categoria do lado, sem voltar à página principal.
    fn switch_tab(&mut self, step: isize) {
        let tabs = Page::Root.items();
        let count = tabs.len() as isize;
        let deep = self.levels.len() > 1;
        let mut at = self.levels[0].selected as isize;
        loop {
            at = (at + step).rem_euclid(count);
            match tabs[at as usize].kind {
                Kind::Link(page) => {
                    self.keep();
                    self.levels.truncate(1);
                    self.levels[0].selected = at as usize;
                    self.levels[0].top = self.levels[0].top.clamp((at as usize + 1).saturating_sub(VISIBLE), at as usize);
                    if deep {
                        self.enter(page);
                    }
                    self.reload();
                    return;
                }
                _ => continue,
            }
        }
    }

    pub fn all_off(&mut self) {
        for t in Toggle::ALL.iter().filter(|t| !t.is_taste()) {
            self.toggles[*t as usize] = false;
        }
        for c in Choice::ALL.iter().filter(|c| !c.is_taste()) {
            self.choices[*c as usize] = 0;
        }
    }

    pub fn lang(&self) -> Lang {
        Lang::from_pick(self.pick(Choice::Language))
    }

    /// Na primeira vez, o menu abre no idioma do sistema. Quem já usava o mod continua em português.
    pub fn first_language(&mut self, lang: Lang) {
        self.choices[Choice::Language as usize] = lang as usize;
    }

    pub fn look(&self) -> Look {
        Look {
            theme: self.pick(Choice::Theme),
            right: self.pick(Choice::Side) == 1,
            size: self.pick(Choice::Size),
            glass: self.pick(Choice::Glass),
            calm: self.pick(Choice::Motion) == 1,
            miles: self.pick(Choice::Unit) == 1,
        }
    }

    /// O que guardar no disco: sempre os gostos; o resto só com "Lembrar opções".
    pub fn prefs(&self) -> String {
        let all = self.on(Toggle::Remember);
        let toggles = Toggle::ALL
            .iter()
            .filter(|t| t.is_taste() || (all && !t.is_wild()))
            .map(|&t| format!("{t:?} = {}\n", u8::from(self.on(t))));
        let choices = Choice::ALL
            .iter()
            .filter(|c| c.is_taste() || (all && !c.is_wild()))
            .filter(|&&c| c != Choice::Theme || !self.colour_is_automatic())
            .map(|&c| format!("{c:?} = {}\n", self.pick(c)));
        toggles.chain(choices).chain(self.season.line()).collect()
    }

    pub fn load_prefs(&mut self, text: &str) {
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (name, Ok(value)) = (name.trim(), value.trim().parse::<usize>()) else { continue };
            if let Some(&t) = Toggle::ALL.iter().find(|t| format!("{t:?}") == name) {
                self.toggles[t as usize] = value == 1 && !t.is_wild();
            } else if let Some(&c) = Choice::ALL.iter().find(|c| format!("{c:?}") == name)
                && value < c.labels().len()
                && !c.is_wild()
            {
                self.choices[c as usize] = value;
                self.season.touched(c);
            } else {
                self.season.load(name, value);
            }
        }
    }

    /// Quantas opções estão ligadas numa página, contando só o que ela mostra.
    fn active(&self, page: Page) -> usize {
        if page == Page::Active {
            return self.live();
        }
        if page.is_personal() || page == Page::Presets {
            return 0;
        }
        // As listas longas não têm nada para ligar.
        if matches!(
            page,
            Page::GunCats | Page::GunList(_) | Page::CarCats | Page::CarList(_) | Page::Teleport
                | Page::Region(_) | Page::Places(..) | Page::Look | Page::Workshop | Page::PartGroup(_)
                | Page::PartSlot(_) | Page::Shield | Page::Versions | Page::SpecialCars | Page::Garage | Page::Space(_)
                | Page::Story | Page::People | Page::PeopleList(_) | Page::Anims | Page::AnimList(_)
                | Page::Animals | Page::ObjectList(_) | Page::Spots | Page::ForgetSpots
                | Page::GunBench | Page::GunFinishes | Page::GunSlot(..)
                | Page::Race | Page::ForgetTracks | Page::Stunt
                | Page::Scenes | Page::MyScenes | Page::ForgetScenes | Page::DriveTo
        ) {
            return 0;
        }
        page.items()
            .iter()
            .filter(|i| match i.kind {
                Kind::Toggle(t) => self.on(t) && !t.is_taste(),
                Kind::Choice(c) => self.pick(c) != 0 && !c.is_taste(),
                _ => false,
            })
            .count()
    }

    pub fn nav(&mut self, nav: Nav) {
        // Esperando um atalho, os botões são só dele.
        if self.waiting().is_some() {
            return;
        }
        if matches!(nav, Nav::PrevTab | Nav::NextTab) {
            return self.switch_tab(if nav == Nav::NextTab { 1 } else { -1 });
        }
        if nav == Nav::Enter {
            self.pressed = Some(Instant::now());
            self.buzz = Some(Buzz::Tap);
        }
        if self.typing_nav(nav) || self.picking(nav) {
            return;
        }
        let count = self.items.len();
        let Some(level) = self.levels.last_mut() else { return };
        let item = self.items.get(level.selected).copied();
        match nav {
            Nav::Up if count > 0 => level.selected = (level.selected + count - 1) % count,
            Nav::Down if count > 0 => level.selected = (level.selected + 1) % count,
            Nav::Back => {
                if self.levels.len() > 1 {
                    self.keep();
                    self.levels.pop();
                    self.reload();
                } else {
                    self.open = false;
                }
                return;
            }
            Nav::Left | Nav::Right => match item.map(|i| i.kind) {
                Some(Kind::Choice(c)) => {
                    let n = c.labels().len();
                    let step = if nav == Nav::Right { 1 } else { n - 1 };
                    self.choices[c as usize] = (self.choices[c as usize] + step) % n;
                    self.season.touched(c);
                }
                Some(Kind::Toggle(t)) => self.toggles[t as usize] = nav == Nav::Right,
                // Nas listas longas, os lados pulam uma tela inteira.
                _ if count > VISIBLE => {
                    level.selected = leap(&self.items, level.selected, nav == Nav::Right);
                }
                _ => {}
            },
            Nav::Enter => {
                if let Some(item) = item {
                    self.act(item, false);
                }
                return;
            }
            _ => {}
        }
        if let Some(level) = self.levels.last_mut() {
            // O texto da busca só mostra: o destaque passa direto.
            if level.page == Page::Search && level.selected == 0 {
                level.selected = if nav == Nav::Up { count - 1 } else { 1 };
            }
            if level.selected < level.top {
                level.top = level.selected;
            } else if level.selected >= level.top + VISIBLE {
                level.top = level.selected + 1 - VISIBLE;
            }
        }
    }

    pub(crate) fn reload(&mut self) {
        self.items = self.levels.last().map_or_else(Vec::new, |l| {
            crate::vitrine::live(l.page, &self.show, &self.garage)
                .or_else(|| crate::arma::page(l.page, &self.gun))
                .unwrap_or_else(|| self.page_items(l.page))
        });
        self.fit();
        self.mark();
    }

    /// Os lugares salvos mudaram: a página aberta e os favoritos acompanham.
    pub fn set_spots(&mut self, spots: Vec<crate::lugares::Spot>) {
        self.spots = spots;
        self.loose.retain(|l| !matches!(l.1.kind, Kind::Run(Command::Spot(..) | Command::ForgetSpot(..))));
        for item in self.spot_rows(false) {
            self.loose.extend(crate::catalogo::key(&item).map(|k| (k, item, "Teleporte")));
        }
        self.reload();
    }

    /// As cenas guardadas mudaram.
    pub fn set_moments(&mut self, moments: Vec<(&'static str, u32)>) {
        self.moments = moments;
        self.loose.retain(|l| !matches!(l.1.kind, Kind::Run(Command::MyScene(_))));
        for item in self.moment_rows(false) {
            self.loose.extend(crate::catalogo::key(&item).map(|k| (k, item, "Destaques")));
        }
        self.reload();
    }

    pub(crate) fn moment_rows(&self, forget: bool) -> Vec<Item> {
        let row = |&(name, id): &(&'static str, u32)| match forget {
            true => run(name, "Tira esta cena da lista. Não dá para desfazer.", Command::ForgetScene(id)),
            false => run(name, "Volta para este momento. Desfazer a cena te traz de volta.", Command::MyScene(id)),
        };
        self.moments.iter().map(row).collect()
    }

    /// Os lugares salvos, como destino do piloto automático.
    pub(crate) fn drive_rows(&self) -> Vec<Item> {
        self.spots.iter().map(|s| run(s.name, DRIVE_HELP, Command::DriveSpot(s.at, s.name))).collect()
    }

    pub(crate) fn spot_rows(&self, forget: bool) -> Vec<Item> {
        let row = |s: &crate::lugares::Spot| match forget {
            true => run(s.name, "Tira este lugar da lista. Não dá para desfazer.", Command::ForgetSpot(s.at, s.name)),
            false => run(s.name, "Volta para este lugar.", Command::Spot(s.at, s.name)),
        };
        self.spots.iter().map(row).collect()
    }

    /// As pistas da corrida mudaram.
    pub fn set_tracks(&mut self, tracks: Vec<crate::pistas::Line>) {
        self.tracks = tracks;
        self.loose.retain(|l| !matches!(l.1.kind, Kind::Run(Command::Race(_) | Command::ForgetTrack(_))));
        for item in self.track_rows(false) {
            self.loose.extend(crate::catalogo::key(&item).map(|k| (k, item, "Destaques")));
        }
        self.reload();
    }

    pub(crate) fn track_rows(&self, forget: bool) -> Vec<Item> {
        let row = |t: &crate::pistas::Line| match forget {
            true => run(t.name, "Apaga a pista e o tempo dela. Aperte duas vezes.", Command::ForgetTrack(t.space)),
            false => run(t.name, "Leva o carro à largada e conta 3, 2, 1.", Command::Race(t.space)),
        };
        self.tracks.iter().map(row).collect()
    }

    /// Uma página aberta espera pelo carro medido.
    pub fn wants_parts(&self) -> bool {
        let page = self.levels.last().map(|l| l.page);
        self.open
            && self.show.car == crate::game::NONE
            && matches!(page, Some(Page::Workshop | Page::PartGroup(_) | Page::PartSlot(_) | Page::Versions))
    }

    /// O motor mediu o carro ou mexeu na garagem: as páginas abertas mudam na hora.
    pub fn display(&mut self, show: &std::sync::Arc<crate::oficina::Show>, garage: &crate::garagem::Garage) {
        let cars = || garage.cars.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?.car)));
        let same = self.garage.iter().map(|s| (s.0, s.1.key)).eq(cars().map(|s| (s.0, s.1.key)));
        if same && std::sync::Arc::ptr_eq(&self.show, show) {
            return;
        }
        self.garage = cars().collect();
        self.show = show.clone();
        self.reload();
    }

    pub fn wants_gun(&self) -> bool {
        let page = self.levels.last().map(|l| l.page);
        self.open && matches!(page, Some(Page::GunBench | Page::GunFinishes | Page::GunSlot(..)))
    }

    /// A arma na mão, medida pelo motor.
    pub fn show_gun(&mut self, gun: &crate::arma::Look) {
        if self.gun != *gun {
            self.gun = gun.clone();
            if self.wants_gun() {
                self.reload();
            }
        }
    }

    pub fn view(&self) -> Option<View> {
        let level = self.levels.last().filter(|_| self.open)?;
        let lang = self.lang();
        let rows = self
            .items
            .iter()
            .enumerate()
            .skip(level.top)
            .take(VISIBLE)
            .map(|(n, i)| Row {
                label: lang.text(i.label),
                value: match i.kind {
                    Kind::Link(Page::GunSlot(_, slot)) => {
                        crate::arma::fitted_name(&self.gun, slot).map_or(Value::Link(0), |n| Value::Note(lang.text(n)))
                    }
                    Kind::Run(Command::GunPart(slot, item)) if self.gun.has(slot, item) => Value::Note(lang.text("Na arma")),
                    Kind::Link(page) => Value::Link(self.active(page)),
                    Kind::Toggle(t) => Value::Switch(self.on(t)),
                    Kind::Choice(c) => {
                        let at = self.pick(c);
                        Value::Choice {
                            label: lang.text(c.labels()[at]),
                            changed: at != 0 || c.is_taste(),
                            at,
                            of: c.labels().len(),
                        }
                    }
                    Kind::Run(Command::Score(r)) => Value::Record(r, self.records[r as usize]),
                    Kind::Run(Command::Race(space) | Command::ForgetTrack(space)) => {
                        let best = self.tracks.iter().find(|t| t.space == space).and_then(|t| t.best);
                        Value::Note(best.map_or_else(|| lang.text("Sem tempo"), |b| b[lang as usize]))
                    }
                    Kind::Run(Command::Fit(slot, item)) if item != 0 && self.show.now(slot) == item => {
                        Value::Note(lang.text("No carro"))
                    }
                    Kind::Run(_) => self.run_note(n),
                    Kind::Own(o) => self.own_value(o),
                },
                favorite: self.marks.get(n).is_some_and(|m| m.0),
                keys: match i.kind {
                    Kind::Own(o) => self.keys_row(o, n == level.selected),
                    _ => None,
                },
                swatch: match i.kind {
                    Kind::Run(Command::Paint(c)) => COLOURS.get(c).map(|c| c.1),
                    Kind::Run(Command::GunPart(slot, item)) => crate::arma::swatch(&self.gun, slot, item),
                    _ => None,
                },
                icon: icones::of(i),
            })
            .collect();
        Some(View {
            title: self
                .levels
                .iter()
                .skip(usize::from(self.levels.len() > 1))
                .map(|l| lang.text(l.page.title()))
                .collect::<Vec<_>>()
                .join(" > "),
            root: self.levels.len() == 1,
            tab: self.levels[0].selected,
            rail: self.levels[0].top,
            depth: self.levels.len(),
            pressed: self.pressed.map_or(f32::MAX, |t| t.elapsed().as_secs_f32()),
            look: self.look(),
            rows,
            selected: level.selected,
            top: level.top,
            total: self.items.len(),
            help: self.items.get(level.selected).map_or("", |i| lang.text(i.help)),
            status: self
                .status
                .as_ref()
                .filter(|(_, at)| at.elapsed() < STATUS_TIME)
                .map(|(s, _)| lang.message(s)),
            mood: self.status.as_ref().map_or((Icon::Bell, Mood::News), |s| icones::of_message(&s.0)),
            lang,
            hints: self.hints(),
            car: self.items.get(level.selected).and_then(|i| match i.kind {
                Kind::Run(Command::Spawn(v)) => Some(v),
                Kind::Link(Page::Space(n)) => self.garage.iter().find(|g| g.0 == n).map(|g| g.1),
                _ => None,
            }),
        })
    }
}
