//! Pintura: a tinta do catálogo do jogo mais parecida com a cor pedida, encaixada como a oficina
//! faz. A leitura do catálogo é a de `vehmods.cpp` do Kerosene (MIT), em fatias para não travar.

use crate::game::{BUILD, Entity, Game, NONE, Out, id};

const DATABASE: u64 = 0x0AB8_3EC0;
const CATALOG: u64 = 0x0AB8_3EB8;
pub const MAIN: u32 = 0xFDB5_08CB;
pub const SECOND: u32 = 0x9685_3611;
const SLOTS: [u32; 4] = [MAIN, SECOND, 0x5A3D_8325, 0x32A8_7BF6];
const PAINT_TRAIT: u32 = 3;
const READ_PER_TICK: usize = 1500;
const ASK_PER_TICK: usize = 120;

pub const COLOURS: [(&str, [u8; 3]); 14] = [
    ("Vermelho", [200, 20, 20]),
    ("Laranja", [245, 100, 15]),
    ("Amarelo", [245, 205, 25]),
    ("Verde-limão", [110, 225, 40]),
    ("Verde-escuro", [15, 95, 40]),
    ("Ciano", [25, 205, 235]),
    ("Azul", [20, 75, 225]),
    ("Roxo", [125, 35, 200]),
    ("Rosa", [245, 55, 155]),
    ("Branco", [240, 240, 240]),
    ("Prata", [165, 170, 178]),
    ("Grafite", [48, 52, 58]),
    ("Preto", [12, 12, 14]),
    ("Dourado", [190, 145, 45]),
];

#[derive(Default)]
enum Catalog {
    #[default]
    Unread,
    Reading { base: u64, offsets: Vec<u32>, at: usize, items: Vec<u32> },
    Asking { items: Vec<u32>, at: usize },
    Ready,
    Broken,
}

struct Ink {
    item: u32,
    slot: u32,
    rgb: [i32; 3],
}

#[derive(Default)]
pub struct Paint {
    catalog: Catalog,
    inks: Vec<Ink>,
    wish: Option<(Entity, usize, bool)>,
}

impl Paint {
    /// `both`: as duas cores do carro.
    pub fn ask(&mut self, car: Entity, colour: usize, both: bool) -> Option<String> {
        self.wish = Some((car, colour, both));
        (!matches!(self.catalog, Catalog::Ready)).then(|| "Procurando a tinta...".into())
    }

    pub fn lost(&mut self) {
        self.wish = None;
    }

    pub fn tick(&mut self, g: &Game) -> Option<String> {
        let (car, colour, both) = self.wish?;
        match &mut self.catalog {
            Catalog::Unread => {
                self.catalog = open(g).unwrap_or(Catalog::Broken);
                None
            }
            Catalog::Reading { base, offsets, at, items } => {
                let end = (*at + READ_PER_TICK).min(offsets.len());
                items.extend(offsets[*at..end].iter().filter_map(|&o| paint_item(g, *base + u64::from(o))));
                *at = end;
                if end == offsets.len() {
                    self.catalog = Catalog::Asking { items: std::mem::take(items), at: 0 };
                }
                None
            }
            Catalog::Asking { items, at } => {
                let end = (*at + ASK_PER_TICK).min(items.len());
                for &item in &items[*at..end] {
                    self.inks.extend(ink(g, item));
                }
                *at = end;
                if end == items.len() {
                    g.0.log(&format!("tintas no catálogo: {}", self.inks.len()));
                    self.catalog =
                        if self.inks.is_empty() { Catalog::Broken } else { Catalog::Ready };
                }
                None
            }
            Catalog::Broken => {
                self.wish = None;
                Some("Não consegui ler as tintas do jogo".into())
            }
            Catalog::Ready => {
                self.wish = None;
                if !g.exists(car) {
                    return Some("O veículo sumiu".into());
                }
                let (name, rgb) = COLOURS[colour];
                let mut painted = false;
                for slot in if both { &[MAIN, SECOND][..] } else { &[MAIN][..] } {
                    if let Some(item) = self.nearest(*slot, rgb) {
                        put(g, car, *slot, item);
                        painted = true;
                    }
                }
                Some(if painted { format!("Pintado: {name}") } else { "Este veículo não aceita tinta".into() })
            }
        }
    }

    fn nearest(&self, slot: u32, rgb: [u8; 3]) -> Option<u32> {
        let far = |ink: &&Ink| {
            ink.rgb.iter().zip(rgb).map(|(a, b)| (a - i32::from(b)).pow(2)).sum::<i32>()
        };
        self.inks.iter().filter(|i| i.slot == slot).min_by_key(far).map(|i| i.item)
    }
}

