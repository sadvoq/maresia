//! O visual do Maresia: painel, categorias, animações, avisos e velocímetro.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pengvin_mod::overlay::Overlay;
use pengvin_mod::vehicles::Vehicle;

use crate::cena;
use crate::estudio;
use crate::fotos::Shelf;
use crate::menu::{Hud, Look, Menu, Row, Toast, VISIBLE, Value, View};
use crate::tinta::{Align, Face, Icon, Ink, Kit, Rgba, fade, mix, rgb};

const TEXT: Rgba = rgb(0xF6F7FB);
const WHITE: Rgba = rgb(0xFFFFFF);
const BLACK: Rgba = rgb(0x000000);

struct Theme {
    /// O painel, de cima para baixo.
    panel: [Rgba; 2],
    muted: Rgba,
    /// Degradê da linha escolhida e do que está ligado.
    accent: [Rgba; 2],
    /// Letra em cima do degradê.
    on: Rgba,
    /// Cor de destaque em cima do painel.
    tint: Rgba,
}

const THEMES: [Theme; 4] = [
    Theme {
        panel: [rgb(0x1A1027), rgb(0x0F0B18)],
        muted: rgb(0xA79DB8),
        accent: [rgb(0xFF4D8D), rgb(0xFFA24C)],
        on: rgb(0x24061A),
        tint: rgb(0xFF7FA6),
    },
    Theme {
        panel: [rgb(0x0A1C28), rgb(0x07131C)],
        muted: rgb(0x8FAAB9),
        accent: [rgb(0x22C1E6), rgb(0x6FF0CF)],
        on: rgb(0x02222B),
        tint: rgb(0x5FDDEB),
    },
    Theme {
        panel: [rgb(0x140A2B), rgb(0x0A0618)],
        muted: rgb(0xA394C4),
        accent: [rgb(0xB45CFF), rgb(0x4FE3FF)],
        on: rgb(0x10052B),
        tint: rgb(0xC98CFF),
    },
    Theme {
        panel: [rgb(0x171A1E), rgb(0x0E1012)],
        muted: rgb(0x99A1AA),
        accent: [rgb(0xFFFFFF), rgb(0xC9D1DA)],
        on: rgb(0x101317),
        tint: rgb(0xE6EBF0),
    },
];

/// Anda até o alvo sem passar dele, e para de vez quando chega perto.
fn ease(v: &mut f32, to: f32, dt: f32, speed: f32, near: f32) {
    *v += (to - *v) * (1.0 - (-dt * speed).exp());
    if (to - *v).abs() < near {
        *v = to;
    }
}

/// O que está se mexendo na tela.
#[derive(Default)]
struct Motion {
    last: Option<Instant>,
    open: f32,
    /// O último quadro do menu, para ele sumir aos poucos ao fechar.
    view: Option<View>,
    row: f32,
    /// Entrada da página: 0 acabou de abrir, 1 parada. O lado diz de onde ela vem.
    page: f32,
    side: f32,
    knobs: HashMap<&'static str, f32>,
    speed: f32,
}

#[derive(Default)]
pub struct Painter {
    kit: Kit,
    motion: Motion,
    /// Cena na tela: qual é, e a textura.
    art: Option<(Wanted, u32)>,
    /// Cena sendo pintada em outra thread, para o jogo não engasgar.
    painting: Option<(Wanted, JoinHandle<Vec<u8>>)>,
    /// Tamanho em que as letras e os ícones do menu já foram preparados.
    ready: f32,
    album: Album,
}

