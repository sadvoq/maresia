//! A garagem: veículos guardados com cor e peças, num texto simples. Uma linha por vaga:
//! `vaga|modelo|conjunto|peça,peça,...`. Linha estragada é ignorada.

use std::path::PathBuf;

use pengvin_mod::vehicles::{VEHICLES, Vehicle};

pub const SPACES: usize = 20;
const BIGGEST: u64 = 512 * 1024;
const MOST_PARTS: usize = 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub car: &'static Vehicle,
    pub kit: u32,
    pub parts: Vec<u32>,
}

#[derive(Default)]
pub struct Garage {
    pub cars: [Option<Saved>; SPACES],
    file: Option<PathBuf>,
}

fn line(text: &str) -> Option<(usize, Saved)> {
    let p: Vec<&str> = text.trim().split('|').collect();
    let [space, model, kit, parts] = p[..] else { return None };
    let space = space.parse::<usize>().ok().filter(|n| (1..=SPACES).contains(n))? - 1;
    let car = VEHICLES.iter().find(|v| v.model == model)?;
    let kit = u32::from_str_radix(kit, 16).ok()?;
    // Barco e bicicleta podem não ter peça nenhuma.
    let parts: Option<Vec<u32>> = parts.split(',').filter(|_| !parts.is_empty()).map(|h| u32::from_str_radix(h, 16).ok()).collect();
    let parts = parts.filter(|p| p.len() <= MOST_PARTS)?;
    Some((space, Saved { car, kit, parts }))
}

impl Garage {
    pub fn open(file: PathBuf) -> Self {
        let mut garage = Self::default();
        let mut lost = file.exists();
        if std::fs::metadata(&file).is_ok_and(|m| m.len() <= BIGGEST)
            && let Ok(text) = std::fs::read(&file)
        {
            lost = false;
            for text in String::from_utf8_lossy(&text).lines().filter(|l| !l.trim().is_empty()) {
                match line(text) {
                    Some((space, saved)) => garage.cars[space] = Some(saved),
                    None => lost = true,
                }
            }
        }
        // A próxima gravação perderia o que não foi entendido: fica uma cópia ao lado.
        if lost {
            let _ = std::fs::copy(&file, file.with_extension("antigo"));
        }
        garage.file = Some(file);
        garage
    }

    /// Guarda na primeira vaga livre.
    pub fn park(&mut self, saved: Saved) -> Result<usize, &'static str> {
        let Some(space) = self.cars.iter().position(Option::is_none) else {
            return Err("A garagem está cheia: apague um antes");
        };
        self.cars[space] = Some(saved);
        self.write().map(|()| space)
    }

    pub fn clear(&mut self, space: usize) -> Result<(), &'static str> {
        self.cars[space] = None;
        self.write()
    }

    fn write(&self) -> Result<(), &'static str> {
        let Some(file) = &self.file else { return Ok(()) };
        let mut text = String::new();
        for (i, s) in self.cars.iter().enumerate() {
            let Some(s) = s else { continue };
            let parts: Vec<String> = s.parts.iter().map(|p| format!("{p:08X}")).collect();
            text += &format!("{}|{}|{:08X}|{}\n", i + 1, s.car.model, s.kit, parts.join(","));
        }
        // Escreve ao lado e troca: nunca fica um arquivo pela metade.
        let part = file.with_extension("novo");
        std::fs::write(&part, text)
            .and_then(|()| std::fs::rename(&part, file))
            .map_err(|_| "Não consegui gravar a garagem no disco")
    }
}
