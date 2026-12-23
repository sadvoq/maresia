//! O que serve em cada arma, e as páginas do menu que dependem da arma na mão. Nada aqui chama o
//! jogo: `bancada.rs` mede a arma e entrega um [`Look`]. Os dados vêm do catálogo do Kerosene (MIT).

use std::sync::LazyLock;

use crate::menu::{Command, Item, Kind, Page};

pub struct Part {
    pub item: u32,
    handling: i32,
    accuracy: i32,
    range: i32,
    /// Já vem na arma.
    pub stock: bool,
    /// O que ela precisa que outra peça ofereça, e o que ela oferece.
    pub needs: u16,
    pub gives: u16,
    pub name: &'static str,
    english: &'static str,
}

pub struct Finish {
    item: u32,
    rgb: Option<[u8; 3]>,
    name: &'static str,
    english: &'static str,
}

pub struct Slot {
    pub id: u32,
    kind: u8,
    palette: Option<usize>,
    pub parts: Vec<Part>,
}

pub struct Gun {
    pub weapon: u32,
    /// Encaixe da própria arma, com a base que segura todas as peças.
    pub base_slot: u32,
    pub base: u32,
    pub slots: Vec<Slot>,
}

struct Catalog {
    guns: Vec<Gun>,
    palettes: Vec<Vec<Finish>>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let mut c = Catalog { guns: Vec::new(), palettes: Vec::new() };
    let hex = |s: &str| u32::from_str_radix(s, 16).unwrap_or(0);
    let int = |s: &str| s.parse::<i32>().unwrap_or(0);
    for line in include_str!("../data/arma_pecas.txt").lines() {
        let Some((kind, rest)) = line.split_at_checked(1) else { continue };
        let w: Vec<&'static str> = rest.split('|').collect();
        match (kind, w.as_slice()) {
            ("L", _) => c.palettes.push(Vec::new()),
            ("F", [item, rgb, name, more @ ..]) => {
                let rgb = (!rgb.is_empty()).then(|| hex(rgb).to_be_bytes()).map(|[_, r, g, b]| [r, g, b]);
                let english = more.first().copied().unwrap_or(name);
                if let Some(p) = c.palettes.last_mut() {
                    p.push(Finish { item: hex(item), rgb, name, english });
                }
            }
            ("W", [weapon, base_slot, base]) => c.guns.push(Gun {
                weapon: hex(weapon),
                base_slot: hex(base_slot),
                base: hex(base),
                slots: Vec::new(),
            }),
            ("S", [id, kind, palette]) => {
                if let Some(g) = c.guns.last_mut() {
                    let palette = usize::try_from(int(palette)).ok();
                    g.slots.push(Slot { id: hex(id), kind: int(kind) as u8, palette, parts: Vec::new() });
                }
            }
            ("P", [item, handling, accuracy, range, stock, needs, gives, name, more @ ..]) => {
                if let Some(s) = c.guns.last_mut().and_then(|g| g.slots.last_mut()) {
                    s.parts.push(Part {
                        item: hex(item),
                        handling: int(handling),
                        accuracy: int(accuracy),
                        range: int(range),
                        stock: *stock == "1",
                        needs: int(needs) as u16,
                        gives: int(gives) as u16,
                        name,
                        english: more.first().copied().unwrap_or(name),
                    });
                }
            }
            _ => {}
        }
    }
    c
});

