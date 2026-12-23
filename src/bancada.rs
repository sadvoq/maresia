//! Lê e troca as peças da arma na mão. As armas do Jason e da Lucia são itens do inventário, e as
//! peças são itens pendurados nelas. O caminho é o de `weaponmods.cpp` e `inventory.cpp` do Kerosene
//! (MIT), conferido no jogo por ele; aqui cada espera vira alguns quadros.

use std::collections::VecDeque;

use crate::arma::{self, Look};
use crate::game::{Entity, Game, NONE, Out, id};

pub const UNARMED: u32 = 0x5595_784F;
pub const CHARACTER: u32 = 0x4F31_C2D3;
pub const WARDROBE: u32 = 0x350B_CC77;
pub const WARDROBE_SLOT: u32 = 0x3DAB_BFA7;
pub const LOCKER: u32 = 0x7A2B_BA25;
/// Onde o armário guarda as armas que o personagem carrega.
pub const CARRIED: [u32; 3] = [0x7A78_C04D, 0xB0D7_7466, 0x1D27_57A5];
const LUCIA: u32 = 0xD058_819F;
/// O item do corpo, que diz de quem é o guarda-roupa.
pub const BODIES: [u32; 2] = [0x28B9_713F, 0xF318_83A7];
/// Quantas roupas olhar por quadro até saber de quem é o guarda-roupa.
const SCAN: u32 = 150;
const EVERY: u32 = 30;
const BOOK_TIME: f32 = 2.0;
const FIT_TIME: f32 = 0.5;

/// O registro de um item, como o jogo o escreve.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Record([u8; 128]);

impl Record {
    fn word(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
    }
    fn pair(&self, at: usize) -> Entity {
        let half = |i| u64::from(self.word(i)) | u64::from(self.word(i + 4)) << 32;
        [half(at), half(at + 8)]
    }
    fn guid(&self) -> Entity {
        self.pair(0)
    }
    fn item(&self) -> u32 {
        self.word(0x10)
    }
    fn parent(&self) -> Entity {
        self.pair(0x14)
    }
    fn slot(&self) -> u32 {
        self.word(0x24)
    }
    fn worn(&self) -> bool {
        self.0[0x28] != 0
    }
    fn kids(&self) -> u32 {
        self.word(0x38).min(8192)
    }
}

fn boxed(guid: Entity) -> Out {
    let mut out = Out::new();
    out.0[..2].copy_from_slice(&guid);
    out
}

fn record(g: &Game, inv: u32, guid: Entity) -> Option<Record> {
    let (mut at, mut r) = (boxed(guid), Record([0; 128]));
    g.yes(id::ITEM_RECORD, &[u64::from(inv), at.ptr(), r.0.as_mut_ptr() as u64, 0]).then_some(r)
}

fn child(g: &Game, inv: u32, guid: Entity, i: u32) -> Option<Record> {
    let (mut at, mut r) = (boxed(guid), Record([0; 128]));
    g.yes(id::ITEM_CHILD, &[u64::from(inv), at.ptr(), u64::from(i), r.0.as_mut_ptr() as u64]).then_some(r)
}

fn children(g: &Game, inv: u32, guid: Entity, most: u32) -> Vec<Record> {
    let kids = record(g, inv, guid).map_or(0, |r| r.kids()).min(most);
    (0..kids).filter_map(|i| child(g, inv, guid, i)).collect()
}

fn equip(g: &Game, inv: u32, guid: Entity, on: bool, slot: u32) {
    let mut at = boxed(guid);
    g.run(id::ITEM_EQUIP, &[u64::from(inv), at.ptr(), u64::from(on), u64::from(slot)]);
}

pub fn in_hand(g: &Game, me: Entity) -> u32 {
    let mut out = Out::new();
    g.on(id::WEAPON_IN_HAND, me, &[out.ptr(), 0, 0]);
    out.0[0] as u32
}

pub fn hold(g: &Game, me: Entity, weapon: u32) {
    g.on(id::HOLD_WEAPON, me, &[u64::from(weapon), 1, 0, 0, 0, 0]);
}

#[derive(Clone, Copy)]
struct Owner {
    ped: Entity,
    inv: u32,
    locker: Entity,
}

/// A procura do armário: um guarda-roupa por vez, um pouco por quadro.
struct Search {
    ped: Entity,
    inv: u32,
    who: u32,
    /// Personagem e guarda-roupa dele.
    left: VecDeque<(Entity, Entity)>,
    at: u32,
}

