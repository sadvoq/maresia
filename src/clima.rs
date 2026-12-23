//! O que a cena do menu percebe do jogo: chuva e polícia. Só lê, duas vezes por segundo e com o menu aberto.

use crate::game::{Entity, Game, id, joaat};
use crate::menu::Hud;

const EVERY: u32 = 30;

/// Os climas com chuva e as variantes por estação do ano, com quanto chove em cada um.
const WET: [(u32, f32); 50] = {
    const fn wet(name: &str, much: f32) -> (u32, f32) {
        (joaat(name), much)
    }
    [
        wet("am_drizzle", 0.4), wet("am_drizzle_au", 0.4), wet("am_drizzle_sp", 0.4), wet("am_drizzle_su", 0.4), wet("am_drizzle_w", 0.4),
        wet("am_shower", 0.7), wet("am_shower_au", 0.7), wet("am_shower_sp", 0.7), wet("am_shower_su", 0.7), wet("am_shower_w", 0.7),
        wet("am_shower_clear_au", 0.7), wet("am_shower_clear_sp", 0.7), wet("am_shower_clear_su", 0.7),
        wet("am_shower_mixed_au", 0.7), wet("am_shower_mixed_sp", 0.7), wet("am_shower_mixed_su", 0.7),
        wet("am_shower_mixedh_au", 0.7), wet("am_shower_mixedh_sp", 0.7), wet("am_shower_mixedh_su", 0.7),
        wet("am_shower_thick_au", 0.7), wet("am_shower_thick_sp", 0.7), wet("am_shower_thick_su", 0.7),
        wet("am_shower_thin_au", 0.7), wet("am_shower_thin_sp", 0.7), wet("am_shower_thin_su", 0.7),
        wet("am_rain", 0.8), wet("am_rain_au", 0.8), wet("am_rain_sp", 0.8), wet("am_rain_su", 0.8),
        wet("am_heavyrain", 1.0), wet("am_heavyrain_au", 1.0), wet("am_heavyrain_sp", 1.0), wet("am_heavyrain_su", 1.0),
        wet("am_thunder", 1.0), wet("am_thunder_au", 1.0), wet("am_thunder_su", 1.0),
        wet("am_thunder_lightning", 1.0), wet("am_thunder_lightning_au", 1.0), wet("am_thunder_lightning_su", 1.0),
        wet("am_thunder_thick_au", 1.0), wet("am_thunder_thick_su", 1.0),
        wet("am_thunder_storm", 1.0), wet("am_thunder_storm_au", 1.0), wet("am_thunder_storm_su", 1.0),
        wet("am_tropical_storm", 1.0), wet("am_tropical_storm_au", 1.0), wet("am_tropical_storm_su", 1.0),
        wet("am_hurricane", 1.0), wet("am_hurricane_au", 1.0), wet("am_hurricane_su", 1.0),
    ]
};

#[derive(Default)]
pub struct Senses {
    /// O menu está aberto; quem chama o motor conta.
    pub open: bool,
    was: bool,
    ticks: u32,
}

impl Senses {
    pub fn tick(&mut self, g: &Game, me: Entity, hud: &mut Hud) {
        let just = self.open && !std::mem::replace(&mut self.was, self.open);
        self.ticks = if just { 0 } else { self.ticks.wrapping_add(1) };
        if !self.open || !self.ticks.is_multiple_of(EVERY) {
            return;
        }
        // GET_RAIN_LEVEL fica em 0 até na chuva forte (medido no Kerosene): vale o nome do clima.
        let sky = g.0.call(id::NEXT_WEATHER, &[]).map_or(0, |r| r[0] as u32);
        hud.rain = WET.iter().find(|w| w.0 == sky).map_or(0.0, |w| w.1);
        hud.chase = g.0.call(id::WANTED, &me).is_some_and(|r| (1..=6).contains(&(r[0] as u32)));
    }
}
