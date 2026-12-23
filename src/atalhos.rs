//! Atalhos: nomes dos botões e das teclas, e o que cada um pode ou não ser.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use pengvin_mod::input::*;

/// O que abre e fecha o menu de fábrica, na ordem em que os botões forem apertados.
pub const CHORDS: [u32; 3] = [
    PAD_RIGHT_SHOULDER | PAD_DPAD_RIGHT,
    PAD_LEFT_SHOULDER | PAD_DPAD_RIGHT,
    PAD_RIGHT_SHOULDER | PAD_VIEW,
];
/// Segurar isto sempre abre, mesmo com o atalho trocado: ninguém fica sem o menu.
pub const RESCUE: u32 = PAD_RIGHT_SHOULDER | PAD_VIEW;
pub const MOST: usize = 16;
const MOST_BUTTONS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Pad(u32),
    Key(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bind {
    pub press: Press,
    /// A chave da linha, como em `catalogo`.
    pub key: String,
}

/// O texto vira fixo: as linhas do menu só guardam textos que duram para sempre. São poucos.
pub fn fixed(text: String) -> &'static str {
    static KNOWN: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Mutex::default);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = known.get(&text) {
        return t;
    }
    let forever: &'static str = Box::leak(text.clone().into_boxed_str());
    known.insert(text, forever);
    forever
}

const BUTTONS: [(u32, &str); 14] = [
    (PAD_LEFT_SHOULDER, "LB"), (PAD_RIGHT_SHOULDER, "RB"), (PAD_VIEW, "View"), (PAD_MENU, "Menu"),
    (PAD_LEFT_THUMB, "LS"), (PAD_RIGHT_THUMB, "RS"),
    (PAD_DPAD_UP, "Cima"), (PAD_DPAD_DOWN, "Baixo"), (PAD_DPAD_LEFT, "Esquerda"), (PAD_DPAD_RIGHT, "Direita"),
    (PAD_A, "A"), (PAD_B, "B"), (PAD_X, "X"), (PAD_Y, "Y"),
];

fn key_name(vk: u8) -> String {
    let name = match vk {
        VK_SPACE => "Espaço",
        VK_TAB => "Tab",
        VK_CAPITAL => "Caps Lock",
        VK_PAUSE => "Pause",
        VK_PRIOR => "PgUp",
        VK_NEXT => "PgDn",
        VK_END => "End",
        VK_HOME => "Home",
        VK_LEFT => "Esquerda",
        VK_UP => "Cima",
        VK_RIGHT => "Direita",
        VK_DOWN => "Baixo",
        VK_INSERT => "Insert",
        VK_DELETE => "Delete",
        VK_0..=VK_9 | VK_A..=VK_Z => return char::from(vk).to_string(),
        VK_NUMPAD0..=VK_NUMPAD9 => return format!("Num {}", vk - VK_NUMPAD0),
        VK_MULTIPLY => "Num *",
        VK_ADD => "Num +",
        VK_SUBTRACT => "Num -",
        VK_DECIMAL => "Num .",
        VK_DIVIDE => "Num /",
        VK_F1..=0x87 => return format!("F{}", vk - VK_F1 + 1),
        _ => return format!("Tecla {vk}"),
    };
    name.to_owned()
}

/// "LB + X" ou "F9", com as setas no idioma do menu.
pub fn name(press: Press, lang: crate::idioma::Lang) -> &'static str {
    fixed(match press {
        Press::Pad(bits) => BUTTONS
            .iter()
            .filter(|b| bits & b.0 != 0)
            .map(|b| lang.text(b.1))
            .collect::<Vec<_>>()
            .join(" + "),
        Press::Key(vk) => match key_name(vk) {
            n if n.starts_with("Tecla ") => n.replace("Tecla", lang.text("Tecla")),
            n => lang.text(fixed(n)).to_owned(),
        },
    })
}

/// Um atalho que contém o outro dispararia os dois.
pub const fn clash(a: u32, b: u32) -> bool {
    a & b == a || a & b == b
}

/// O que impede este botão ou tecla de ser um atalho, qualquer que seja.
pub fn refused(press: Press) -> Option<&'static str> {
    match press {
        Press::Pad(b) if b & PAD_MENU != 0 => Some("O botão Menu é do jogo; escolha outro"),
        Press::Pad(b) if b.count_ones() > MOST_BUTTONS => Some("Use até três botões"),
        Press::Key(VK_W | VK_A | VK_S | VK_D) => Some("W, A, S e D são para andar; escolha outra tecla"),
        Press::Key(VK_F6 | VK_F7 | VK_F8) => Some("F6, F7 e F8 já são do Maresia"),
        Press::Key(VK_ESCAPE | VK_RETURN | VK_BACK | VK_SHIFT | VK_CONTROL | VK_MENU | VK_LSHIFT..=VK_RMENU) => {
            Some("Esta tecla não serve; escolha outra")
        }
        _ => None,
    }
}

/// O que o jogo perde com este atalho. Os usos vêm das listas de comandos do PengVIn (`rico`).
pub fn warning(press: Press) -> Option<&'static str> {
    match press {
        Press::Pad(b) if b.count_ones() > 1 => None,
        Press::Pad(PAD_Y) => Some("No jogo, Y entra e sai do veículo: deixa de funcionar lá"),
        Press::Pad(PAD_A) => Some("No jogo, A pula: deixa de funcionar lá"),
        Press::Pad(PAD_LEFT_THUMB) => Some("No jogo, LS corre: deixa de funcionar lá"),
        Press::Pad(PAD_RIGHT_SHOULDER) => Some("No jogo, RB é a cobertura: deixa de funcionar lá"),
        Press::Pad(_) => Some("O jogo usa este botão sozinho: deixa de funcionar lá"),
        Press::Key(VK_SPACE | VK_TAB | VK_CAPITAL | VK_LEFT..=VK_DOWN | VK_0..=VK_9 | VK_A..=VK_Z | VK_F1) => {
            Some("O jogo pode usar esta tecla: deixa de funcionar lá")
        }
        Press::Key(_) => None,
    }
}
