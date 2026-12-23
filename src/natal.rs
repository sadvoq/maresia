//! O tema de Natal entra sozinho em dezembro para quem nunca escolheu cor, e sai em janeiro.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::menu::{Choice, Menu};

/// O lugar do Natal em `Choice::Theme`.
pub const THEME: usize = 9;
/// O nome da linha em `opcoes.txt` que guarda o ano do último aviso.
const TOLD: &str = "NatalAvisado";

/// Ano e mês.
pub type Date = (i64, u32);

#[derive(Default)]
pub struct Season {
    /// A pessoa já escolheu a cor: nada mais muda sozinho.
    chosen: bool,
    /// O Natal está no ar por conta própria.
    on: bool,
    /// Ano do último aviso; 0, nunca.
    told: i64,
}

impl Season {
    pub(crate) fn touched(&mut self, c: Choice) {
        self.chosen |= c == Choice::Theme;
    }

    pub(crate) fn load(&mut self, name: &str, value: usize) {
        if name == TOLD {
            self.told = value as i64;
        }
    }

    pub(crate) fn line(&self) -> Option<String> {
        (self.told != 0).then(|| format!("{TOLD} = {}\n", self.told))
    }
}

/// Dias desde 1970, em UTC.
pub fn day(now: SystemTime) -> i64 {
    now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64
}

/// O mês do relógio do sistema, em UTC.
pub fn today(now: SystemTime) -> Date {
    let days = day(now);
    // Calendário a partir de março: o dia a mais do bissexto fica no fim do ano.
    let z = days + 719_468;
    let (era, day) = (z / 146_097, z % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let month = (5 * (day - (365 * year + year / 4 - year / 100)) + 2) / 153;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month as u32)
}

impl Menu {
    /// A cor na tela não foi escolha de ninguém, e por isso não vai para o disco.
    pub(crate) fn colour_is_automatic(&self) -> bool {
        !self.season.chosen && self.pick(Choice::Theme) == if self.season.on { THEME } else { 0 }
    }

    /// Põe ou tira o Natal conforme a data. `ready`: o jogo já começou e dá para avisar.
    pub fn christmas(&mut self, (year, month): Date, ready: bool) {
        if !self.colour_is_automatic() {
            return;
        }
        self.season.on = month == 12;
        self.choices[Choice::Theme as usize] = if self.season.on { THEME } else { 0 };
        // Com o menu ou as boas-vindas na tela, o aviso não apareceria: espera.
        if self.season.on && ready && self.season.told != year && !self.open && self.welcome().is_none() {
            self.season.told = year;
            self.notify("Cores de Natal até o fim do mês. Mude em Aparência > Cores".into(), 7.0);
        }
    }
}
