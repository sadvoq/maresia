//! Tira o rastreador dos veículos criados. No GTA VI ele é uma peça, e muitas versões de fábrica já
//! vêm com ela. O caminho (achar, tirar, olhar de novo, trocar de versão) é o de `trackers.cpp` do
//! Kerosene (MIT).

use crate::game::{Entity, Game, NONE, Out, distance, id};
use crate::paint::fitted;
use crate::presets_limpos::CLEAN;
use crate::versoes::BODYLESS;

pub const SLOT: u32 = 0x8C57_0222;
/// Básico, integrado, avançado, militar e um quinto sem nome conhecido.
pub const ITEMS: [u32; 5] = [0x8BC8_BE8D, 0x3A40_2C7E, 0xBCD8_A25F, 0x6CFD_DD3E, 0x2147_F71C];
/// Segundos entre uma olhada e a outra: o jogo pode pôr a peça de volta um pouco depois.
const LOOKS: [f32; 5] = [0.1, 0.3, 1.2, 3.5, 5.0];
/// Quanto tempo procurar o veículo que o jogo acabou de criar.
const SEARCH: f32 = 5.0;

struct Fresh {
    key: u64,
    at: [f32; 3],
    before: Vec<Entity>,
    left: f32,
    made: bool,
}

struct Job {
    car: Entity,
    look: usize,
    wait: f32,
    /// Pedido pelo menu: responde ao jogador e nunca troca a versão do carro dele.
    asked: bool,
    seen: bool,
    /// A versão foi escolhida: trocar por outra só se nada mais tirar o rastreador.
    keep: bool,
}

#[derive(Default)]
pub struct Trackers {
    fresh: Option<Fresh>,
    jobs: Vec<Job>,
    /// O próximo veículo criado tem uma versão escolhida.
    pub keep: bool,
    /// O veículo criado, assim que aparece.
    pub born: Option<Entity>,
}

/// A peça no veículo agora, se houver uma.
pub fn tracker(g: &Game, car: Entity) -> Option<u32> {
    fitted(g, car, SLOT).or_else(|| g.hashes(id::PARTS_ON, car).into_iter().find(|i| ITEMS.contains(i)))
}

fn remove(g: &Game, car: Entity, seen: Option<u32>) {
    for item in seen.into_iter().filter(|i| !ITEMS.contains(i)).chain(ITEMS).chain([SLOT]) {
        g.on(id::PART_REMOVE, car, &[u64::from(item)]);
    }
}

impl Trackers {
    /// Antes de pedir o veículo: guarda quem já estava em volta.
    pub fn expect(&mut self, g: &Game, me: Entity, key: u64, at: [f32; 3]) {
        let mut before: Vec<_> = g.around(me, 200.0).into_iter().map(|n| n.0).collect();
        before.push(g.vehicle(me));
        self.fresh = Some(Fresh { key, at, before, left: SEARCH, made: false });
    }

    /// A resposta do PengVIn ao pedido.
    pub fn made(&mut self, ok: bool) {
        match &mut self.fresh {
            Some(f) if ok => f.made = true,
            _ => self.fresh = None,
        }
    }

    pub fn ask(&mut self, g: &Game, car: Entity) -> Option<String> {
        let seen = tracker(g, car);
        remove(g, car, seen);
        self.watch(car, true, seen.is_some(), true);
        seen.is_none().then(|| "Este veículo está sem rastreador".into())
    }

    pub fn lost(&mut self) {
        *self = Self::default();
    }

    /// O veículo mudou de versão: ela pode ter trazido um rastreador.
    pub fn follow(&mut self, car: Entity) {
        self.watch(car, false, false, true);
    }

    fn watch(&mut self, car: Entity, asked: bool, seen: bool, keep: bool) {
        self.jobs.retain(|j| j.car != car);
        self.jobs.push(Job { car, look: 0, wait: LOOKS[0], asked, seen, keep });
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32) -> Vec<String> {
        if let Some(f) = self.fresh.as_mut().filter(|f| f.made) {
            f.left -= dt;
            let over = f.left <= 0.0;
            // Você pode já ter entrado nele, e `around` não conta o seu veículo.
            let mine = Some(g.vehicle(me)).filter(|c| *c != NONE).and_then(|c| Some((c, g.coords(c)?)));
            let near = g.around(me, 200.0).into_iter().map(|n| (n.0, n.1)).chain(mine);
            let found = near
                .filter(|(e, _)| !f.before.contains(e) && g.is(id::IS_VEHICLE, *e))
                .map(|(e, at)| (e, distance(at, f.at), g.0.call(id::MODEL, &e).is_some_and(|m| m[0] == f.key)))
                .filter(|(_, far, same)| *same || *far < 4.0)
                .min_by(|a, b| b.2.cmp(&a.2).then(a.1.total_cmp(&b.1)));
            if let Some((car, _, same)) = found {
                self.fresh = None;
                self.watch(car, false, false, self.keep);
                // Um carro da rua que só passou perto não é o criado: ninguém entra nele nem o muda.
                self.born = same.then_some(car);
            } else if over {
                self.fresh = None;
                g.0.log("rastreador: não achei o veículo criado");
            }
        }
        let mut notes = Vec::new();
        self.jobs.retain_mut(|j| {
            j.wait -= dt;
            if j.wait > 0.0 {
                return true;
            }
            if !g.exists(j.car) {
                return false;
            }
            let now = tracker(g, j.car);
            if j.asked && j.seen && now.is_none() {
                notes.push("Rastreador tirado".into());
                j.seen = false;
            }
            j.seen |= now.is_some();
            if j.look < 2 || now.is_some() {
                remove(g, j.car, now);
            }
            if j.look == if j.keep { 3 } else { 2 } && now.is_some() && !j.asked {
                // A peça não saiu: uma versão do mesmo carro que já vem sem ela.
                let clean = g.hashes(id::PRESETS_OF, j.car).into_iter().find(|p| CLEAN.binary_search(p).is_ok() && !BODYLESS.contains(p));
                if let Some(preset) = clean {
                    g.on(id::PRESET_APPLY, j.car, &[u64::from(preset)]);
                    remove(g, j.car, None);
                }
            }
            j.look += 1;
            let Some(wait) = LOOKS.get(j.look) else {
                let left = tracker(g, j.car);
                if left.is_some() {
                    notes.push("O jogo não deixou tirar o rastreador".into());
                }
                g.0.log(&format!("rastreador: visto {}, no fim {left:08X?}", j.seen));
                return false;
            };
            j.wait = *wait;
            true
        });
        notes
    }
}

/// Lista interna de números de 32 bits: quantidade em +0x10, itens a partir de +0x28.
impl Game<'_> {
    pub fn hashes(&self, native: u64, e: Entity) -> Vec<u32> {
        let mut out = Out::new();
        if !self.run(native, &[e[0], e[1], out.ptr()]) || out.0[0] == 0 {
            return Vec::new();
        }
        let list = out.0[0];
        let Some(count) = self.read_u64(list + 0x10).filter(|n| (1..=1024).contains(n)) else {
            return Vec::new();
        };
        let mut raw = vec![0u8; count as usize * 4];
        if !self.0.read(list + 0x28, &mut raw) {
            return Vec::new();
        }
        raw.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap_or_default())).filter(|h| *h != 0).collect()
    }
}