/// O que está no encaixe; o jogo devolve o próprio encaixe quando ele não existe.
pub fn fitted(g: &Game, car: Entity, slot: u32) -> Option<u32> {
    let [now, _] = g.0.call(id::PART_SLOT, &[car[0], car[1], u64::from(slot)])?;
    (now as u32 != slot && now as u32 != 0).then_some(now as u32)
}

fn put(g: &Game, car: Entity, slot: u32, item: u32) {
    match fitted(g, car, slot) {
        Some(old) if old == item => return,
        Some(old) => {
            g.on(id::PART_REMOVE, car, &[u64::from(old)]);
        }
        None => {}
    }
    g.on(id::PART_FIT, car, &[u64::from(item), 0]);
}

fn open(g: &Game) -> Option<Catalog> {
    if g.0.build() != BUILD {
        return None;
    }
    let base = g.0.image_base();
    let catalog = g.read_u64(base + CATALOG)?;
    let db = g.read_u64(base + DATABASE)?;
    let count = g.read_u32(catalog + 0x14).filter(|n| (1..=262_144).contains(n))?;
    let table = g.read_u64(catalog + 0x18)?;
    let mut raw = vec![0u8; count as usize * 4];
    if !g.0.read(table, &mut raw) {
        return None;
    }
    let offsets = raw
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap_or_default()))
        .filter(|&o| o != 0)
        .collect();
    Some(Catalog::Reading { base: db, offsets, at: 0, items: Vec::new() })
}

fn paint_item(g: &Game, at: u64) -> Option<u32> {
    let mut e = [0u8; 0x74];
    if !g.0.read(at, &mut e) || e[0x19] != 1 {
        return None;
    }
    let u32_at = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap_or_default());
    let u64_at = |i: usize| u64::from_le_bytes(e[i..i + 8].try_into().unwrap_or_default());
    let item = Some(u32_at(0x20)).filter(|&h| h != 0)?;
    if g.read_u32(u64_at(0x10) + 0x0C).is_some_and(|s| SLOTS.contains(&s)) {
        return Some(item);
    }
    let (all, first) = (u32_at(0x2C), u32::from(e[0x70]));
    let traits = u64_at(0x50);
    if traits == 0 || all <= first || all - first > 64 {
        return None;
    }
    let from = traits + u64::from(e[0x71]) * 4;
    (0..all - first)
        .any(|i| g.read_u32(from + u64::from(i) * 4) == Some(PAINT_TRAIT))
        .then_some(item)
}

fn ink(g: &Game, item: u32) -> Option<Ink> {
    let (mut r, mut gr, mut b) = (Out::new(), Out::new(), Out::new());
    if !g.yes(id::PAINT_RGB, &[u64::from(item), r.ptr(), gr.ptr(), b.ptr()]) {
        return None;
    }
    let slot = g.0.call(id::ITEM_SLOT, &[u64::from(item)]).map(|r| r[0] as u32)?;
    let rgb = [r, gr, b].map(|c| (c.0[0] as i32).clamp(0, 255));
    (SLOTS.contains(&slot)).then_some(Ink { item, slot, rgb })
}

const BOOST: u32 = 0xCF23_7743;
const NITRO: u64 = 0x587B_20F4;

/// Nitro sempre cheio, com a peça do próprio jogo.
#[derive(Default)]
pub struct Nitro {
    car: Entity,
    fitted: bool,
    sized: bool,
    checks: u32,
}

impl Nitro {
    /// `car` é o veículo da vez, ou nenhum para desligar.
    pub fn tick(&mut self, g: &Game, car: Entity) {
        if self.car != car {
            if self.car != NONE && g.exists(self.car) {
                if self.sized {
                    g.on(id::NITRO_SIZE, self.car, &[0]);
                }
                if self.fitted && fitted(g, self.car, BOOST) == Some(NITRO as u32) {
                    g.on(id::PART_REMOVE, self.car, &[NITRO]);
                }
            }
            *self = Self { car, ..Self::default() };
        }
        if car == NONE {
            return;
        }
        if !g.is(id::HAS_NITRO, car) {
            if !self.fitted && fitted(g, car, BOOST).is_none() {
                g.on(id::PART_FIT, car, &[NITRO, 0]);
                self.fitted = true;
                return;
            }
            self.checks += 1;
            if !self.sized && (!self.fitted || self.checks > 4) {
                g.on(id::NITRO_SIZE, car, &[crate::game::f(100.0)]);
                self.sized = true;
            }
        }
        g.on(id::NITRO_LEVEL, car, &[crate::game::f(1.0)]);
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