#[derive(Clone, Copy)]
struct Held {
    guid: Entity,
    parent: Entity,
    item: u32,
    slot: u32,
    worn: bool,
    depth: u8,
}

struct Copy {
    parts: Vec<Held>,
    worn: bool,
    weapon: u32,
    guid: Entity,
}

enum Step {
    Start,
    /// O pedido foi aceito: a peça aparece logo.
    Booked { owner: Entity, left: f32 },
    Fitted { guid: Entity, left: f32 },
}

struct Change {
    weapon: u32,
    slot: u32,
    item: u32,
    copy: usize,
    step: Step,
    /// A base da variante especial que deu lugar à comum: volta se a peça for recusada.
    swapped: Option<Entity>,
}

/// O que contar quando a fila acabar.
#[derive(Clone, Copy, PartialEq)]
enum Told {
    Part { weapon: u32, slot: u32, item: u32, on: bool },
    Build,
    Quiet,
}

#[derive(Default)]
pub struct Bench {
    pub look: Look,
    owner: Option<Owner>,
    search: Option<Search>,
    queue: VecDeque<(u32, u32, u32)>,
    now: Option<Change>,
    told: Option<Told>,
    done: u32,
    refused: u32,
    /// Arma guardada e pega de novo, para o jogo mostrar as peças.
    redraw: Option<(u32, u8)>,
    wanted: u32,
    since: u32,
    hand: u32,
}

const CLOSED: &str = "Só o Jason e a Lucia têm peças de arma.";

impl Bench {
    /// O menu está numa página da arma: mede por mais um instante.
    pub fn want(&mut self) {
        self.wanted = 10;
    }

    pub fn lost(&mut self) {
        *self = Self::default();
    }

    pub fn busy(&self) -> bool {
        self.now.is_some() || !self.queue.is_empty()
    }

    pub fn closed(&self) -> bool {
        matches!(self.look, Look::Closed(_))
    }

    /// Uma peça pedida pelo menu: põe, ou tira se já estiver lá e o encaixe puder ficar vazio.
    pub fn part(&mut self, g: &Game, me: Entity, slot: u32, item: u32) -> String {
        if self.busy() {
            return "Calma, ainda estou montando a arma".into();
        }
        let weapon = in_hand(g, me);
        let Some((gun, shelf)) = arma::gun(weapon).and_then(|n| Some((n, n.slot(slot)?))) else {
            return "Esta peça não serve na arma da sua mão".into();
        };
        if !shelf.takes(item) {
            return "Esta peça não serve na arma da sua mão".into();
        }
        let on = self.look.weapon() == weapon && self.look.has(slot, item);
        if on && !shelf.optional() {
            return "Esta peça já está na arma".into();
        }
        if !on && let Some(part) = gun.part(item) {
            for bit in (0..16).map(|b| 1u16 << b).filter(|b| part.needs & b != 0) {
                if !gun.gives(&self.look, bit) && let Some((slot, item)) = gun.giver(bit) {
                    self.queue.push_back((weapon, slot, item));
                }
            }
        }
        self.queue.push_back((weapon, slot, if on { 0 } else { item }));
        self.told = Some(Told::Part { weapon, slot, item, on: !on });
        "Mexendo na arma...".into()
    }

    pub fn build(&mut self, g: &Game, me: Entity, best: bool) -> String {
        if self.busy() {
            return "Calma, ainda estou montando a arma".into();
        }
        let weapon = in_hand(g, me);
        if weapon == 0 || weapon == UNARMED {
            return "Pegue uma arma primeiro".into();
        }
        let Some(gun) = arma::gun(weapon) else { return "Esta arma não tem peças para trocar".into() };
        if self.look.weapon() != weapon {
            // Atalho com o menu fechado: ainda não mediu.
            self.want();
            return "Olhando a arma... aperte de novo".into();
        }
        let plan = if best { gun.best(&self.look) } else { gun.stock(&self.look) };
        if plan.is_empty() {
            return if best { "Já é a melhor versão" } else { "A arma já está como veio" }.into();
        }
        self.queue.extend(plan.into_iter().map(|(s, i)| (weapon, s, i)));
        self.told = Some(Told::Build);
        "Montando a arma...".into()
    }

