//! O que a corrida e o dublê mostram na tela: contagem, tempo ao vivo, diferença e o cartão do fim.

use crate::cartoes::card;
use crate::corrida::{Card, Live, Outcome};
use crate::duble::Tally;
use crate::icones::Icon;
use crate::idioma::Lang;
use crate::menu::Hud;
use crate::pistas::clock;
use crate::temas::Theme;
use crate::tinta::{Align, Face, Ink, Kit, Rgba, fade, rgb};

const GOOD: Rgba = rgb(0x5BE08A);
const TOP: f32 = 62.0;

/// "+0,8 s" ou "-0,3 s", em décimos.
pub fn gap(tenths: i32, comma: bool) -> String {
    let sign = if tenths > 0 { "+" } else if tenths < 0 { "-" } else { "" };
    let dot = if comma { ',' } else { '.' };
    format!("{sign}{}{dot}{} s", tenths.abs() / 10, tenths.abs() % 10)
}

fn metres(tenths: i32, comma: bool) -> String {
    format!("{}{}{} m", tenths / 10, if comma { ',' } else { '.' }, tenths % 10)
}

/// Desenha o que houver e devolve quanto os avisos precisam descer.
pub fn draw(k: &mut Kit, hud: &Hud, theme: &Theme, u: f32, size: (f32, f32), lang: Lang, calm: bool) -> f32 {
    // O cartão da cena ou do desafio do dia usa o primeiro lugar.
    let top = if hud.job.is_some() { TOP + 50.0 } else { TOP };
    let mut y = top;
    if let Some(c) = &hud.finish {
        y += finish(k, c, theme, u, (size.0, top), lang, calm);
    } else if let Some(r) = &hud.race {
        y += live(k, r, theme, u, (size.0, top), lang);
        if let Some(n) = r.count {
            count(k, n, theme, u, size, lang);
        }
    }
    if let Some(t) = &hud.stunt {
        y += stunt(k, t, theme, u, size.0, y, lang);
    }
    y - TOP
}

fn count(k: &mut Kit, n: u8, theme: &Theme, u: f32, (width, height): (f32, f32), lang: Lang) {
    let d = (150.0 * u).round();
    let (x, y) = (((width - d) * 0.5).round(), (height * 0.30 - d * 0.5).round());
    card(k, x, y, d, d, d * 0.5, u, theme);
    let (cx, cy, r) = (x + d * 0.5, y + d * 0.5, d * 0.5 - 9.0 * u);
    let full = f32::from(3 - n.min(3)) / 3.0;
    k.arc(cx, cy, r, 7.0 * u, 0.0, 1.0, theme.veil(0.12), theme.veil(0.12));
    if full > 0.0 {
        k.arc(cx, cy, r, 7.0 * u, 0.0, full, theme.accent[0], theme.accent[1]);
    }
    if n == 0 {
        k.text(Face::Bold, 44.0 * u, cx, cy, lang.text("VAI!"), theme.tint, Align::Centre);
    } else {
        k.text(Face::Bold, 78.0 * u, cx, cy, &n.to_string(), theme.text, Align::Centre);
    }
}

/// Texto em que cada algarismo tem a mesma largura: o número muda sem tremer. Devolve a largura.
fn steady(k: &mut Kit, px: f32, x: f32, cy: f32, text: &str, ink: Rgba) -> f32 {
    let cell = k.width(Face::Bold, px, "0", 0.0);
    let mut at = x;
    for c in text.chars() {
        let mut b = [0; 4];
        let s: &str = c.encode_utf8(&mut b);
        let w = if c.is_ascii_digit() { cell } else { k.width(Face::Bold, px, s, 0.0) };
        k.text(Face::Bold, px, at + w * 0.5, cy, s, ink, Align::Centre);
        at += w;
    }
    at - x
}

fn live(k: &mut Kit, r: &Live, theme: &Theme, u: f32, (width, top): (f32, f32), lang: Lang) -> f32 {
    let comma = lang == Lang::Portuguese;
    let (w, h) = ((330.0 * u).round(), (52.0 * u).round());
    let (x, y) = (((width - w) * 0.5).round(), (top * u).round());
    card(k, x, y, w, h, h * 0.5, u, theme);
    let mid = y + h * 0.5;
    let (icon, ink) = if r.fair { (Icon::Flag, theme.tint) } else { (Icon::Warn, theme.trouble) };
    k.icon(icon, x + 27.0 * u, mid, 19.0 * u, 2.2, ink);
    steady(k, 25.0 * u, x + 46.0 * u, mid, &clock(r.time * 100, comma), theme.text);
    if r.fair {
        if let Some(d) = r.delta.filter(|_| r.count.is_none()) {
            let ink = if d <= 0 { GOOD } else { theme.trouble };
            k.rect(x + 143.0 * u, mid - 15.0 * u, 88.0 * u, 30.0 * u, 15.0 * u, fade(ink, 0.17));
            k.text(Face::Bold, 17.0 * u, x + 187.0 * u, mid, &gap(d, comma), ink, Align::Centre);
        }
    } else {
        k.text(Face::Semi, 14.0 * u, x + 187.0 * u, mid, lang.text("Não vale"), theme.trouble, Align::Centre);
    }
    let left = if r.left >= 1000 {
        format!("{}{}{} km", r.left / 1000, if comma { ',' } else { '.' }, r.left % 1000 / 100)
    } else {
        format!("{} m", r.left)
    };
    k.text(Face::Semi, 15.0 * u, x + w - 20.0 * u, mid, &left, theme.muted, Align::Right);
    62.0
}

