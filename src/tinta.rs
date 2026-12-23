//! Pintura: tudo sai de uma textura só (letras, cantos, sombras e ícones) e vira malhas de triângulos.
//!
//! Cada letra e cada forma é calculada no tamanho exato da tela, então nada fica borrado nem serrilhado.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use ab_glyph_rasterizer::{Point as At, Rasterizer, point};
use pengvin_mod::overlay::{MeshVertex, Overlay};
use ttf_parser::OutlineBuilder;

use crate::icones::{Icon, Point, strokes};

pub type Rgba = [f32; 4];

pub const fn rgb(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes();
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

pub const fn fade(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], c[3] * a]
}

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Cor lisa, ou um degradê na horizontal ou na vertical.
#[derive(Clone, Copy)]
pub enum Ink {
    Flat(Rgba),
    Across(Rgba, Rgba),
    Down(Rgba, Rgba),
}

impl Ink {
    fn at(self, tx: f32, ty: f32) -> Rgba {
        match self {
            Self::Flat(c) => c,
            Self::Across(a, b) => mix(a, b, tx.clamp(0.0, 1.0)),
            Self::Down(a, b) => mix(a, b, ty.clamp(0.0, 1.0)),
        }
    }
}

impl From<Rgba> for Ink {
    fn from(c: Rgba) -> Self {
        Self::Flat(c)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Medium,
    Semi,
    Bold,
}

const FILES: [&[u8]; 3] = [
    include_bytes!("../fontes/Inter-Medium.ttf"),
    include_bytes!("../fontes/Inter-SemiBold.ttf"),
    include_bytes!("../fontes/Inter-Bold.ttf"),
];
/// Altura da maiúscula na Inter, em partes do tamanho da letra.
const CAP: f32 = 0.727;
/// Linhas da textura por envio.
const BAND: u32 = 64;

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    /// Fonte, letra, tamanho em 1/8 de pixel e posição em 1/4 de pixel.
    Glyph(Face, char, u16, u8),
    /// Raio, e o que é: cheio, contorno (espessura) ou sombra (alcance), em 1/8 de pixel.
    Fill(u16),
    Ring(u16, u16),
    Blur(u16, u16),
    /// Bola cheia, e anel com a espessura.
    Disc(u16),
    Hoop(u16, u16),
    /// Desenho, lado e traço em 1/8 de pixel.
    Icon(Icon, u16, u16),
    /// Mancha macia, esticada para virar nuvem, estrela, brilho ou fio.
    Soft,
}

#[derive(Clone, Copy)]
struct Sprite {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    /// Da caneta até o canto da letra.
    left: f32,
    top: f32,
}

enum Layer {
    Mesh(Vec<MeshVertex>, Vec<u32>),
    Art(u32, [f32; 4], f32),
    Clip([f32; 4]),
    Unclip,
}

/// As chaves são pequenas e feitas aqui: não precisa do sorteio caro do `HashMap` de sempre.
#[derive(Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_u64(b.into()));
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v.into());
    }
    fn write_u16(&mut self, v: u16) {
        self.write_u64(v.into());
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v.into());
    }
    fn write_isize(&mut self, v: isize) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
}

type Quickly = BuildHasherDefault<Quick>;

pub struct Kit {
    fonts: [ttf_parser::Face<'static>; 3],
    canvas: Option<u32>,
    /// Largura da textura, e a maior altura que ela pode ter.
    side: u32,
    /// Altura de agora: começa baixa e dobra quando enche.
    tall: u32,
    /// Só a cobertura; a cor é sempre branca e entra no envio.
    pixels: Vec<u8>,
    /// Canto livre da prateleira atual e a altura dela.
    pen: (u32, u32, u32),
    /// Linhas mexidas desde o último envio.
    dirty: Option<(u32, u32)>,
    full: bool,
    sprites: HashMap<Key, Option<Sprite>, Quickly>,
    /// Largura de cada letra, em partes do tamanho.
    widths: RefCell<HashMap<(Face, char), f32, Quickly>>,
    layers: Vec<Layer>,
    /// Malhas já usadas, para o próximo quadro não pedir memória de novo.
    spare: Vec<(Vec<MeshVertex>, Vec<u32>)>,
    /// Tudo o que é desenhado sai com esta transparência e deslocamento.
    pub alpha: f32,
    pub shift: f32,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            fonts: FILES.map(|f| ttf_parser::Face::parse(f, 0).expect("a fonte vem dentro do mod")),
            canvas: None,
            side: 0,
            tall: 0,
            pixels: Vec::new(),
            pen: (0, 0, 0),
            dirty: None,
            full: false,
            sprites: HashMap::default(),
            widths: RefCell::default(),
            layers: Vec::new(),
            spare: Vec::new(),
            alpha: 1.0,
            shift: 0.0,
        }
    }
}

