//! O teclado da busca na tela: o que foi escrito e as teclas, com a escolhida em destaque.

use crate::busca::{KEYS, place};
use crate::idioma::Lang;
use crate::menu::Keys;
use crate::temas::Theme;
use crate::icones::Icon;
use crate::tinta::{Align, Face, Ink, Kit, mix};

/// `area`: começo, fim, meio e altura da linha.
#[allow(clippy::too_many_arguments)]
pub fn draw(k: &mut Kit, keys: &Keys, theme: &Theme, area: [f32; 4], u: f32, lang: Lang) {
    let Theme { accent, on, muted, .. } = *theme;
    let [left, right, mid, row] = area;
    let h = (row - 6.0 * u).round();
    let y = (mid - h * 0.5).round();
    match keys {
        Keys::Field(text) => {
            k.rect(left, y, right - left, h, 10.0 * u, theme.veil(0.08));
            let empty = text.is_empty();
            let shown = if empty { lang.text("Escreva o nome") } else { text };
            let ink = if empty { muted } else { theme.text };
            let shown = k.fit(Face::Semi, 18.0 * u, shown, right - left - 40.0 * u);
            let wide = k.text(Face::Semi, 18.0 * u, left + 16.0 * u, mid, &shown, ink, Align::Left);
            if !empty {
                k.rect(left + 19.0 * u + wide, y + 8.0 * u, 2.0 * u, h - 16.0 * u, 1.0 * u, accent[0]);
            }
        }
        Keys::Line(line, chosen) => {
            let line = KEYS[*line];
            let step = (right - left) / 10.0;
            for (i, c) in line.chars().enumerate() {
                let (at, wide) = place(line, i);
                let (x, w) = ((left + at * step + 2.0 * u).round(), (wide * step - 4.0 * u).round());
                let here = *chosen == Some(i);
                if here {
                    k.rect(x, y, w, h, 9.0 * u, Ink::Across(accent[0], accent[1]));
                } else {
                    k.rect(x, y, w, h, 9.0 * u, theme.veil(0.07));
                }
                let ink = if here { on } else { mix(muted, theme.text, 0.7) };
                let cx = x + w * 0.5;
                match c {
                    ' ' => {
                        k.text(Face::Semi, 14.0 * u, cx, mid, lang.text("Espaço"), ink, Align::Centre);
                    }
                    '\u{8}' => k.icon(Icon::Left, cx, mid, 18.0 * u, 2.6, ink),
                    c => {
                        k.text(Face::Semi, 17.0 * u, cx, mid, c.encode_utf8(&mut [0; 4]), ink, Align::Centre);
                    }
                }
            }
        }
    }
}