/// Os tipos de encaixe, pelo número do catálogo: nome e tradução.
const KINDS: &[(u8, &str, &str)] = &[
    (8, "Mira", "Optic"),
    (7, "Boca do cano", "Muzzle"),
    (6, "Pente", "Magazine"),
    (0, "Cano", "Barrel"),
    (5, "Lanterna e laser", "Light and laser"),
    (1, "Empunhadura da frente", "Foregrip"),
    (9, "Coronha", "Stock"),
    (4, "Mira de ferro", "Iron sights"),
    (3, "Guarda-mão", "Handguard"),
    (2, "Empunhadura", "Grip"),
    (34, "Cabo de pistola", "Pistol grip"),
    (26, "Gatilho", "Trigger"),
    (31, "Ferrolho", "Slide"),
    (29, "Armação", "Frame"),
    (32, "Corpo", "Receiver"),
    (33, "Telha", "Forend"),
    (30, "Boca do pente", "Magwell"),
    (25, "Cabo", "Handle"),
    (35, "Porta-cartuchos", "Shell Holder"),
    (36, "Gravação", "Engraving"),
    (37, "Madeira ou polímero", "Wood or polymer"),
    (10, "Camuflagem", "Camo"),
    (20, "Cor principal", "Main color"),
    (19, "Acabamento principal", "Main finish"),
    (22, "Cor das outras peças", "Other parts color"),
    (21, "Acabamento das outras peças", "Other parts finish"),
    (14, "Cor dos detalhes", "Details color"),
    (13, "Acabamento dos detalhes", "Details finish"),
    (16, "Cor do metal", "Metal color"),
    (15, "Acabamento do metal", "Metal finish"),
    (18, "Cor do polímero", "Polymer color"),
    (17, "Acabamento do polímero", "Polymer finish"),
    (28, "Cor do polímero 2", "Polymer color 2"),
    (27, "Acabamento do polímero 2", "Polymer finish 2"),
    (23, "Cor da madeira", "Wood stain"),
];

const FINISH_KINDS: [u8; 14] = [10, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 27, 28];
const MAGAZINE: u8 = 6;

/// Nomes de peças e cores com a tradução.
pub fn words() -> impl Iterator<Item = (&'static str, &'static str)> {
    let parts = CATALOG.guns.iter().flat_map(|g| &g.slots).flat_map(|s| &s.parts).map(|p| (p.name, p.english));
    let colours = CATALOG.palettes.iter().flatten().map(|f| (f.name, f.english));
    parts.chain(colours).chain(KINDS.iter().map(|k| (k.1, k.2)))
}

pub fn gun(weapon: u32) -> Option<&'static Gun> {
    CATALOG.guns.iter().find(|g| g.weapon == weapon)
}

pub fn kind_name(kind: u8) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("Peça", |k| k.1)
}

/// A arma na mão, como o motor a viu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Reading,
    Unarmed,
    /// A arma não tem peças para trocar.
    Plain,
    /// O jogo não deixou ler as peças; o motivo.
    Closed(&'static str),
    Ready {
        weapon: u32,
        /// Encaixe e o que está posto nele.
        fitted: Vec<(u32, u32)>,
        /// Encaixe e o que está guardado nele, posto ou não.
        stored: Vec<(u32, u32)>,
    },
}

impl Look {
    pub fn weapon(&self) -> u32 {
        if let Self::Ready { weapon, .. } = self { *weapon } else { 0 }
    }
    pub fn has(&self, slot: u32, item: u32) -> bool {
        matches!(self, Self::Ready { fitted, .. } if fitted.contains(&(slot, item)))
    }
    pub fn on(&self, slot: u32) -> Option<u32> {
        let Self::Ready { fitted, .. } = self else { return None };
        fitted.iter().find(|f| f.0 == slot).map(|f| f.1)
    }
    fn stored(&self, slot: u32) -> Option<u32> {
        let Self::Ready { stored, .. } = self else { return None };
        stored.iter().find(|f| f.0 == slot).map(|f| f.1)
    }
}

impl Slot {
    pub fn is_finish(&self) -> bool {
        FINISH_KINDS.contains(&self.kind)
    }
    fn finishes(&self) -> &'static [Finish] {
        self.palette.and_then(|p| CATALOG.palettes.get(p)).map_or(&[], Vec::as_slice)
    }
    pub fn takes(&self, item: u32) -> bool {
        self.name_of(item).is_some()
    }
    /// Pode ficar vazio: nenhuma peça é de fábrica.
    pub fn optional(&self) -> bool {
        self.parts.iter().all(|p| !p.stock)
    }
    fn name_of(&self, item: u32) -> Option<&'static str> {
        let part = self.parts.iter().find(|p| p.item == item).map(|p| p.name);
        part.or_else(|| self.finishes().iter().find(|f| f.item == item).map(|f| f.name))
    }
}

