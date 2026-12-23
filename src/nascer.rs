//! O que acontece com o veículo logo depois de criado: destrancar, entrar, apagar o anterior, trocar a
//! versão, pôr as peças da garagem e tunar. Destrancar segue `nokey.cpp` do Kerosene (MIT).

use crate::game::{Entity, Game, NONE, id};
use crate::oficina::Shop;
use crate::pecas::{Bench, Goal, Parts};

pub enum Recipe {
    Plain,
    Version(u32),
    /// Uma versão que traz o conjunto, se precisar, e todas as peças.
    Saved(Option<u32>, Vec<u32>),
}

pub struct Order {
    pub recipe: Recipe,
    pub enter: bool,
    pub tune: bool,
    /// O que sai do mundo quando este chegar.
    pub old: Entity,
}

struct Birth {
    car: Entity,
    order: Order,
    age: f32,
    step: usize,
}

/// Segundos de vida em que o carro é destrancado de novo: o jogo às vezes tranca depois.
const UNLOCK: [f32; 3] = [0.0, 1.0, 4.0];
/// Quando as peças da versão nova já estão no lugar.
const DRESS: f32 = 0.8;
/// Tunar vem depois da troca de versão que tira um rastreador teimoso (1,6 s).
const TUNE: f32 = 2.0;
const DRIVER: u64 = 0xFFFF_FFFF;

#[derive(Default)]
pub struct Births {
    order: Option<Order>,
    all: Vec<Birth>,
    /// O último veículo criado pelo menu.
    pub last: Entity,
}

pub fn unlock(g: &Game, car: Entity) -> bool {
    let ok = g.on(id::CAR_LOCK, car, &[1]);
    for native in id::CAR_IMMOBILE {
        g.on(native, car, &[0]);
    }
    ok
}

fn enter(g: &Game, me: Entity, car: Entity) {
    if g.vehicle(me) != car && g.yes(id::SEAT_FREE, &[car[0], car[1], DRIVER]) {
        g.on(id::PUT_IN_CAR, me, &[car[0], car[1], DRIVER]);
    }
}

impl Births {
    pub fn lost(&mut self) {
        *self = Self::default();
    }

    pub fn expect(&mut self, order: Order) {
        self.order = Some(order);
    }

    pub fn failed(&mut self) {
        self.order = None;
    }

    pub fn born(&mut self, car: Entity) {
        self.last = car;
        if let Some(order) = self.order.take() {
            self.all.push(Birth { car, order, age: 0.0, step: 0 });
        }
    }

    /// Um carro criado por outro caminho recebe os mesmos cuidados, e a pessoa entra nele.
    pub fn adopt(&mut self, car: Entity, recipe: Recipe) {
        let order = Order { recipe, enter: true, tune: false, old: NONE };
        self.all.push(Birth { car, order, age: 0.0, step: 0 });
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, parts: &Parts, bench: &mut Bench, shop: &mut Shop) {
        self.all.retain_mut(|b| {
            let before = b.age;
            let due = |t: f32| (before <= t && before + dt > t) || (t == 0.0 && b.step == 0);
            if !g.exists(b.car) {
                return false;
            }
            if UNLOCK.iter().any(|&t| due(t)) {
                unlock(g, b.car);
            }
            // A segunda vez é para quando o jogo ainda não aceitava ninguém no banco.
            if b.order.enter && (due(0.0) || due(0.5)) {
                enter(g, me, b.car);
            }
            let (dress, tune) = (due(DRESS), due(TUNE));
            if b.step == 0 {
                b.step = 1;
                if let Recipe::Version(p) | Recipe::Saved(Some(p), _) = b.order.recipe {
                    g.on(id::PRESET_APPLY, b.car, &[u64::from(p)]);
                }
            }
            // Sem peça guardada, não há o que tirar nem pôr.
            if dress
                && let Recipe::Saved(_, all) = &mut b.order.recipe
                && !all.is_empty()
            {
                bench.ask(b.car, Goal::Exact(std::mem::take(all), None), "Veículo da garagem pronto", false);
            }
            if tune && b.order.tune {
                bench.remember(g, parts, b.car, false);
                shop.measure(b.car, true);
            }
            // O anterior só sai quando você não está mais nele.
            let old = b.order.old;
            if old != NONE && old != b.car && g.vehicle(me) != old && (!b.order.enter || g.vehicle(me) == b.car) {
                g.delete(old);
                b.order.old = NONE;
            }
            b.age += dt;
            b.age < 4.5
        });
    }
}
