//! As cenas do topo do menu, uma para cada tema. O cenário parado é pintado uma vez, em outra thread;
//! o que se mexe por cima (brilho na água, estrelas, chuva, vaga-lumes) são poucas peças por quadro, em `life`.
//!
//! Tudo aqui usa uma folha de 519 por 128, seja qual for o tamanho na tela.

use ab_glyph_rasterizer::{Rasterizer, point};

use crate::icones::Point;
use crate::tinta::{Ink, Kit, Rgba, fade, mix, rgb, segment};

const W: f32 = 519.0;
const H: f32 = 128.0;
/// Onde o céu encontra o mar na maioria das cenas.
const SEA: f32 = 90.0;
const WHITE: Rgba = rgb(0xFFFFFF);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Sunset,
    Ocean,
    Neon,
    Rain,
    Miami,
    Swamp,
    Morning,
    Night,
    Christmas,
}

/// O fundo e o que fica na frente de tudo (palmeiras, torre), para a vida da cena passar entre os dois.
pub struct Art {
    pub back: Vec<u8>,
    pub front: Vec<u8>,
}

/// Sorteio fixo de 0 a 1: a cena sai sempre igual.
fn luck(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Sorteio contínuo, para relevo e nuvens.
fn hills(x: f32, seed: i32) -> f32 {
    let (i, f) = (x.floor(), x - x.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let (a, b) = (luck(i as i32, seed), luck(i as i32 + 1, seed));
    a + (b - a) * f
}

/// A folha onde a cena é pintada, em pixels de verdade.
struct Paper {
    w: usize,
    h: usize,
    s: f32,
    px: Vec<Rgba>,
}

/// Um traço: começo, fim e meia espessura em cada ponta.
type Stroke = (Point, Point, f32, f32);

impl Paper {
    fn new(w: usize, h: usize) -> Self {
        Self { w, h, s: h as f32 / H, px: vec![[0.0; 4]; w * h] }
    }

    /// Passa por cada pixel da caixa, com o ponto na medida da folha.
    fn each(&mut self, area: [f32; 4], ink: impl Fn(f32, f32) -> (Rgba, f32)) {
        let side = |v: f32, most: usize| (v * self.s).clamp(0.0, most as f32) as usize;
        let (x0, y0) = (side(area[0], self.w), side(area[1], self.h));
        let (x1, y1) = (side(area[2] + 1.0 / self.s, self.w), side(area[3] + 1.0 / self.s, self.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (c, cover) = ink((x as f32 + 0.5) / self.s, (y as f32 + 0.5) / self.s);
                let a = c[3] * cover.clamp(0.0, 1.0);
                if a > 0.0 {
                    let d = &mut self.px[y * self.w + x];
                    let all = a + d[3] * (1.0 - a);
                    let part = a / all;
                    *d = [d[0] + (c[0] - d[0]) * part, d[1] + (c[1] - d[1]) * part, d[2] + (c[2] - d[2]) * part, all];
                }
            }
        }
    }

    fn sky(&mut self, to: f32, stops: [Rgba; 3], turn: f32) {
        self.each([0.0, 0.0, W + 9.0, to], |_, y| {
            let t = y / to;
            let c = if t < turn { mix(stops[0], stops[1], t / turn) } else { mix(stops[1], stops[2], ((t - turn) / (1.0 - turn)).min(1.0)) };
            (c, 1.0)
        });
    }

    fn stars(&mut self, to: f32, bright: f32) {
        let s = self.s;
        self.each([0.0, 0.0, W + 9.0, to], |x, y| {
            let (cx, cy) = ((x / 13.0) as i32, (y / 13.0) as i32);
            if luck(cx, cy + 40) < 0.6 {
                return (WHITE, 0.0);
            }
            let at = ((cx as f32 + luck(cx, cy)) * 13.0, (cy as f32 + luck(cy, cx)) * 13.0);
            let r = 0.45 + 0.55 * luck(cx, cy + 9);
            let a = ((r - (x - at.0).hypot(y - at.1)) * s + 0.5).clamp(0.0, 1.0);
            (WHITE, a * bright * (1.0 - y / to).powf(0.7))
        });
    }

    fn glow(&mut self, x: f32, y: f32, r: f32, reach: f32, c: Rgba) {
        let far = r + reach * 4.0;
        self.each([x - far, y - far, x + far, y + far], |px, py| {
            (c, (-((px - x).hypot(py - y) - r).max(0.0) / reach).exp())
        });
    }

    fn disc(&mut self, x: f32, y: f32, r: f32, c: [Rgba; 2], cut: bool) {
        let s = self.s;
        self.each([x - r, y - r, x + r, y + r], |px, py| {
            let mut a = ((r - (px - x).hypot(py - y)) * s + 0.5).clamp(0.0, 1.0);
            if cut && py > y - r * 0.25 {
                // Faixas cada vez mais largas para baixo.
                let k = (py - (y - r * 0.25)) / 6.5;
                let gap = (0.12 + 0.07 * k.floor()) * 6.5;
                a *= 1.0 - ((gap - k.fract() * 6.5) * s + 0.5).clamp(0.0, 1.0);
            }
            (mix(c[0], c[1], (py - y + r) / (2.0 * r)), a)
        });
    }

    /// Mancha macia, para nuvem fina e névoa.
    fn mist(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Rgba) {
        self.each([x - rx, y - ry, x + rx, y + ry], |px, py| {
            let d = ((px - x) / rx).powi(2) + ((py - y) / ry).powi(2);
            (c, (1.0 - d).clamp(0.0, 1.0))
        });
    }

    /// Nuvem gorda de base reta, clara em cima e sombreada embaixo.
    fn cumulus(&mut self, x: f32, y: f32, size: f32, light: Rgba, shade: Rgba) {
        const PUFFS: [(f32, f32, f32); 7] =
            [(-1.05, -0.16, 0.24), (-0.62, -0.34, 0.38), (-0.12, -0.60, 0.50), (0.36, -0.44, 0.44), (0.78, -0.26, 0.32), (1.14, -0.12, 0.20), (0.05, -0.18, 0.42)];
        let s = self.s;
        self.each([x - size * 1.4, y - size * 1.2, x + size * 1.4, y], |px, py| {
            let d = PUFFS.iter().map(|p| (px - x - p.0 * size).hypot(py - y - p.1 * size) - p.2 * size).fold(f32::MAX, f32::min);
            let base = (y - py) * s;
            let a = (0.5 - d * s * 0.5).clamp(0.0, 1.0) * base.clamp(0.0, 1.0);
            (mix(light, shade, ((py - y) / size + 1.0).clamp(0.0, 1.0).powi(2)), a)
        });
    }

    /// Tudo o que fica abaixo de uma linha de relevo, até `to`.
    fn below(&mut self, to: f32, top: impl Fn(f32) -> f32, ink: impl Fn(f32, f32) -> Rgba) {
        let s = self.s;
        self.each([0.0, 0.0, W + 9.0, to], |x, y| (ink(x, y), if y > to { 0.0 } else { (y - top(x)) * s + 0.5 }));
    }

    fn poly(&mut self, points: &[Point], ink: impl Fn(f32, f32) -> Rgba) {
        let edge = |pick: fn(&Point) -> f32| points.iter().map(pick).fold((f32::MAX, f32::MIN), |b, v| (b.0.min(v), b.1.max(v)));
        let ((x0, x1), (y0, y1)) = (edge(|p| p.0), edge(|p| p.1));
        let (ox, oy) = ((x0 * self.s).floor() - 1.0, (y0 * self.s).floor() - 1.0);
        let (w, h) = ((x1 * self.s - ox).ceil() as usize + 2, (y1 * self.s - oy).ceil() as usize + 2);
        let mut to = Rasterizer::new(w, h);
        for (i, a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            to.draw_line(point(a.0 * self.s - ox, a.1 * self.s - oy), point(b.0 * self.s - ox, b.1 * self.s - oy));
        }
        let mut cover = vec![0.0f32; w * h];
        to.for_each_pixel(|i, a| {
            if let Some(c) = cover.get_mut(i) {
                *c = a;
            }
        });
        let s = self.s;
        self.each([x0, y0, x1, y1], |x, y| {
            let (cx, cy) = ((x * s - ox) as usize, (y * s - oy) as usize);
            (ink(x, y), cover.get(cy * w + cx).copied().unwrap_or(0.0))
        });
    }

    fn block(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], |_, _| c);
    }

    fn strokes(&mut self, parts: &[Stroke], c: Rgba) {
        let s = self.s;
        for &(a, b, ra, rb) in parts {
            let m = ra.max(rb) + 1.0;
            let area = [a.0.min(b.0) - m, a.1.min(b.1) - m, a.0.max(b.0) + m, a.1.max(b.1) + m];
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = (dx * dx + dy * dy).max(1e-4);
            self.each(area, |x, y| {
                let t = (((x - a.0) * dx + (y - a.1) * dy) / long).clamp(0.0, 1.0);
                (c, (ra + (rb - ra) * t - segment((x, y), a, b)) * s + 0.5)
            });
        }
    }

    fn line(&mut self, points: &[Point], r: f32, c: Rgba) {
        let parts: Vec<Stroke> = points.windows(2).map(|p| (p[0], p[1], r, r)).collect();
        self.strokes(&parts, c);
    }

    /// Fileira de prédios com janelas acesas. `tall` diz a altura em cada ponto.
    fn city(&mut self, base: f32, seed: i32, tall: impl Fn(f32, f32) -> f32, wall: Rgba, haze: Rgba, window: Rgba) {
        let (mut x, mut i) = (-4.0, seed);
        while x < W + 9.0 {
            let wide = (9.0 + 12.0 * luck(i, 1)).round();
            let h = tall(x + wide * 0.5, luck(i, 2));
            self.tower(x, base, wide, h, i, wall, haze, window);
            x += wide + if luck(i, 3) > 0.7 { 5.0 } else { 0.0 };
            i += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tower(&mut self, x: f32, base: f32, wide: f32, h: f32, id: i32, wall: Rgba, haze: Rgba, window: Rgba) {
        // Janela em pixels inteiros: borrada, ela vira uma mancha.
        let unit = (3.6 * self.s).round() / self.s;
        self.each([x, base - h, x + wide, base], |px, py| {
            let (wx, wy) = ((px - x) / unit, (py - base + h) / unit);
            let c = mix(wall, haze, 0.30 * (py - base + h) / h.max(1.0) + 0.12 * luck(id, 7));
            let lit = wx.fract() > 0.45 && wy.fract() > 0.5 && px < x + wide - unit * 0.4 && luck(id * 31 + wx as i32, wy as i32) > 0.62;
            (if lit { mix(c, window, 0.8) } else { c }, 1.0)
        });
    }

    /// Mar que espelha o que já está pintado acima, tremido pelas ondas, com o reflexo do sol.
    fn sea(&mut self, from: f32, near: Rgba, ground: Rgba, mirror: f32, sun: Option<(f32, f32, Rgba)>) {
        let (above, w, s) = (self.px.clone(), self.w, self.s);
        self.each([0.0, from, W + 9.0, H], |x, y| {
            let t = (y - from) / (H - from);
            let row = ((y - from) / 2.4) as i32;
            let wave = ((y - from) / 2.4).fract();
            let shake = (luck(row, 6) - 0.5) * (3.0 + 12.0 * t);
            let (mx, my) = (((x + shake) * s).clamp(0.0, w as f32 - 1.0) as usize, ((from - (y - from) * 1.7 - 0.5).max(0.0) * s) as usize);
            let mut c = mix(near, ground, 0.8 * t);
            c = mix(c, above[my * w + mx], mirror * (1.0 - t) * if wave < 0.62 { 1.0 } else { 0.6 });
            if let Some((sx, r, light)) = sun {
                let wide = r * (0.95 - 0.25 * t) * (0.45 + 0.75 * luck(row, 5));
                let d = (x - sx - (luck(row, 6) - 0.5) * 16.0).abs() - wide;
                let a = (0.5 - d / 5.0).clamp(0.0, 1.0) * if wave < 0.62 { 1.0 } else { 0.25 };
                c = mix(c, light, a * 0.8 * (1.0 - t * 0.7));
            }
            (c, 1.0)
        });
    }

    /// Some dentro do painel embaixo, escurece atrás do nome e vira bytes com os cantos redondos.
    fn finish(mut self, corner: f32, ground: Rgba, shade: Option<Rgba>) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for y in 0..self.h {
            let low = ((y as f32 + 0.5) / self.s - H + 26.0).clamp(0.0, 26.0) / 26.0;
            let low = low * low * (3.0 - 2.0 * low);
            for x in 0..self.w {
                let c = &mut self.px[y * self.w + x];
                // Some no pé: por baixo está o painel, com a transparência que a pessoa escolheu.
                let a = c[3] * (1.0 - low);
                *c = mix(*c, ground, low);
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                if let Some(dark) = shade {
                    let far = (1.0 - fx / self.s / (W * 0.62)).clamp(0.0, 1.0);
                    *c = mix(*c, dark, far * 0.42 * (1.0 - low));
                }
                let qx = (corner - fx).max(fx - (self.w as f32 - corner)).max(0.0);
                let qy = (corner - fy).max(0.0);
                let round = if qy > 0.0 { (corner - qx.hypot(qy) + 0.5).clamp(0.0, 1.0) } else { 1.0 };
                // Um tico de ruído tira as faixas do degradê.
                let grain = (luck(x as i32, y as i32 + 7000) - 0.5) / 255.0;
                out.extend([c[0], c[1], c[2]].map(|v| ((v + grain).clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
                out.push((a * round * 255.0 + 0.5) as u8);
            }
        }
        out
    }
}

/// Ângulo de cada folha da palmeira a partir da horizontal, comprimento e queda.
const LEAVES: [(f32, f32, f32); 8] = [
    (8.0, 1.0, 0.62), (38.0, 0.95, 0.52), (68.0, 0.72, 0.36), (104.0, 0.7, 0.34),
    (140.0, 0.92, 0.5), (172.0, 1.0, 0.62), (-22.0, 0.72, 0.5), (202.0, 0.74, 0.5),
];

/// Um ponto da folha: 0 é a copa, 1 a ponta.
fn along(leaf: (f32, f32, f32), top: Point, size: f32, t: f32) -> Point {
    let (sin, cos) = leaf.0.to_radians().sin_cos();
    let d = t * leaf.1 * size;
    (top.0 + cos * d, top.1 - sin * d + leaf.2 * size * t * t)
}

/// Pedaços de uma palmeira.
fn palm(root: Point, top: Point, size: f32) -> Vec<Stroke> {
    let mut parts = Vec::new();
    let bend = |t: f32| (root.0 + (top.0 - root.0) * t * t, root.1 + (top.1 - root.1) * t);
    for i in 0..10 {
        let (a, b) = (i as f32 / 10.0, (i + 1) as f32 / 10.0);
        let thick = |t: f32| size * (0.062 - 0.028 * t);
        parts.push((bend(a), bend(b), thick(a), thick(b)));
    }
    for leaf in LEAVES {
        let cos = leaf.0.to_radians().cos();
        let at = |t: f32| along(leaf, top, size, t);
        for i in 0..9 {
            let (a, b) = (i as f32 / 9.0, (i + 1) as f32 / 9.0);
            parts.push((at(a), at(b), size * 0.02 * (1.0 - a), size * 0.02 * (1.0 - b)));
            // Franjas penduradas, que dão o serrilhado da folha.
            let (p, long) = (at(b), size * 0.22 * (1.0 - b * 0.75));
            let side = cos.signum() * size * 0.05;
            parts.push((p, (p.0 + side, p.1 + long), size * 0.017, 0.0));
            let p = at(a + 0.055);
            parts.push((p, (p.0 + side, p.1 + long * 0.92), size * 0.016, 0.0));
        }
    }
    parts
}

/// Pinta `w` por `h` pixels RGBA. `ground` é a cor do painel, onde a cena se apaga.
pub fn paint(scene: Scene, w: u32, h: u32, corner: f32, ground: Rgba) -> Art {
    let (mut p, mut f) = (Paper::new(w as usize, h as usize), Paper::new(w as usize, h as usize));
    let shade = match scene {
        Scene::Sunset => sunset(&mut p, &mut f, ground),
        Scene::Ocean => ocean(&mut p, &mut f, ground),
        Scene::Neon => neon(&mut p, &mut f, ground),
        Scene::Rain => rain(&mut p, &mut f, ground),
        Scene::Miami => miami(&mut p, &mut f, ground),
        Scene::Swamp => swamp(&mut p, &mut f, ground),
        Scene::Morning => morning(&mut p, &mut f, ground),
        Scene::Night => night(&mut p),
        Scene::Christmas => christmas(&mut p, ground),
    };
    Art { back: p.finish(corner, ground, Some(shade)), front: f.finish(corner, ground, None) }
}

fn sunset(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (glow, low, dark) = (rgb(0xFFB36B), rgb(0xFF9A5C), rgb(0x150A24));
    let (x, y, r) = (345.0, 61.0, 33.0);
    p.sky(SEA, [rgb(0x2B1B63), rgb(0xC43A8C), low], 0.55);
    p.stars(SEA, 0.32);
    p.glow(x, y, r, 34.0, fade(glow, 0.55));
    p.disc(x, y, r, [rgb(0xFFE79A), rgb(0xFF5F7E)], true);
    for (cx, cy, rx, a) in [(0.6, 32.0, 62.0, 0.40), (0.79, 45.0, 48.0, 0.48), (0.33, 18.0, 80.0, 0.24), (0.12, 47.0, 60.0, 0.24)] {
        p.mist(cx * W, cy, rx, 2.6, fade(low, a));
    }
    // Mais baixos atrás do nome e na frente do sol.
    let tall = |at: f32, k: f32| {
        if (at - x).abs() < r * 1.25 { 4.0 + 8.0 * k } else if at < W * 0.5 { 6.0 + 10.0 * k } else { 9.0 + 25.0 * k.powf(1.4) }
    };
    p.city(SEA, 0, tall, rgb(0x4A1F63), low, rgb(0xFFD98A));
    p.sea(SEA, rgb(0x5B2A78), ground, 0.5, Some((x, r, rgb(0xFF8175))));
    f.strokes(&palm((483.0, 134.0), (459.0, 34.0), 42.0), dark);
    f.strokes(&palm((501.0, 134.0), (511.0, 58.0), 32.0), dark);
    dark
}

fn ocean(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (light, blue) = (rgb(0xFFFFFF), rgb(0x9FD3E6));
    p.sky(SEA - 6.0, [rgb(0x0B5FA8), rgb(0x36A6D6), rgb(0xBDEBEA)], 0.6);
    p.glow(322.0, 27.0, 12.0, 26.0, fade(rgb(0xFFF6D6), 0.75));
    p.disc(322.0, 27.0, 12.0, [rgb(0xFFFFFF), rgb(0xFFF4CF)], false);
    p.cumulus(408.0, 73.0, 34.0, light, blue);
    p.cumulus(268.0, 79.0, 20.0, light, blue);
    p.cumulus(492.0, 80.0, 24.0, light, blue);
    p.cumulus(120.0, 82.0, 16.0, fade(light, 0.8), blue);
    p.cumulus(196.0, 20.0, 13.0, fade(light, 0.45), fade(blue, 0.5));
    // Água rasa, em faixas do azul-escuro ao turquesa.
    let (deep, clear) = (rgb(0x0C6FA6), rgb(0x2FD0CB));
    p.each([0.0, 84.0, W + 9.0, H], |x, y| {
        let t = (y - 84.0) / 44.0;
        let band = hills(x / 46.0 + (y * 0.7).floor() * 3.7, 11) - 0.5;
        (mix(mix(deep, clear, (t * 1.5 + band * 0.22).clamp(0.0, 1.0)), ground, (t * 1.3 - 0.55).clamp(0.0, 0.7)), 1.0)
    });
    // Veleiro ao longe.
    p.poly(&[(262.0, 85.0), (281.0, 85.0), (277.5, 89.4), (265.5, 89.4)], |_, _| rgb(0xF7FBFF));
    p.poly(&[(271.0, 60.0), (271.0, 83.4), (282.5, 83.4)], |_, _| rgb(0xFFFFFF));
    p.poly(&[(269.6, 65.0), (269.6, 83.4), (261.5, 83.4)], |_, _| rgb(0xFF7D66));
    p.mist(271.0, 92.0, 13.0, 1.6, fade(light, 0.5));
    // Ilhota de areia e palmeiras, na frente.
    let top = |x: f32, high: f32| 101.0 - high * (1.0 - ((x - 462.0) / 74.0).powi(2)).max(-4.0);
    f.below(H, |x| top(x, 11.0) + 2.4, |_, _| rgb(0xDFFBF4));
    f.below(H, |x| top(x, 10.0) + 4.0, |_, y| mix(rgb(0xFFEBC0), rgb(0xD9B27A), (y - 90.0) / 24.0));
    f.below(H, |x| 97.0 - 9.0 * (1.0 - ((x - 474.0) / 40.0).powi(2)).max(-9.0) - 1.4 * hills(x / 3.0, 4), |_, y| mix(rgb(0x2F8F5B), rgb(0x14573F), (y - 86.0) / 14.0));
    let trunk = rgb(0x0B3B3A);
    f.strokes(&palm((470.0, 98.0), (452.0, 42.0), 31.0), trunk);
    f.strokes(&palm((478.0, 98.0), (494.0, 52.0), 26.0), trunk);
    rgb(0x06283A)
}

/// Ponto para onde correm as linhas da grade do Neon.
const GRID: Point = (352.0, 84.0);

fn neon(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (cyan, pink) = (rgb(0x5CF2FF), rgb(0xFF4FD0));
    let line = GRID.1;
    p.sky(line, [rgb(0x0A0520), rgb(0x3A0F78), rgb(0xD12BB0)], 0.6);
    p.stars(line, 0.8);
    p.glow(GRID.0, 52.0, 35.0, 30.0, fade(rgb(0xD94BFF), 0.6));
    p.disc(GRID.0, 52.0, 35.0, [rgb(0x8CF6FF), pink], true);
    // Serras de arame dos dois lados do sol.
    let ridge = |x: f32, seed: i32, high: f32| {
        let open = ((x - GRID.0).abs() / 150.0 - 0.16).clamp(0.0, 1.0);
        let step = x / 21.0;
        let (a, b) = (luck(step.floor() as i32, seed), luck(step.floor() as i32 + 1, seed));
        line - (3.0 + high * (a + (b - a) * step.fract())) * open
    };
    p.below(line, |x| ridge(x, 21, 40.0), |_, y| mix(rgb(0x2A0E63), rgb(0x7A1C9C), (y - 40.0) / 44.0));
    p.below(line, |x| ridge(x + 9.0, 22, 24.0), |_, _| rgb(0x17083D));
    for (seed, high, off, c) in [(21, 40.0, 0.0, fade(pink, 0.75)), (22, 24.0, 9.0, fade(cyan, 0.9))] {
        let points: Vec<Point> = (0..=130).map(|i| (i as f32 * 4.0, ridge(i as f32 * 4.0 + off, seed, high))).collect();
        p.line(&points, 0.42, c);
    }
    p.each([0.0, line, W + 9.0, H], |_, y| (mix(rgb(0x3A0E72), ground, ((y - line) / 40.0).min(1.0)), 1.0));
    p.glow(GRID.0, line + 2.0, 0.0, 26.0, fade(pink, 0.22));
    for i in -22..=22 {
        let x = GRID.0 + i as f32 * 34.0;
        p.strokes(&[((GRID.0 + i as f32 * 8.0, line), (x, H), 0.28, 0.75)], fade(cyan, 0.42));
    }
    p.line(&[(0.0, line), (W + 9.0, line)], 0.7, cyan);
    f.strokes(&palm((497.0, 134.0), (476.0, 40.0), 38.0), rgb(0x07031A));
    rgb(0x07031A)
}

fn rain(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (cloud, pale, warm) = (rgb(0x3B434D), rgb(0xAEB9C6), rgb(0xFFC978));
    p.sky(SEA, [rgb(0x14181D), rgb(0x2C333C), rgb(0x69747F)], 0.6);
    p.glow(300.0, 32.0, 13.0, 24.0, fade(pale, 0.55));
    p.disc(300.0, 32.0, 13.0, [rgb(0xF7F9FB), rgb(0xC3CBD4)], false);
    // Nuvens pesadas, uma passando na frente da lua.
    for i in 0..26 {
        let (x, y) = (luck(i, 60) * W, 2.0 + 34.0 * luck(i, 61).powf(1.6));
        p.mist(x, y, 50.0 + 50.0 * luck(i, 62), 6.0 + 7.0 * luck(i, 63), fade(mix(rgb(0x20262D), cloud, luck(i, 64)), 0.5));
    }
    p.mist(318.0, 39.0, 60.0, 5.0, fade(cloud, 0.95));
    p.city(SEA, 90, |x, k| if x < 250.0 { 3.0 + 6.0 * k } else { 0.5 }, rgb(0x262C34), rgb(0x69747F), warm);
    // Ponte estaiada.
    let steel = rgb(0x12161B);
    let deck = |x: f32| 82.0 - 5.0 * (1.0 - ((x - 395.0) / 150.0).powi(2)).max(-2.0);
    let road: Vec<Point> = (0..=36).map(|i| (225.0 + i as f32 * 9.0, deck(225.0 + i as f32 * 9.0))).collect();
    for tower in [338.0, 452.0] {
        for i in 1..=9 {
            for side in [-1.0, 1.0] {
                let x = tower + side * i as f32 * 6.2;
                p.line(&[(tower, 34.0 + i as f32 * 2.6), (x, deck(x))], 0.24, fade(rgb(0x9AA5B1), 0.55));
            }
        }
        p.strokes(&[((tower, 30.0), (tower, SEA + 3.0), 1.0, 2.2)], steel);
    }
    for i in 0..12 {
        let x = 236.0 + i as f32 * 26.0;
        p.line(&[(x, deck(x)), (x, SEA + 1.0)], 0.7, steel);
    }
    p.line(&road, 1.5, steel);
    for i in 0..24 {
        let x = 232.0 + i as f32 * 12.4;
        p.glow(x, deck(x) - 3.2, 0.5, 1.5, fade(warm, 0.9));
    }
    p.sea(SEA, rgb(0x2A3038), ground, 0.75, Some((300.0, 12.0, fade(pale, 0.6))));
    f.strokes(&palm((512.0, 134.0), (500.0, 48.0), 34.0), rgb(0x0A0C0F));
    rgb(0x0A0C0F)
}

/// Os prédios da orla de Miami: posição, largura, altura e cor do neon.
const SKYLINE: [(f32, f32, f32, u32); 15] = [
    (232.0, 15.0, 20.0, 0), (248.0, 12.0, 31.0, 2), (262.0, 18.0, 25.0, 0), (281.0, 13.0, 47.0, 1), (296.0, 20.0, 34.0, 0),
    (317.0, 14.0, 62.0, 2), (333.0, 17.0, 40.0, 0), (351.0, 12.0, 53.0, 1), (365.0, 21.0, 30.0, 0), (387.0, 15.0, 69.0, 1),
    (404.0, 18.0, 44.0, 2), (423.0, 13.0, 56.0, 0), (438.0, 20.0, 36.0, 1), (459.0, 16.0, 49.0, 2), (477.0, 44.0, 24.0, 0),
];

fn miami(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (pink, teal, dark) = (rgb(0xFF4FA3), rgb(0x2FE6D6), rgb(0x040E16));
    p.sky(SEA, [rgb(0x04121F), rgb(0x0C3A52), rgb(0xD9478F)], 0.62);
    p.stars(70.0, 0.7);
    p.glow(388.0, SEA, 10.0, 44.0, fade(pink, 0.45));
    // Prédios do fundo, só silhueta.
    p.city(SEA, 40, |x, k| if x < 225.0 { 4.0 + 9.0 * k } else { 12.0 + 24.0 * k }, rgb(0x123448), rgb(0xD9478F), rgb(0xFFB9D8));
    for (i, (x, w, h, sign)) in SKYLINE.into_iter().enumerate() {
        p.tower(x, SEA, w, h, 200 + i as i32, rgb(0x081C2B), rgb(0x4A2A5C), rgb(0xFFE2A8));
        let (top, c) = (SEA - h, if sign == 1 { pink } else { teal });
        if sign > 0 {
            // Letreiro: coroa em degraus e um fio de neon que desce pela quina.
            p.block(x + w * 0.25, top - 4.0, w * 0.5, 4.2, rgb(0x081C2B));
            p.glow(x + w * 0.5, top - 3.0, 1.0, 5.0, fade(c, 0.55));
            p.line(&[(x + w * 0.25, top - 4.4), (x + w * 0.75, top - 4.4)], 0.55, c);
            p.line(&[(x + 0.5, top), (x + w - 1.0, top)], 0.5, c);
            p.line(&[(x + 0.5, top), (x + 0.5, SEA - 4.0)], 0.42, fade(c, 0.8));
        }
        if sign == 1 {
            p.line(&[(x + w * 0.5, top - 4.0), (x + w * 0.5, top - 13.0)], 0.4, rgb(0x2A4A5C));
        }
    }
    p.sea(SEA, rgb(0x0B2B3E), ground, 0.85, None);
    f.strokes(&palm((497.0, 134.0), (482.0, 40.0), 40.0), dark);
    f.strokes(&palm((230.0, 140.0), (219.0, 74.0), 25.0), dark);
    dark
}

fn swamp(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (gold, dark) = (rgb(0xF6CF6E), rgb(0x06140F));
    p.sky(SEA, [rgb(0x123A34), rgb(0x4F8F5E), gold], 0.62);
    p.glow(352.0, 66.0, 20.0, 34.0, fade(rgb(0xFFE9A6), 0.6));
    p.disc(352.0, 66.0, 20.0, [rgb(0xFFF6D2), rgb(0xFFD979)], false);
    for (x, y, rx) in [(250.0, 34.0, 90.0), (430.0, 46.0, 80.0), (110.0, 52.0, 100.0)] {
        p.mist(x, y, rx, 3.0, fade(gold, 0.3));
    }
    // Três fileiras de mata, cada vez mais escuras.
    for (seed, high, wide, c) in [(31, 13.0, 9.0, rgb(0x6FA067)), (32, 17.0, 13.0, rgb(0x356B4B)), (33, 9.0, 6.0, rgb(0x1C4634))] {
        p.below(SEA, |x| SEA - 2.0 - high * hills(x / wide, seed) - 4.0 * hills(x / 3.1, seed + 9), |_, y| mix(c, gold, ((y - 74.0) / 60.0).clamp(0.0, 0.25)));
    }
    p.mist(300.0, SEA - 2.0, 330.0, 6.0, fade(rgb(0xFBEBB4), 0.5));
    p.sea(SEA, rgb(0x274F3D), ground, 0.7, Some((352.0, 17.0, rgb(0xFFE08A))));
    // Ciprestes: tronco aberto no pé, copa larga e achatada em cima, com musgo pendurado.
    let mut cypress = |x: f32, top: f32, size: f32, seed: i32| {
        let foot = 101.0;
        let knee = foot - size * 0.26;
        f.strokes(&[((x + 1.0, top), (x, knee), size * 0.008, size * 0.022), ((x, knee), (x, foot), size * 0.022, size * 0.085)], dark);
        for i in 0..11 {
            let t = i as f32 / 10.0;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let long = size * (0.10 + 0.30 * (t * 2.6).min(1.0) * (1.25 - t)) * (0.7 + 0.5 * luck(i, seed));
            let y = top + size * 0.44 * t.powf(1.2);
            let tip = (x + side * long, y - size * 0.045);
            f.strokes(&[((x, y + size * 0.05), tip, size * 0.012, 0.35)], dark);
            // Tufos de folha ao longo do galho.
            for j in 0..5 {
                let k = 0.25 + 0.2 * j as f32;
                let at = (x + side * long * k, y - size * 0.045 * k + (luck(i * 5 + j, seed + 1) - 0.5) * size * 0.035);
                let r = size * (0.030 + 0.026 * luck(i * 5 + j, seed + 2));
                f.strokes(&[((at.0 - r * 1.3, at.1), (at.0 + r * 1.3, at.1 - r * 0.2), r * 0.75, r * 0.5)], dark);
                let hang = size * (0.05 + 0.12 * luck(i * 5 + j, seed + 3));
                f.strokes(&[((at.0, at.1), (at.0 + 0.5, at.1 + hang), size * 0.011, 0.0)], fade(dark, 0.9));
            }
        }
    };
    cypress(455.0, 14.0, 88.0, 301);
    cypress(501.0, 32.0, 70.0, 302);
    cypress(410.0, 54.0, 46.0, 303);
    // Garça e capim.
    f.strokes(&[((281.0, 86.0), (290.5, 87.6), 1.9, 0.5), ((282.0, 85.0), (278.6, 79.0), 0.8, 0.55), ((278.6, 79.0), (280.6, 74.6), 0.55, 0.5), ((280.8, 74.4), (275.6, 75.4), 0.9, 0.0), ((284.0, 87.6), (283.6, 97.0), 0.35, 0.3), ((286.0, 87.6), (286.6, 97.0), 0.35, 0.3)], dark);
    for i in 0..95 {
        let x = 200.0 + 330.0 * luck(i, 50).powf(0.7);
        let tall = 8.0 + 20.0 * luck(i, 51) * (x - 170.0) / 330.0;
        f.strokes(&[((x, 126.0), (x + (luck(i, 52) - 0.5) * 9.0, 122.0 - tall), 0.8, 0.0)], rgb(0x0B2218));
    }
    dark
}

fn morning(p: &mut Paper, f: &mut Paper, ground: Rgba) -> Rgba {
    let (coral, mint, wood) = (rgb(0xFF7F73), rgb(0x3FC4BC), rgb(0xFFF7EC));
    p.sky(76.0, [rgb(0x3E9BD0), rgb(0xA9D8E4), rgb(0xFFDDB8)], 0.6);
    p.glow(318.0, 58.0, 12.0, 26.0, fade(rgb(0xFFF3CE), 0.9));
    p.disc(318.0, 58.0, 12.0, [rgb(0xFFFFFF), rgb(0xFFEFC0)], false);
    p.cumulus(238.0, 70.0, 15.0, rgb(0xFFFFFF), rgb(0xFFD9C4));
    p.cumulus(382.0, 73.0, 19.0, rgb(0xFFFFFF), rgb(0xFFD9C4));
    p.cumulus(70.0, 73.0, 17.0, fade(WHITE, 0.8), rgb(0xE8D8D0));
    // Mar, espuma e areia molhada.
    p.each([0.0, 76.0, W + 9.0, 104.0], |x, y| {
        let t = ((y - 76.0) / 22.0 + (hills(x / 40.0 + y.floor() * 2.3, 14) - 0.5) * 0.16).clamp(0.0, 1.0);
        (mix(rgb(0x2B95B8), rgb(0x8BE3D6), t), 1.0)
    });
    p.glow(318.0, 77.0, 0.0, 12.0, fade(rgb(0xFFF3CE), 0.45));
    p.below(H, |x| shore(x) - 2.6, |_, _| rgb(0xFFFFFF));
    p.below(H, shore, |x, y| mix(rgb(0xE2B98C), rgb(0xFBE3BE), ((y - shore(x)) / 9.0).clamp(0.0, 1.0)));
    let _ = ground;
    // Posto de salva-vidas: palafita, varanda, rampa e bandeira.
    for x in [424.0, 441.0, 458.0, 474.0] {
        f.block(x, 80.0, 2.0, 29.0, rgb(0xE9D5BD));
    }
    f.line(&[(425.0, 84.0), (442.0, 106.0), (459.0, 84.0), (475.0, 106.0)], 0.6, rgb(0xD8BFA2));
    f.poly(&[(418.0, 80.0), (394.0, 108.0), (398.0, 108.0), (422.0, 82.0)], |_, _| wood);
    f.block(416.0, 78.0, 64.0, 3.4, wood);
    f.block(428.0, 50.0, 44.0, 28.0, coral);
    f.block(428.0, 60.0, 44.0, 5.0, rgb(0xFFC2A8));
    f.block(436.0, 56.0, 13.0, 12.0, rgb(0x2B6F8C));
    f.block(455.0, 56.0, 10.0, 22.0, wood);
    f.poly(&[(420.0, 51.0), (430.0, 40.0), (470.0, 40.0), (480.0, 51.0)], |_, _| mint);
    f.block(420.0, 50.0, 60.0, 2.0, wood);
    f.line(&[(417.0, 78.0), (417.0, 68.0), (428.0, 68.0)], 0.6, wood);
    f.line(&[(472.0, 68.0), (479.0, 68.0), (479.0, 78.0)], 0.6, wood);
    f.line(&[(450.0, 41.0), (450.0, 22.0)], 0.6, wood);
    f.poly(&[(450.5, 22.0), (464.0, 24.4), (450.5, 30.0)], |_, _| rgb(0xFFD25E));
    // Guarda-sol.
    f.line(&[(352.0, 84.0), (347.0, 112.0)], 0.7, wood);
    let rib = |t: f32| (331.0 + 43.0 * t, 90.0 + 6.0 * t - 3.0 * (t * 5.0).fract() * (1.0 - (t * 5.0).fract()));
    for i in 0..5 {
        let (a, b) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
        let dome = |t: f32| {
            let v = std::f32::consts::PI * (1.0 - t);
            (353.0 + 21.6 * v.cos(), 93.0 + 3.0 * (t * 2.0 - 1.0) - 17.0 * v.sin().powf(0.8))
        };
        let mut points: Vec<Point> = (0..=6).map(|k| dome(a + (b - a) * k as f32 / 6.0)).collect();
        points.extend([rib(b), (353.0, 77.0), rib(a)]);
        f.poly(&points, |_, _| if i % 2 == 0 { coral } else { wood });
    }
    rgb(0x0E4A66)
}

/// Onde a areia da praia começa.
fn shore(x: f32) -> f32 {
    98.0 + 3.0 * (x / 47.0).sin() + 1.4 * (x / 17.0 + 1.0).sin()
}

fn night(p: &mut Paper) -> Rgba {
    let (amber, black) = (rgb(0xFFB547), rgb(0x000000));
    p.each([0.0, 0.0, W + 9.0, H], |_, _| (black, 1.0));
    p.stars(80.0, 0.55);
    let (x, y) = (392.0, SEA - 6.0);
    // Sol em arcos finos, meio dentro do mar.
    for i in 0..7 {
        let (r, a) = (14.0 + i as f32 * 9.0, 1.0 - i as f32 * 0.135);
        let arc: Vec<Point> = (0..=60).map(|k| (180.0 + k as f32 * 3.0).to_radians()).map(|v| (x + r * v.cos(), y + r * v.sin())).collect();
        p.line(&arc, 0.75 - i as f32 * 0.06, fade(mix(amber, rgb(0xFF5C4D), i as f32 / 7.0), a));
    }
    p.glow(x, y, 0.0, 30.0, fade(amber, 0.16));
    p.each([0.0, y, W + 9.0, H], |_, _| (black, 1.0));
    for i in 0..6 {
        let (half, dy) = (112.0 - 14.0 * i as f32 + 10.0 * luck(i, 4), y + 2.0 + i as f32 * 5.0);
        let wave: Vec<Point> = (0..=50).map(|k| x - half + half * k as f32 / 25.0).map(|v| (v, dy + 0.9 * (v / 7.0 + i as f32 * 2.0).sin())).collect();
        p.line(&wave, 0.55, fade(mix(amber, rgb(0xFF5C4D), i as f32 / 6.0), 0.85 - 0.13 * i as f32));
    }
    black
}

/// A palmeira de Natal: pé, copa e tamanho.
const PINE: (Point, Point, f32) = ((396.0, 90.5), (412.0, 47.0), 53.0);
/// A estrela, logo acima da copa.
const STAR: Point = (413.0, 24.0);
/// Onde o mar de Natal começa.
const BAY: f32 = 82.0;
/// Vermelho, dourado, verde e branco quente.
const LAMPS: [Rgba; 4] = [rgb(0xFF4A3D), rgb(0xFFC24D), rgb(0x55D98A), rgb(0xFFE9C4)];
const BULBS: i32 = 40;

/// Lugar e cor de cada luzinha da palmeira: quatro por folha e oito enroladas no tronco.
fn bulb(i: i32) -> (Point, Rgba) {
    let (root, top, size) = PINE;
    let at = if i < 32 {
        let (x, y) = along(LEAVES[(i / 4) as usize], top, size, 0.30 + 0.22 * (i % 4) as f32);
        (x, y + 1.2)
    } else {
        let t = 0.10 + 0.11 * (i - 32) as f32;
        (root.0 + (top.0 - root.0) * t * t + if i % 2 == 0 { -1.3 } else { 1.3 }, root.1 + (top.1 - root.1) * t)
    };
    (at, LAMPS[((i * 7 + i / 4) % 4) as usize])
}

/// Quanto uma luzinha está acesa, de 0 a 1: sobe e desce macio, cada uma no seu tempo.
fn blink(i: i32, t: f32) -> f32 {
    0.62 + 0.38 * (t * (1.1 + 0.9 * luck(i, 121)) + 6.3 * luck(i, 122)).sin()
}

fn christmas(p: &mut Paper, ground: Rgba) -> Rgba {
    let (dark, gold, snow) = (rgb(0x03130F), rgb(0xFFC66B), rgb(0xE6F1EC));
    p.sky(BAY, [rgb(0x04151A), rgb(0x0E3B37), rgb(0x3F6B55)], 0.62);
    p.stars(62.0, 0.6);
    // Calor das luzes atrás da palmeira.
    p.glow(PINE.1.0, PINE.1.1 + 4.0, 10.0, 26.0, fade(rgb(0xE8A04A), 0.34));
    p.glow(300.0, BAY, 0.0, 34.0, fade(gold, 0.16));
    for (x, y, rx, a) in [(250.0, 60.0, 90.0, 0.16), (470.0, 52.0, 80.0, 0.14), (90.0, 50.0, 110.0, 0.10)] {
        p.mist(x, y, rx, 4.0, fade(rgb(0xA9D3C0), a));
    }
    // A costa do outro lado: morro com neve no alto e uma vila acesa.
    let ridge = |x: f32| BAY - 3.0 - 15.0 * hills(x / 58.0, 131) - 3.0 * hills(x / 11.0, 132);
    p.below(BAY, ridge, |x, y| mix(rgb(0x7FA79A), rgb(0x123C36), ((y - ridge(x)) / 7.0).clamp(0.0, 1.0).powf(0.6)));
    // Juntas em volta de três pontos, para parecer vila e não um cordão.
    for i in 0..84 {
        let (mid, wide) = [(296.0, 46.0), (150.0, 70.0), (492.0, 34.0)][(i % 3) as usize];
        let off = (luck(i, 133) - 0.5) * 2.0;
        let y = BAY - 1.6 - 6.5 * luck(i, 134).powf(1.7) * (1.0 - off.abs());
        p.glow(mid + off * off.abs().sqrt() * wide, y, 0.2, 0.55, fade(mix(gold, rgb(0xFFF0D0), luck(i, 136)), 0.45 + 0.5 * luck(i, 137)));
    }
    p.sea(BAY, rgb(0x0C2F30), ground, 0.85, None);
    // Ilhota de areia com neve por cima.
    let top = |x: f32| BAY + 11.0 - 6.5 * (1.0 - ((x - 404.0) / 62.0).powi(2)).max(-4.0) - 0.8 * hills(x / 6.0, 135);
    let foot = |x: f32| BAY + 9.0 + 2.6 * (1.0 - ((x - 404.0) / 62.0).powi(2)).max(-4.0);
    let s = p.s;
    p.each([330.0, 70.0, 480.0, 100.0], |x, y| {
        let cover = ((y - top(x)) * s + 0.5).clamp(0.0, 1.0) * ((foot(x) - y) * s + 0.5).clamp(0.0, 1.0);
        let warm = (1.0 - (x - 402.0).abs() / 46.0).clamp(0.0, 1.0);
        let c = mix(mix(rgb(0xB9D0CB), rgb(0xFFE6BC), warm * 0.8), rgb(0x6E5F48), ((y - top(x)) / 6.0 - 0.25).clamp(0.0, 1.0));
        (c, cover)
    });
    // Dois presentes na areia.
    for (x, y, w, h, c) in [(379.0, 81.5, 8.0, 6.5, rgb(0xB3262A)), (388.2, 83.0, 5.6, 5.0, rgb(0x1E6B4C))] {
        p.block(x, y, w, h, c);
        p.block(x + w * 0.5 - 0.6, y, 1.2, h, gold);
        p.line(&[(x, y + h * 0.3), (x + w, y + h * 0.3)], 0.4, gold);
        p.line(&[(x + w * 0.5 - 1.7, y - 1.5), (x + w * 0.5, y), (x + w * 0.5 + 1.7, y - 1.5)], 0.45, gold);
    }
    let (root, crown, size) = PINE;
    p.strokes(&palm(root, crown, size), dark);
    // Neve pousada nas folhas e o fio que sobe pelo tronco.
    for leaf in LEAVES {
        for i in 1..8 {
            let at = |t: f32| { let q = along(leaf, crown, size, t); (q.0, q.1 - size * 0.018) };
            let (a, b) = (i as f32 / 9.0, (i as f32 + 0.8) / 9.0);
            p.strokes(&[(at(a), at(b), 0.55 * (1.1 - a), 0.45 * (1.0 - b))], fade(snow, 0.75));
        }
    }
    for i in 32..BULBS - 1 {
        p.line(&[bulb(i).0, bulb(i + 1).0], 0.3, fade(gold, 0.6));
    }
    p.glow(STAR.0, STAR.1, 2.0, 7.0, fade(gold, 0.6));
    let star: Vec<Point> = (0..10).map(|i| {
        let (r, v) = (if i % 2 == 0 { 7.4 } else { 3.0 }, (i as f32 * 36.0 - 90.0).to_radians());
        (STAR.0 + r * v.cos(), STAR.1 + r * v.sin())
    }).collect();
    p.poly(&star, |_, y| mix(rgb(0xFFF3C9), rgb(0xFFB43E), (y - STAR.1 + 7.0) / 14.0));
    dark
}

/// O que acontece no jogo e aparece na cena, tudo de 0 a 1.
#[derive(Clone, Copy, Default)]
pub struct Air {
    pub rain: f32,
    pub chase: f32,
    pub night: f32,
    pub dusk: f32,
}

/// O tom da hora do jogo, por cima do cenário parado. Cena que já é noite ou chuva não escurece mais.
pub fn tone(k: &mut Kit, scene: Scene, x: f32, y: f32, w: f32, h: f32, corner: f32, air: Air) {
    if matches!(scene, Scene::Rain | Scene::Neon | Scene::Miami | Scene::Night | Scene::Christmas) {
        return;
    }
    for (c, most) in [(rgb(0x050B26), 0.42 * air.night), (rgb(0xFF7A3C), 0.17 * air.dusk), (rgb(0x27313C), 0.55 * air.rain)] {
        if most > 0.0 {
            k.rect(x, y, w, h, corner, Ink::Down(fade(c, most), fade(c, 0.0)));
        }
    }
}

/// Chuva e luz de polícia, entre o cenário e a palmeira.
pub fn weather(k: &mut Kit, scene: Scene, x: f32, y: f32, s: f32, t: f32, air: Air) {
    let mut stage = Stage { k, x, y, s, t };
    // Na Grafite já chove, e no Natal o que cai é neve.
    if air.rain > 0.0 && !matches!(scene, Scene::Rain | Scene::Christmas) {
        for i in 0..26 {
            let far = luck(i, 191);
            let way = t * (100.0 + 60.0 * luck(i, 192)) + luck(i, 193) * 400.0;
            let (fall, turn) = (way % 118.0, (way / 118.0) as i32);
            let px = luck(i + turn * 41, 194) * (W + 20.0) - fall * 0.16;
            let long = 7.0 + 7.0 * far;
            let c = if scene == Scene::Morning { rgb(0x3F6F8C) } else { rgb(0xDCE8F2) };
            stage.line((px, fall), (px - long * 0.16, (fall + long).min(120.0)), 0.5 + 0.3 * far, fade(c, (0.24 + 0.24 * far) * air.rain));
        }
    }
    if air.chase > 0.0 {
        // Uma cor de cada vez, devagar o bastante para não incomodar os olhos.
        let beat = 0.5 + 0.5 * (t * 4.2).sin();
        for (px, c, on) in [(70.0, rgb(0xFF2B3A), beat), (W - 70.0, rgb(0x2F6BFF), 1.0 - beat)] {
            stage.spot(px, 74.0, 200.0, 52.0, fade(c, (0.10 + 0.40 * on) * air.chase));
        }
    }
}

/// Luzinhas penduradas na beira de cima do painel. `y` é o alto dele e `u` a escala do menu.
pub fn wreath(k: &mut Kit, x: f32, y: f32, w: f32, u: f32, t: f32) {
    const ARCS: i32 = 7;
    const EACH: i32 = 6;
    let (left, wide) = (x + 16.0 * u, w - 32.0 * u);
    let at = |i: i32| {
        let v = i as f32 / (ARCS * EACH) as f32;
        let dip = (v * ARCS as f32).fract();
        (left + wide * v, y + (2.5 + 40.0 * dip * (1.0 - dip)) * u)
    };
    for i in 0..ARCS * EACH {
        k.thread(at(i), at(i + 1), (1.1 * u).max(1.0), Ink::Flat(fade(rgb(0x5C8A72), 0.55)));
    }
    for i in 0..ARCS * EACH {
        if i % EACH == 0 {
            continue;
        }
        let ((bx, by), c, on) = (at(i), LAMPS[(i % 4) as usize], blink(i + 60, t));
        k.glow(bx, by + 1.6 * u, 7.0 * u, 7.0 * u, fade(c, 0.34 * on));
        k.glow(bx, by + 1.6 * u, 2.5 * u, 3.1 * u, fade(mix(c, WHITE, 0.35 * on), 0.35 + 0.65 * on));
    }
}

/// Neve bem leve no corpo do painel; quem chama desenha antes do texto.
pub fn flurry(k: &mut Kit, x: f32, y: f32, w: f32, h: f32, u: f32, t: f32) {
    for i in 0..30 {
        let size = luck(i, 141);
        let way = t * (7.0 + 9.0 * size) + luck(i, 142) * h;
        let (fall, turn) = (way % h, (way / h) as i32);
        let sway = 7.0 * u * (t * 0.4 + 6.3 * luck(i, 143)).sin();
        let px = x + 12.0 * u + (w - 24.0 * u) * luck(i + turn * 37, 144) + sway;
        // Nasce e some aos poucos nas pontas.
        let ends = (fall.min(h - fall) / (40.0 * u)).min(1.0);
        let r = (1.6 + 1.7 * size) * u;
        k.glow(px.clamp(x + r, x + w - r), y + fall, r, r, fade(WHITE, (0.10 + 0.10 * size) * ends));
    }
}

/// O que se mexe na cena. `t` em segundos; `x, y` é o canto do cabeçalho e `s` a escala.
pub fn life(k: &mut Kit, scene: Scene, x: f32, y: f32, s: f32, t: f32) {
    let mut stage = Stage { k, x, y, s, t };
    match scene {
        Scene::Sunset => {
            stage.twinkle(12, 40.0, 0.8);
            stage.drift(0.45, 30.0, 70.0, 5.0, fade(rgb(0xFFB08A), 0.26));
            stage.shimmer(345.0, 40.0, SEA, rgb(0xFFD9A0), 0.7);
            stage.gulls(rgb(0x2B0F33), 40.0);
        }
        Scene::Ocean => {
            stage.drift(0.8, 24.0, 60.0, 9.0, fade(WHITE, 0.22));
            stage.shimmer(300.0, 210.0, 88.0, WHITE, 0.75);
            stage.gulls(WHITE, 34.0);
        }
        Scene::Neon => {
            stage.twinkle(16, 50.0, 1.0);
            // A grade corre na direção de quem olha.
            for i in 0..7 {
                let d = (i as f32 + (t * 0.35).fract()) / 7.0;
                let at = GRID.1 + 44.0 * d * d;
                stage.line((0.0, at), (W, at), 0.5 + 0.9 * d, fade(rgb(0x5CF2FF), 0.55 * d.min(0.5) * 2.0 * (1.0 - d * d)));
            }
        }
        Scene::Rain => {
            for i in 0..34 {
                let (fast, far) = (95.0 + 60.0 * luck(i, 71), luck(i, 72));
                let fall = (t * fast + luck(i, 73) * 400.0) % 118.0;
                let turn = ((t * fast + luck(i, 73) * 400.0) / 118.0) as i32;
                let px = luck(i + turn * 41, 74) * (W + 20.0) - fall * 0.16;
                let long = 7.0 + 7.0 * far;
                stage.line((px, fall), (px - long * 0.16, (fall + long).min(120.0)), 0.55 + 0.3 * far, fade(rgb(0xD6E2EE), 0.20 + 0.22 * far));
            }
            stage.shimmer(300.0, 24.0, SEA, rgb(0xDDE6EF), 0.4);
        }
        Scene::Miami => {
            stage.twinkle(12, 34.0, 0.9);
            // Neon que respira, luz no alto das torres e um avião passando.
            for (i, &(bx, w, h, sign)) in SKYLINE.iter().enumerate().filter(|b| b.1.3 > 0) {
                let beat = 0.5 + 0.5 * (t * 0.9 + i as f32 * 1.7).sin();
                let c = if sign == 1 { rgb(0xFF4FA3) } else { rgb(0x2FE6D6) };
                stage.spot(bx + w * 0.5, SEA - h - 3.0, w * 0.8, 7.0, fade(c, 0.30 * beat));
                stage.spot(bx + w * 0.5, SEA + 8.0, w * 0.45, 8.0, fade(c, 0.22 * beat));
                if sign == 1 {
                    let blink = (1.0 - ((t * 0.55 + i as f32 * 0.37).fract() * 3.0)).max(0.0);
                    stage.spot(bx + w * 0.5, SEA - h - 13.4, 2.6, 2.6, fade(rgb(0xFF5A5A), 0.35 + 0.65 * blink));
                }
            }
            let fly = (t * 0.022 + 0.3).fract();
            let blink = if (t * 1.1).fract() < 0.22 { 1.0 } else { 0.35 };
            stage.spot(W * (1.05 - 1.1 * fly), 12.0 + 6.0 * fly, 1.9, 1.9, fade(WHITE, blink));
            stage.shimmer(388.0, 120.0, SEA, rgb(0xFF9BC9), 0.4);
        }
        Scene::Swamp => {
            stage.drift(0.5, 88.0, 110.0, 6.0, fade(rgb(0xFFF0BE), 0.24));
            stage.shimmer(352.0, 22.0, SEA, rgb(0xFFF0B0), 0.6);
            for i in 0..13 {
                let (a, b) = (luck(i, 81) * 6.3, 0.25 + 0.35 * luck(i, 82));
                let px = 215.0 + 295.0 * luck(i, 83) + 9.0 * (t * b + a).sin();
                let py = 66.0 + 46.0 * luck(i, 84) + 5.0 * (t * b * 1.7 + a * 2.0).cos();
                let on = (t * (0.5 + 0.5 * luck(i, 85)) + a).sin().max(0.0);
                stage.spot(px, py, 6.0, 6.0, fade(rgb(0xD8FF7A), 0.34 * on));
                stage.spot(px, py, 1.7, 1.7, fade(rgb(0xF6FFC8), on));
            }
        }
        Scene::Morning => {
            stage.drift(0.6, 26.0, 60.0, 7.0, fade(WHITE, 0.3));
            stage.shimmer(318.0, 90.0, 78.0, WHITE, 0.7);
            // A espuma sobe na areia e volta.
            let reach = 2.2 + 2.2 * (t * 0.8).sin();
            for i in 0..26 {
                let px = |i: i32| i as f32 * 20.0;
                let at = |i: i32| shore(px(i)) + reach + 0.8 * (i as f32 * 1.3 + t * 0.6).sin();
                stage.line((px(i), at(i)), (px(i + 1), at(i + 1)), 1.7, fade(WHITE, 0.75));
            }
            stage.gulls(rgb(0x35586B), 36.0);
        }
        Scene::Night => {
            stage.twinkle(18, 70.0, 1.0);
            // Um brilho corre por cada fio de onda.
            for i in 0..6 {
                let half = 112.0 - 14.0 * i as f32;
                let at = 392.0 + half * (t * (0.35 + 0.05 * i as f32) + i as f32 * 1.9).sin();
                stage.spot(at, SEA - 4.0 + i as f32 * 5.0, 15.0, 1.9, fade(rgb(0xFFE2A8), 0.6 - 0.07 * i as f32));
            }
        }
        Scene::Christmas => stage.christmas(),
    }
}

struct Stage<'a> {
    k: &'a mut Kit,
    x: f32,
    y: f32,
    s: f32,
    t: f32,
}

impl Stage<'_> {
    fn spot(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Rgba) {
        self.k.glow(self.x + x * self.s, self.y + y * self.s, rx * self.s, ry * self.s, c);
    }

    fn line(&mut self, a: Point, b: Point, thick: f32, c: Rgba) {
        let at = |p: Point| (self.x + p.0 * self.s, self.y + p.1 * self.s);
        self.k.thread(at(a), at(b), (thick * self.s).max(1.0), Ink::Flat(c));
    }

    fn twinkle(&mut self, count: i32, to: f32, bright: f32) {
        for i in 0..count {
            let wave = (self.t * (0.5 + 0.8 * luck(i, 91)) + luck(i, 92) * 6.3).sin().max(0.0).powi(3);
            let (x, y) = (12.0 + (W - 24.0) * (i as f32 + luck(i, 93)) / count as f32, 5.0 + to * luck(i, 94));
            self.spot(x, y, 2.3, 2.3, fade(WHITE, wave * bright));
            self.spot(x, y, 6.5, 0.8, fade(WHITE, wave * bright * 0.5));
        }
    }

    /// Três nuvens finas que atravessam a cena bem devagar.
    fn drift(&mut self, fast: f32, y: f32, rx: f32, ry: f32, c: Rgba) {
        for i in 0..3 {
            let wide = W + rx * 2.0;
            let x = (i as f32 * 0.37 * wide + self.t * 5.0 * fast * (1.0 + 0.3 * i as f32)) % wide - rx;
            self.spot(x, y + (i as f32 - 1.0) * 9.0 * (ry / 9.0), rx * (1.0 - 0.18 * i as f32), ry, c);
        }
    }

    /// Brilhos que acendem e somem na água, mais juntos perto de `x`.
    fn shimmer(&mut self, x: f32, wide: f32, from: f32, c: Rgba, bright: f32) {
        for i in 0..18 {
            let life = self.t * (0.35 + 0.35 * luck(i, 95)) + luck(i, 96);
            let turn = life as i32;
            let wave = (life.fract() * std::f32::consts::PI).sin();
            let deep = luck(i + turn * 19, 97);
            let off = (luck(i + turn * 23, 98) - 0.5) * 2.0;
            let long = 3.0 + 7.0 * luck(i, 99) * (0.6 + deep);
            self.spot(x + off * off.abs().sqrt() * wide * (0.6 + deep), from + 3.0 + 22.0 * deep, long, 0.9 + 0.5 * deep, fade(c, wave * bright * (1.0 - 0.7 * deep)));
        }
    }

    fn christmas(&mut self) {
        let t = self.t;
        self.twinkle(10, 44.0, 0.7);
        self.shimmer(300.0, 230.0, BAY, rgb(0xFFD99A), 0.4);
        // O reflexo de cada cor desce pela água, em traços que tremem.
        for i in 0..11 {
            let (c, on) = (LAMPS[((i * 3 + 1) % 4) as usize], blink(i + 20, t));
            let px = 362.0 + 9.0 * i as f32;
            for row in 0..5 {
                let deep = row as f32 / 4.0;
                let shake = (1.2 + 3.0 * deep) * (t * (1.2 + 0.3 * luck(i, 124)) + row as f32 * 1.9 + i as f32).sin();
                let (dy, wide) = (3.6 * luck(i, row + 170), 0.6 + 0.6 * luck(i, row + 180));
                self.spot(px + shake, BAY + 11.0 + 18.0 * deep + dy, (5.4 - 1.4 * deep) * wide, 1.25, fade(c, on * 0.85 * (1.0 - 0.75 * deep)));
            }
        }
        for i in 0..BULBS {
            let ((x, y), c) = bulb(i);
            let on = blink(i, t);
            self.spot(x, y, 5.4, 5.4, fade(c, 0.42 * on));
            self.spot(x, y, 1.5, 1.5, fade(mix(c, WHITE, 0.4 * on), 0.4 + 0.6 * on));
        }
        // A estrela respira, com dois raios finos.
        let beat = 0.75 + 0.25 * (t * 0.9).sin();
        self.spot(STAR.0, STAR.1, 21.0, 21.0, fade(rgb(0xFFD27A), 0.34 * beat));
        self.spot(STAR.0, STAR.1, 19.0 * beat, 0.9, fade(rgb(0xFFF1C8), 0.7 * beat));
        self.spot(STAR.0, STAR.1, 0.9, 16.0 * beat, fade(rgb(0xFFF1C8), 0.7 * beat));
        // Neve em três distâncias: quanto mais perto, maior, mais rápida e mais macia.
        for (seed, count, fast, size, bright) in [(151, 44, 4.0, 1.0, 0.5), (156, 26, 7.5, 1.9, 0.8), (161, 10, 12.0, 4.2, 0.42)] {
            for i in 0..count {
                let way = t * fast * (0.8 + 0.4 * luck(i, seed)) + luck(i, seed + 1) * 480.0;
                let (fall, turn) = (way % 120.0, (way / 120.0) as i32);
                let sway = 1.6 * size * (t * (0.35 + 0.3 * luck(i, seed + 2)) + 6.3 * luck(i, seed + 3)).sin();
                let r = size * (0.8 + 0.4 * luck(i, seed + 4));
                let low = ((118.0 - fall) / 26.0).clamp(0.0, 1.0);
                self.spot(luck(i + turn * 53, seed) * W + sway, fall - 4.0, r, r, fade(WHITE, bright * low));
            }
        }
    }

    fn gulls(&mut self, c: Rgba, y: f32) {
        for i in 0..3 {
            let path = (self.t * 0.018 + i as f32 * 0.035 + 0.55).fract();
            let (x, y) = (W * (1.1 * path - 0.05), y - 14.0 * path + i as f32 * 5.0 + 2.0 * (self.t * 0.5 + i as f32).sin());
            // Bate as asas um pouco e plana.
            let beat = (self.t * 6.0 + i as f32 * 2.0).sin() * (self.t * 0.6 + i as f32).sin().max(0.0);
            let (span, lift) = (4.6 - 0.7 * i as f32, 1.4 + 1.3 * beat);
            for side in [-1.0, 1.0] {
                self.line((x, y), (x + side * span * 0.5, y - lift), 0.9, c);
                self.line((x + side * span * 0.5, y - lift), (x + side * span, y - lift * 0.35), 0.75, c);
            }
        }
    }
}