/// A foto do veículo escolhido.
#[derive(Default)]
struct Album {
    /// As tiradas aqui e as que vieram com o mod.
    folders: Vec<PathBuf>,
    /// As que já vêm no jogo.
    shelf: Arc<Shelf>,
    want: Option<(&'static Vehicle, Instant)>,
    /// Foto sendo aberta em outra thread.
    opening: Option<(&'static Vehicle, JoinHandle<Option<estudio::Frame>>)>,
    /// O último sem foto, para não procurar de novo a cada quadro.
    none: Option<&'static Vehicle>,
    shown: Option<Photo>,
}

#[derive(Clone, Copy)]
struct Photo {
    car: &'static Vehicle,
    canvas: u32,
    /// Altura dividida pela largura.
    ratio: f32,
    since: Instant,
}

const PHOTO_W: f32 = 440.0;
/// Passando rápido pela lista, só abre a foto de quem fica escolhido um instante.
const LINGER: Duration = Duration::from_millis(70);

impl Album {
    fn turn(&mut self, o: &Overlay, car: Option<&'static Vehicle>, now: Instant) -> Option<Photo> {
        let same = |v: &'static Vehicle| car.is_some_and(|c| std::ptr::eq(c, v));
        if self.want.is_none_or(|w| !same(w.0)) {
            self.want = car.map(|c| (c, now));
        }
        // Fechando o menu, a última foto some junto com ele.
        let (car, since) = self.want?;
        if let Some((whose, job)) = self.opening.take_if(|j| j.1.is_finished()) {
            if let Some((w, h, px)) = job.join().ok().flatten() {
                if let Some(old) = self.shown.take() {
                    o.canvas_destroy(old.canvas);
                }
                if let Some(canvas) = o.canvas_create(w, h) {
                    o.canvas_update(canvas, &px, w * 4);
                    self.shown = Some(Photo { car: whose, canvas, ratio: h as f32 / w as f32, since: now });
                }
            } else {
                self.none = Some(whose);
            }
        }
        let shown = self.shown.filter(|p| std::ptr::eq(p.car, car));
        let settled = now.saturating_duration_since(since) >= LINGER;
        if shown.is_none() && settled && self.opening.is_none() && !self.none.is_some_and(|n| std::ptr::eq(n, car)) {
            let (shelf, files) = (Arc::clone(&self.shelf), self.folders.iter().map(|f| estudio::file(f, car)).collect::<Vec<_>>());
            let open = move || {
                let mut frame = shelf.picture(car).or_else(|| files.iter().find_map(|f| estudio::open(f)))?;
                estudio::round(&mut frame, CORNER / PHOTO_W);
                Some(frame)
            };
            self.opening = std::thread::Builder::new().name("maresia-foto".into()).spawn(open).ok().map(|j| (car, j));
        }
        shown
    }
}

/// Tema, largura e altura de uma cena.
type Wanted = (usize, u32, u32);

impl Drop for Painter {
    fn drop(&mut self) {
        // A thread roda código deste mod: ele não pode sair da memória antes dela.
        if let Some((_, job)) = self.painting.take() {
            let _ = job.join();
        }
        if let Some((_, job)) = self.album.opening.take() {
            let _ = job.join();
        }
    }
}

/// Medidas do painel na tela.
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u: f32,
}

const WIDTH: f32 = 560.0;
const HEAD: f32 = 138.0;
const CRUMB: f32 = 46.0;
const ROW: f32 = 43.0;
/// Respiro em cima e embaixo da lista.
const GAP: f32 = 6.0;
const HELP: f32 = 74.0;
const KEYS: f32 = 48.0;
const RAIL: f32 = 64.0;
const CORNER: f32 = 18.0;

impl Frame {
    fn new(o: &Overlay, look: Look) -> Self {
        let screen = o.height / 1080.0;
        let u = screen * [1.0, 1.18, 0.85][look.size];
        let w = (WIDTH * u).round();
        let h = ((HEAD + CRUMB + GAP * 2.0 + HELP + KEYS) * u).round() + (ROW * u).round() * VISIBLE as f32;
        let edge = (48.0 * screen).round();
        Self { x: if look.right { o.width.round() - w - edge } else { edge }, y: edge, w, h, u }
    }
}

/// O tema de verdade: "Hora do jogo" usa o dia, o pôr do sol ou o neon da noite.
fn worn(theme: usize, hour: Option<u32>) -> usize {
    if theme < THEMES.len() {
        return theme;
    }
    match hour.unwrap_or(18) {
        7..=16 => 1,
        5 | 6 | 17..=19 => 0,
        _ => 2,
    }
}

impl Painter {
    /// As pastas onde procurar as fotos dos veículos, na ordem.
    pub fn with_photos(folders: impl Into<Vec<PathBuf>>, shelf: Arc<Shelf>) -> Self {
        let mut painter = Self::default();
        (painter.album.folders, painter.album.shelf) = (folders.into(), shelf);
        painter
    }

    /// Se a cena certa ainda está sendo pintada.
    pub fn busy(&self) -> bool {
        self.painting.is_some() || self.album.opening.is_some()
    }

    pub fn can_write(&self, text: &str) -> bool {
        text.chars().all(|c| self.kit.can_write(c))
    }