fn finish(k: &mut Kit, c: &Card, theme: &Theme, u: f32, (width, top): (f32, f32), lang: Lang, calm: bool) -> f32 {
    let comma = lang == Lang::Portuguese;
    let show = if calm { 1.0 } else { f32::from(c.show) / 20.0 };
    let (w, h) = ((400.0 * u).round(), (132.0 * u).round());
    let (x, y) = (((width - w) * 0.5).round(), (top * u - (1.0 - show) * 14.0 * u).round());
    k.alpha = show;
    card(k, x, y, w, h, 22.0 * u, u, theme);
    let best = matches!(c.result, Outcome::First | Outcome::Record);
    let (icon, title) = match c.result {
        Outcome::First => (Icon::Trophy, "Primeira volta gravada"),
        Outcome::Record => (Icon::Trophy, "Novo recorde!"),
        Outcome::Slower => (Icon::Flag, "Chegada"),
        Outcome::Helped => (Icon::Warn, "Com ajuda, não vale recorde"),
    };
    let (cx, cy) = (x + 48.0 * u, y + h * 0.5);
    let back: Ink = if best { Ink::Down(theme.accent[0], theme.accent[1]) } else { theme.veil(0.12).into() };
    k.dot(cx, cy, 28.0 * u, back);
    k.icon(icon, cx, cy, 30.0 * u, 2.0, if best { theme.on } else { theme.tint });
    let left = x + 94.0 * u;
    k.text(Face::Bold, 18.0 * u, left, y + 27.0 * u, lang.text(title), if best { theme.tint } else { theme.text }, Align::Left);
    let wide = steady(k, 38.0 * u, left, y + 65.0 * u, &clock(c.ms, comma), theme.text);
    if let Some(d) = c.diff {
        let tenths = (d as f32 / 100.0).round() as i32;
        let ink = if d <= 0 { GOOD } else { theme.trouble };
        k.text(Face::Bold, 20.0 * u, left + wide + 18.0 * u, y + 67.0 * u, &gap(tenths, comma), ink, Align::Left);
    }
    let name = k.fit(Face::Medium, 15.0 * u, c.name, w - 114.0 * u);
    k.text(Face::Medium, 15.0 * u, left, y + 104.0 * u, &name, theme.muted, Align::Left);
    k.alpha = 1.0;
    142.0
}

fn stunt(k: &mut Kit, t: &Tally, theme: &Theme, u: f32, width: f32, top: f32, lang: Lang) -> f32 {
    let comma = lang == Lang::Portuguese;
    let (w, h) = ((330.0 * u).round(), (78.0 * u).round());
    let (x, y) = (((width - w) * 0.5).round(), (top * u).round());
    card(k, x, y, w, h, 20.0 * u, u, theme);
    k.icon(Icon::Wheel, x + 32.0 * u, y + h * 0.5, 27.0 * u, 2.1, if t.helped { theme.trouble } else { theme.tint });
    let row = |k: &mut Kit, cy: f32, label: &'static str, v: Option<[i32; 2]>, ink: Rgba| {
        k.text(Face::Medium, 14.5 * u, x + 62.0 * u, cy, lang.text(label), theme.muted, Align::Left);
        let show = |i: usize| v.map_or_else(|| "-".to_owned(), |v| metres(v[i], comma));
        k.icon(Icon::Ruler, x + 141.0 * u, cy, 15.0 * u, 2.2, theme.muted);
        k.text(Face::Bold, 17.0 * u, x + 224.0 * u, cy, &show(0), ink, Align::Right);
        k.icon(Icon::Jump, x + 243.0 * u, cy, 14.0 * u, 2.4, theme.muted);
        k.text(Face::Bold, 17.0 * u, x + w - 18.0 * u, cy, &show(1), ink, Align::Right);
    };
    let ahead = !t.helped && matches!((t.now, t.best), (Some(n), Some(b)) if n[0] >= b[0]);
    let now = if t.helped { "Não vale" } else { "Agora" };
    row(k, y + 25.0 * u, now, t.now, if ahead { GOOD } else { theme.text });
    row(k, y + 53.0 * u, "Melhor", t.best, theme.text);
    88.0
}
