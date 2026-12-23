//! As pistas da corrida contra você, com a melhor volta de cada uma, num arquivo só. Cada pista tem
//! tamanho e soma próprios: uma estragada não leva as outras.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use crate::atalhos::fixed;
use crate::gravador::{BYTES, MOST, STEP, Sample, State, Tape};

pub const SPACES: usize = 10;
const MAGIC: &[u8; 8] = b"MARESIA1";
/// Dez pistas cheias dão uns 870 KB.
const BIGGEST: u64 = 1024 * 1024;
const LONGEST: i32 = MOST as i32 * STEP;

#[derive(Clone, Debug)]
pub struct Best {
    pub ms: i32,
    /// O modelo do carro da volta.
    pub model: u64,
    pub tape: Tape,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub name: &'static str,
    pub start: State,
    pub finish: State,
    pub best: Option<Best>,
}

/// Uma pista como o menu mostra: vaga, nome e tempo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub space: usize,
    pub name: &'static str,
    /// Com vírgula e com ponto, na ordem dos idiomas.
    pub best: Option<[&'static str; 2]>,
}

#[derive(Default)]
pub struct Tracks {
    pub list: [Option<Track>; SPACES],
    file: Option<PathBuf>,
    changed: bool,
    unsaved: bool,
    /// Gravar no disco acontece fora do jogo.
    job: Option<JoinHandle<bool>>,
}

/// "1:23.4", ou com vírgula.
pub fn clock(ms: i32, comma: bool) -> String {
    let tenths = ms.max(0) / 100;
    let dot = if comma { ',' } else { '.' };
    format!("{}:{:02}{dot}{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

fn sum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}

fn pack(space: usize, t: &Track) -> Vec<u8> {
    let name = &t.name.as_bytes()[..t.name.floor_char_boundary(120)];
    let mut out = vec![space as u8, name.len() as u8];
    out.extend(name);
    Sample::new(&t.start, 0).write(&mut out);
    Sample::new(&t.finish, 0).write(&mut out);
    let none = Tape::default();
    let (ms, model, tape) = t.best.as_ref().map_or((0, 0, &none), |b| (b.ms, b.model, &b.tape));
    out.extend(ms.to_le_bytes());
    out.extend(model.to_le_bytes());
    out.extend((tape.samples().len() as u32).to_le_bytes());
    tape.samples().iter().for_each(|s| s.write(&mut out));
    out
}

fn unpack(b: &[u8]) -> Option<(usize, Track)> {
    let (head, b) = b.split_first_chunk::<2>()?;
    let space = usize::from(head[0]);
    let (name, b) = b.split_at_checked(usize::from(head[1]))?;
    let name = std::str::from_utf8(name).ok()?;
    let (start, b) = b.split_first_chunk::<BYTES>()?;
    let (finish, b) = b.split_first_chunk::<BYTES>()?;
    let (ms, b) = b.split_first_chunk::<4>()?;
    let (model, b) = b.split_first_chunk::<8>()?;
    let (count, b) = b.split_first_chunk::<4>()?;
    let (ms, count) = (i32::from_le_bytes(*ms), u32::from_le_bytes(*count) as usize);
    if space >= SPACES || count > MOST || b.len() != count * BYTES || !(0..=LONGEST).contains(&ms) {
        return None;
    }
    let samples: Vec<Sample> = b.as_chunks::<BYTES>().0.iter().map(Sample::read).collect::<Option<_>>()?;
    let model = u64::from_le_bytes(*model);
    let best = (count > 1 && ms > 0 && model != 0).then(|| Best { ms, model, tape: Tape::from(samples) });
    let (start, finish) = (Sample::read(start)?.state(), Sample::read(finish)?.state());
    Some((space, Track { name: fixed(name.to_owned()), start, finish, best }))
}

/// As pistas que dá para entender, e se alguma coisa ficou de fora.
pub fn read(bytes: &[u8]) -> ([Option<Track>; SPACES], bool) {
    let mut list: [Option<Track>; SPACES] = Default::default();
    let Some(mut b) = bytes.strip_prefix(MAGIC) else { return (list, true) };
    let mut bad = false;
    while !b.is_empty() {
        let Some((head, rest)) = b.split_first_chunk::<8>() else { return (list, true) };
        let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
        let Some((body, rest)) = rest.split_at_checked(word(0) as usize) else { return (list, true) };
        match unpack(body).filter(|_| sum(body) == word(4)) {
            Some((space, t)) => list[space] = Some(t),
            None => bad = true,
        }
        b = rest;
    }
    (list, bad)
}

pub fn write(list: &[Option<Track>; SPACES]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for (i, t) in list.iter().enumerate() {
        let Some(t) = t else { continue };
        let body = pack(i, t);
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(sum(&body).to_le_bytes());
        out.extend(body);
    }
    out
}

/// Escreve ao lado e troca: nunca fica um arquivo pela metade.
fn save(file: &Path, bytes: &[u8]) -> bool {
    let part = file.with_extension("novo");
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, file)).is_ok()
}

