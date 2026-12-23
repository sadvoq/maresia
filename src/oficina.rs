//! A oficina: mede o carro atual aos poucos e entrega ao menu uma vitrine pronta, só com o que serve
//! nele. Encaixes, nomes e a escolha do "máximo" vêm de `vehshop.cpp` do Kerosene (MIT); neon e película,
//! das listas do ViceHook (MIT).

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};

use pengvin_mod::vehicles::VEHICLES;

use crate::game::{Entity, Game, NONE, id};
use crate::pecas::{Bench, Goal, Op, Parts};

pub const GROUPS: [&str; 6] =
    ["Desempenho", "Carroceria", "Rodas e pneus", "Adesivos", "Luzes e sirene", "Vidros e interior"];

const RIMS: u32 = 0x5FBD_8E4D;
const NEON_SLOT: u32 = 0xE709_E2D2;
const NEON: [(u32, &str); 4] =
    [(0x6B5C_3311, "Azul"), (0x9A2F_FC41, "Branco"), (0xCCB1_EBDE, "Rosa"), (0xDF91_2DC6, "Verde")];
const TINT_SLOT: u32 = 0x8FA5_BFC6;
const TINTS: [u32; 20] = [
    0x65F5_E3D7, 0x616A_4F6A, 0x2CF4_CAFC, 0x1B1B_682D, 0xCA30_C7B9, 0xEECB_8EEC, 0xD819_4106, 0x9C56_C109, 0xB176_67D3,
    0x20B5_3B47, 0x7DB0_6B78, 0x3AE2_AFEC, 0x7755_1085, 0x9BD0_2262, 0x72FB_3F1D, 0x4718_3F59, 0x6180_A605, 0x9DF0_37C6,
    0x0B3D_1D5A, 0x0577_8032,
];
pub const GLASS: u32 = 0xB8F2_3806;
pub const TYRES: u32 = 0x814A_5969;
pub const BODY: u32 = 0x06F8_B9A9;
/// Encaixes que a oficina mostra: número, nome e grupo. Ficam de fora os que o Kerosene marca como
/// problema (0x975AC445 tira as rodas), a pintura, que tem página própria, e o rastreador.
pub const SLOTS: &[(u32, &str, u8)] = &[
    (0x1324_C9DA, "Motor", 0),
    (0x3A25_339A, "Freios", 0),
    (0x03BC_4FB4, "Transmissão", 0),
    (0xE6DE_018F, "Suspensão", 0),
    (0xDA2A_A669, "Turbo e indução", 0),
    (0xFB1F_80FF, "Ajuste do motor", 0),
    (0x4732_53EA, "Tração", 0),
    (0x9C0E_774C, "Redução de peso", 0),
    (0x8A4A_3454, "Preparo de corrida", 0),
    (0x46E7_A30F, "Projetos prontos", 0),
    (0xBA5D_EDEE, "Entradas de ar", 0),
    (0x235E_97C9, "Filtro de ar", 0),
    (0x3BE3_6A74, "Comando de válvulas", 0),
    (0x2163_7767, "Arrefecimento", 0),
    (0x895F_E9CB, "Cabeçote", 0),
    (0x3850_B474, "Escape esportivo", 0),
    (0x8A9A_DBB6, "Coletor de escape", 0),
    (0x5396_4537, "Combustível", 0),
    (0x6D52_07FA, "Ignição", 0),
    (0x8456_94EE, "Coletor de admissão", 0),
    (0x2B3E_2378, "Pistões", 0),
    (0xEFF9_F698, "Válvulas", 0),
    (0x8CB8_1681, "Aerofólio", 1),
    (0x659D_A09B, "Capô", 1),
    (0xE7A4_B1F5, "Para-choque dianteiro", 1),
    (0x8D48_FD33, "Para-choque traseiro", 1),
    (0xA0E3_AB7F, "Saias laterais", 1),
    (0xEF9F_3DC2, "Para-lamas", 1),
    (0xBC96_A7E5, "Teto", 1),
    (0xB55E_9119, "Porta-malas", 1),
    (0x87C4_912B, "Portas", 1),
    (0x8011_6E55, "Escapamento", 1),
    (0x2A1B_3FE0, "Fogo no escapamento", 1),
    (0xF6A0_EA1C, "Aerodinâmica", 1),
    (0x7057_084C, "Quebra-mato", 1),
    (0x6618_31AD, "Snorkel", 1),
    (0x1C9D_D6FE, "Caçamba", 1),
    (0xD450_D996, "Carga", 1),
    (0x8D60_8FF1, "Engate", 1),
    (0xEE67_77A4, "Antena", 1),
    (0x3F7F_3587, "Emblemas", 1),
    (0xA49E_0F7D, "Plaquetas", 1),
    (0x6A3D_B192, "Protetores de guia", 1),
    (0x232D_2B5F, "Enfeites de fora", 1),
    (0x63E5_6DDF, "Lataria", 1),
    (0xA657_751C, "Chassi", 1),
    (0x11AF_89BA, "Estilo", 1),
    (RIMS, "Rodas", 2),
    (0x39D5_E253, "Aro", 2),
    (0x70CC_453C, "Tamanho da roda", 2),
    (0xAFF3_4718, "Largura da roda", 2),
    (0x90C4_FF07, "Pneus", 2),
    (0x113E_14BB, "Pneus traseiros", 2),
    (0x1793_7B6A, "Lateral do pneu", 2),
    (0x1E26_2ED5, "Letras do pneu", 2),
    (0xE3BF_B1AC, "Cor da roda", 2),
    (0x6991_6BD7, "Acabamento da roda", 2),
    (0x07BE_9004, "Calotinhas", 2),
    (0x2210_2152, "Cambagem", 2),
    (0x2709_D15C, "Bitola", 2),
    (0x6132_676B, "Offset da roda", 2),
    (0x5DAB_D1FE, "Altura na frente", 2),
    (0xD2BA_6A19, "Altura atrás", 2),
    (0x814A_6407, "Discos de freio", 2),
    (0xE2F7_859B, "Pinças de freio", 2),
    (0x805D_8F10, "Estampa do carro", 3),
    (0x4626_8FEE, "Segunda estampa", 3),
    (0xD2D6_ADDC, "Frisos", 3),
    (0xCA4A_D6F8, "Adesivos", 3),
    (0xD158_8A4A, "Pacote de adesivos", 3),
    (0xAE62_93FD, "Adesivo do para-brisa", 3),
    (0x6AE7_2F96, "Faixa do para-brisa", 3),
    (0x574A_C2CD, "Adesivo do vidro de trás", 3),
    (0xB341_236F, "Adesivo do vidro lateral", 3),
    (0x97B2_584C, "Adesivo do aerofólio", 3),
    (0x129C_95B7, "Cores da moto", 3),
    (0xEE46_32B2, "Pintura do barco", 3),
    (NEON_SLOT, "Neon", 4),
    (0x1E61_4435, "Faróis", 4),
    (0x1EAD_7C99, "Cor do farol", 4),
    (0x9578_6AEB, "Cor da lanterna", 4),
    (0x439F_DDAC, "Luz nas rodas", 4),
    (0x2532_70AB, "Luzes no teto", 4),
    (0x4149_E54F, "Luzes na caçamba", 4),
    (0x3DF4_5510, "Giroflex", 4),
    (TINT_SLOT, "Película completa", 5),
    (0x7513_9CD6, "Película da frente", 5),
    (0x312A_AB15, "Película de trás", 5),
    (0x1466_F110, "Película do para-brisa", 5),
    (0x40C3_8113, "Película do vidro traseiro", 5),
    (0xF977_AF0D, "Bancos", 5),
    (0x74D5_E091, "Volante", 5),
    (0x7E46_2AEC, "Cores do interior", 5),
    (0x3957_BE3F, "Estilo do interior", 5),
    (0x172F_EB5A, "Alto-falantes", 5),
    (0xAC89_920D, "Enfeites de dentro", 5),
    (0x3C38_2D35, "Cores do cofre do motor", 5),
];

