//! "Minha cena": o momento de agora guardado com lugar, hora, clima e carro. Uma linha por cena:
//! `x y z|giro|minutos|clima|modelo|conjunto|peça,peça|nome`. Linha estragada é ignorada, com uma cópia
//! do arquivo ao lado.

use std::path::PathBuf;

use pengvin_mod::vehicles::VEHICLES;

use crate::cenas::{Face, Plan};
use crate::game::{Game, joaat};
use crate::garagem::Saved;

pub const MOST: usize = 8;
const MOST_PARTS: usize = 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub at: [f32; 3],
    pub turn: f32,
    pub minutes: u32,
    pub weather: u32,
    pub car: Option<Saved>,
    pub name: &'static str,
}

impl Moment {
    /// O número que o menu usa: não muda quando outra cena é apagada.
    pub fn id(&self) -> u32 {
        joaat(&self.line())
    }

    fn line(&self) -> String {
        let [x, y, z] = self.at;
        let car = self.car.as_ref().map_or_else(|| "-|0|".into(), |c| {
            let parts: Vec<String> = c.parts.iter().map(|p| format!("{p:08X}")).collect();
            format!("{}|{:08X}|{}", c.car.model, c.kit, parts.join(","))
        });
        format!("{x} {y} {z}|{}|{}|{:08X}|{car}|{}", self.turn, self.minutes, self.weather, self.name)
    }

    fn parse(line: &str) -> Option<Self> {
        let p: Vec<&str> = line.trim().splitn(8, '|').collect();
        let [at, turn, minutes, weather, model, kit, parts, name] = p[..] else { return None };
        let at = crate::engine::parse_spot(at).filter(|at| at.iter().all(|c| c.abs() < 50_000.0))?;
        let car = match model {
            "-" => None,
            _ => {
                let parts: Option<Vec<u32>> =
                    parts.split(',').filter(|_| !parts.is_empty()).map(|h| u32::from_str_radix(h, 16).ok()).collect();
                Some(Saved {
                    car: VEHICLES.iter().find(|v| v.model == model)?,
                    kit: u32::from_str_radix(kit, 16).ok()?,
                    parts: parts.filter(|p| p.len() <= MOST_PARTS)?,
                })
            }
        };
        let name = name.trim();
        Some(Self {
            at,
            turn: turn.parse().ok().filter(|t: &f32| t.is_finite())?,
            minutes: minutes.parse().ok().filter(|m| *m < 1440)?,
            weather: u32::from_str_radix(weather, 16).ok()?,
            car,
            // O menu guarda textos fixos: são poucos e só nascem ao guardar.
            name: Box::leak(name.to_owned().into_boxed_str()),
        })
        .filter(|_| !name.is_empty())
    }

    pub fn plan(&self) -> Plan {
        let car = self.car.as_ref().map(|c| (c.car.key, crate::versoes::of_kit(c.car.key, c.kit), c.parts.clone()));
        Plan {
            name: self.name,
            at: self.at,
            exact: true,
            place: self.name,
            face: Face::Turn(self.turn),
            minutes: self.minutes,
            weather: self.weather,
            car,
            ahead: 0.0,
            stars: 0,
            cast: &[],
        }
    }
}

#[derive(Default)]
pub struct Moments {
    list: Vec<Moment>,
    file: Option<PathBuf>,
    changed: bool,
}

impl Moments {
    pub fn open(file: PathBuf) -> Self {
        let mut list = Vec::new();
        let text = crate::data::read_text(&file);
        let mut lost = text.is_none() && file.exists();
        for line in text.unwrap_or_default().lines().filter(|l| !l.trim().is_empty()) {
            match Moment::parse(line).filter(|_| list.len() < MOST) {
                Some(m) => list.push(m),
                None => lost = true,
            }
        }
        // A próxima gravação perderia o que não foi entendido.
        if lost {
            let _ = std::fs::copy(&file, file.with_extension("antigo"));
        }
        Self { changed: !list.is_empty(), list, file: Some(file) }
    }

    pub fn list(&self) -> &[Moment] {
        &self.list
    }

    pub fn find(&self, id: u32) -> Option<&Moment> {
        self.list.iter().find(|m| m.id() == id)
    }

    /// Nome e número de cada uma, quando mudaram, para o menu mostrar.
    pub fn news(&mut self) -> Option<Vec<(&'static str, u32)>> {
        std::mem::take(&mut self.changed).then(|| self.list.iter().map(|m| (m.name, m.id())).collect())
    }

    pub fn full(&self) -> bool {
        self.list.len() >= MOST
    }

    pub fn save(&mut self, g: &Game, m: Moment) -> String {
        let name = m.name;
        if self.find(m.id()).is_some() {
            return "Este momento já está guardado".into();
        }
        self.list.push(m);
        if self.write(g) { format!("Cena guardada: {name}") } else { "Cena guardada só até fechar o jogo".into() }
    }

    pub fn forget(&mut self, g: &Game, id: u32) -> String {
        let Some(i) = self.list.iter().position(|m| m.id() == id) else { return "Esta cena já foi apagada".into() };
        let gone = self.list.remove(i);
        self.write(g);
        format!("Cena apagada: {}", gone.name)
    }

    fn write(&mut self, g: &Game) -> bool {
        self.changed = true;
        let Some(file) = &self.file else { return false };
        let text: String = self.list.iter().map(|m| m.line() + "\n").collect();
        let part = file.with_extension("novo");
        let done = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file));
        if let Err(e) = &done {
            g.0.log(&format!("cenas só até fechar o jogo: {e}"));
        }
        done.is_ok()
    }
}
