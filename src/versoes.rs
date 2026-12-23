//! Versões de fábrica de cada modelo: polícia, táxi e outras. Os números vêm de `vehicles.txt` e
//! `vehicle_parts.txt` do Kerosene (MIT).

use std::sync::LazyLock;

use pengvin_mod::vehicles::{VEHICLES, Vehicle};

use crate::game::{Entity, Game, NONE, id};
use crate::presets_limpos::CLEAN;

/// Sem carroceria: o carro ficaria só com o chassi.
pub const BODYLESS: [u32; 3] = [0x526B_C3A0, 0x6459_677B, 0x691E_2C3B];

pub struct Version {
    pub car: &'static Vehicle,
    pub kit: u32,
    pub name: &'static str,
    pub presets: Vec<u32>,
}

impl Version {
    /// De preferência uma que já vem sem rastreador.
    pub fn preset(&self) -> u32 {
        let clean = self.presets.iter().find(|p| CLEAN.binary_search(p).is_ok());
        clean.or(self.presets.first()).copied().unwrap_or(0)
    }
    pub fn common(&self) -> bool {
        self.name == "Versão comum"
    }
}

pub static VERSIONS: LazyLock<Vec<Version>> = LazyLock::new(|| {
    let mut all: Vec<Version> = include_str!("../data/versoes.txt")
        .lines()
        .filter_map(|l| {
            let mut p = l.split('|');
            let car = p.next().and_then(|m| VEHICLES.iter().find(|v| v.model == m))?;
            let kit = u32::from_str_radix(p.next()?, 16).ok()?;
            let name = match p.next()? {
                "=" => "Versão comum",
                "+" => "Outra versão",
                name => name,
            };
            let presets = p.nth(1)?.split(',').filter_map(|h| u32::from_str_radix(h, 16).ok());
            let presets: Vec<u32> = presets.filter(|h| !BODYLESS.contains(h)).collect();
            (!presets.is_empty()).then_some(Version { car, kit, name, presets })
        })
        .collect();
    all.sort_by_key(|v| (!v.common(), v.name));
    all
});

/// As que vale a pena oferecer para um modelo: só quando há mais do que a comum.
pub fn of(model: u64) -> Vec<usize> {
    let mine: Vec<usize> = (0..VERSIONS.len()).filter(|&i| VERSIONS[i].car.key == model).collect();
    if mine.iter().any(|&i| !VERSIONS[i].common()) { mine } else { Vec::new() }
}

/// Uma versão do mesmo conjunto de fábrica: é o que traz o conjunto de volta num carro novo.
pub fn of_kit(model: u64, kit: u32) -> Option<u32> {
    VERSIONS.iter().find(|v| v.car.key == model && v.kit == kit && !v.common()).map(Version::preset)
}

/// Passa pelas variações que o próprio jogo dá para o carro.
#[derive(Default)]
pub struct Cycle {
    car: Entity,
    at: usize,
}

impl Cycle {
    pub fn next(&mut self, g: &Game, car: Entity) -> Result<(u32, usize, usize), &'static str> {
        let mut all = g.hashes(id::PRESETS_OF, car);
        all.retain(|p| !BODYLESS.contains(p));
        if all.iter().any(|p| CLEAN.binary_search(p).is_ok()) {
            all.retain(|p| CLEAN.binary_search(p).is_ok());
        }
        if all.is_empty() {
            return Err("Este veículo não tem outra variação");
        }
        self.at = if self.car == car && self.car != NONE { (self.at + 1) % all.len() } else { 0 };
        self.car = car;
        Ok((all[self.at], self.at + 1, all.len()))
    }
}
