//! O cartão com a nota da fuga, no estilo dos outros de `cartoes.rs`.

use crate::cartoes::{card, presence};
use crate::fuga::{Card, Grade, minutes};
use crate::icones::Icon;
use crate::idioma::Lang;
use crate::temas::Theme;
use crate::tinta::{Align, Face, Ink, Kit, Rgba, fade, mix, rgb};

/// Segundos na tela.
pub const TIME: f32 = 9.0;
const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 194.0;
const TOP: f32 = 64.0;
/// Quando tudo já entrou e nada mais se mexe.
const SETTLED: f32 = 1.3;

/// Parado, a idade é sempre a mesma: o quadro sai igual e nada é refeito. `calm`: sem entrada animada.
pub fn settle(age: f32, calm: bool) -> f32 {
    if calm || (SETTLED..TIME - 0.3).contains(&age) { TIME * 0.5 } else { age }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn colour(grade: Grade, theme: &Theme) -> [Rgba; 2] {
    match grade {
        Grade::S => [rgb(0xFFE08A), rgb(0xFFA62B)],
        Grade::A | Grade::B => theme.accent,
        Grade::C => [theme.tint, theme.tint],
        Grade::D => [theme.muted, theme.muted],
    }
}

/// Faixas pretas em cima e embaixo; `show` de 0 a 1.
pub fn bars(k: &mut Kit, show: f32, width: f32, height: f32) {
    let h = (height * 0.075 * show).round();
    if h < 1.0 {
        return;
    }
    k.rect(0.0, 0.0, width, h, 0.0, rgb(0x000000));
    k.rect(0.0, height - h, width, h, 0.0, rgb(0x000000));
}

/// Devolve onde os avisos podem começar, embaixo dele.
#[allow(clippy::too_many_arguments)]
pub fn draw(k: &mut Kit, c: &Card, age: f32, theme: &Theme, u: f32, width: f32, below: f32, miles: bool, lang: Lang) -> f32 {
    let show = presence(age, TIME);
    let (w, h) = ((WIDTH * u).round(), (HEIGHT * u).round());
    let (x, y) = (((width - w) * 0.5).round(), ((TOP + below) * u - (1.0 - show) * 18.0 * u).round());
    let grade = c.grade();
    let [light, deep] = colour(grade, theme);
    k.alpha = show;
    card(k, x, y, w, h, 18.0 * u, u, theme);

    // A nota, com um anel que enche até os pontos.
    let (cx, cy, r) = (x + 92.0 * u, y + h * 0.5, 62.0 * u);
    let fill = ease((age - 0.2) / 0.9) * c.points as f32 / 100.0;
    k.glow(cx, cy, r * 1.5, r * 1.5, fade(deep, 0.20));
    let base = mix(theme.panel[0], theme.veil, 0.13);
    k.arc(cx, cy, r, 9.0 * u, 0.0, 1.0, base, base);
    if fill > 0.004 {
        let end = mix(light, deep, fill);
        k.arc(cx, cy, r, 9.0 * u, 0.0, fill, light, end);
        let on = |f: f32| {
            let (sin, cos) = (f * std::f32::consts::TAU).sin_cos();
            (cx + sin * (r - 4.5 * u), cy - cos * (r - 4.5 * u))
        };
        let (a, b) = (on(0.0), on(fill));
        k.bead(a.0, a.1, 4.5 * u, light);
        k.bead(b.0, b.1, 4.5 * u, end);
    }
    let pop = ease((age - 0.05) / 0.35);
    k.alpha = show * pop;
    k.text(Face::Bold, 62.0 * u, cx, cy - 6.0 * u, grade.name(), Ink::Down(light, deep), Align::Centre);
    k.text(Face::Semi, 13.0 * u, cx, cy + 33.0 * u, &format!("{} pts", c.points), theme.muted, Align::Centre);
    k.alpha = show;

    // Título e estrelas.
    let left = x + 184.0 * u;
    let right = x + w - 24.0 * u;
    k.text(Face::Bold, 22.0 * u, left, y + 32.0 * u, lang.text("Você escapou"), theme.text, Align::Left);
    for i in 0..6 {
        let on = i < c.tally.stars;
        let sx = right - (5 - i) as f32 * 22.0 * u - 9.0 * u;
        k.icon(Icon::Star, sx, y + 32.0 * u, 18.0 * u, if on { 2.8 } else { 1.8 }, if on { rgb(0xFFC24A) } else { theme.veil(0.20) });
    }

    let comma = |s: String| if lang == Lang::English { s } else { s.replace('.', ",") };
    // Seis números em duas linhas.
    let t = &c.tally;
    let (far, top) = if miles {
        (format!("{:.1} mi", t.far / 1609.344), format!("{:.0} mph", t.top * 2.236_936))
    } else {
        (format!("{:.1} km", t.far / 1000.0), format!("{:.0} km/h", t.top * 3.6))
    };
    let cells = [
        ("Tempo", minutes(t.time)), ("Distância", comma(far)), ("Máxima", top),
        ("Batidas", t.hits.to_string()), ("Viaturas perto", t.cops.to_string()),
        (if c.record { "Recorde anterior" } else { "Recorde" }, c.best.map_or_else(|| "-".to_owned(), |b| format!("{} {b}", Grade::of(b).name()))),
    ];
    let col = (right - left) / 3.0;
    for (i, (name, value)) in cells.iter().enumerate() {
        let (cx, cy) = (left + (i % 3) as f32 * col, y + (66.0 + (i / 3) as f32 * 45.0) * u);
        let room = col - 8.0 * u;
        k.text(Face::Medium, 13.0 * u, cx, cy, &k.fit(Face::Medium, 13.0 * u, lang.text(name), room), theme.muted, Align::Left);
        k.text(Face::Bold, 17.5 * u, cx, cy + 19.0 * u, &k.fit(Face::Bold, 17.5 * u, value, room), theme.text, Align::Left);
    }

    // Uma linha só para dizer se valeu.
    let foot = y + h - 23.0 * u;
    let (icon, text, ink) = if !c.fair {
        (Icon::Info, "Com ajuda do mod, não vale recorde", theme.muted)
    } else if c.record {
        (Icon::Trophy, "Novo recorde", light)
    } else {
        (Icon::Flag, "O recorde continua de pé", theme.muted)
    };
    k.icon(icon, left + 8.0 * u, foot, 17.0 * u, 2.2, ink);
    k.text(Face::Semi, 14.5 * u, left + 24.0 * u, foot, lang.text(text), ink, Align::Left);
    k.alpha = 1.0;
    y + h + 14.0 * u
}
