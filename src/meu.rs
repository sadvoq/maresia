//! O que é da pessoa: favoritos, recentes, atalhos e perfis, num arquivo à parte. O `opcoes.txt`
//! continua como era.

use crate::atalhos::{Bind, MOST, Press, refused};
use crate::menu::{CHOICES, Choice, TOGGLES, Toggle};

pub const FAVORITES: usize = 60;
const RECENT: usize = 20;
pub const PRESETS: usize = 5;

/// Um conjunto de opções ligadas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub toggles: [bool; TOGGLES],
    pub choices: [usize; CHOICES],
}

impl Preset {
    pub const EMPTY: Self = Self { toggles: [false; TOGGLES], choices: [0; CHOICES] };

    fn of(toggles: &[Toggle], choices: &[(Choice, usize)]) -> Self {
        let mut p = Self::EMPTY;
        toggles.iter().for_each(|&t| p.toggles[t as usize] = true);
        choices.iter().for_each(|&(c, at)| p.choices[c as usize] = at);
        p
    }

    /// O que está ligado agora, sem os gostos: idioma, cores e lado não mudam com o perfil.
    pub fn now(toggles: &[bool; TOGGLES], choices: &[usize; CHOICES]) -> Self {
        let mut p = Self { toggles: *toggles, choices: *choices };
        Toggle::ALL.iter().filter(|t| t.is_taste()).for_each(|&t| p.toggles[t as usize] = false);
        Choice::ALL.iter().filter(|c| c.is_taste()).for_each(|&c| p.choices[c as usize] = 0);
        p
    }

    fn write(&self) -> String {
        let toggles = Toggle::ALL.iter().filter(|&&t| self.toggles[t as usize]).map(|t| format!("{t:?}"));
        let choices = Choice::ALL
            .iter()
            .filter(|&&c| self.choices[c as usize] != 0)
            .map(|&c| format!("{c:?}:{}", self.choices[c as usize]));
        toggles.chain(choices).collect::<Vec<_>>().join(", ")
    }

    fn parse(text: &str) -> Self {
        let mut p = Self::EMPTY;
        for word in text.split(',').map(str::trim) {
            if let Some((name, at)) = word.split_once(':') {
                if let (Some(&c), Ok(at)) = (Choice::ALL.iter().find(|c| format!("{c:?}") == name), at.parse::<usize>())
                    && at < c.labels().len()
                {
                    p.choices[c as usize] = at;
                }
            } else if let Some(&t) = Toggle::ALL.iter().find(|t| format!("{t:?}") == word) {
                p.toggles[t as usize] = true;
            }
        }
        Self::now(&p.toggles, &p.choices)
    }
}

pub struct Mine {
    /// Chaves de `catalogo`. As que esta versão não conhece ficam guardadas.
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub binds: Vec<Bind>,
    /// Combinação própria para abrir o menu; 0 usa as de fábrica.
    pub open_pad: u32,
    /// Tecla a mais para abrir, além da F6; 0 é nenhuma.
    pub open_key: u8,
    pub presets: [Option<Preset>; PRESETS],
    /// Quais perfis a pessoa gravou por cima.
    pub own: [bool; PRESETS],
    changed: bool,
}

impl Default for Mine {
    fn default() -> Self {
        use Toggle as T;
        let calm = Preset::of(&[T::God, T::NeverWanted, T::CarGod, T::Fuel, T::CarRepair, T::Stamina, T::NoRagdoll], &[]);
        let wild = Preset::of(
            &[T::God, T::InfAmmo, T::NoReload, T::Explosive, T::Shove, T::CarGod, T::Nitro],
            &[(Choice::Jump, 3), (Choice::Power, 2)],
        );
        let photo = Preset::of(&[T::God, T::Invisible, T::IgnoreAll, T::NeverWanted, T::PoliceIgnore, T::FreezeClock], &[]);
        Self {
            favorites: Vec::new(),
            recent: Vec::new(),
            binds: Vec::new(),
            open_pad: 0,
            open_key: 0,
            presets: [Some(calm), Some(wild), Some(photo), None, None],
            own: [false; PRESETS],
            changed: false,
        }
    }
}

