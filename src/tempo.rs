//! Relógio, clima travado, luzes distantes e mar. Os números vêm do Kerosene (clima travado) e do
//! VISE (MIT), que os achou lendo o jogo: por isso cada um é conferido ou volta sozinho ao normal.

use std::path::PathBuf;

use crate::game::{Game, id};
use crate::menu::{CHOICES, Choice, TOGGLES, Toggle};

/// Vezes mais rápido que o normal, na ordem de `Choice::ClockSpeed`.
const RATES: [f32; 5] = [1.0, 2.0, 5.0, 20.0, 0.5];
/// Escala Beaufort, na ordem de `Choice::Sea`; -1 devolve ao jogo.
const SEAS: [i32; 5] = [-1, 0, 5, 8, 12];
const MISSING: &str = "Esta versão do jogo não tem essa função";

#[derive(Default)]
pub struct Sky {
    rate: usize,
    /// Quanto durava um minuto do jogo antes de mexer, em milésimos de segundo.
    minute: Option<i32>,
    sea: usize,
    weather: bool,
    dark: bool,
    /// Existe enquanto o relógio anda mudado, com o ritmo normal: se o mod for recarregado, ele não
    /// lê o ritmo mudado como se fosse o do jogo.
    mark: PathBuf,
}

fn minute(g: &Game) -> Option<i32> {
    g.0.call(id::CLOCK_RATE, &[]).map(|r| r[0] as i32).filter(|n| (1..=600_000).contains(n))
}

fn set_minute(g: &Game, n: i32) -> bool {
    g.run(id::SET_CLOCK_RATE, &[n as u64])
}

impl Sky {
    pub fn new(mark: PathBuf) -> Self {
        let text = crate::data::read_text(&mark).unwrap_or_default();
        let mine = text.split_once(' ').filter(|t| t.0 == std::process::id().to_string());
        let minute = mine.and_then(|t| t.1.trim().parse().ok()).filter(|n| (1..=600_000).contains(n));
        if minute.is_none() {
            let _ = std::fs::remove_file(&mark);
        }
        Self { mark, minute, ..Self::default() }
    }

    /// Põe o ritmo do jogo de volta, se ele estava mudado.
    fn normal(&mut self, g: &Game) {
        if let Some(n) = self.minute.take() {
            set_minute(g, n);
            let _ = std::fs::remove_file(&self.mark);
        }
    }

    pub fn tick(&mut self, g: &Game, slow: bool, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) -> Option<String> {
        let mut note = None;
        let rate = choices[Choice::ClockSpeed as usize];
        if rate != self.rate {
            self.rate = rate;
            if rate == 0 {
                self.normal(g);
            } else {
                note = self.speed(g, RATES[rate]).err().map(str::to_owned);
            }
        } else if rate == 0 {
            // Só sobra algo aqui de antes de o mod ser recarregado.
            self.normal(g);
        } else if let Some(n) = self.minute.filter(|_| slow) {
            set_minute(g, scaled(n, RATES[rate]));
        }
        let sea = choices[Choice::Sea as usize];
        if sea != self.sea || (sea != 0 && slow) {
            let ok = g.run(id::SEA, &[u64::from(SEAS[sea] as u32), 1]);
            if !ok && sea != self.sea && sea != 0 {
                note = Some(MISSING.into());
            }
            self.sea = sea;
        }
        for (now, was, native) in [
            (on[Toggle::HoldWeather as usize], &mut self.weather, id::HOLD_WEATHER),
            (on[Toggle::FarDark as usize], &mut self.dark, id::FAR_LIGHTS),
        ] {
            if now != *was || (now && slow) {
                let ok = g.run(native, &[u64::from(now)]);
                if !ok && now && !*was {
                    note = Some(MISSING.into());
                }
                *was = now;
            }
        }
        note
    }

    fn speed(&mut self, g: &Game, times: f32) -> Result<(), &'static str> {
        let normal = match self.minute {
            Some(n) => n,
            None => minute(g).ok_or("Não consegui ler o relógio do jogo")?,
        };
        let want = scaled(normal, times);
        if self.minute.is_none() && !self.mark.as_os_str().is_empty() {
            // Sem disco, só se perde a volta depois de recarregar o mod.
            let _ = std::fs::write(&self.mark, format!("{} {normal}", std::process::id()));
        }
        self.minute = Some(normal);
        if !set_minute(g, want) {
            self.normal(g);
            return Err(MISSING);
        }
        if minute(g) != Some(want) {
            self.normal(g);
            return Err("O jogo não deixou mudar o relógio");
        }
        Ok(())
    }
}

fn scaled(n: i32, times: f32) -> i32 {
    ((n as f32 / times).round() as i32).clamp(1, 600_000)
}

/// Anda o relógio em horas, sem mexer nos minutos.
pub fn step(g: &Game, hours: i32) -> String {
    let read = |native| g.0.call(native, &[]).map(|r| r[0] as u32);
    let Some((h, m)) = read(id::HOURS).zip(read(id::MINUTES)).filter(|t| t.0 < 24 && t.1 < 60) else {
        return "Não consegui ler o relógio do jogo".into();
    };
    let h = (h as i32 + hours).rem_euclid(24) as u64;
    if g.run(id::SET_CLOCK, &[h, u64::from(m), 0, 0]) { format!("Agora são {h:02}:{m:02}") } else { MISSING.into() }
}