const fn eighths(v: f32) -> u16 {
    (v * 8.0 + 0.5) as u16
}

impl Kit {
    pub fn can_write(&self, c: char) -> bool {
        c == ' ' || self.fonts.iter().all(|f| f.glyph_index(c).is_some())
    }

    /// Junta o que `draw` pede e manda para a tela.
    pub fn frame(&mut self, o: &Overlay, mut draw: impl FnMut(&mut Self)) {
        let side = if o.height > 1500.0 { 2048 } else { 1024 };
        if self.side != side {
            if let Some(id) = self.canvas.take() {
                o.canvas_destroy(id);
            }
            self.reset(side);
        }
        // Encheu a textura no meio: cresce, ou começa uma limpa, e refaz o quadro.
        let mut clean = false;
        loop {
            self.discard();
            draw(self);
            if !std::mem::take(&mut self.full) {
                break;
            }
            if self.tall < self.side {
                self.grow(o);
            } else if !std::mem::replace(&mut clean, true) {
                self.wipe();
            } else {
                break;
            }
        }
        self.again(o);
    }

    /// Manda de novo o último quadro, sem refazer nada.
    pub fn again(&mut self, o: &Overlay) {
        if !self.upload(o) || self.layers.is_empty() {
            return;
        }
        let id = self.canvas.unwrap_or(0);
        for layer in &self.layers {
            match layer {
                Layer::Mesh(v, i) => o.draw_mesh(id, v, i),
                Layer::Art(id, [x, y, w, h], a) => {
                    o.canvas_draw(*id, *x, *y, *w, *h, [1.0, 1.0, 1.0, *a]);
                }
                Layer::Clip([x, y, w, h]) => o.push_clip(*x, *y, *w, *h),
                Layer::Unclip => o.pop_clip(),
            }
        }
    }

    /// Esquece o que foi pedido até aqui; as letras e formas continuam prontas.
    pub fn discard(&mut self) {
        for layer in self.layers.drain(..) {
            if let Layer::Mesh(mut v, mut i) = layer {
                (v.clear(), i.clear());
                self.spare.push((v, i));
            }
        }
        (self.alpha, self.shift) = (1.0, 0.0);
    }

    fn reset(&mut self, side: u32) {
        (self.side, self.tall) = (side, side / 4);
        self.pixels = Vec::new();
        self.wipe();
    }

    fn wipe(&mut self) {
        self.pixels.clear();
        self.pixels.resize((self.side * self.tall) as usize, 0);
        self.pen = (1, 1, 0);
        self.sprites.clear();
        self.dirty = Some((0, self.tall));
    }

    /// Dobra a altura sem perder o que já está pronto.
    fn grow(&mut self, o: &Overlay) {
        if let Some(id) = self.canvas.take() {
            o.canvas_destroy(id);
        }
        self.tall *= 2;
        let size = (self.side * self.tall) as usize;
        self.pixels.reserve_exact(size - self.pixels.len());
        self.pixels.resize(size, 0);
        // O que não coube tenta de novo.
        self.sprites.retain(|_, s| s.is_some());
        self.dirty = Some((0, self.tall));
    }

    fn upload(&mut self, o: &Overlay) -> bool {
        let id = match self.canvas {
            Some(id) => id,
            None => {
                let Some(id) = o.canvas_create(self.side, self.tall) else { return false };
                self.canvas = Some(id);
                self.dirty = Some((0, self.tall));
                id
            }
        };
        let Some((top, bottom)) = self.dirty.take() else { return true };
        // Em faixas: a cópia com a cor fica pequena mesmo quando vai a textura inteira.
        let mut rgba = Vec::new();
        let sent = (top..bottom).step_by(BAND as usize).all(|y| {
            let h = BAND.min(bottom - y);
            let rows = &self.pixels[(y * self.side) as usize..((y + h) * self.side) as usize];
            rgba.clear();
            rgba.resize(rows.len() * 4, 255);
            rgba.chunks_exact_mut(4).zip(rows).for_each(|(p, a)| p[3] = *a);
            o.canvas_update_rect(id, 0, y, self.side, h, &rgba, self.side * 4)
        });
        if sent {
            return true;
        }
        // O PengVIn jogou a textura fora: cria outra no próximo quadro.
        self.canvas = None;
        false
    }