impl Tracks {
    pub fn open(file: PathBuf) -> Self {
        let mut t = Self::default();
        if let Ok(m) = std::fs::metadata(&file) {
            let bytes = if m.is_file() && m.len() <= BIGGEST { std::fs::read(&file).ok() } else { None };
            let (list, bad) = read(&bytes.unwrap_or_default());
            // A próxima gravação perderia o que não foi entendido: fica uma cópia ao lado.
            if bad && m.is_file() && m.len() <= BIGGEST {
                let _ = std::fs::copy(&file, file.with_extension("antigo"));
            }
            t.changed = list.iter().any(Option::is_some);
            t.list = list;
        }
        t.file = Some(file);
        t
    }

    pub fn get(&self, space: usize) -> Option<&Track> {
        self.list.get(space)?.as_ref()
    }

    /// Guarda na primeira vaga livre.
    pub fn add(&mut self, t: Track) -> Option<usize> {
        let space = self.list.iter().position(Option::is_none)?;
        self.list[space] = Some(t);
        self.touch();
        Some(space)
    }

    pub fn beat(&mut self, space: usize, best: Best) {
        if let Some(t) = self.list.get_mut(space).and_then(Option::as_mut) {
            t.best = Some(best);
            self.touch();
        }
    }

    pub fn remove(&mut self, space: usize) -> bool {
        let gone = self.list.get_mut(space).and_then(Option::take).is_some();
        if gone {
            self.touch();
        }
        gone
    }

    fn touch(&mut self) {
        (self.changed, self.unsaved) = (true, true);
    }

    /// A lista, quando mudou, para o menu mostrar.
    pub fn news(&mut self) -> Option<Vec<Line>> {
        let line = |(space, t): (usize, &Option<Track>)| {
            let t = t.as_ref()?;
            Some(Line { space, name: t.name, best: t.best.as_ref().map(|b| [true, false].map(|comma| fixed(clock(b.ms, comma)))) })
        };
        std::mem::take(&mut self.changed).then(|| self.list.iter().enumerate().filter_map(line).collect())
    }

    /// Começa a gravar o que mudou, uma gravação de cada vez. Devolve um aviso se a última falhou.
    pub fn tick(&mut self) -> Option<&'static str> {
        let done = self.job.take_if(|j| j.is_finished()).map(|j| j.join().unwrap_or(false));
        if self.unsaved && self.job.is_none() && let Some(file) = self.file.clone() {
            self.unsaved = false;
            let bytes = write(&self.list);
            self.job = std::thread::Builder::new().name("maresia-pistas".into()).spawn(move || save(&file, &bytes)).ok();
        }
        (done == Some(false)).then_some("Pistas guardadas só até fechar o jogo")
    }
}

impl Drop for Tracks {
    fn drop(&mut self) {
        // A thread roda código deste mod: ele não pode sair da memória antes dela.
        if let Some(job) = self.job.take() {
            let _ = job.join();
        }
        if self.unsaved && let Some(file) = &self.file {
            save(file, &write(&self.list));
        }
    }
}
