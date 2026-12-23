//! Lugares salvos, com nome automático, e o caminho de volta dos teleportes.

use std::path::PathBuf;

use crate::data::REGIONS;
use crate::game::{Entity, Game, id};

pub const MOST: usize = 12;
const TRAIL: usize = 10;
/// O teleporte do jogo recebe a altura do chão, um metro abaixo do personagem.
const FEET: f32 = 0.942;

#[derive(Clone, Copy)]
pub struct Spot {
    pub at: [f32; 3],
    pub name: &'static str,
}

#[derive(Default)]
pub struct Spots {
    file: PathBuf,
    list: Vec<Spot>,
    /// De onde você saiu em cada teleporte.
    trail: Vec<[f32; 3]>,
    changed: bool,
}

/// Uma linha é `x y z|nome`; sem nome, é o arquivo das versões até a 2.4.
fn parse(line: &str) -> Option<Spot> {
    let (at, name) = line.split_once('|').unwrap_or((line, "Lugar salvo"));
    let name = name.trim();
    // O menu guarda textos fixos: são poucos e só nascem ao salvar.
    crate::engine::parse_spot(at).map(|at| Spot { at, name: Box::leak(name.to_owned().into_boxed_str()) })
}

pub fn feet(g: &Game, me: Entity) -> Option<[f32; 3]> {
    g.coords(me).map(|[x, y, z]| [x, y, z - FEET])
}

/// O lugar conhecido mais perto e a hora do jogo.
pub fn name(g: &Game, at: [f32; 3]) -> String {
    let far = |p: &[f32; 3]| (p[0] - at[0]).hypot(p[1] - at[1]);
    let places = REGIONS.iter().flat_map(|r| &r.groups).flat_map(|g| &g.places);
    let near = places.min_by(|a, b| far(&a.at).total_cmp(&far(&b.at))).map_or("", |p| p.name);
    let read = |native| g.0.call(native, &[]).map(|r| r[0] as u32);
    match read(id::HOURS).zip(read(id::MINUTES)).filter(|t| t.0 < 24 && t.1 < 60) {
        Some((h, m)) => format!("{near}, {h:02}:{m:02}"),
        None => near.to_owned(),
    }
}

impl Spots {
    pub fn new(file: PathBuf) -> Self {
        let text = crate::data::read_text(&file).unwrap_or_default();
        let list: Vec<Spot> = text.lines().filter_map(parse).take(MOST).collect();
        Self { file, changed: !list.is_empty(), list, ..Self::default() }
    }

    /// Os lugares, quando mudaram, para o menu mostrar.
    pub fn news(&mut self) -> Option<Vec<Spot>> {
        std::mem::take(&mut self.changed).then(|| self.list.clone())
    }

    pub fn last(&self) -> Option<&Spot> {
        self.list.last()
    }

    pub fn save(&mut self, g: &Game, me: Entity) -> String {
        if self.list.len() >= MOST {
            return format!("São no máximo {MOST} lugares: apague um antes");
        }
        let Some(at) = feet(g, me) else { return "Não consegui ler sua posição".into() };
        let name: &'static str = Box::leak(name(g, at).into_boxed_str());
        self.list.push(Spot { at, name });
        if self.write(g) { format!("Salvo: {name}") } else { "Lugar salvo só até fechar o jogo".into() }
    }

    pub fn forget(&mut self, g: &Game, at: [f32; 3]) -> String {
        let Some(i) = self.list.iter().position(|s| s.at == at) else {
            return "Este lugar já foi apagado".into();
        };
        let gone = self.list.remove(i);
        self.write(g);
        format!("Lugar apagado: {}", gone.name)
    }

    fn write(&mut self, g: &Game) -> bool {
        self.changed = true;
        let text: String =
            self.list.iter().map(|s| format!("{} {} {}|{}\n", s.at[0], s.at[1], s.at[2], s.name)).collect();
        let part = self.file.with_extension("novo");
        let done = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &self.file));
        if let Err(e) = &done {
            g.0.log(&format!("lugares só até fechar o jogo: {e}"));
        }
        done.is_ok()
    }

    /// Guarda de onde você está saindo.
    pub fn leave(&mut self, at: [f32; 3]) {
        if self.trail.len() >= TRAIL {
            self.trail.remove(0);
        }
        self.trail.push(at);
    }

    pub fn origin(&self) -> Option<[f32; 3]> {
        self.trail.last().copied()
    }

    pub fn returned(&mut self) {
        self.trail.pop();
    }
}