    /// Reserva um pedaço da textura e pinta a cobertura de cada pixel.
    fn paint(&mut self, w: u32, h: u32, left: f32, top: f32, cover: impl Fn(f32, f32) -> f32) -> Option<Sprite> {
        let (mut x, mut y, mut tall) = self.pen;
        if x + w + 1 > self.side {
            (x, y, tall) = (1, y + tall + 1, 0);
        }
        if w + 2 > self.side || y + h + 1 > self.tall {
            self.full = true;
            return None;
        }
        self.pen = (x + w + 1, y, tall.max(h));
        for py in 0..h {
            for px in 0..w {
                let a = cover(px as f32 + 0.5, py as f32 + 0.5).clamp(0.0, 1.0);
                self.pixels[((y + py) * self.side + x + px) as usize] = (a * 255.0 + 0.5) as u8;
            }
        }
        let (a, b) = self.dirty.unwrap_or((y, y + h));
        self.dirty = Some((a.min(y), b.max(y + h)));
        Some(Sprite { x, y, w, h, left, top })
    }

    /// Põe um pedaço da textura na tela.
    fn quad(&mut self, at: [f32; 4], tex: [f32; 4], colours: [Rgba; 4], skew: f32) {
        let [x0, y0, x1, y1] = at;
        let [u0, v0, u1, v1] = tex;
        let [u0, u1] = [u0, u1].map(|t| t / self.side as f32);
        let [v0, v1] = [v0, v1].map(|t| t / self.tall as f32);
        let (x0, x1) = (x0 + self.shift, x1 + self.shift);
        let alpha = self.alpha;
        self.push(
            &[(x0 + skew, y0, u0, v0), (x1 + skew, y0, u1, v0), (x1, y1, u1, v1), (x0, y1, u0, v1)],
            &colours.map(|c| fade(c, alpha)),
            &[0, 1, 2, 0, 2, 3],
        );
    }

    fn push(&mut self, points: &[(f32, f32, f32, f32)], colours: &[Rgba], faces: &[u32]) {
        if !matches!(self.layers.last(), Some(Layer::Mesh(v, _)) if v.len() < 60_000) {
            let (v, i) = self.spare.pop().unwrap_or_default();
            self.layers.push(Layer::Mesh(v, i));
        }
        let Some(Layer::Mesh(v, i)) = self.layers.last_mut() else { return };
        let base = v.len() as u32;
        v.extend(points.iter().zip(colours).map(|(&(x, y, u, w), &[r, g, b, a])| MeshVertex {
            x, y, u, v: w, r, g, b, a,
        }));
        i.extend(faces.iter().map(|f| f + base));
    }

    pub fn art(&mut self, id: u32, x: f32, y: f32, w: f32, h: f32) {
        self.layers.push(Layer::Art(id, [x + self.shift, y, w, h], self.alpha));
    }