/// Encaixes que "Tunar no máximo" não mexe: tração, peso e projetos mudam o carro inteiro.
const NOT_TUNED: [u32; 3] = [0x9C0E_774C, 0x4732_53EA, 0x46E7_A30F];

pub fn slot_name(slot: u32) -> &'static str {
    SLOTS.iter().find(|s| s.0 == slot).map_or("Peças", |s| s.1)
}

static NAMES: LazyLock<Vec<(u32, &'static str)>> = LazyLock::new(|| {
    let mut all: Vec<_> = include_str!("../data/pecas.txt")
        .lines()
        .filter_map(|l| l.split_once('|'))
        .filter_map(|(h, n)| Some((u32::from_str_radix(h, 16).ok()?, n)))
        .collect();
    all.sort_unstable_by_key(|n| n.0);
    all
});

pub fn part_name(item: u32) -> Option<&'static str> {
    let own = NEON.iter().find(|n| n.0 == item).map(|n| n.1);
    own.or_else(|| NAMES.binary_search_by_key(&item, |n| n.0).ok().map(|i| NAMES[i].1))
}

/// O menu só guarda textos fixos; cada nome montado é criado uma vez só.
pub fn fixed(text: String) -> &'static str {
    static ALL: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = all.get(text.as_str()) {
        return t;
    }
    let t: &'static str = Box::leak(text.into_boxed_str());
    all.insert(t);
    t
}