    /// Peças de um conjunto guardado, sem aviso: quem pediu já avisa.
    pub fn restore(&mut self, weapon: u32, parts: &[(u32, u32)]) {
        self.queue.extend(parts.iter().map(|&(s, i)| (weapon, s, i)));
        self.told.get_or_insert(Told::Quiet);
    }

    /// Quem vai guardar as armas agora: o que foi medido em outro personagem não vale.
    pub fn renew(&mut self, me: Entity) {
        self.want();
        if self.owner.is_some_and(|o| o.ped != me) {
            self.owner = None;
        }
        if self.owner.is_none() {
            self.look = Look::Reading;
        }
    }

    /// As armas carregadas com as peças postas em cada uma. Vazio até saber de quem é o armário.
    pub fn carried(&self, g: &Game) -> Vec<(u32, Vec<(u32, u32)>)> {
        let Some(o) = self.owner else { return Vec::new() };
        let mut all: Vec<(u32, Vec<(u32, u32)>)> = Vec::new();
        for c in copies(g, o, 0) {
            if all.iter().all(|a| a.0 != c.weapon) {
                let on = c.parts.iter().filter(|p| p.worn && p.depth > 0).map(|p| (p.slot, p.item));
                all.push((c.weapon, on.collect()));
            }
        }
        all
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32) -> Option<String> {
        if let Some((weapon, left)) = self.redraw {
            self.redraw = (left > 0).then(|| (weapon, left - 1));
            if left == 0 {
                hold(g, me, weapon);
            }
        }
        self.wanted = self.wanted.saturating_sub(1);
        if self.wanted == 0 && !self.busy() {
            return None;
        }
        if self.owner.is_some_and(|o| o.ped != me) {
            // Trocou de personagem.
            (self.owner, self.search, self.now) = (None, None, None);
            self.queue.clear();
            (self.told, self.done, self.refused) = (None, 0, 0);
            self.look = Look::Reading;
        }
        let Some(owner) = self.owner else {
            match self.find(g, me) {
                Ok(()) => return None,
                Err(why) => {
                    self.look = Look::Closed(why);
                    self.queue.clear();
                    self.now = None;
                    return self.told.take().filter(|t| *t != Told::Quiet).map(|_| why.into());
                }
            }
        };
        if self.busy() {
            return self.work(g, me, owner, dt);
        }
        let hand = in_hand(g, me);
        self.since += 1;
        if hand != self.hand || self.since >= EVERY {
            (self.hand, self.since) = (hand, 0);
            self.measure(g, owner, hand);
        }
        None
    }

    fn measure(&mut self, g: &Game, owner: Owner, hand: u32) {
        self.look = if hand == 0 || hand == UNARMED {
            Look::Unarmed
        } else if arma::gun(hand).is_none() {
            Look::Plain
        } else if let Some(c) = copies(g, owner, hand).into_iter().max_by_key(|c| c.worn) {
            let parts = || c.parts.iter().filter(|p| p.depth > 0);
            Look::Ready {
                weapon: hand,
                fitted: parts().filter(|p| p.worn).map(|p| (p.slot, p.item)).collect(),
                stored: parts().map(|p| (p.slot, p.item)).collect(),
            }
        } else {
            Look::Closed("Esta arma não está no inventário do personagem.")
        };
    }