    /// Daqui até `unclip`, nada sai desta caixa.
    pub fn clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.layers.push(Layer::Clip([(x + self.shift).round(), y.round(), w.round(), h.round()]));
    }

    pub fn unclip(&mut self) {
        self.layers.push(Layer::Unclip);
    }

    fn soft(&mut self) -> Option<Sprite> {
        const SIDE: f32 = 32.0;
        if let Some(s) = self.sprites.get(&Key::Soft) {
            return *s;
        }
        let s = self.paint(SIDE as u32, SIDE as u32, 0.0, 0.0, |x, y| {
            let d = ((x / SIDE - 0.5).hypot(y / SIDE - 0.5) * 2.0).min(1.0);
            (1.0 - d * d).powi(2)
        });
        self.sprites.insert(Key::Soft, s);
        s
    }

    /// Mancha macia com o centro em qualquer fração de pixel.
    pub fn glow(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, ink: impl Into<Ink>) {
        let Some(s) = self.soft() else { return };
        let (x, y, side) = (s.x as f32, s.y as f32, s.w as f32);
        let ink = ink.into();
        let c = [ink.at(0.0, 0.0), ink.at(1.0, 0.0), ink.at(1.0, 1.0), ink.at(0.0, 1.0)];
        if c.iter().any(|c| c[3] * self.alpha > 0.004) {
            self.quad([cx - rx, cy - ry, cx + rx, cy + ry], [x, y, x + side, y + side], c, 0.0);
        }
    }

    /// Fio de `a` até `b`, em qualquer direção.
    pub fn thread(&mut self, a: Point, b: Point, thick: f32, ink: impl Into<Ink>) {
        let Some(s) = self.soft() else { return };
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy).max(0.01);
        let (nx, ny) = (-dy / long * thick, dx / long * thick);
        let (k, kv) = (1.0 / self.side as f32, 1.0 / self.tall as f32);
        let (u, v0, v1) = ((s.x as f32 + 16.0) * k, s.y as f32 * kv, (s.y + s.h) as f32 * kv);
        let (ink, shift, alpha) = (ink.into(), self.shift, self.alpha);
        let points = [(a, 1.0, v0), (b, 1.0, v0), (b, -1.0, v1), (a, -1.0, v1)]
            .map(|(p, side, v)| (p.0 + nx * side + shift, p.1 + ny * side, u, v));
        let c = [0.0, 1.0, 1.0, 0.0].map(|t| fade(ink.at(t, t), alpha));
        self.push(&points, &c, &[0, 1, 2, 0, 2, 3]);
    }

    /// Estica uma forma quadrada para `w` por `h` sem deformar os cantos. `out` é o que passa da caixa.
    fn nine(&mut self, s: Sprite, x: f32, y: f32, w: f32, h: f32, out: f32, ink: Ink) {
        let c = (s.w / 2) as f32;
        let (sx, sy, sw, sh) = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
        let xs = [x - out, x - out + c, x + w + out - c, x + w + out];
        let ys = [y - out, y - out + c, y + h + out - c, y + h + out];
        let us = [sx, sx + c, sx + sw - c, sx + sw];
        let vs = [sy, sy + c, sy + sh - c, sy + sh];
        for j in 0..3 {
            for i in 0..3 {
                if xs[i + 1] <= xs[i] || ys[j + 1] <= ys[j] {
                    continue;
                }
                // O miolo tem um pixel só: lê o centro dele.
                let u = if i == 1 { [us[1] + 0.5; 2] } else { [us[i], us[i + 1]] };
                let v = if j == 1 { [vs[1] + 0.5; 2] } else { [vs[j], vs[j + 1]] };
                let ink = |px: f32, py: f32| ink.at((px - x) / w, (py - y) / h);
                let c = [
                    ink(xs[i], ys[j]),
                    ink(xs[i + 1], ys[j]),
                    ink(xs[i + 1], ys[j + 1]),
                    ink(xs[i], ys[j + 1]),
                ];
                self.quad([xs[i], ys[j], xs[i + 1], ys[j + 1]], [u[0], v[0], u[1], v[1]], c, 0.0);
            }
        }
    }

    fn shape(&mut self, key: Key, r: f32, out: f32, inner: f32, cover: impl Fn(f32) -> f32) -> Option<Sprite> {
        if let Some(s) = self.sprites.get(&key) {
            return *s;
        }
        let c = (out + r.max(inner)).ceil() + 1.0;
        let side = c * 2.0 + 1.0;
        let half = side * 0.5 - out;
        let s = self.paint(side as u32, side as u32, 0.0, 0.0, |x, y| {
            let (qx, qy) = ((x - side * 0.5).abs() - half + r, (y - side * 0.5).abs() - half + r);
            cover(qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r)
        });
        self.sprites.insert(key, s);
        s
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, ink: impl Into<Ink>) {
        let [x, y, w, h] = [x, y, w, h].map(f32::round);
        // O canto precisa caber na metade da caixa, com o pixel de folga.
        let r = r.min(w.min(h) * 0.5 - 1.0).max(0.0).floor();
        if w < 1.0 || h < 1.0 {
            return;
        }
        if let Some(s) = self.shape(Key::Fill(eighths(r)), r, 0.0, 0.0, |d| 0.5 - d) {
            if w >= 2.0 * (r + 1.0) && h >= 2.0 * (r + 1.0) {
                self.nine(s, x, y, w, h, 0.0, ink.into());
            } else {
                let mid = [s.x as f32 + s.w as f32 * 0.5, s.y as f32 + s.h as f32 * 0.5];
                let ink = ink.into();
                let c = [ink.at(0.0, 0.0), ink.at(1.0, 0.0), ink.at(1.0, 1.0), ink.at(0.0, 1.0)];
                self.quad([x, y, x + w, y + h], [mid[0], mid[1], mid[0], mid[1]], c, 0.0);
            }
        }
    }

    pub fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, ink: impl Into<Ink>) {
        let [x, y, w, h] = [x, y, w, h].map(f32::round);
        let r = r.min(w.min(h) * 0.5 - 1.0).max(0.0).floor();
        let key = Key::Ring(eighths(r), eighths(t));
        if let Some(s) = self.shape(key, r, 0.0, t, |d| 0.5 + t * 0.5 - (d + t * 0.5).abs()) {
            self.nine(s, x, y, w, h, 0.0, ink.into());
        }
    }

    /// Sombra ou brilho em volta de uma caixa. `reach` é até onde ele vai.
    pub fn blur(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, reach: f32, ink: impl Into<Ink>) {
        let [x, y, w, h, r, reach] = [x, y, w, h, r, reach].map(f32::round);
        let reach = reach.min(w.min(h) * 0.5 - 2.0).max(1.0);
        let r = r.min(w.min(h) * 0.5 - 2.0);
        let key = Key::Blur(eighths(r), eighths(reach));
        let soft = |d: f32| {
            let t = ((reach - d) / (2.0 * reach)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        if let Some(s) = self.shape(key, r, reach, reach, soft) {
            self.nine(s, x, y, w, h, reach, ink.into());
        }
    }

    /// Bola em pixels inteiros: fica nítida.
    pub fn dot(&mut self, cx: f32, cy: f32, r: f32, ink: impl Into<Ink>) {
        if let Some((s, d)) = self.ball(r) {
            self.sprite(s, (cx - d * 0.5).round(), (cy - d * 0.5).round(), ink.into(), 0.0);
        }
    }

    /// Bola que anda sem dar pulinhos.
    pub fn bead(&mut self, cx: f32, cy: f32, r: f32, ink: impl Into<Ink>) {
        if let Some((s, d)) = self.ball(r) {
            self.sprite(s, cx - d * 0.5, cy - d * 0.5, ink.into(), 0.0);
        }
    }

    fn ball(&mut self, r: f32) -> Option<(Sprite, f32)> {
        // Raio inteiro e meio: o centro cai sempre no meio de um pixel.
        let d = (r * 2.0).round().max(4.0);
        let key = Key::Disc(eighths(d));
        if !self.sprites.contains_key(&key) {
            let s = self.paint(d as u32, d as u32, 0.0, 0.0, |x, y| {
                d * 0.5 - (x - d * 0.5).hypot(y - d * 0.5) + 0.5
            });
            self.sprites.insert(key, s);
        }
        self.sprites.get(&key).copied().flatten().map(|s| (s, d))
    }

    fn sprite(&mut self, s: Sprite, x: f32, y: f32, ink: Ink, skew: f32) {
        let (sx, sy, w, h) = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
        let c = [ink.at(0.0, 0.0), ink.at(1.0, 0.0), ink.at(1.0, 1.0), ink.at(0.0, 1.0)];
        self.quad([x, y, x + w, y + h], [sx, sy, sx + w, sy + h], c, skew);
    }

    /// Ícone de lado `size` com o centro em `cx, cy`.
    pub fn icon(&mut self, icon: Icon, cx: f32, cy: f32, size: f32, stroke: f32, ink: impl Into<Ink>) {
        let size = size.round();
        let key = Key::Icon(icon, eighths(size), eighths(stroke));
        if !self.sprites.contains_key(&key) {
            let k = size / 24.0;
            // Cada traço só mexe nos pixels em volta dele: o ícone sai em microssegundos.
            let side = size as usize + 2;
            let mut near = vec![f32::MAX; side * side];
            let reach = stroke * 0.5 * k + 1.5;
            for s in strokes(icon).iter().flat_map(|l| l.windows(2)) {
                let [a, b] = [s[0], s[1]].map(|p| (p.0 * k + 1.0, p.1 * k + 1.0));
                let span = |p: f32, q: f32| ((p.min(q) - reach).max(0.0) as usize, ((p.max(q) + reach).ceil().max(0.0) as usize).min(side));
                let ((x0, x1), (y0, y1)) = (span(a.0, b.0), span(a.1, b.1));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let d = &mut near[y * side + x];
                        *d = d.min(segment((x as f32 + 0.5, y as f32 + 0.5), a, b));
                    }
                }
            }
            let s = self.paint(side as u32, side as u32, 0.0, 0.0, |x, y| 0.5 + stroke * 0.5 * k - near[y as usize * side + x as usize]);
            self.sprites.insert(key, s);
        }
        if let Some(Some(s)) = self.sprites.get(&key).copied() {
            let half = s.w as f32 * 0.5;
            self.sprite(s, (cx - half).round(), (cy - half).round(), ink.into(), 0.0);
        }
    }

    /// Arco com pontas retas. Ângulos em voltas, a partir do alto, no sentido do relógio.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, t: f32, from: f32, to: f32, a: Rgba, b: Rgba) {
        let side = (r * 2.0).round();
        let ring = Key::Hoop(eighths(side), eighths(t));
        if !self.sprites.contains_key(&ring) {
            let s = self.paint(side as u32 + 2, side as u32 + 2, 0.0, 0.0, |x, y| {
                let d = (x - 1.0 - side * 0.5).hypot(y - 1.0 - side * 0.5) - side * 0.5;
                0.5 + t * 0.5 - (d + t * 0.5).abs()
            });
            self.sprites.insert(ring, s);
        }
        let Some(Some(s)) = self.sprites.get(&ring).copied() else { return };
        let steps = (((to - from) * 64.0).ceil() as u32).max(1);
        let reach = [side * 0.5 - t - 1.5, side * 0.5 + 1.0];
        let (k, kv) = (1.0 / self.side as f32, 1.0 / self.tall as f32);
        let mid = s.w as f32 * 0.5;
        let (mut points, mut colours, mut faces) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let (sin, cos) = ((from + (to - from) * f) * std::f32::consts::TAU).sin_cos();
            for d in reach {
                let (dx, dy) = (sin * d, -cos * d);
                points.push((
                    cx + dx + self.shift,
                    cy + dy,
                    (s.x as f32 + mid + dx) * k,
                    (s.y as f32 + mid + dy) * kv,
                ));
                colours.push(fade(mix(a, b, f), self.alpha));
            }
            if i < steps {
                let n = i * 2;
                faces.extend([n, n + 1, n + 3, n, n + 3, n + 2]);
            }
        }
        self.push(&points, &colours, &faces);
    }

    fn advance(&self, face: Face, px: f32, c: char) -> f32 {
        let wide = *self.widths.borrow_mut().entry((face, c)).or_insert_with(|| {
            let f = &self.fonts[face as usize];
            let id = f.glyph_index(c).unwrap_or_default();
            f.glyph_hor_advance(id).map_or(0.0, |a| f32::from(a) / f32::from(f.units_per_em()))
        });
        wide * px
    }

    pub fn width(&self, face: Face, px: f32, text: &str, track: f32) -> f32 {
        let sum: f32 = text.chars().map(|c| self.advance(face, px, c) + track).sum();
        (sum - track).max(0.0)
    }

    /// Escreve com as maiúsculas centradas em `cy`. Devolve a largura.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, face: Face, px: f32, x: f32, cy: f32, text: &str, ink: impl Into<Ink>, align: Align) -> f32 {
        self.styled(face, px, x, cy, text, ink.into(), align, 0.0, 0.0)
    }

    /// `track` abre o espaço entre as letras; `lean` inclina.
    #[allow(clippy::too_many_arguments)]
    pub fn styled(
        &mut self, face: Face, px: f32, x: f32, cy: f32, text: &str, ink: Ink, align: Align, track: f32, lean: f32,
    ) -> f32 {
        let total = self.width(face, px, text, track);
        let mut pen = match align {
            Align::Left => x,
            Align::Centre => x - total * 0.5,
            Align::Right => x - total,
        };
        let base = (cy + px * CAP * 0.5).round();
        for c in text.chars() {
            let quarter = ((pen - pen.floor()) * 4.0).floor();
            let key = Key::Glyph(face, c, eighths(px), quarter as u8);
            if !self.sprites.contains_key(&key) {
                let s = self.glyph(face, c, px, quarter * 0.25);
                self.sprites.insert(key, s);
            }
            if let Some(Some(s)) = self.sprites.get(&key).copied() {
                let y = base + s.top;
                let h = s.h as f32;
                // O degradê corre da altura da maiúscula até a base, igual em todas as letras.
                let ty = |py: f32| (py - (base - px * CAP)) / (px * CAP);
                let ink = match ink {
                    Ink::Down(a, b) => Ink::Down(mix(a, b, ty(y)), mix(a, b, ty(y + h))),
                    other => other,
                };
                let skew = lean * h;
                self.sprite(s, pen.floor() + s.left + lean * (base - y - h), y, ink, skew);
            }
            pen += self.advance(face, px, c) + track;
        }
        total
    }

    fn glyph(&mut self, face: Face, c: char, px: f32, offset: f32) -> Option<Sprite> {
        let font = &self.fonts[face as usize];
        let k = px / f32::from(font.units_per_em());
        let id = font.glyph_index(c)?;
        let b = font.glyph_bounding_box(id)?;
        let left = (f32::from(b.x_min) * k + offset).floor();
        let top = (-f32::from(b.y_max) * k).floor();
        let w = ((f32::from(b.x_max) * k + offset).ceil() - left) as u32;
        let h = ((-f32::from(b.y_min) * k).ceil() - top) as u32;
        let mut pen = Outline {
            to: Rasterizer::new(w as usize, h as usize),
            place: (k, offset - left, -top),
            start: point(0.0, 0.0),
            at: point(0.0, 0.0),
        };
        font.outline_glyph(id, &mut pen)?;
        let mut cover = vec![0.0f32; (w * h) as usize];
        pen.to.for_each_pixel(|i, a| {
            if let Some(p) = cover.get_mut(i) {
                *p = a;
            }
        });
        // Um pixel de folga em volta, para letras inclinadas.
        self.paint(w + 2, h + 2, left - 1.0, top - 1.0, |x, y| {
            let (x, y) = (x as i32 - 1, y as i32 - 1);
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                0.0
            } else {
                // Letra clara em fundo escuro sai fina sem este reforço.
                cover[(y as u32 * w + x as u32) as usize].powf(0.88)
            }
        })
    }

    /// Corta `text` com reticências para caber em `max`.
    pub fn fit(&self, face: Face, px: f32, text: &str, max: f32) -> String {
        if self.width(face, px, text, 0.0) <= max {
            return text.to_owned();
        }
        let mut cut: Vec<char> = text.chars().collect();
        while cut.pop().is_some() {
            let s = cut.iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(face, px, &s, 0.0) <= max {
                return s;
            }
        }
        String::new()
    }

    /// Quebra `text` em até duas linhas.
    pub fn wrap(&self, face: Face, px: f32, text: &str, max: f32) -> Vec<String> {
        let mut first = String::new();
        let mut words = text.split(' ').peekable();
        while let Some(word) = words.peek() {
            let next = if first.is_empty() { (*word).to_owned() } else { format!("{first} {word}") };
            if !first.is_empty() && self.width(face, px, &next, 0.0) > max {
                break;
            }
            first = next;
            words.next();
        }
        let rest = words.collect::<Vec<_>>().join(" ");
        let mut lines = vec![self.fit(face, px, &first, max)];
        if !rest.is_empty() {
            lines.push(self.fit(face, px, &rest, max));
        }
        lines
    }
}

/// Leva o contorno da letra, em unidades da fonte, para os pixels.
struct Outline {
    to: Rasterizer,
    /// Escala e deslocamento.
    place: (f32, f32, f32),
    start: At,
    at: At,
}

impl Outline {
    fn map(&self, x: f32, y: f32) -> At {
        let (k, dx, dy) = self.place;
        point(x * k + dx, dy - y * k)
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.map(x, y);
        self.start = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.map(x, y);
        self.to.draw_line(self.at, to);
        self.at = to;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let to = self.map(x, y);
        self.to.draw_quad(self.at, self.map(x1, y1), to);
        self.at = to;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let to = self.map(x, y);
        self.to.draw_cubic(self.at, self.map(x1, y1), self.map(x2, y2), to);
        self.at = to;
    }
    fn close(&mut self) {
        self.to.draw_line(self.at, self.start);
        self.at = self.start;
    }
}

/// Distância de `p` até o traço de `a` a `b`.
pub fn segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}
