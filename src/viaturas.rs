//! Quantas estrelas você tem e quais carros da polícia estão por perto. Só lê, poucas vezes por
//! segundo, e só para o diretor e a fuga com nota. Quem é policial se sabe pelo grupo dele, como em
//! `player.cpp` do Kerosene (MIT).

use crate::game::{Entity, Game, NONE, Out, distance, id, joaat};

const STARS_EVERY: u32 = 15;
const CARS_EVERY: u32 = 30;
/// Até onde uma viatura conta como perto, em metros.
pub const REACH: f32 = 60.0;
const MOST: usize = 16;
/// Quantos carros da lista do jogo olhar.
const LOOKED: usize = 128;
const COP: u32 = joaat("COP");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patrol {
    pub car: Entity,
    pub at: [f32; 3],
    pub far: f32,
}

#[derive(Default)]
pub struct Radar {
    ticks: u32,
    pub stars: u32,
    cars: [Option<Patrol>; MOST],
}

impl Radar {
    pub fn lost(&mut self) {
        *self = Self::default();
    }

    pub fn near(&self) -> impl Iterator<Item = &Patrol> {
        self.cars.iter().flatten()
    }

    pub fn closest(&self) -> Option<Patrol> {
        self.near().min_by(|a, b| a.far.total_cmp(&b.far)).copied()
    }

    pub fn tick(&mut self, g: &Game, me: Entity, on: bool) {
        if !on {
            if self.ticks != 0 {
                self.lost();
            }
            return;
        }
        if self.ticks.is_multiple_of(STARS_EVERY) {
            self.stars = g.0.call(id::WANTED, &me).map_or(0, |r| r[0] as u32).min(6);
        }
        if self.stars == 0 {
            self.cars = Default::default();
        } else if self.ticks.is_multiple_of(CARS_EVERY) {
            self.look(g, me);
        }
        self.ticks = self.ticks.wrapping_add(1).max(1);
    }

    fn look(&mut self, g: &Game, me: Entity) {
        self.cars = Default::default();
        let Some(here) = g.coords(me) else { return };
        let (mine, mut out) = (g.vehicle(me), Out::new());
        if !g.run(id::NEARBY_CARS, &[me[0], me[1], out.ptr()]) || out.0[0] == 0 {
            return;
        }
        // A mesma lista de `Game::around`, sem criar outra.
        let list = out.0[0];
        let Some(count) = g.read_u64(list + 0x10).filter(|n| (1..=512).contains(n)) else { return };
        let mut raw = [0u8; LOOKED * 16];
        let raw = &mut raw[..(count as usize).min(LOOKED) * 16];
        if !g.0.read(list + 0x28, raw) {
            return;
        }
        let word = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap_or_default());
        let mut free = self.cars.iter_mut();
        for e in raw.chunks_exact(16).map(|c| [word(&c[..8]), word(&c[8..])]) {
            if e == mine || !g.exists(e) {
                continue;
            }
            let Some(at) = g.coords(e) else { continue };
            let far = distance(at, here);
            if far > REACH || !patrol(g, e) {
                continue;
            }
            let Some(slot) = free.next() else { return };
            *slot = Some(Patrol { car: e, at, far });
        }
    }
}

/// Um policial ao volante.
fn patrol(g: &Game, car: Entity) -> bool {
    let driver = g.0.call(id::IN_SEAT, &[car[0], car[1], u64::from(u32::MAX)]).unwrap_or(NONE);
    driver != NONE && g.0.call(id::SIDE, &driver).is_some_and(|r| r[0] as u32 == COP)
}

/// Perdeu velocidade mais depressa do que qualquer freio: bateu.
pub fn crashed(was: f32, now: f32, dt: f32) -> bool {
    was - now > 40.0 * dt + 4.0
}
