//! O que aparece solto na tela, fora do painel: avisos, hora e posição, foto do veículo, velocímetro
//! e o cartão de boas-vindas.

use pengvin_mod::vehicles::Vehicle;

use crate::cenas::Job;
use crate::icones::{self, Icon, Mood};
use crate::idioma::Lang;
use crate::menu::{Hud, Toast, WELCOME_TIME, car_category};
use crate::temas::Theme;
use crate::tinta::{Align, Face, Ink, Kit, Rgba, fade, mix, rgb};

const BLACK: Rgba = rgb(0x000000);

/// De 0 a 1 na entrada, 1 parado, de volta a 0 na saída.
pub(crate) fn presence(age: f32, length: f32) -> f32 {
    let show = (age / 0.18).min((length - age) / 0.25).clamp(0.0, 1.0);
    show * show * (3.0 - 2.0 * show)
}

/// Um cartão parado tem sempre a mesma idade: assim o quadro sai igual e nada é refeito.
pub fn settle(age: f32, length: f32) -> f32 {
    if presence(age, length) >= 1.0 { length * 0.5 } else { age }
}

/// Fundo com sombra e fio de luz, a base de todos os cartões.
#[allow(clippy::too_many_arguments)]
pub(crate) fn card(k: &mut Kit, x: f32, y: f32, w: f32, h: f32, r: f32, u: f32, theme: &Theme) {
    k.blur(x, y + 5.0 * u, w, h, r, 16.0 * u, fade(BLACK, 0.45));
    k.rect(x, y, w, h, r, Ink::Down(fade(theme.panel[0], 0.94), fade(theme.panel[1], 0.94)));
    k.ring(x, y, w, h, r, u.max(1.0), Ink::Down(theme.veil(0.24), theme.veil(0.08)));
}

/// Avisos com o menu fechado, o mais antigo em cima; quando ele sai, os outros sobem no lugar.
pub fn notices(k: &mut Kit, toasts: &[Toast], theme: &Theme, u: f32, width: f32, top: f32) {
    let mut y = top;
    for t in toasts {
        let show = presence(t.age, t.length);
        k.alpha = show;
        let px = 17.0 * u;
        let lines = k.wrap(Face::Semi, px, &t.text, (width * 0.6).min(620.0 * u));
        let wide = lines.iter().map(|l| k.width(Face::Semi, px, l, 0.0)).fold(0.0, f32::max);
        let h = ((46.0 + 22.0 * (lines.len() - 1) as f32) * u).round();
        let w = (wide + 78.0 * u).round();
        let x = ((width - w) * 0.5).round();
        let top = (y - (1.0 - show) * 16.0 * u).round();
        card(k, x, top, w, h, 23.0 * u, u, theme);
        let (cx, mid) = (x + 25.0 * u, top + h * 0.5);
        let (back, ink) = match t.mood {
            Mood::Done => (Ink::Down(theme.accent[0], theme.accent[1]), theme.on),
            Mood::News => (theme.veil(0.13).into(), theme.tint),
            Mood::Trouble => (fade(theme.trouble, 0.22).into(), theme.trouble),
        };
        k.dot(cx, mid, 16.0 * u, back);
        k.icon(t.icon, cx, mid, 19.0 * u, 2.1, ink);
        for (i, l) in lines.iter().enumerate() {
            let ly = mid + (i as f32 - (lines.len() - 1) as f32 * 0.5) * 22.0 * u;
            k.text(Face::Semi, px, x + 52.0 * u, ly, l, theme.text, Align::Left);
        }
        y += (h + 10.0 * u) * show;
    }
    k.alpha = 1.0;
}