impl Part {
    /// Quantos tiros cabem, quando é um pente.
    fn rounds(&self) -> i32 {
        self.name.split_once(" tiros").and_then(|(n, _)| n.parse().ok()).unwrap_or(0)
    }
    fn score(&self, kind: u8) -> i32 {
        let stats = self.handling + self.accuracy + self.range;
        if kind == MAGAZINE { self.rounds() * 100 + stats } else { stats }
    }
}

impl Gun {
    pub fn slot(&self, id: u32) -> Option<&Slot> {
        self.slots.iter().find(|s| s.id == id)
    }

    pub fn part(&self, item: u32) -> Option<&Part> {
        self.slots.iter().flat_map(|s| &s.parts).find(|p| p.item == item)
    }

    /// A peça que oferece o que falta, com o encaixe dela.
    pub fn giver(&self, bit: u16) -> Option<(u32, u32)> {
        let parts = self.slots.iter().flat_map(|s| s.parts.iter().map(move |p| (s.id, p)));
        parts.filter(|(_, p)| p.gives & bit != 0).map(|(s, p)| (s, p.item)).next()
    }

    pub fn gives(&self, look: &Look, bit: u16) -> bool {
        let Look::Ready { fitted, .. } = look else { return false };
        fitted.iter().filter_map(|f| self.part(f.1)).any(|p| p.gives & bit != 0)
    }

    pub fn silencer(&self) -> Option<(u32, u32)> {
        let slot = self.slots.iter().find(|s| s.kind == 7)?;
        let quiet = slot.parts.iter().filter(|p| p.english.contains("Suppressor"));
        quiet.max_by_key(|p| p.score(slot.kind)).map(|p| (slot.id, p.item))
    }

    /// A melhor soma de controle, precisão e alcance em cada encaixe; no pente, mais tiros.
    pub fn best(&self, look: &Look) -> Vec<(u32, u32)> {
        let mut plan: Vec<(u32, &Part)> = Vec::new();
        for s in self.slots.iter().filter(|s| !s.is_finish()) {
            let now = look.on(s.id);
            let current = s.parts.iter().find(|p| Some(p.item) == now).or_else(|| s.parts.iter().find(|p| p.stock));
            let base = current.map_or(0, |p| p.score(s.kind));
            // Empate fica com o que já está lá.
            let better = s.parts.iter().filter(|p| p.score(s.kind) > base).max_by_key(|p| p.score(s.kind));
            if let Some(p) = better.or(current) {
                plan.push((s.id, p));
            }
        }
        for i in 0..plan.len() {
            let needs = plan[i].1.needs;
            for bit in (0..16).map(|b| 1u16 << b).filter(|b| needs & b != 0) {
                if plan.iter().any(|p| p.1.gives & bit != 0) {
                    continue;
                }
                let Some((slot, item)) = self.giver(bit) else { continue };
                let Some(part) = self.part(item) else { continue };
                match plan.iter().position(|p| p.0 == slot) {
                    Some(at) => plan[at].1 = part,
                    None => plan.push((slot, part)),
                }
            }
        }
        // Primeiro quem oferece, depois quem precisa.
        plan.sort_by_key(|p| p.1.needs != 0);
        plan.retain(|p| !look.has(p.0, p.1.item));
        plan.into_iter().map(|(s, p)| (s, p.item)).collect()
    }

    /// Como veio de fábrica: a peça de cada encaixe, ou 0 para tirar o que está nele.
    pub fn stock(&self, look: &Look) -> Vec<(u32, u32)> {
        let slots = self.slots.iter().filter_map(|s| {
            let want = s.parts.iter().find(|p| p.stock).map_or(0, |p| p.item);
            let now = look.on(s.id).unwrap_or(0);
            (now != 0 && now != want).then_some((s.id, want))
        });
        let mut plan: Vec<_> = slots.collect();
        // Tira antes o que depende das outras.
        plan.sort_by_key(|p| p.1 != 0);
        plan
    }
}

const fn row(label: &'static str, help: &'static str, c: Command) -> Item {
    Item { label, help, kind: Kind::Run(c) }
}

