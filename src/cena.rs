//! A cena do topo do menu: céu, sol, prédios, mar e palmeiras, pintada uma vez para cada tema e tamanho.

use crate::tinta::{Point, Rgba, mix, rgb, segment};

pub struct Scene {
    sky: [Rgba; 3],
    sun: [Rgba; 2],
    glow: Rgba,
    city: Rgba,
    window: Rgba,
    sea: Rgba,
    palm: Rgba,
    stars: f32,
    /// Sol cortado em faixas, ou inteiro.
    cut: bool,
}

pub const SCENES: [Scene; 4] = [
    // Pôr do sol.
    Scene {
        sky: [rgb(0x2B1B63), rgb(0xC43A8C), rgb(0xFF9A5C)],
        sun: [rgb(0xFFE79A), rgb(0xFF5F7E)],
        glow: rgb(0xFFB36B),
        city: rgb(0x4A1F63),
        window: rgb(0xFFD98A),
        sea: rgb(0x5B2A78),
        palm: rgb(0x150A24),
        stars: 0.35,
        cut: true,
    },
    // Oceano: dia claro.
    Scene {
        sky: [rgb(0x0A4E8A), rgb(0x2C9CCB), rgb(0xB6EDE6)],
        sun: [rgb(0xFFFFFF), rgb(0xFFF1C2)],
        glow: rgb(0xFFFFFF),
        city: rgb(0x3D8FB0),
        window: rgb(0xD8F6FF),
        sea: rgb(0x0E7C96),
        palm: rgb(0x06283A),
        stars: 0.0,
        cut: false,
    },
    // Neon: noite.
    Scene {
        sky: [rgb(0x0A0520), rgb(0x3A0F78), rgb(0xD12BB0)],
        sun: [rgb(0x8CF6FF), rgb(0xFF4FD0)],
        glow: rgb(0xD94BFF),
        city: rgb(0x1C0A45),
        window: rgb(0x5CF2FF),
        sea: rgb(0x2A0C5E),
        palm: rgb(0x07031A),
        stars: 0.9,
        cut: true,
    },
    // Grafite: noite de lua.
    Scene {
        sky: [rgb(0x0F1216), rgb(0x272D35), rgb(0x5A646F)],
        sun: [rgb(0xF7F9FB), rgb(0xC3CBD4)],
        glow: rgb(0xAEB9C6),
        city: rgb(0x1B2026),
        window: rgb(0xFFC978),
        sea: rgb(0x2A3038),
        palm: rgb(0x0A0C0F),
        stars: 0.7,
        cut: false,
    },
];

