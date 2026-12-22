//! Páginas, opções e navegação do menu. Nada aqui chama o jogo: as escolhas viram [`Command`]s
//! e estados que `engine.rs` aplica na thread de script.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pengvin_mod::vehicles::{VEHICLE_CATEGORIES, Vehicle, VehicleCategory, vehicles_in};

use crate::data::{REGIONS, WEAPON_CATS, WEAPONS, WEATHERS};
use crate::idioma::Lang;
use crate::paint::COLOURS;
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
);

options!(Choice, CHOICES:
    Jump, Run, FlySpeed, Power, DriveSpeed, People, Speed, Gravity, Wind, Stars,
    GuardKind, GuardGun, Theme, Side, Size, Language,
);

impl Toggle {
    /// Gosto do jogador, não trapaça: "Desligar tudo" não mexe e fica sempre guardado.
    pub const fn is_taste(self) -> bool {
        matches!(self, Self::PaintBoth | Self::ShowSpeed | Self::ShowInfo | Self::Remember)
    }
    /// Nunca volta ligado sozinho quando o jogo abre.
    const fn is_wild(self) -> bool {
        matches!(
            self,
            Self::Fly | Self::AllFlee | Self::ForceField | Self::Meteors | Self::BlackHole
                | Self::Quake | Self::FlyCars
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
            Self::Theme => &["Pôr do sol", "Oceano", "Neon", "Grafite", "Hora do jogo"],
            Self::Side => &["Esquerda", "Direita"],
            Self::Size => &["Normal", "Grande", "Pequeno"],
            Self::Language => &["Português", "English"],
        }
    }
    pub const fn is_taste(self) -> bool {
        matches!(
            self,
            Self::FlySpeed | Self::DriveSpeed | Self::Stars | Self::GuardKind | Self::GuardGun
                | Self::Theme | Self::Side | Self::Size | Self::Language
        )
    }
    const fn is_wild(self) -> bool {
        matches!(self, Self::Speed | Self::Gravity | Self::Wind)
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
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Link(Page),
    Toggle(Toggle),
    Choice(Choice),
    Run(Command),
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

fn car_category(c: VehicleCategory) -> &'static str {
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
        }
    }

    pub fn items(self) -> Vec<Item> {
        use Command as C;
        use Toggle as T;
        match self {
            Self::Root => vec![
                link("Dinheiro", "Carteira cheia e milhões no banco.", Self::Money),
                link("Jogador", "Imortal, voar, super pulo, correr mais.", Self::Player),
                link("Personagem", "Treino, perfil criminal e relação.", Self::Story),
                link("Polícia", "Estrelas e a atenção dos policiais.", Self::Wanted),
                link("Armas", "Munição, tiro explosivo e todas as armas.", Self::Guns),
                link("Veículos", "Criar, pintar, turbinar, piloto automático.", Self::Cars),
                link("Guarda-costas", "Até quatro seguranças armados com você.", Self::Guards),
                link("Teleporte", "Marcador do mapa e mais de 1300 lugares.", Self::Teleport),
                link("Mundo", "Hora, clima, trânsito, mapa e salvar.", Self::World),
                link("Bagunça", "Buraco negro, terremoto, meteoros, briga geral.", Self::Chaos),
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
            ],
            Self::Wanted => vec![
                toggle("Nunca procurado", "Segura as estrelas em zero.", T::NeverWanted),
                run("Limpar estrelas", "Tira o nível de procurado de agora.", C::ClearWanted),
                choice("Quantas estrelas", "Usado pela opção de baixo.", Choice::Stars),
                run("Chamar a polícia", "Dá as estrelas escolhidas acima.", C::RaiseWanted),
                toggle("Polícia te ignora", "Os policiais não reagem a você.", T::PoliceIgnore),
                toggle("Sem viaturas na rua", "Para de criar policiais por acaso.", T::NoCops),
            ],
            Self::Guns => vec![
                link("Pegar arma", "Todas as armas, por tipo.", Self::GunCats),
                run("Encher munição", "Munição máxima nas armas que você carrega.", C::RefillAmmo),
                toggle("Munição infinita", "A arma na mão fica sempre cheia.", T::InfAmmo),
                toggle("Sem recarregar", "O pente não acaba.", T::NoReload),
                toggle("Matar com um tiro", "Quem você acertar cai na hora.", T::OneHit),
                toggle("Tiro explosivo", "Explode onde a mira aponta, a mais de 4 m.", T::Explosive),
                toggle("Tiro que arremessa", "Quem você acertar sai voando. Carro também.", T::Shove),
            ],
            Self::GunCats => WEAPON_CATS
                .iter()
                .enumerate()
                .filter(|(i, _)| WEAPONS.iter().any(|w| usize::from(w.cat) == *i))
                .map(|(i, &label)| link(label, "", Self::GunList(i as u8)))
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
                link("Piloto automático", "O carro dirige sozinho.", Self::Drive),
                link("Pintura", "Troca a cor na hora.", Self::Paint),
                run("Consertar", "Arruma e limpa o veículo.", C::Repair),
                toggle("Indestrutível", "O veículo que você usa não estraga.", T::CarGod),
                toggle("Conserto automático", "Amassou, arruma sozinho.", T::CarRepair),
                toggle("Nitro infinito", "Põe nitro no carro e não deixa acabar.", T::Nitro),
                toggle("Gasolina infinita", "O tanque fica cheio.", T::Fuel),
                choice("Potência", "Motor e velocidade máxima.", Choice::Power),
                run("Turbo", "Empurrão para a frente. Atalho: F7.", C::Boost),
                run("Pulo do carro", "O carro salta. Atalho: F8.", C::CarJump),
                run("Desvirar", "Põe o veículo de pé.", C::Flip),
                run("Parar na hora", "Zera a velocidade.", C::Stop),
                toggle("Sem gravidade", "O veículo flutua quando sai do chão.", T::CarFloat),
                run("Destrancar o mais perto", "Abre o veículo mais próximo, até 15 m.", C::Unlock),
                run("Explodir o último", "O último veículo que você usou. Saia dele antes.", C::ExplodeCar),
                run("Apagar o último", "Some com o último veículo que você usou.", C::DeleteCar),
                run("Fotografar os que faltam", "Só os veículos sem foto no jogo. Num lugar aberto e plano, a pé. Demora; abra o menu para parar.", C::Studio),
            ],
            Self::CarCats => VEHICLE_CATEGORIES
                .iter()
                .filter(|&&c| vehicles_in(c).next().is_some())
                .map(|&c| link(car_category(c), "", Self::CarList(c)))
                .collect(),
            Self::CarList(c) => vehicles_in(c)
                .map(|v| run(v.name, "Cria na sua frente. Barco: olhe para a água.", C::Spawn(v)))
                .collect(),
            Self::Drive => vec![
                run("Ir até o marcador", "Segue a rota do GPS. Marque um ponto no mapa antes.", C::DriveTo),
                run("Passear sem destino", "Fica rodando pela cidade.", C::DriveAround),
                choice("Jeito de dirigir", "Calmo respeita o sinal. Os outros não.", Choice::DriveSpeed),
                run("Assumir o volante", "Acelerar, frear ou virar também devolve o controle.", C::DriveStop),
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
                    run("Salvar este lugar", "Guarda onde você está.", C::SaveSpot),
                    run("Voltar ao lugar salvo", "Vai para o lugar guardado.", C::GoSpot),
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
                .map(|(g, group)| link(group.label, "", Self::Places(r, g)))
                .collect(),
            Self::Places(r, g) => REGIONS[r].groups[g]
                .places
                .iter()
                .map(|p| run(p.name, "O carro vai junto se você estiver nele.", C::Place(p.at, p.name)))
                .collect(),
            Self::World => vec![
                link("Hora do dia", "Escolhe a hora.", Self::Clock),
                toggle("Parar o relógio", "A hora não passa.", T::FreezeClock),
                link("Clima", "Muda agora. O jogo pode trocar depois.", Self::Weather),
                choice("Carros e pessoas", "Quanta gente o jogo cria na rua.", Choice::People),
                choice("Velocidade do jogo", "Câmera lenta.", Choice::Speed),
                choice("Gravidade", "O peso das coisas no mundo.", Choice::Gravity),
                choice("Vento", "Força do vento.", Choice::Wind),
                run("Relâmpago", "Um clarão no céu.", C::Lightning),
                toggle("Todo mundo foge", "As pessoas em volta saem correndo.", T::AllFlee),
                run("Limpar a área", "Tira carros, pessoas e fogo num raio de 60 m.", C::ClearArea),
                run("Revelar o mapa inteiro", "Não dá para desfazer. Aperte duas vezes.", C::Reveal),
                run("Salvar o jogo", "Pede ao jogo para salvar agora.", C::SaveGame),
            ],
            Self::Clock => vec![
                run("Madrugada, 03:00", "", C::Clock(3)),
                run("Amanhecer, 06:00", "", C::Clock(6)),
                run("Manhã, 09:00", "", C::Clock(9)),
                run("Meio-dia, 12:00", "", C::Clock(12)),
                run("Tarde, 16:00", "", C::Clock(16)),
                run("Pôr do sol, 19:00", "", C::Clock(19)),
                run("Noite, 22:00", "", C::Clock(22)),
                run("Meia-noite, 00:00", "", C::Clock(0)),
            ],
            Self::Weather => {
                let free = run("Deixar com o jogo", "O clima volta a mudar sozinho.", C::WeatherFree);
                let all = WEATHERS.iter().enumerate();
                [free].into_iter().chain(all.map(|(i, w)| run(w.0, "", C::Weather(i)))).collect()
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
            ],
            Self::Look => vec![
                choice("Idioma / Language", "Português ou inglês. Muda na hora. / Portuguese or English.", Choice::Language),
                choice("Cores", "O visual do menu. Hora do jogo muda sozinho: dia, pôr do sol e noite.", Choice::Theme),
                choice("Lado da tela", "Onde o menu aparece.", Choice::Side),
                choice("Tamanho", "Letra e painel.", Choice::Size),
                toggle("Velocímetro", "Mostra os km/h quando você dirige.", T::ShowSpeed),
                toggle("Posição e hora", "Mostra a hora do jogo e onde você está.", T::ShowInfo),
                toggle("Lembrar opções", "Liga de novo o que estava ligado. Bagunça e voo não voltam.", T::Remember),
            ],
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

const BANK_HELP: &str = "O jogo aceita até o limite da sua parte da história.";

/// Quantas linhas aparecem de uma vez.
pub const VISIBLE: usize = 12;
const STATUS_TIME: Duration = Duration::from_secs(4);
const QUEUE_MAX: usize = 32;

struct Level {
    page: Page,
    selected: usize,
    top: usize,
}

pub struct Menu {
    pub open: bool,
    levels: Vec<Level>,
    items: Vec<Item>,
    pub toggles: [bool; TOGGLES],
    pub choices: [usize; CHOICES],
    pub queue: VecDeque<Command>,
    status: Option<(String, Instant)>,
    toast: Option<(String, Instant, f32)>,
    pressed: Option<Instant>,
    pub hud: Hud,
}

/// Aviso na tela com o menu fechado. Tempos em segundos.
#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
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
}

/// O que o desenho precisa de um quadro do menu.
pub struct View {
    pub title: String,
    pub root: bool,
    /// Categoria aberta e quantas páginas para dentro.
    pub tab: usize,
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
    pub lang: Lang,
    /// O veículo da linha escolhida, para mostrar a foto.
    pub car: Option<&'static Vehicle>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub theme: usize,
    pub right: bool,
    pub size: usize,
}

pub struct Row {
    pub label: &'static str,
    pub value: Value,
    /// Amostra de cor, na pintura.
    pub swatch: Option<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    None,
    /// Quantas opções estão ligadas lá dentro.
    Link(usize),
    Switch(bool),
    /// O nome da escolha, se saiu do normal, e qual é de quantas.
    Choice { label: &'static str, changed: bool, at: usize, of: usize },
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
            toast: None,
            pressed: None,
            hud: Hud::default(),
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

    /// Aviso solto na tela, para quando o menu está fechado.
    pub fn notify(&mut self, text: String, length: f32) {
        self.toast = Some((text, Instant::now(), length));
    }

    pub fn toast(&self) -> Option<Toast> {
        let (text, at, length) = self.toast.as_ref().filter(|_| !self.open)?;
        let age = at.elapsed().as_secs_f32();
        (age < *length).then(|| Toast { text: self.lang().message(text), age, length: *length })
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
                    self.levels.truncate(1);
                    self.levels[0].selected = at as usize;
                    if deep {
                        self.levels.push(Level { page, selected: 0, top: 0 });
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
            .map(|&c| format!("{c:?} = {}\n", self.pick(c)));
        toggles.chain(choices).collect()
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
            }
        }
    }

    /// Quantas opções estão ligadas numa página, contando só o que ela mostra.
    fn active(&self, page: Page) -> usize {
        // As listas longas não têm nada para ligar.
        if matches!(
            page,
            Page::GunCats | Page::GunList(_) | Page::CarCats | Page::CarList(_) | Page::Teleport
                | Page::Region(_) | Page::Places(..) | Page::Look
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
        if matches!(nav, Nav::PrevTab | Nav::NextTab) {
            return self.switch_tab(if nav == Nav::NextTab { 1 } else { -1 });
        }
        if nav == Nav::Enter {
            self.pressed = Some(Instant::now());
        }
        let count = self.items.len();
        let Some(level) = self.levels.last_mut() else { return };
        let item = self.items.get(level.selected).copied();
        match nav {
            Nav::Up if count > 0 => level.selected = (level.selected + count - 1) % count,
            Nav::Down if count > 0 => level.selected = (level.selected + 1) % count,
            Nav::Back => {
                if self.levels.len() > 1 {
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
                }
                Some(Kind::Toggle(t)) => self.toggles[t as usize] = nav == Nav::Right,
                // Nas listas longas, os lados pulam uma tela inteira.
                _ if count > VISIBLE => {
                    level.selected = if nav == Nav::Right {
                        (level.selected + VISIBLE).min(count - 1)
                    } else {
                        level.selected.saturating_sub(VISIBLE)
                    };
                }
                _ => {}
            },
            Nav::Enter => match item.map(|i| i.kind) {
                Some(Kind::Link(page)) => {
                    self.levels.push(Level { page, selected: 0, top: 0 });
                    self.reload();
                    return;
                }
                Some(Kind::Toggle(t)) => self.toggles[t as usize] ^= true,
                Some(Kind::Choice(c)) => {
                    self.choices[c as usize] = (self.choices[c as usize] + 1) % c.labels().len();
                }
                Some(Kind::Run(c)) => self.push(c),
                None => {}
            },
            _ => {}
        }
        if let Some(level) = self.levels.last_mut() {
            if level.selected < level.top {
                level.top = level.selected;
            } else if level.selected >= level.top + VISIBLE {
                level.top = level.selected + 1 - VISIBLE;
            }
        }
    }

    fn reload(&mut self) {
        self.items = self.levels.last().map_or_else(Vec::new, |l| l.page.items());
    }

    pub fn view(&self) -> Option<View> {
        let level = self.levels.last().filter(|_| self.open)?;
        let lang = self.lang();
        let rows = self
            .items
            .iter()
            .skip(level.top)
            .take(VISIBLE)
            .map(|i| Row {
                label: lang.text(i.label),
                value: match i.kind {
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
                    Kind::Run(_) => Value::None,
                },
                swatch: match i.kind {
                    Kind::Run(Command::Paint(c)) => COLOURS.get(c).map(|c| c.1),
                    _ => None,
                },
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
            lang,
            car: self.items.get(level.selected).and_then(|i| match i.kind {
                Kind::Run(Command::Spawn(v)) => Some(v),
                _ => None,
            }),
        })
    }
}