/// Hora e posição, no alto da tela.
pub fn hud_info(k: &mut Kit, hud: &Hud, theme: &Theme, u: f32, width: f32, lang: Lang) {
    let px = 15.0 * u;
    let mut parts: Vec<(Icon, String)> = Vec::new();
    if let Some((h, m)) = hud.clock {
        parts.push((Icon::Clock, format!("{h:02}:{m:02}")));
    }
    if let Some([x, y, z]) = hud.at {
        parts.push((Icon::Pin, format!("{x:.0}   {y:.0}   {z:.0}")));
    }
    let info = !parts.is_empty();
    if let Some(job) = hud.job {
        // Abaixo da hora e da posição, quando elas estão na tela.
        job_card(k, job, theme, u, width, if info { 62.0 } else { 18.0 }, lang);
    }
    if !info {
        return;
    }
    let wide: Vec<f32> = parts.iter().map(|p| k.width(Face::Semi, px, &p.1, 0.0) + 24.0 * u).collect();
    let w = (wide.iter().sum::<f32>() + 32.0 * u + 24.0 * u * (parts.len() - 1) as f32).round();
    let (x, y, h) = (((width - w) * 0.5).round(), (18.0 * u).round(), (36.0 * u).round());
    card(k, x, y, w, h, h * 0.5, u, theme);
    let mut at = x + 16.0 * u;
    for ((icon, text), wide) in parts.iter().zip(wide) {
        if at > x + 20.0 * u {
            k.rect(at - 12.0 * u, y + 10.0 * u, 1.0, h - 20.0 * u, 0.0, theme.veil(0.16));
        }
        k.icon(*icon, at + 8.0 * u, y + h * 0.5, 17.0 * u, 2.2, theme.tint);
        k.text(Face::Semi, px, at + 24.0 * u, y + h * 0.5, text, theme.text, Align::Left);
        at += wide + 24.0 * u;
    }
}

/// A cena sendo montada, com uma barra; ou o desafio do dia, com uma seta para a chegada.
fn job_card(k: &mut Kit, job: Job, theme: &Theme, u: f32, width: f32, top: f32, lang: Lang) {
    let px = 16.0 * u;
    let (text, more) = match job {
        Job::Build(name, share) => (lang.text(name).to_owned(), format!("{share}%")),
        Job::Race { secs, tens, .. } => {
            let far = tens as f32 * 10.0;
            (format!("{}:{:02}", secs / 60, secs % 60), if far < 1000.0 { format!("{far:.0} m") } else { format!("{:.1} km", far / 1000.0) })
        }
    };
    let (a, b) = (k.width(Face::Semi, px, &text, 0.0), k.width(Face::Semi, px, &more, 0.0));
    let (h, w) = ((40.0 * u).round(), (a + b + 84.0 * u).round());
    let (x, y) = (((width - w) * 0.5).round(), (top * u).round());
    card(k, x, y, w, h, h * 0.5, u, theme);
    let (cx, cy) = (x + 26.0 * u, y + h * 0.5);
    match job {
        Job::Build(_, share) => {
            k.icon(Icon::Camera, cx, cy, 18.0 * u, 2.2, theme.tint);
            let long = w - 40.0 * u;
            k.rect(x + 20.0 * u, y + h - 6.0 * u, long, 2.0 * u, u, theme.veil(0.12));
            k.rect(x + 20.0 * u, y + h - 6.0 * u, long * f32::from(share) / 100.0, 2.0 * u, u, theme.tint);
        }
        Job::Race { turn, .. } => {
            let (sin, cos) = (f32::from(turn) / 8.0 * std::f32::consts::PI).sin_cos();
            // Um ponto do desenho da seta, que nasce apontando para cima.
            let at = |right: f32, up: f32| (cx + (right * cos + up * sin) * u, cy + (right * sin - up * cos) * u);
            for (from, to) in [((0.0, -9.0), (0.0, 9.0)), ((-6.0, 3.0), (0.0, 9.0)), ((6.0, 3.0), (0.0, 9.0))] {
                k.thread(at(from.0, from.1), at(to.0, to.1), 2.4 * u, theme.tint);
            }
        }
    }
    k.text(Face::Semi, px, x + 44.0 * u, cy, &text, theme.text, Align::Left);
    k.text(Face::Semi, px, x + w - 22.0 * u - b, cy, &more, theme.muted, Align::Left);
}

