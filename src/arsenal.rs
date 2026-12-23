//! Pacotes de armas prontos e três conjuntos guardados num arquivo, com as peças de cada arma.

use std::path::PathBuf;

use crate::arma;
use crate::bancada::Bench;
use crate::data::WEAPONS;
use crate::game::{Entity, Game, id};

pub const SETS: usize = 3;
/// Quantas armas por conjunto, e a última categoria que é arma de verdade.
const MOST: usize = 10;
const LAST_CAT: u8 = 13;
const WAIT: f32 = 4.0;

/// Nome, ajuda e armas; a última fica na mão. O corpo leva duas longas, duas curtas e uma branca.
pub const PACKS: [(&str, &str, &[u32]); 6] = [
    ("Pegar o essencial", "Fuzil, escopeta, pistola, faca e granada.", &[0x4969_611C, 0xC24E_18BF, 0x5875_B5DC, 0x2E40_179C, 0x5DD5_E66D]),
    ("Pacote furtivo", "Submetralhadora e rifle com silenciador, faca e clarão.", &[0x6B99_2EEE, 0x82AC_E2D4, 0x5875_B5DC, 0xACBF_3E81, 0x9B87_7501]),
    ("Pacote pesado", "Metralhadora, lança-foguetes, marreta e bomba adesiva.", &[0x027D_F103, 0x25EA_E03C, 0x40C2_BFB8, 0x1FEF_3CBD, 0xD188_2243]),
    ("Pacote policial", "Fuzil, escopeta, choque, cassetete e clarão.", &[0x3043_58ED, 0x82AC_E2D4, 0xF591_E1D5, 0x8A47_693C, 0x298D_4E30]),
    ("Pacote atirador", "Rifle de precisão, rifle, revólver e faca.", &[0x6B99_2EEE, 0xA96D_4140, 0xACBF_3E81, 0xF6F0_83A9]),
    ("Pacote de rua", "Taco, molotov, revólver e escopeta curta.", &[0x29E4_8687, 0x517A_B3F0, 0xB094_2FB7, 0xDD26_FA33]),
];
const QUIET: usize = 1;

pub type Parts = Vec<(u32, u32)>;
pub type Set = Vec<(u32, Parts)>;

#[derive(Default)]
pub struct Arsenal {
    pub file: PathBuf,
    sets: [Set; SETS],
    /// Vaga esperando o motor achar o armário, e por quanto tempo ainda.
    saving: Option<(usize, f32)>,
    /// Peças para pôr quando as armas chegarem.
    after: Set,
}

fn name(hash: u32) -> Option<&'static str> {
    WEAPONS.iter().find(|w| w.hash == hash).map(|w| w.name)
}

pub fn read(text: &str) -> [Set; SETS] {
    let mut sets: [Set; SETS] = Default::default();
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    for line in text.lines() {
        let mut words = line.split('|');
        let Some(set) = words.next().and_then(|n| n.parse::<usize>().ok()).and_then(|n| sets.get_mut(n)) else { continue };
        for w in words {
            let (gun, parts) = w.split_once(':').unwrap_or((w, ""));
            let Some(gun) = hex(gun).filter(|&h| name(h).is_some()) else { continue };
            let pair = |p: &str| p.split_once('=').and_then(|(a, b)| Some((hex(a)?, hex(b)?)));
            if set.len() < MOST {
                set.push((gun, parts.split(',').filter_map(pair).take(40).collect()));
            }
        }
    }
    sets
}

fn write(sets: &[Set; SETS]) -> String {
    let gun = |(h, parts): &(u32, Parts)| {
        let parts: Vec<String> = parts.iter().map(|p| format!("{:08X}={:08X}", p.0, p.1)).collect();
        format!("|{h:08X}:{}", parts.join(","))
    };
    let line = |(i, s): (usize, &Set)| format!("{i}{}\n", s.iter().map(gun).collect::<String>());
    sets.iter().enumerate().map(line).collect()
}

impl Arsenal {
    pub fn load(file: PathBuf) -> Self {
        let sets = crate::data::read_text(&file).map(|t| read(&t)).unwrap_or_default();
        Self { file, sets, ..Self::default() }
    }

    pub fn lost(&mut self) {
        self.saving = None;
        self.after.clear();
    }

    pub fn full(&self, n: usize) -> bool {
        self.sets.get(n).is_some_and(|s| !s.is_empty())
    }

    pub fn save(&mut self, n: usize) -> String {
        self.saving = Some((n, WAIT));
        "Guardando as armas...".into()
    }

    /// As armas do pacote, na ordem de entrega.
    pub fn pack(&mut self, n: usize) -> Vec<(u32, &'static str)> {
        self.after.clear();
        let Some(pack) = PACKS.get(n) else { return Vec::new() };
        if n == QUIET {
            let quiet = pack.2.iter().filter_map(|&h| Some((h, vec![arma::gun(h)?.silencer()?])));
            self.after = quiet.collect();
        }
        pack.2.iter().filter_map(|&h| Some((h, name(h)?))).collect()
    }

    pub fn take(&mut self, n: usize) -> Vec<(u32, &'static str)> {
        self.after = self.sets.get(n).cloned().unwrap_or_default();
        self.after.iter().filter_map(|w| Some((w.0, name(w.0)?))).collect()
    }

    /// `free`: nenhuma arma na fila de entrega.
    pub fn tick(&mut self, g: &Game, me: Entity, bench: &mut Bench, free: bool, dt: f32) -> Option<String> {
        if free && !self.after.is_empty() && !bench.busy() {
            for (gun, parts) in std::mem::take(&mut self.after) {
                if !parts.is_empty() && g.yes(id::CARRYING, &[me[0], me[1], u64::from(gun)]) {
                    bench.restore(gun, &parts);
                }
            }
        }
        let (n, left) = self.saving.as_mut()?;
        let n = *n;
        *left -= dt;
        bench.want();
        let parts = bench.carried(g);
        if parts.is_empty() && *left > 0.0 && !bench.closed() {
            return None;
        }
        self.saving = None;
        let guns = WEAPONS.iter().filter(|w| w.cat <= LAST_CAT && g.yes(id::CARRYING, &[me[0], me[1], u64::from(w.hash)]));
        let fitted = |h: u32| parts.iter().find(|p| p.0 == h).map(|p| p.1.clone()).unwrap_or_default();
        let set: Set = guns.take(MOST).map(|w| (w.hash, fitted(w.hash))).collect();
        if set.is_empty() {
            return Some("Você não está com nenhuma arma".into());
        }
        let count = set.len();
        self.sets[n] = set;
        let part = self.file.with_extension("novo");
        let kept = std::fs::write(&part, write(&self.sets)).and_then(|()| std::fs::rename(&part, &self.file));
        Some(match kept {
            Ok(()) => format!("Conjunto {} guardado: {count} armas", n + 1),
            Err(e) => {
                g.0.log(&format!("conjunto guardado só até fechar o jogo: {e}"));
                "Conjunto guardado só até fechar o jogo".into()
            }
        })
    }
}