    /// Acha o armário do personagem de agora.
    fn find(&mut self, g: &Game, me: Entity) -> Result<(), &'static str> {
        if self.search.as_ref().is_none_or(|s| s.ped != me) {
            let number = |native| g.0.call(native, &me).map_or(0, |r| r[0] as u32);
            let (inv, who) = (number(id::INVENTORY_OF), number(id::STORY_WHO));
            if inv == 0 || inv == u32::MAX {
                return Err(CLOSED);
            }
            let (mut top, mut at) = (Out::new(), Out::new());
            let ask = [u64::from(inv), top.ptr(), u64::from(WARDROBE), u64::from(WARDROBE_SLOT), at.ptr()];
            if !g.yes(id::ITEM_FIND, &ask) {
                return Err(CLOSED);
            }
            let mut root = [at.0[0], at.0[1]];
            for _ in 0..16 {
                match record(g, inv, root).map(|r| r.parent()) {
                    Some(up) if up != NONE => root = up,
                    _ => break,
                }
            }
            let mut left = VecDeque::new();
            for c in children(g, inv, root, 256).iter().filter(|c| c.item() == CHARACTER) {
                let all = children(g, inv, c.guid(), 256);
                left.extend(all.iter().filter(|w| w.item() == WARDROBE).map(|w| (c.guid(), w.guid())));
            }
            self.search = Some(Search { ped: me, inv, who, left, at: 0 });
        }
        let Some(s) = self.search.as_mut() else { return Err(CLOSED) };
        let Some(&(character, wardrobe)) = s.left.front() else {
            self.search = None;
            return Err(CLOSED);
        };
        let want = BODIES[usize::from(s.who == LUCIA)];
        let kids = record(g, s.inv, wardrobe).map_or(0, |r| r.kids());
        let end = (s.at + SCAN).min(kids);
        let body = (s.at..end).filter_map(|i| child(g, s.inv, wardrobe, i)).map(|r| r.item()).find(|i| BODIES.contains(i));
        s.at = end;
        if body == Some(want) {
            let (ped, inv) = (s.ped, s.inv);
            self.search = None;
            let all = children(g, inv, character, 512);
            let Some(locker) = all.iter().find(|r| r.item() == LOCKER) else { return Err(CLOSED) };
            self.owner = Some(Owner { ped, inv, locker: locker.guid() });
            self.since = EVERY;
        } else if body.is_some() || end >= kids {
            s.left.pop_front();
            s.at = 0;
        }
        Ok(())
    }

    fn work(&mut self, g: &Game, me: Entity, o: Owner, dt: f32) -> Option<String> {
        if self.now.is_none() {
            let (weapon, slot, item) = self.queue.pop_front()?;
            self.now = Some(Change { weapon, slot, item, copy: 0, step: Step::Start, swapped: None });
        }
        let change = self.now.as_mut()?;
        let weapon = change.weapon;
        // Todas as cópias carregadas mudam: o jogo não diz qual delas está na mão.
        let guns = copies(g, o, weapon);
        let ok = match guns.get(change.copy) {
            None => Some(change.copy > 0),
            Some(gun) => change.tick(g, o, gun, dt),
        };
        match ok {
            None => return None,
            Some(true) if change.copy + 1 < guns.len() => {
                change.copy += 1;
                (change.step, change.swapped) = (Step::Start, None);
                return None;
            }
            Some(true) => self.done += 1,
            Some(false) => {
                if let Some(gun) = guns.get(change.copy) {
                    change.undo(g, o, gun);
                }
                self.refused += 1;
            }
        }
        self.now = None;
        if !self.queue.is_empty() {
            return None;
        }
        let (done, refused) = (std::mem::take(&mut self.done), std::mem::take(&mut self.refused));
        let hand = in_hand(g, me);
        if done > 0 && arma::gun(hand).is_some() {
            hold(g, me, UNARMED);
            self.redraw = Some((hand, 2));
        }
        // Mede já: a página aberta mostra o resultado.
        self.hand = hand;
        self.measure(g, o, hand);
        self.told.take().and_then(|t| match t {
            Told::Quiet => None,
            Told::Part { .. } if refused > 0 => Some("O jogo não aceitou esta peça".into()),
            Told::Part { weapon, slot, item, on } => {
                let name = arma::name(weapon, slot, item);
                Some(if on { format!("{name}: na arma") } else { format!("{name}: fora da arma") })
            }
            Told::Build if done == 0 => Some("O jogo não aceitou estas peças".into()),
            Told::Build if refused > 0 => Some(format!("Arma montada, mas o jogo recusou {refused}")),
            Told::Build => Some(format!("Arma montada: {done} trocas")),
        })
    }
}

/// As cópias carregadas de uma arma (0: de todas) e tudo que está pendurado na base delas.
fn copies(g: &Game, o: Owner, weapon: u32) -> Vec<Copy> {
    let guns = children(g, o.inv, o.locker, 256);
    let mine = guns.into_iter().filter(|r| CARRIED.contains(&r.slot()) && (weapon == 0 || r.item() == weapon));
    mine.take(16)
        .map(|r| {
            let base = arma::gun(r.item()).map_or(0, |n| n.base_slot);
            let mut parts: Vec<Held> = Vec::new();
            let mut left = vec![(r.guid(), 0u8)];
            while let Some((parent, depth)) = left.pop() {
                for k in children(g, o.inv, parent, 128) {
                    if parts.len() >= 256 || (depth == 0 && base != 0 && k.slot() != base) {
                        continue;
                    }
                    parts.push(Held { guid: k.guid(), parent, item: k.item(), slot: k.slot(), worn: k.worn(), depth });
                    if depth < 2 && k.kids() > 0 {
                        left.push((k.guid(), depth + 1));
                    }
                }
            }
            Copy { parts, worn: r.worn(), weapon: r.item(), guid: r.guid() }
        })
        .collect()
}