/// O que mostrar da foto do veículo neste quadro.
#[derive(Clone, Copy)]
pub struct Slide {
    pub car: &'static Vehicle,
    pub canvas: u32,
    /// Altura dividida pela largura.
    pub ratio: f32,
    /// A foto anterior, por baixo, enquanto esta aparece.
    pub before: Option<u32>,
    pub show: f32,
}

impl PartialEq for Slide {
    fn eq(&self, o: &Self) -> bool {
        std::ptr::eq(self.car, o.car) && (self.canvas, self.ratio, self.before, self.show) == (o.canvas, o.ratio, o.before, o.show)
    }
}

pub const PHOTO_W: f32 = 440.0;

/// A foto do veículo escolhido, com nome e categoria. `x, y` é o canto de cima.
#[allow(clippy::too_many_arguments)]
pub fn photo(k: &mut Kit, p: &Slide, theme: &Theme, x: f32, y: f32, u: f32, corner: f32, cover: f32, lang: Lang) {
    let (w, tall, foot) = ((PHOTO_W * u).round(), (PHOTO_W * p.ratio * u).round(), (72.0 * u).round());
    let h = tall + foot;
    let whole = k.alpha;
    k.blur(x, y + 8.0 * u, w, h, corner, 26.0 * u, fade(BLACK, 0.5));
    k.rect(x, y, w, h, corner, Ink::Down(fade(theme.panel[0], cover), fade(theme.panel[1], cover)));
    if let Some(old) = p.before {
        k.art(old, x, y, w, tall);
    }
    k.alpha = whole * p.show;
    k.art(p.canvas, x, y, w, tall);
    k.alpha = whole;
    // O pé da foto escurece até o painel.
    let fall = (46.0 * u).round();
    k.rect(x, y + tall - fall, w, fall, 0.0, Ink::Down(fade(theme.panel[1], 0.0), fade(theme.panel[1], 0.75)));
    k.rect(x, y + tall, w, (2.0 * u).max(1.0), 0.0, Ink::Across(theme.accent[0], theme.accent[1]));
    let kind = car_category(p.car.category);
    let (cx, cy) = (x + 39.0 * u, y + tall + foot * 0.52);
    k.rect(cx - 20.0 * u, cy - 20.0 * u, 40.0 * u, 40.0 * u, 11.0 * u, fade(theme.tint, 0.16));
    k.icon(icones::named(kind), cx, cy, 25.0 * u, 1.9, theme.tint);
    let left = x + 73.0 * u;
    let name = k.fit(Face::Bold, 19.0 * u, p.car.name, w - 92.0 * u);
    k.text(Face::Bold, 19.0 * u, left, cy - 10.0 * u, &name, theme.text, Align::Left);
    k.text(Face::Medium, 14.5 * u, left, cy + 13.0 * u, lang.text(kind), theme.muted, Align::Left);
    k.ring(x, y, w, h, corner, u.max(1.0), Ink::Down(theme.veil(0.26), theme.veil(0.08)));
}