/// Rodas que as versões de fábrica do modelo usam.
fn factory_rims(model: &str) -> impl Iterator<Item = u32> {
    let line = include_str!("../data/rodas.txt").lines().find_map(|l| l.split_once('|').filter(|(m, _)| *m == model));
    line.map_or("", |l| l.1).split(',').filter_map(|h| u32::from_str_radix(h, 16).ok())
}

pub fn model_name(key: u64) -> &'static str {
    VEHICLES.iter().find(|v| v.key == key).map_or("", |v| v.model)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    pub slot: u32,
    pub now: u32,
    pub parts: Vec<u32>,
}

/// O carro medido. Vazia (`car` sem ninguém) até alguém abrir a oficina.
#[derive(Clone, Debug, Default)]
pub struct Show {
    pub car: Entity,
    pub model: u64,
    pub slots: Vec<Shelf>,
}

impl Show {
    pub fn now(&self, slot: u32) -> u32 {
        self.slots.iter().find(|s| s.slot == slot).map_or(0, |s| s.now)
    }
}

struct Measure {
    car: Entity,
    tune: bool,
    readable: bool,
    left: Option<VecDeque<u32>>,
    on: Vec<u32>,
    slots: Vec<Shelf>,
}

const SLOTS_PER_TICK: usize = 8;

#[derive(Default)]
pub struct Shop {
    pub show: Arc<Show>,
    queue: VecDeque<Measure>,
}

fn best(parts: &[u32]) -> Option<u32> {
    let rank = |item: &u32| {
        let name = part_name(*item).unwrap_or("");
        ["Stage ", "Level "]
            .iter()
            .filter_map(|w| name.split_once(w)?.1.chars().next()?.to_digit(10))
            .max()
            .unwrap_or(0)
    };
    // No empate vale a última: o jogo lista da mais simples para a melhor.
    parts.iter().copied().max_by_key(rank)
}

impl Shop {
    pub fn lost(&mut self) {
        *self = Self::default();
    }

    /// `tune`: põe o melhor de cada encaixe assim que souber o que serve.
    pub fn measure(&mut self, car: Entity, tune: bool) {
        if let Some(m) = self.queue.iter_mut().find(|m| m.car == car && m.left.is_none()) {
            m.tune |= tune;
        } else if self.queue.len() < 6 {
            self.queue.push_back(Measure { car, tune, readable: false, left: None, on: Vec::new(), slots: Vec::new() });
        }
    }