impl Change {
    /// Recusada mesmo na base comum: a variante especial volta, senão a arma perderia a cara dela.
    fn undo(&mut self, g: &Game, o: Owner, gun: &Copy) {
        let Some(special) = self.swapped.take() else { return };
        let slot = arma::gun(self.weapon).map_or(0, |n| n.base_slot);
        equip(g, o.inv, special, true, slot);
        for p in gun.parts.iter().filter(|p| p.depth == 0 && p.worn && p.guid != special) {
            equip(g, o.inv, p.guid, false, 0);
        }
    }

    /// Nada enquanto espera; depois, se deu certo nesta cópia.
    fn tick(&mut self, g: &Game, o: Owner, gun: &Copy, dt: f32) -> Option<bool> {
        // Conjunto guardado com peças de uma arma fora do catálogo: esperar travaria a fila.
        let Some(info) = arma::gun(self.weapon) else { return Some(false) };
        let here = |p: &&Held| p.slot == self.slot && p.depth > 0;
        match &mut self.step {
            Step::Start => {
                if self.item == 0 {
                    for p in gun.parts.iter().filter(here).filter(|p| p.worn) {
                        equip(g, o.inv, p.guid, false, 0);
                    }
                    return Some(true);
                }
                if gun.parts.iter().filter(here).any(|p| p.worn && p.item == self.item) {
                    return Some(true);
                }
                let homes = g.0.part_homes(self.item, self.slot);
                let offered = homes.iter().filter(|h| gun.parts.iter().any(|p| p.guid == h.0)).max_by_key(|h| h.1);
                let bases = || gun.parts.iter().filter(|p| p.depth == 0);
                let stock = bases().find(|p| p.item == info.base).map(|p| p.guid);
                let guess = stock.or_else(|| bases().find(|p| p.worn).or_else(|| bases().next()).map(|p| p.guid));
                let owner = offered.map(|h| h.0).or(guess).unwrap_or(gun.guid);
                if let Some(p) = gun.parts.iter().find(|p| p.parent == owner && p.slot == self.slot && p.item == self.item) {
                    equip(g, o.inv, p.guid, true, self.slot);
                    self.step = Step::Fitted { guid: p.guid, left: FIT_TIME };
                    return None;
                }
                let finish = info.slot(self.slot).is_some_and(arma::Slot::is_finish);
                if finish && gun.parts.iter().any(|p| p.slot == self.slot && p.parent == owner) {
                    return Some(false);
                }
                if g.0.book_part(o.inv, self.item, self.slot, owner) {
                    self.step = Step::Booked { owner, left: BOOK_TIME };
                    return None;
                }
                // Uma variante especial não aceita peças: a base comum volta e tenta de novo.
                let special = bases().find(|p| p.worn && Some(p.guid) != stock);
                if let (None, Some(stock), Some(special)) = (self.swapped, stock, special) {
                    equip(g, o.inv, stock, true, info.base_slot);
                    equip(g, o.inv, special.guid, false, 0);
                    self.swapped = Some(special.guid);
                    return None;
                }
                Some(false)
            }
            Step::Booked { owner, left } => {
                let found = gun.parts.iter().find(|p| p.parent == *owner && p.slot == self.slot && p.item == self.item);
                if let Some(p) = found {
                    equip(g, o.inv, p.guid, true, self.slot);
                    self.step = Step::Fitted { guid: p.guid, left: FIT_TIME };
                    return None;
                }
                *left -= dt;
                (*left <= 0.0).then_some(false)
            }
            Step::Fitted { guid, left } => {
                let guid = *guid;
                if gun.parts.iter().any(|p| p.guid == guid && p.worn) {
                    for p in gun.parts.iter().filter(here).filter(|p| p.worn && p.guid != guid) {
                        equip(g, o.inv, p.guid, false, 0);
                    }
                    return Some(true);
                }
                *left -= dt;
                (*left <= 0.0).then_some(false)
            }
        }
    }
}