/// Velocímetro redondo. `right` é o canto direito dele; `kmh` já vem suavizado.
#[allow(clippy::too_many_arguments)]
pub fn gauge(k: &mut Kit, kmh: f32, miles: bool, hud: &Hud, theme: &Theme, u: f32, right: f32, bottom: f32) {
    // De baixo à esquerda até embaixo à direita, três quartos de volta.
    const FROM: f32 = -0.375;
    const SWEEP: f32 = 0.75;
    let (value, top, step, unit) = if miles { (kmh * 0.621_371, 200.0, 50, "mph") } else { (kmh, 320.0, 80, "km/h") };
    let d = (224.0 * u).round();
    let (x, y) = ((right - d).round(), (bottom - d).round());
    let (cx, cy) = (x + d * 0.5, y + d * 0.5);
    k.blur(x, y + 6.0 * u, d, d, d * 0.5, 24.0 * u, fade(BLACK, 0.5));
    k.rect(x, y, d, d, d * 0.5, Ink::Down(fade(theme.panel[0], 0.92), fade(theme.panel[1], 0.92)));
    k.ring(x, y, d, d, d * 0.5, u.max(1.0), Ink::Down(theme.veil(0.26), theme.veil(0.07)));

    let on = |f: f32, r: f32| {
        let (sin, cos) = ((FROM + SWEEP * f) * std::f32::consts::TAU).sin_cos();
        (cx + sin * r, cy - cos * r)
    };
    let full = (value / top).clamp(0.0, 1.0);
    let (r, t) = (d * 0.5 - 12.0 * u, 12.0 * u);
    let base = mix(theme.panel[0], theme.veil, 0.13);
    k.arc(cx, cy, r, t, FROM, FROM + SWEEP, base, base);
    for f in [0.0, 1.0] {
        let p = on(f, r - t * 0.5);
        k.bead(p.0, p.1, t * 0.5, base);
    }
    let end = mix(theme.accent[0], theme.accent[1], full);
    if full > 0.003 {
        let (a, b) = (on(0.0, r - t * 0.5), on(full, r - t * 0.5));
        k.glow(b.0, b.1, 24.0 * u, 24.0 * u, fade(end, 0.5));
        k.bead(a.0, a.1, t * 0.5, theme.accent[0]);
        k.arc(cx, cy, r, t, FROM, FROM + SWEEP * full, theme.accent[0], end);
        k.bead(b.0, b.1, t * 0.5, end);
        k.bead(b.0, b.1, t * 0.24, fade(rgb(0xFFFFFF), 0.92));
    }
    // Riscos: grandes com número, pequenos no meio.
    for i in 0..=16 {
        let f = i as f32 / 16.0;
        let big = i % 4 == 0;
        let c = if f <= full + 0.001 { theme.tint } else { theme.veil(if big { 0.42 } else { 0.22 }) };
        let (a, b) = (on(f, r - t - 7.0 * u), on(f, r - t - if big { 15.0 } else { 11.0 } * u));
        k.thread(a, b, 1.7 * u, c);
        if big {
            let p = on(f, r - t - 25.0 * u);
            k.text(Face::Semi, 11.5 * u, p.0, p.1, &(i / 4 * step).to_string(), theme.muted, Align::Centre);
        }
    }
    if let Some(rpm) = hud.rpm.map(|r| r.clamp(0.0, 1.0)) {
        // Rotação: um arco fino por dentro, vermelho perto do corte.
        let r = r - t - 2.0 * u;
        k.arc(cx, cy, r, 3.0 * u, FROM, FROM + SWEEP, theme.veil(0.10), theme.veil(0.10));
        let c = if rpm > 0.88 { theme.trouble } else { theme.tint };
        k.arc(cx, cy, r, 3.0 * u, FROM, FROM + SWEEP * rpm, fade(c, 0.35), c);
    }
    // Cada algarismo no seu lugar: com largura própria, o número treme.
    let px = 48.0 * u;
    let cell = k.width(Face::Bold, px, "0", 0.0) * 0.97;
    let digits = format!("{value:.0}");
    for (i, c) in digits.chars().enumerate() {
        let at = cx + (i as f32 - (digits.len() - 1) as f32 * 0.5) * cell;
        k.text(Face::Bold, px, at, cy + 9.0 * u, c.encode_utf8(&mut [0; 4]), theme.text, Align::Centre);
    }
    k.text(Face::Semi, 14.5 * u, cx, cy + 40.0 * u, unit, theme.muted, Align::Centre);
    if let Some(gear) = hud.gear {
        let (w, h) = (34.0 * u, 26.0 * u);
        let gy = cy + d * 0.5 - 40.0 * u;
        k.rect(cx - w * 0.5, gy - h * 0.5, w, h, 8.0 * u, fade(theme.tint, 0.18));
        let text = if gear == 0 { "R".to_owned() } else { gear.to_string() };
        k.text(Face::Bold, 16.0 * u, cx, gy, &text, theme.tint, Align::Centre);
    }
    // Ao lado da marcha, só quando há o que avisar: carro quase quebrando e nitro queimando.
    let low = cy + d * 0.5 - 40.0 * u;
    if hud.health.is_some_and(|h| h < 0.35) {
        k.icon(Icon::Wrench, cx - 34.0 * u, low, 18.0 * u, 2.2, theme.trouble);
    }
    if hud.nitro == Some(true) {
        k.icon(Icon::Flame, cx + 34.0 * u, low, 18.0 * u, 2.2, theme.tint);
    }
}