impl Mine {
    pub fn touch(&mut self) {
        self.changed = true;
    }

    /// Marca ou desmarca. `None`: a lista está cheia.
    pub fn favorite(&mut self, key: &str) -> Option<bool> {
        if let Some(i) = self.favorites.iter().position(|k| k == key) {
            self.favorites.remove(i);
            self.changed = true;
            return Some(false);
        }
        if self.favorites.len() >= FAVORITES {
            return None;
        }
        self.favorites.push(key.to_owned());
        self.changed = true;
        Some(true)
    }

    pub fn used(&mut self, key: String) {
        if self.recent.first() == Some(&key) {
            return;
        }
        self.recent.retain(|k| *k != key);
        self.recent.insert(0, key);
        self.recent.truncate(RECENT);
        self.changed = true;
    }

    /// O texto para o disco, se algo mudou desde a última vez.
    pub fn save(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let mut out = String::from("# Maresia: favoritos, recentes, atalhos e perfis\n");
        let mut line = |name: &str, value: &str| {
            out.push_str(name);
            out.push_str(" = ");
            out.push_str(value);
            out.push('\n');
        };
        self.favorites.iter().for_each(|k| line("favorito", k));
        self.recent.iter().for_each(|k| line("recente", k));
        for b in &self.binds {
            match b.press {
                Press::Pad(p) => line("atalho", &format!("controle {p:x} {}", b.key)),
                Press::Key(k) => line("atalho", &format!("tecla {k:x} {}", b.key)),
            }
        }
        if self.open_pad != 0 {
            line("abrir_controle", &format!("{:x}", self.open_pad));
        }
        if self.open_key != 0 {
            line("abrir_tecla", &format!("{:x}", self.open_key));
        }
        for (i, p) in self.presets.iter().enumerate().filter(|(i, _)| self.own[*i]) {
            line(&format!("perfil{i}"), &p.map_or_else(String::new, |p| p.write()));
        }
        Some(out)
    }

    pub fn load(&mut self, text: &str) {
        for (name, value) in text.lines().filter_map(|l| l.split_once(" = ")) {
            let hex = |v: &str| u32::from_str_radix(v.trim(), 16).ok();
            match name {
                "favorito" if self.favorites.len() < FAVORITES && !self.favorites.iter().any(|k| k == value) => {
                    self.favorites.push(value.to_owned());
                }
                "recente" if self.recent.len() < RECENT => self.recent.push(value.to_owned()),
                "atalho" if self.binds.len() < MOST => {
                    let mut p = value.splitn(3, ' ');
                    let (Some(kind), Some(n), Some(key)) = (p.next(), p.next().and_then(hex), p.next()) else { continue };
                    let press = match (kind, u8::try_from(n)) {
                        ("controle", _) if n != 0 => Press::Pad(n),
                        ("tecla", Ok(vk)) if vk != 0 => Press::Key(vk),
                        _ => continue,
                    };
                    // Um arquivo mexido à mão não pode tomar um botão que o menu precisa.
                    if refused(press).is_none() && !self.binds.iter().any(|b| b.press == press) {
                        self.binds.push(Bind { press, key: key.to_owned() });
                    }
                }
                "abrir_controle" => self.open_pad = hex(value).filter(|&b| b.count_ones() > 1 && refused(Press::Pad(b)).is_none()).unwrap_or(0),
                "abrir_tecla" => {
                    let vk = hex(value).and_then(|v| u8::try_from(v).ok());
                    self.open_key = vk.filter(|&v| refused(Press::Key(v)).is_none()).unwrap_or(0);
                }
                _ => {
                    let Some(i) = name.strip_prefix("perfil").and_then(|n| n.parse::<usize>().ok()) else { continue };
                    if i < PRESETS {
                        (self.presets[i], self.own[i]) = (Some(Preset::parse(value)), true);
                    }
                }
            }
        }
        self.changed = false;
    }
}