    /// Nada na tela nem na fila: não precisa saber em que veículo você está.
    pub fn idle(&self) -> bool {
        self.show.car == NONE && self.queue.is_empty()
    }

    pub fn measuring(&self, car: Entity) -> bool {
        self.queue.iter().any(|m| m.car == car)
    }

    /// `mine`: o veículo em que você está, o único que aparece no menu.
    pub fn tick(&mut self, g: &Game, parts: &mut Parts, bench: &mut Bench, mine: Entity) -> Option<String> {
        if self.show.car != NONE && self.show.car != mine {
            self.show = Arc::default();
        }
        for car in std::mem::take(&mut bench.changed) {
            if car == self.show.car {
                self.measure(car, false);
            }
        }
        let m = self.queue.front_mut()?;
        if bench.busy(m.car) || !parts.prepare(g) {
            return None;
        }
        let model = g.0.call(id::MODEL, &m.car).map_or(0, |r| r[0]);
        if m.left.is_none() {
            let rack = parts.rack(g, m.car);
            m.readable = rack.is_some();
            m.on = parts.on(g, m.car).unwrap_or_default();
            let has = rack.map(|r| parts.slots(g, r)).unwrap_or_default();
            m.left = Some(SLOTS.iter().map(|s| s.0).filter(|s| has.contains(s)).collect());
            return None;
        }
        if let Some(left) = m.left.as_mut().filter(|l| !l.is_empty()) {
            // Achado de novo a cada quadro: o carro pode ter sumido desde o último.
            let Some(rack) = parts.rack(g, m.car) else {
                self.queue.pop_front();
                return Some("Não consegui ler as peças deste veículo".into());
            };
            for slot in left.drain(..left.len().min(SLOTS_PER_TICK)) {
                let mut fit = parts.choices(g, rack, slot);
                fit.retain(|i| parts.record(*i).is_some_and(|r| r.alone));
                m.slots.push(Shelf { slot, now: 0, parts: fit });
            }
            return None;
        }
        let mut m = self.queue.pop_front()?;
        if m.readable {
            let extra = [
                (RIMS, factory_rims(model_name(model)).collect::<Vec<_>>()),
                (NEON_SLOT, NEON.iter().map(|n| n.0).collect()),
                (TINT_SLOT, TINTS.to_vec()),
            ];
            for (slot, items) in extra {
                let items = items.into_iter().filter(|i| parts.record(*i).is_some_and(|r| r.alone));
                match m.slots.iter_mut().find(|s| s.slot == slot) {
                    Some(s) if slot == RIMS || s.parts.is_empty() => {
                        for i in items {
                            if !s.parts.contains(&i) {
                                s.parts.push(i);
                            }
                        }
                    }
                    Some(_) => {}
                    None if slot == RIMS => {}
                    None => m.slots.push(Shelf { slot, now: 0, parts: items.collect() }),
                }
            }
        }
        m.slots.retain(|s| !s.parts.is_empty());
        for s in &mut m.slots {
            s.now = m.on.iter().copied().find(|&i| parts.slot(i) == s.slot).unwrap_or(0);
        }
        let mut said = (!m.readable).then(|| "Não consegui ler as peças deste veículo".to_string());
        if m.tune {
            let group = |slot: u32| SLOTS.iter().find(|s| s.0 == slot).map(|s| s.2);
            let tuned = m.slots.iter().filter(|s| group(s.slot) == Some(0) && !NOT_TUNED.contains(&s.slot));
            let ops: Vec<Op> = tuned.filter_map(|s| best(&s.parts).filter(|b| *b != s.now)).map(Op::Put).collect();
            said = if !m.readable {
                said
            } else if ops.is_empty() {
                Some("Este veículo já está no máximo".into())
            } else {
                bench.ask(m.car, Goal::Ops(ops), "Tunado no máximo", true);
                None
            };
        }
        if m.car == mine {
            self.show = Arc::new(Show { car: m.car, model, slots: m.slots });
        }
        said
    }
}