/// O que é novo nesta versão: poucas linhas, curtas.
pub const NEWS: [(Icon, &str); 6] = [
    (Icon::Clapper, "Diretor de cinema: suas perseguições, com cortes"),
    (Icon::Medal, "Fuga com nota: despiste a polícia e veja o cartão"),
    (Icon::Flag, "Corrida contra você: o rival é a sua melhor volta"),
    (Icon::Picture, "Cenas prontas: lugar, clima, carro e gente de uma vez"),
    (Icon::Calendar, "Desafio do dia: carro e percurso iguais para todos"),
    (Icon::Palette, "Tema de Natal, com neve e luzinhas"),
];

pub const WELCOME_W: f32 = 560.0;
pub const WELCOME_H: f32 = 392.0;

/// Texto do cartão da primeira vez ou de versão nova; a cena e o nome vêm de quem chama.
pub fn welcome(k: &mut Kit, theme: &Theme, x: f32, y: f32, u: f32, head: f32, lang: Lang) {
    let mut at = y + head + 13.0 * u;
    let title = format!("{} {}", lang.text("Novidades da versão"), env!("CARGO_PKG_VERSION"));
    k.text(Face::Bold, 18.0 * u, x + 26.0 * u, at, &title, theme.text, Align::Left);
    at += 32.0 * u;
    for (icon, text) in NEWS {
        k.icon(icon, x + 36.0 * u, at, 20.0 * u, 2.0, theme.tint);
        k.text(Face::Medium, 16.0 * u, x + 60.0 * u, at, lang.text(text), mix(theme.muted, theme.text, 0.6), Align::Left);
        at += 27.0 * u;
    }
    at = y + (WELCOME_H - 24.0) * u;
    k.rect(x + 20.0 * u, at - 22.0 * u, (WELCOME_W - 40.0) * u, 1.0, 0.0, theme.veil(0.09));
    let mut kx = x + 24.0 * u;
    kx += key(k, "RB", kx, at, u, theme) + 6.0 * u;
    k.text(Face::Semi, 14.0 * u, kx, at, "+", theme.muted, Align::Left);
    kx += 15.0 * u;
    k.icon(Icon::Pad, kx + 11.0 * u, at, 21.0 * u, 2.0, theme.text);
    k.icon(Icon::Right, kx + 27.0 * u, at, 13.0 * u, 3.0, theme.text);
    kx += 42.0 * u;
    kx += k.text(Face::Medium, 14.0 * u, kx, at, lang.text("ou"), theme.muted, Align::Left) + 8.0 * u;
    kx += key(k, "F6", kx, at, u, theme) + 9.0 * u;
    k.text(Face::Medium, 14.0 * u, kx, at, lang.text("abre o menu"), theme.muted, Align::Left);
}

/// Quanto o cartão de boas-vindas aparece.
pub fn welcome_show(age: f32) -> f32 {
    presence(age * 0.5, WELCOME_TIME * 0.5)
}

/// Tecla ou botão de forma comprida. Devolve a largura.
pub fn key(k: &mut Kit, name: &str, x: f32, mid: f32, u: f32, theme: &Theme) -> f32 {
    let w = k.width(Face::Bold, 11.5 * u, name, 0.0) + 14.0 * u;
    k.rect(x, mid - 10.0 * u, w, 20.0 * u, 6.0 * u, theme.veil(0.13));
    k.text(Face::Bold, 11.5 * u, x + w * 0.5, mid, name, mix(theme.muted, theme.text, 0.7), Align::Centre);
    w
}