    /// Desenha um quadro. Parado, sai sempre igual, e o PengVIn nem repinta.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self, o: &Overlay, view: Option<View>, hud: &Hud, look: Look, toast: Option<&Toast>, pad: bool, now: Instant,
    ) {
        if o.width < 480.0 || o.height < 360.0 {
            return;
        }
        let look = Look { theme: worn(look.theme, hud.hour), ..look };
        let f = Frame::new(o, look);
        // Pronta antes de abrir pela primeira vez, para não engasgar.
        let art = self.scene(o, look.theme, &f);
        let m = &mut self.motion;
        let dt = m.last.map_or(1.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(1.0);
        m.last = Some(now);
        m.follow(view, dt, f.u);
        ease(&mut m.speed, hud.speed.unwrap_or(0.0).abs() * 3.6, dt, 14.0, 0.05);
        let theme = &THEMES[look.theme];
        let screen = o.height / 1080.0;
        let (width, height) = (o.width, o.height);
        // Prepara letras e ícones ainda na tela de carregamento: abrir o menu depois é na hora.
        let cold = std::mem::replace(&mut self.ready, f.u) != f.u;
        let first = cold.then(Menu::default).and_then(|mut menu| {
            menu.open = true;
            menu.view()
        });
        let photo = m.view.as_ref().and_then(|v| v.car).and_then(|car| self.album.turn(o, Some(car), now));
        self.kit.frame(o, |k| {
            if let Some(v) = &first {
                panel(k, v, m, theme, &f, None, pad);
                k.discard();
            }
            hud_info(k, hud, theme, screen, width);
            if hud.speed.is_some() {
                gauge(k, m.speed, theme, screen, width, height);
            }
            if let Some(t) = toast {
                notice(k, t, theme, screen, width);
            }
            if let Some(v) = &m.view {
                panel(k, v, m, theme, &f, art, pad);
                if let Some(p) = &photo {
                    let show = (now.saturating_duration_since(p.since).as_secs_f32() / 0.14).min(1.0);
                    picture(k, p, theme, &f, look.right, show);
                }
            }
        });
    }

    /// A cena deste tema, ou a anterior enquanto a nova não fica pronta.
    fn scene(&mut self, o: &Overlay, theme: usize, f: &Frame) -> Option<u32> {
        let want = (theme, f.w as u32, (HEAD * f.u).round() as u32);
        if let Some((what, job)) = self.painting.take_if(|p| p.1.is_finished())
            && let Ok(pixels) = job.join()
        {
            if let Some((_, old)) = self.art.take() {
                o.canvas_destroy(old);
            }
            if let Some(id) = o.canvas_create(what.1, what.2) {
                o.canvas_update(id, &pixels, what.1 * 4);
                self.art = Some((what, id));
            }
        }
        if self.painting.is_none() && self.art.is_none_or(|a| a.0 != want) {
            let corner = (CORNER * f.u).round();
            let job = std::thread::Builder::new().name("maresia-cena".into()).spawn(move || {
                cena::paint(&cena::SCENES[theme], want.1, want.2, corner, THEMES[theme].panel[0])
            });
            self.painting = job.ok().map(|j| (want, j));
        }
        self.art.map(|a| a.1)
    }
}

impl Motion {
    fn follow(&mut self, view: Option<View>, dt: f32, u: f32) {
        let Some(v) = view else {
            ease(&mut self.open, 0.0, dt, 20.0, 0.02);
            if self.open == 0.0 {
                self.view = None;
            }
            return;
        };
        let row = (v.selected - v.top) as f32;
        match &self.view {
            Some(old) if old.title == v.title => {}
            Some(old) => {
                let ahead = (v.depth, v.tab) > (old.depth, old.tab);
                (self.page, self.side) = (0.0, if ahead { 1.0 } else { -1.0 });
                self.row = row;
                self.knobs.clear();
            }
            None => {
                (self.page, self.row) = (1.0, row);
                self.knobs.clear();
            }
        }
        // Dar a volta na lista pula direto: atravessar tudo só distrai.
        if (self.row - row).abs() > 6.0 {
            self.row = row;
        }
        ease(&mut self.open, 1.0, dt, 18.0, 0.01);
        ease(&mut self.row, row, dt, 26.0, 0.4 / (ROW * u));
        ease(&mut self.page, 1.0, dt, 16.0, 0.01);
        for r in &v.rows {
            if let Value::Switch(on) = r.value {
                let to = f32::from(u8::from(on));
                ease(self.knobs.entry(r.label).or_insert(to), to, dt, 22.0, 0.02);
            }
        }
        self.view = Some(v);
    }
}

fn panel(k: &mut Kit, v: &View, m: &Motion, theme: &Theme, f: &Frame, art: Option<u32>, pad: bool) {
    let Frame { x, y, w, h, u } = *f;
    let row = (ROW * u).round();
    let [accent, accent2] = theme.accent;
    k.alpha = m.open;
    k.shift = ((m.open - 1.0) * 28.0 * u).round() * if x > 200.0 * u { -1.0 } else { 1.0 };

    // Fundo: sombra, painel e um fio de luz em cima.
    let corner = CORNER * u;
    k.blur(x, y + 10.0 * u, w, h, corner, 34.0 * u, fade(BLACK, 0.55));
    let [top, bottom] = theme.panel.map(|c| fade(c, 0.965));
    k.rect(x, y, w, h, corner, Ink::Down(top, bottom));
    if let Some(id) = art {
        k.art(id, x, y, w, (HEAD * u).round());
    }

    // O nome, inclinado, com sombra.
    let (nx, ny, npx) = (x + 26.0 * u, y + 57.0 * u, 47.0 * u);
    for (d, a) in [(5.0, 0.10), (3.0, 0.18), (1.5, 0.28)] {
        k.styled(Face::Bold, npx, nx + 1.0 * u, ny + d * u, "MARESIA", fade(BLACK, a).into(), Align::Left, -0.4 * u, 0.2);
    }
    let shine = Ink::Down(WHITE, mix(WHITE, accent2, 0.42));
    k.styled(Face::Bold, npx, nx, ny, "MARESIA", shine, Align::Left, -0.4 * u, 0.2);

    // Caminho e posição.
    let cy = y + (HEAD + CRUMB * 0.5 - 2.0) * u;
    let mut cx = x + 26.0 * u;
    let (small, body) = (14.5 * u, 18.0 * u);
    let count = format!("{} / {}", (v.selected + 1).min(v.total), v.total);
    let cw = k.width(Face::Semi, 13.0 * u, &count, 0.0) + 22.0 * u;
    let end = x + w - 20.0 * u - cw;
    k.rect(end, cy - 12.0 * u, cw, 24.0 * u, 12.0 * u, fade(WHITE, 0.07));
    k.text(Face::Semi, 13.0 * u, end + cw * 0.5, cy, &count, theme.muted, Align::Centre);
    let crumbs: Vec<&str> = v.title.split(" > ").collect();
    let last = crumbs.last().copied().unwrap_or("");
    let own = k.width(Face::Bold, body, last, 0.0);
    // Sem lugar para o caminho todo, os primeiros saem.
    let mut parents = &crumbs[..crumbs.len().saturating_sub(1)];
    let long = |k: &Kit, p: &[&str]| p.iter().map(|c| k.width(Face::Medium, small, c, 0.0) + 24.0 * u).sum::<f32>();
    while !parents.is_empty() && long(k, parents) + own > end - cx - 12.0 * u {
        parents = &parents[1..];
    }
    for c in parents {
        cx += k.text(Face::Medium, small, cx, cy, c, theme.muted, Align::Left) + 12.0 * u;
        k.icon(Icon::Right, cx, cy, 13.0 * u, 2.6, fade(theme.muted, 0.7));
        cx += 12.0 * u;
    }
    let title = k.fit(Face::Bold, body, last, end - cx - 12.0 * u);
    k.text(Face::Bold, body, cx, cy, &title, TEXT, Align::Left);

    // Lista, com a coluna das categorias sempre à vista.
    let edge = (y + (HEAD + CRUMB) * u).round();
    let gap = (GAP * u).round();
    let list = edge + gap;
    let tall = row * VISIBLE as f32;
    let rail = (RAIL * u).round();
    k.rect(x, edge, rail, tall + gap * 2.0, 0.0, fade(BLACK, 0.20));
    k.rect(x, edge, w, 1.0, 0.0, fade(WHITE, 0.07));

    let (left, right) = (x + if v.root { 10.0 } else { RAIL + 8.0 } * u, x + w - 14.0 * u);
    if !v.root {
        // Página curta: o ícone da categoria enche o espaço vazio.
        if v.rows.len() + 4 <= VISIBLE {
            k.icon(Icon::Tab(v.tab as u8), x + w - 100.0 * u, list + tall - 92.0 * u, 168.0 * u, 1.3, fade(theme.tint, 0.07));
        }
        let ty = list + row * v.tab as f32;
        k.rect(x + 11.0 * u, ty + 2.0 * u, 42.0 * u, row - 4.0 * u, 11.0 * u, fade(theme.tint, 0.17));
        k.rect(x + 3.0 * u, ty + 9.0 * u, 4.0 * u, row - 18.0 * u, 2.0 * u, Ink::Down(accent, accent2));
    }
    // A linha escolhida, com brilho em volta.
    if v.total > 0 {
        let ry = (list + m.row * row + 2.0 * u).round();
        let (rw, rh) = (right - left, (row - 4.0 * u).round());
        k.blur(left, ry, rw, rh, 11.0 * u, 13.0 * u, Ink::Across(fade(accent, 0.42), fade(accent2, 0.42)));
        k.rect(left, ry, rw, rh, 11.0 * u, Ink::Across(accent, accent2));
        k.rect(left, ry, rw, rh, 11.0 * u, Ink::Down(fade(WHITE, 0.20), fade(WHITE, 0.0)));
        if v.pressed < 0.28 {
            k.rect(left, ry, rw, rh, 11.0 * u, fade(WHITE, 0.55 * (1.0 - v.pressed / 0.28)));
        }
    }
    for tab in 0..VISIBLE {
        let here = tab == v.tab;
        let c = if v.root {
            mix(theme.muted, theme.on, lit(m.row, tab))
        } else if here {
            theme.tint
        } else {
            fade(theme.muted, 0.6)
        };
        k.icon(Icon::Tab(tab as u8), x + 32.0 * u, list + row * (tab as f32 + 0.5), 22.0 * u, 2.0, c);
    }

    let whole = k.alpha;
    let slide = (1.0 - m.page) * 26.0 * u * m.side;
    k.alpha *= m.page;
    for (i, r) in v.rows.iter().enumerate() {
        let mid = list + row * (i as f32 + 0.5);
        let at = if v.root { x + RAIL * u + 12.0 * u } else { left + 16.0 * u } + slide.round();
        line(k, r, m, theme, at, right - 16.0 * u, mid, u, lit(m.row, i), v.top + i == v.selected, pad);
    }
    k.alpha = whole;

    if v.total > VISIBLE {
        let size = (tall * VISIBLE as f32 / v.total as f32).max(36.0 * u);
        let at = v.top as f32 / (v.total - VISIBLE) as f32;
        let sx = x + w - 9.0 * u;
        k.rect(sx, list + 4.0 * u, 4.0 * u, tall - 8.0 * u, 2.0 * u, fade(WHITE, 0.07));
        k.rect(sx, list + 4.0 * u + (tall - 8.0 * u - size) * at, 4.0 * u, size, 2.0 * u, Ink::Down(accent, accent2));
    }

    // Explicação, ou o último aviso.
    let hy = list + tall + gap;
    k.rect(x, hy, w, 1.0, 0.0, fade(WHITE, 0.07));
    let mid = hy + HELP * 0.5 * u;
    let (icon, text, ink) = match &v.status {
        Some(s) => {
            k.rect(x + 12.0 * u, hy + 9.0 * u, w - 24.0 * u, HELP * u - 18.0 * u, 12.0 * u, fade(theme.tint, 0.15));
            (Icon::Bell, s.as_str(), TEXT)
        }
        None => (Icon::Info, v.help, mix(theme.muted, TEXT, 0.45)),
    };
    k.icon(icon, x + 36.0 * u, mid, 22.0 * u, 2.0, theme.tint);
    let lines = k.wrap(Face::Medium, 15.5 * u, text, w - 88.0 * u);
    let from = mid - (lines.len() - 1) as f32 * 10.5 * u;
    for (i, l) in lines.iter().enumerate() {
        k.text(Face::Medium, 15.5 * u, x + 62.0 * u, from + i as f32 * 21.0 * u, l, ink, Align::Left);
    }

    // Botões.
    let ky = hy + HELP * u;
    k.rect(x + 20.0 * u, ky, w - 40.0 * u, 1.0, 0.0, fade(WHITE, 0.07));
    let mid = ky + KEYS * 0.5 * u;
    let mut kx = x + 24.0 * u;
    let back = if v.root { "Fechar" } else { "Voltar" };
    let hints: [(&[&str], &'static str); 3] = if pad {
        [(&["A"], "Escolher"), (&["B"], back), (&["LB", "RB"], "Categoria")]
    } else {
        [(&["Enter"], "Escolher"), (&["Backspace"], back), (&["PgUp", "PgDn"], "Categoria")]
    };
    for (keys, label) in hints {
        for key in keys {
            kx += button(k, key, kx, mid, u, theme) + 5.0 * u;
        }
        kx += 3.0 * u + k.text(Face::Medium, 14.0 * u, kx + 3.0 * u, mid, v.lang.text(label), theme.muted, Align::Left) + 20.0 * u;
    }
    // Contorno por último, por cima da cena.
    k.ring(x, y, w, h, corner, u.max(1.0), Ink::Down(fade(WHITE, 0.26), fade(WHITE, 0.07)));
}

/// Quanto a linha `i` está coberta pelo destaque, que desliza.
fn lit(row: f32, i: usize) -> f32 {
    (1.0 - (row - i as f32).abs() * 1.6).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn line(k: &mut Kit, r: &Row, m: &Motion, theme: &Theme, mut left: f32, right: f32, mid: f32, u: f32, lit: f32, chosen: bool, pad: bool) {
    let ink = mix(TEXT, theme.on, lit);
    let soft = mix(theme.muted, theme.on, lit);
    let px = 17.5 * u;
    let used = match r.value {
        Value::None if chosen => {
            let key = if pad { "A" } else { "" };
            if key.is_empty() {
                k.icon(Icon::Enter, right - 9.0 * u, mid, 19.0 * u, 2.2, fade(theme.on, lit));
            } else {
                k.dot(right - 11.0 * u, mid, 11.0 * u, fade(theme.on, lit));
                k.text(Face::Bold, 13.0 * u, right - 11.0 * u, mid, key, fade(WHITE, lit), Align::Centre);
            }
            24.0 * u
        }
        Value::None => 0.0,
        Value::Link(active) => {
            k.icon(Icon::Right, right - 6.0 * u, mid, 17.0 * u, 2.4, soft);
            if active > 0 {
                let text = active.to_string();
                let w = (k.width(Face::Bold, 13.0 * u, &text, 0.0) + 16.0 * u).max(24.0 * u);
                let bx = right - 22.0 * u - w;
                k.rect(bx, mid - 12.0 * u, w, 24.0 * u, 12.0 * u, mix(fade(theme.tint, 0.22), theme.on, lit));
                k.text(Face::Bold, 13.0 * u, bx + w * 0.5, mid, &text, mix(theme.tint, WHITE, lit), Align::Centre);
                26.0 * u + w
            } else {
                20.0 * u
            }
        }
        Value::Switch(on) => {
            let t = m.knobs.get(r.label).copied().unwrap_or(f32::from(u8::from(on)));
            let (w, h) = ((44.0 * u).round(), (24.0 * u).round());
            let (sx, sy) = (right - w, (mid - h * 0.5).round());
            let off = mix(fade(WHITE, 0.13), fade(theme.on, 0.28), lit);
            k.rect(sx, sy, w, h, h * 0.5, off);
            if t > 0.0 {
                let [a, b] = theme.accent.map(|c| fade(mix(c, theme.on, lit), t));
                k.rect(sx, sy, w, h, h * 0.5, Ink::Across(a, b));
            }
            let knob = sx + h * 0.5 + (w - h) * t;
            k.dot(knob, sy + h * 0.5 + 1.0, h * 0.5 - 2.0 * u, fade(BLACK, 0.25));
            k.dot(knob, sy + h * 0.5, h * 0.5 - 3.0 * u, mix(mix(rgb(0xC9C6D2), WHITE, t), WHITE, lit));
            w
        }
        Value::Choice { label, changed, at, of } => {
            let c = mix(if changed { theme.tint } else { theme.muted }, theme.on, lit);
            let w = k.width(Face::Semi, 16.0 * u, label, 0.0);
            if chosen {
                // Setas dos lados e um ponto para cada escolha.
                let dots = (2..=12).contains(&of);
                let ty = mid - if dots { 4.0 * u } else { 0.0 };
                let step = 8.0 * u;
                let box_w = w.max(step * (of - 1) as f32);
                let centre = right - 20.0 * u - box_w * 0.5;
                k.icon(Icon::Right, right - 6.0 * u, mid, 16.0 * u, 2.6, c);
                k.icon(Icon::Left, right - 34.0 * u - box_w, mid, 16.0 * u, 2.6, c);
                k.text(Face::Semi, 16.0 * u, centre, ty, label, c, Align::Centre);
                if dots {
                    for i in 0..of {
                        let dx = centre + (i as f32 - (of - 1) as f32 * 0.5) * step;
                        k.dot(dx, mid + 12.0 * u, 2.2 * u, fade(theme.on, if i == at { 1.0 } else { 0.3 }));
                    }
                }
                box_w + 44.0 * u
            } else {
                k.text(Face::Semi, 16.0 * u, right, mid, label, c, Align::Right);
                w
            }
        }
    };
    if let Some([r, g, b]) = r.swatch {
        let c = rgb(u32::from_be_bytes([0, r, g, b]));
        k.dot(left + 11.0 * u, mid, 12.0 * u, fade(WHITE, 0.85));
        k.dot(left + 11.0 * u, mid, 10.0 * u, c);
        left += 36.0 * u;
    }
    let face = if chosen { Face::Semi } else { Face::Medium };
    let label = k.fit(face, px, r.label, right - left - used - 14.0 * u);
    k.text(face, px, left, mid, &label, ink, Align::Left);
}

/// Botão do controle ou tecla. Devolve a largura.
fn button(k: &mut Kit, key: &str, x: f32, mid: f32, u: f32, theme: &Theme) -> f32 {
    let colour = match key {
        "A" => Some(rgb(0x5FC85A)),
        "B" => Some(rgb(0xEF5350)),
        _ => None,
    };
    if let Some(c) = colour {
        k.dot(x + 11.0 * u, mid, 11.0 * u, c);
        k.text(Face::Bold, 13.0 * u, x + 11.0 * u, mid, key, rgb(0x0B1210), Align::Centre);
        return 22.0 * u;
    }
    let w = k.width(Face::Bold, 11.5 * u, key, 0.0) + 14.0 * u;
    k.rect(x, mid - 10.0 * u, w, 20.0 * u, 6.0 * u, fade(WHITE, 0.13));
    k.text(Face::Bold, 11.5 * u, x + w * 0.5, mid, key, mix(theme.muted, TEXT, 0.7), Align::Centre);
    w
}

/// Cartão pequeno, a base dos avisos e do painel de informações.
fn card(k: &mut Kit, x: f32, y: f32, w: f32, h: f32, u: f32, theme: &Theme) {
    let r = h * 0.5;
    k.blur(x, y + 4.0 * u, w, h, r, 14.0 * u, fade(BLACK, 0.45));
    k.rect(x, y, w, h, r, Ink::Down(fade(theme.panel[0], 0.93), fade(theme.panel[1], 0.93)));
    k.ring(x, y, w, h, r, u.max(1.0), Ink::Down(fade(WHITE, 0.24), fade(WHITE, 0.07)));
}

/// A foto do veículo escolhido, ao lado do painel. Vem depois dele e usa a mesma transparência.
fn picture(k: &mut Kit, p: &Photo, theme: &Theme, f: &Frame, right: bool, show: f32) {
    let u = f.u;
    let (w, tall, foot) = ((PHOTO_W * u).round(), (PHOTO_W * p.ratio * u).round(), (50.0 * u).round());
    let x = if right { f.x - w - 18.0 * u } else { f.x + f.w + 18.0 * u }.round();
    let y = (f.y + (HEAD + CRUMB) * u).round();
    let (h, corner) = (tall + foot, CORNER * u);
    let whole = k.alpha;
    k.blur(x, y + 8.0 * u, w, h, corner, 26.0 * u, fade(BLACK, 0.5));
    k.rect(x, y, w, h, corner, Ink::Down(fade(theme.panel[0], 0.965), fade(theme.panel[1], 0.965)));
    k.alpha = whole * show;
    k.art(p.canvas, x, y, w, tall);
    k.alpha = whole;
    k.rect(x, y + tall, w, (2.0 * u).max(1.0), 0.0, Ink::Across(theme.accent[0], theme.accent[1]));
    let name = k.fit(Face::Bold, 18.0 * u, p.car.name, w - 40.0 * u);
    k.text(Face::Bold, 18.0 * u, x + 20.0 * u, y + tall + foot * 0.52, &name, TEXT, Align::Left);
    k.ring(x, y, w, h, corner, u.max(1.0), Ink::Down(fade(WHITE, 0.26), fade(WHITE, 0.07)));
}

/// Aviso com o menu fechado: entra, espera e sai.
fn notice(k: &mut Kit, t: &Toast, theme: &Theme, u: f32, width: f32) {
    let show = (t.age / 0.18).min((t.length - t.age) / 0.25).clamp(0.0, 1.0);
    let show = show * show * (3.0 - 2.0 * show);
    k.alpha = show;
    let text = k.fit(Face::Semi, 17.0 * u, &t.text, width * 0.6);
    let h = (46.0 * u).round();
    let w = (k.width(Face::Semi, 17.0 * u, &text, 0.0) + 74.0 * u).round();
    let x = ((width - w) * 0.5).round();
    let y = (68.0 * u - (1.0 - show) * 18.0 * u).round();
    card(k, x, y, w, h, u, theme);
    let mid = y + h * 0.5;
    k.dot(x + h * 0.5, mid, 16.0 * u, Ink::Down(theme.accent[0], theme.accent[1]));
    k.icon(Icon::Bell, x + h * 0.5, mid, 18.0 * u, 2.2, theme.on);
    k.text(Face::Semi, 17.0 * u, x + h + 5.0 * u, mid, &text, TEXT, Align::Left);
    k.alpha = 1.0;
}

/// Hora e posição, no alto da tela.
fn hud_info(k: &mut Kit, hud: &Hud, theme: &Theme, u: f32, width: f32) {
    let px = 15.0 * u;
    let mut parts: Vec<(Option<Icon>, String)> = Vec::new();
    if let Some((h, m)) = hud.clock {
        parts.push((Some(Icon::Clock), format!("{h:02}:{m:02}")));
    }
    if let Some([x, y, z]) = hud.at {
        parts.push((Some(Icon::Tab(7)), format!("{x:.0}   {y:.0}   {z:.0}")));
    }
    if parts.is_empty() {
        return;
    }
    let wide: Vec<f32> = parts.iter().map(|p| k.width(Face::Semi, px, &p.1, 0.0) + 24.0 * u).collect();
    let w = (wide.iter().sum::<f32>() + 32.0 * u + 24.0 * u * (parts.len() - 1) as f32).round();
    let (x, y, h) = (((width - w) * 0.5).round(), (18.0 * u).round(), (36.0 * u).round());
    card(k, x, y, w, h, u, theme);
    let mut at = x + 16.0 * u;
    for ((icon, text), wide) in parts.iter().zip(wide) {
        if at > x + 20.0 * u {
            k.rect(at - 12.0 * u, y + 10.0 * u, 1.0, h - 20.0 * u, 0.0, fade(WHITE, 0.16));
        }
        if let Some(icon) = icon {
            k.icon(*icon, at + 8.0 * u, y + h * 0.5, 17.0 * u, 2.2, theme.tint);
        }
        k.text(Face::Semi, px, at + 24.0 * u, y + h * 0.5, text, TEXT, Align::Left);
        at += wide + 24.0 * u;
    }
}

/// Velocímetro redondo, no canto de baixo.
fn gauge(k: &mut Kit, kmh: f32, theme: &Theme, u: f32, width: f32, height: f32) {
    const TOP: f32 = 320.0;
    let d = (196.0 * u).round();
    let (x, y) = ((width - d - 48.0 * u).round(), (height - d - 48.0 * u).round());
    let (cx, cy) = (x + d * 0.5, y + d * 0.5);
    k.blur(x, y + 6.0 * u, d, d, d * 0.5, 22.0 * u, fade(BLACK, 0.5));
    k.rect(x, y, d, d, d * 0.5, Ink::Down(fade(theme.panel[0], 0.9), fade(theme.panel[1], 0.9)));
    k.ring(x, y, d, d, d * 0.5, u.max(1.0), Ink::Down(fade(WHITE, 0.24), fade(WHITE, 0.06)));
    // De baixo à esquerda até embaixo à direita, três quartos de volta.
    let (from, sweep) = (-0.375, 0.75);
    let full = (kmh / TOP).clamp(0.0, 1.0);
    let (r, t) = (d * 0.5 - 14.0 * u, 11.0 * u);
    let base = mix(theme.panel[0], WHITE, 0.13);
    // As pontas do arco são redondas.
    let tip = |k: &mut Kit, at: f32, c: Rgba| {
        let (sin, cos) = (at * std::f32::consts::TAU).sin_cos();
        k.dot(cx + sin * (r - t * 0.5), cy - cos * (r - t * 0.5), t * 0.5, c);
    };
    k.arc(cx, cy, r, t, from, from + sweep, base, base);
    tip(k, from, base);
    tip(k, from + sweep, base);
    if full > 0.003 {
        let end = mix(theme.accent[0], theme.accent[1], full);
        k.arc(cx, cy, r, t, from, from + sweep * full, theme.accent[0], end);
        tip(k, from, theme.accent[0]);
        tip(k, from + sweep * full, end);
    }
    for i in 0..=8 {
        let f = i as f32 / 8.0;
        let (sin, cos) = ((from + sweep * f) * std::f32::consts::TAU).sin_cos();
        let c = if f <= full { theme.tint } else { fade(WHITE, 0.28) };
        k.dot(cx + sin * (r - 22.0 * u), cy - cos * (r - 22.0 * u), 2.0 * u, c);
    }
    k.text(Face::Bold, 55.0 * u, cx, cy - 2.0 * u, &format!("{kmh:.0}"), TEXT, Align::Centre);
    k.text(Face::Semi, 15.0 * u, cx, cy + 42.0 * u, "km/h", theme.muted, Align::Centre);
}