/// Sorteio fixo de 0 a 1: a cena sai sempre igual.
fn luck(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Pedaços de uma palmeira: começo, fim e meia espessura em cada ponta.
fn palm(root: Point, top: Point, size: f32) -> Vec<(Point, Point, f32, f32)> {
    let mut parts = Vec::new();
    let bend = |t: f32| {
        let lean = (top.0 - root.0) * t * t;
        (root.0 + lean, root.1 + (top.1 - root.1) * t)
    };
    for i in 0..10 {
        let (a, b) = (i as f32 / 10.0, (i + 1) as f32 / 10.0);
        let thick = |t: f32| size * (0.062 - 0.028 * t);
        parts.push((bend(a), bend(b), thick(a), thick(b)));
    }
    // Ângulo da folha a partir da horizontal, comprimento e queda.
    for (angle, long, fall) in [
        (8.0f32, 1.0f32, 0.62f32), (38.0, 0.95, 0.52), (68.0, 0.72, 0.36), (104.0, 0.7, 0.34),
        (140.0, 0.92, 0.5), (172.0, 1.0, 0.62), (-22.0, 0.72, 0.5), (202.0, 0.74, 0.5),
    ] {
        let (sin, cos) = angle.to_radians().sin_cos();
        let at = |t: f32| {
            let d = t * long * size;
            (top.0 + cos * d, top.1 - sin * d + fall * size * t * t)
        };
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
pub fn paint(scene: &Scene, w: u32, h: u32, corner: f32, ground: Rgba) -> Vec<u8> {
    let (wf, hf) = (w as f32, h as f32);
    let s = hf / 128.0;
    let horizon = (hf * 0.7).round();
    let (sx, sy, sr) = (wf * 0.665, horizon - 29.0 * s, 33.0 * s);

    // Prédios: posição, largura e altura, mais baixos atrás do nome e na frente do sol.
    let mut city = Vec::new();
    let (mut x, mut i) = (-4.0 * s, 0);
    while x < wf {
        let wide = (9.0 + 12.0 * luck(i, 1)) * s;
        let place = x / wf;
        let sun = (x + wide * 0.5 - sx).abs() < sr * 1.25;
        let tall = if sun {
            4.0 + 8.0 * luck(i, 2)
        } else if place < 0.5 { 6.0 + 10.0 * luck(i, 2) } else { 9.0 + 25.0 * luck(i, 2).powf(1.4) };
        city.push((x.round(), (x + wide).round(), (horizon - tall * s).round(), i));
        x += wide + if luck(i, 3) > 0.7 { 5.0 * s } else { 0.0 };
        i += 1;
    }
    let trees = [
        palm((wf * 0.93, hf + 6.0 * s), (wf * 0.885, 34.0 * s), 42.0 * s),
        palm((wf * 0.965, hf + 6.0 * s), (wf * 0.985, 58.0 * s), 32.0 * s),
    ];
    let boxes = trees.each_ref().map(|t| {
        t.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, (p, q, ..)| {
            [b[0].min(p.0).min(q.0), b[1].min(p.1).min(q.1), b[2].max(p.0).max(q.0), b[3].max(p.1).max(q.1)]
        })
    });

    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for py in 0..h {
        // Só os galhos que passam perto desta linha.
        let row = trees.each_ref().map(|t| {
            let (y, m) = (py as f32 + 0.5, 4.0 * s);
            t.iter()
                .filter(|(p, q, ..)| y > p.1.min(q.1) - m && y < p.1.max(q.1) + m)
                .copied()
                .collect::<Vec<_>>()
        });
        for px in 0..w {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let far = (x - sx).hypot(y - sy) - sr;
            let glow = (-far.max(0.0) / (34.0 * s)).exp();
            let mut c;
            if y < horizon {
                let t = y / horizon;
                c = if t < 0.55 {
                    mix(scene.sky[0], scene.sky[1], t / 0.55)
                } else {
                    mix(scene.sky[1], scene.sky[2], (t - 0.55) / 0.45)
                };
                if scene.stars > 0.0 {
                    let cell = 13.0 * s;
                    let (cx, cy) = ((x / cell) as i32, (y / cell) as i32);
                    if luck(cx, cy + 40) > 0.6 {
                        let at = ((cx as f32 + luck(cx, cy)) * cell, (cy as f32 + luck(cy, cx)) * cell);
                        let r = (0.45 + 0.55 * luck(cx, cy + 9)) * s;
                        let a = (r - (x - at.0).hypot(y - at.1) + 0.5).clamp(0.0, 1.0);
                        c = mix(c, rgb(0xFFFFFF), a * scene.stars * (1.0 - t).powf(0.7) * 0.9);
                    }
                }
                c = mix(c, scene.glow, glow * 0.55);
                let mut body = (0.5 - far).clamp(0.0, 1.0);
                if scene.cut && y > sy - sr * 0.25 {
                    // Faixas cada vez mais largas para baixo.
                    let step = 6.5 * s;
                    let k = (y - (sy - sr * 0.25)) / step;
                    let gap = (0.12 + 0.07 * k.floor()) * step;
                    let from = k.fract() * step;
                    body *= 1.0 - (gap - from + 0.5).clamp(0.0, 1.0);
                }
                c = mix(c, mix(scene.sun[0], scene.sun[1], (y - sy + sr) / (2.0 * sr)), body);
                // Nuvens finas, na frente do sol.
                for (cx, cy, rx, a) in [(0.6, 0.36, 62.0, 0.20), (0.79, 0.50, 48.0, 0.24), (0.33, 0.20, 80.0, 0.12), (0.12, 0.52, 60.0, 0.12)] {
                    let d = ((x - cx * wf) / (rx * s)).powi(2) + ((y - cy * horizon) / (2.6 * s)).powi(2);
                    c = mix(c, scene.sky[2], a * 2.0 * (1.0 - d).clamp(0.0, 1.0));
                }
                if let Some(&(l, r, top, id)) = city.iter().rev().find(|b| x >= b.0 && x < b.1)
                    && y >= top
                {
                    c = mix(scene.city, scene.sky[2], 0.30 * (y - top) / (horizon - top).max(1.0) + 0.12 * luck(id, 7));
                    let unit = 3.6 * s;
                    let (wx, wy) = ((x - l) / unit, (y - top) / unit);
                    let inside = wx.fract() > 0.45 && wy.fract() > 0.5 && x < r - unit * 0.4;
                    if inside && luck(id * 31 + wx as i32, wy as i32) > 0.62 {
                        c = mix(c, scene.window, 0.8);
                    }
                }
            } else {
                let t = (y - horizon) / (hf - horizon);
                c = mix(mix(scene.sea, scene.sky[2], 0.35 * (1.0 - t)), mix(scene.sea, ground, 0.75), t);
                // Reflexo do sol, quebrado em ondas.
                let row = ((y - horizon) / (2.4 * s)) as i32;
                let wide = sr * (0.95 - 0.25 * t) * (0.45 + 0.75 * luck(row, 5));
                let shift = (luck(row, 6) - 0.5) * 16.0 * s;
                let d = (x - sx - shift).abs() - wide;
                let line = ((y - horizon) / (2.4 * s)).fract();
                let a = (0.5 - d / (5.0 * s)).clamp(0.0, 1.0) * if line < 0.62 { 1.0 } else { 0.25 };
                c = mix(c, mix(scene.sun[1], scene.glow, 0.4), a * 0.8 * (1.0 - t * 0.7));
                // Brilhos soltos no resto da água.
                let cell = 26.0 * s;
                let col = ((x + luck(row, 8) * 200.0 * s) / cell) as i32;
                if line < 0.4 && luck(col, row + 90) > 0.72 {
                    c = mix(c, scene.sky[2], 0.28 * (1.0 - t));
                }
            }
            // O pé da cena some dentro do painel.
            let low = ((y - hf + 26.0 * s) / (26.0 * s)).clamp(0.0, 1.0);
            c = mix(c, ground, low * low * (3.0 - 2.0 * low));
            for (tree, b) in row.iter().zip(boxes) {
                let m = 4.0 * s;
                if x < b[0] - m || x > b[2] + m || y < b[1] - m || y > b[3] + m {
                    continue;
                }
                let d = tree
                    .iter()
                    .map(|&(p, q, ra, rb)| {
                        let long = (q.0 - p.0).hypot(q.1 - p.1).max(0.01);
                        let t = (((x - p.0) * (q.0 - p.0) + (y - p.1) * (q.1 - p.1)) / (long * long)).clamp(0.0, 1.0);
                        segment((x, y), p, q) - (ra + (rb - ra) * t)
                    })
                    .fold(f32::MAX, f32::min);
                c = mix(c, mix(scene.palm, ground, low), (0.5 - d).clamp(0.0, 1.0));
            }
            // Sombra atrás do nome.
            let shade = (1.0 - x / (wf * 0.62)).clamp(0.0, 1.0) * 0.38;
            c = mix(c, scene.palm, shade * (1.0 - low));
            // Cantos de cima.
            let qx = (corner - x).max(x - (wf - corner)).max(0.0);
            let qy = (corner - y).max(0.0);
            let a = (corner - qx.hypot(qy) + 0.5).clamp(0.0, 1.0);
            // Um tico de ruído tira as faixas do degradê.
            let grain = (luck(px as i32, py as i32 + 7000) - 0.5) / 255.0;
            out.extend([c[0], c[1], c[2]].map(|v| ((v + grain).clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            out.push((if qy > 0.0 { a } else { 1.0 } * 255.0 + 0.5) as u8);
        }
    }
    out
}