const SAVED: &str = "Só com Jason ou Lucia. Pode ficar no save.";
const ONE_COLOUR: &str = "Este lugar já tem um: o jogo não deixa trocar, só tirar e pôr de volta.";

/// Fora do jogo, ou antes de medir: o que sempre dá para pedir.
pub fn bench_basics() -> Vec<Item> {
    vec![
        row("Montar a melhor versão", "A melhor peça em cada lugar da arma na sua mão. Pode ficar no save.", Command::BestGun),
        row("Voltar ao original", "As peças de fábrica. A arma não perde as outras. Pode ficar no save.", Command::StockGun),
    ]
}

/// As páginas que mudam com a arma; as outras respondem nada.
pub fn page(page: Page, look: &Look) -> Option<Vec<Item>> {
    let say = |label, help| Some(vec![row(label, help, Command::LookGun)]);
    if !matches!(page, Page::GunBench | Page::GunFinishes | Page::GunSlot(..)) {
        return None;
    }
    let gun = match look {
        Look::Reading => return say("Olhando a arma...", "Um instante."),
        Look::Unarmed => return say("Nenhuma arma na mão", "Pegue uma arma e as peças aparecem aqui."),
        Look::Plain => return say("Esta arma não muda", "Ela não tem peças para trocar."),
        Look::Closed(why) => return say("Não dá para mexer agora", why),
        Look::Ready { weapon, .. } => gun(*weapon)?,
    };
    let link = |s: &Slot| Item { label: kind_name(s.kind), help: SAVED, kind: Kind::Link(Page::GunSlot(s.kind, s.id)) };
    let sorted = |finish: bool| {
        let mut slots: Vec<&Slot> = gun.slots.iter().filter(|s| s.is_finish() == finish).collect();
        slots.sort_by_key(|s| KINDS.iter().position(|k| k.0 == s.kind));
        slots
    };
    let mut items = Vec::new();
    match page {
        Page::GunBench => {
            items.extend(bench_basics());
            if let Some((slot, item)) = gun.silencer() {
                items.push(row("Silenciador", "Um toque põe, outro tira. Escolha o modelo em Boca do cano.", Command::GunPart(slot, item)));
            }
            if gun.slots.iter().any(Slot::is_finish) {
                items.push(Item { label: "Cores e camuflagem", help: "Cada lugar da arma aceita uma vez.", kind: Kind::Link(Page::GunFinishes) });
            }
            items.extend(sorted(false).into_iter().map(link));
        }
        Page::GunFinishes => items.extend(sorted(true).into_iter().map(link)),
        Page::GunSlot(_, id) => {
            let slot = gun.slot(id)?;
            let kept = look.stored(id).filter(|_| slot.is_finish());
            if let Some(item) = kept {
                items.push(row(slot.name_of(item).unwrap_or("Acabamento de agora"), ONE_COLOUR, Command::GunPart(id, item)));
                return Some(items);
            }
            let help = if slot.is_finish() { "Escolha bem: depois de posto, o jogo não troca." } else { part_help(slot) };
            items.extend(slot.parts.iter().map(|p| row(p.name, help, Command::GunPart(id, p.item))));
            items.extend(slot.finishes().iter().map(|f| row(f.name, help, Command::GunPart(id, f.item))));
        }
        _ => {}
    }
    (!items.is_empty()).then_some(items)
}

fn part_help(slot: &Slot) -> &'static str {
    if slot.optional() { "Um toque põe, outro tira. Pode ficar no save." } else { "Troca na hora. Pode ficar no save." }
}

/// O nome do que está posto num encaixe.
pub fn fitted_name(look: &Look, slot: u32) -> Option<&'static str> {
    gun(look.weapon())?.slot(slot)?.name_of(look.on(slot)?)
}

pub fn swatch(look: &Look, slot: u32, item: u32) -> Option<[u8; 3]> {
    let slot = gun(look.weapon())?.slot(slot)?;
    slot.finishes().iter().find(|f| f.item == item)?.rgb
}

pub fn name(weapon: u32, slot: u32, item: u32) -> &'static str {
    gun(weapon).and_then(|g| g.slot(slot)).and_then(|s| s.name_of(item)).unwrap_or("Peça")
}
