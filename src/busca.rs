//! Buscar em tudo: o teclado na tela e a procura, sem acento e nos dois idiomas.

use crate::catalogo::{self, Entry};

/// Linhas do teclado, de cima para baixo; a primeira linha da página é o texto escrito.
pub const KEYS: [&str; 4] = ["1234567890", "QWERTYUIOP", "ASDFGHJKL\u{8}", "ZXCVBNM "];
/// Quantas linhas da página são do teclado; os resultados vêm depois.
pub const HEAD: usize = KEYS.len() + 1;
const FIRST: usize = 2;
const COLUMNS: usize = 10;
/// O espaço ocupa da oitava coluna até o fim.
const SPACE: usize = 7;
const LONGEST: usize = 24;
const MOST: usize = 50;

/// O que foi escrito e onde está o destaque no teclado.
#[derive(Clone, Default)]
pub struct Typing {
    pub text: String,
    pub column: usize,
}

impl Typing {
    /// A linha onde o destaque começa.
    pub const fn start() -> usize {
        FIRST
    }

    /// Qual tecla da linha está escolhida.
    pub fn on(&self, line: usize) -> usize {
        self.column.min(KEYS[line].len() - 1)
    }

    pub fn step(&mut self, line: usize, right: bool) {
        let (n, at) = (KEYS[line].len(), self.on(line));
        self.column = if right { (at + 1) % n } else { (at + n - 1) % n };
    }

    /// Aperta a tecla escolhida.
    pub fn press(&mut self, line: usize) -> bool {
        KEYS[line].chars().nth(self.on(line)).is_some_and(|c| self.put(c))
    }

    /// Escreve uma letra, ou apaga a última. Devolve se algo mudou.
    pub fn put(&mut self, c: char) -> bool {
        match c {
            '\u{8}' => self.text.pop().is_some(),
            ' ' if self.text.is_empty() || self.text.ends_with(' ') => false,
            c if self.text.len() < LONGEST => {
                self.text.push(c.to_ascii_lowercase());
                true
            }
            _ => false,
        }
    }
}

/// Onde a tecla `i` da linha fica, em colunas: começo e largura.
pub fn place(line: &str, i: usize) -> (f32, f32) {
    let wide = if line.len() < COLUMNS && i == SPACE { COLUMNS - SPACE } else { 1 };
    (i as f32, wide as f32)
}

/// Minúsculas, sem acento, e um espaço no lugar do que não é letra nem número.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            '\'' | '’' => continue,
            _ => ' ',
        };
        if c != ' ' || !out.ends_with(' ') {
            out.push(c);
        }
    }
    out.trim().to_owned()
}

/// Quanto menor, mais em cima; `None` se alguma palavra não aparece.
fn score(e: &Entry, query: &str, tight: &str, words: &[&str]) -> Option<u8> {
    let name = |(n, joined): (&String, &String)| {
        if n.starts_with(query) {
            0
        } else if words.iter().all(|w| n.split(' ').any(|p| p.starts_with(w))) {
            1
        } else if words.iter().all(|w| n.contains(w)) || joined.contains(tight) {
            2
        } else {
            9
        }
    };
    let best = e.names.iter().zip(&e.joined).map(name).min().unwrap_or(9);
    if best < 9 {
        return Some(best);
    }
    // Uma letra solta acharia quase tudo pela explicação.
    let deep = query.len() > 2
        && words.iter().all(|w| {
            let mut texts = e.names.iter().chain([&e.rest]);
            texts.any(|t| t.split(' ').any(|p| p.starts_with(w)))
        });
    deep.then_some(3)
}

/// As linhas do menu que combinam com o texto, as melhores primeiro.
pub fn search(text: &str) -> Vec<&'static Entry> {
    let query = plain(text);
    if query.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = query.split(' ').collect();
    let tight = query.replace(' ', "");
    let mut found: Vec<(u8, &Entry)> =
        catalogo::all().entries.iter().filter_map(|e| Some((score(e, &query, &tight, &words)?, e))).collect();
    // Ordem estável: dentro da mesma nota, a do menu.
    found.sort_by_key(|f| f.0);
    found.into_iter().take(MOST).map(|f| f.1).collect()
}

/// Se um nome fora do catálogo combina com o texto.
pub fn fits(text: &str, label: &str) -> bool {
    let (query, name) = (plain(text), plain(label));
    !query.is_empty() && query.split(' ').all(|w| name.contains(w))
}
