//! As cores de cada tema e a cena que vai com ele.

use crate::cena::Scene;
use crate::tinta::{Rgba, fade, rgb};

pub struct Theme {
    pub scene: Scene,
    /// O painel, de cima para baixo.
    pub panel: [Rgba; 2],
    pub text: Rgba,
    pub muted: Rgba,
    /// Degradê da linha escolhida e do que está ligado.
    pub accent: [Rgba; 2],
    /// Letra em cima do degradê.
    pub on: Rgba,
    /// Cor de destaque em cima do painel.
    pub tint: Rgba,
    /// Clareia o painel escuro, ou escurece o claro: linhas, botões e trilhos.
    pub veil: Rgba,
    pub trouble: Rgba,
    /// Sem transparência, a não ser que a pessoa peça.
    pub solid: bool,
}

impl Theme {
    pub const fn veil(&self, a: f32) -> Rgba {
        fade(self.veil, a)
    }

    /// Quanto o painel cobre, conforme a opção Transparência.
    pub const fn cover(&self, glass: usize) -> f32 {
        match glass {
            0 if self.solid => 1.0,
            0 => 0.965,
            1 => 0.88,
            2 => 0.76,
            _ => 1.0,
        }
    }
}

const DARK: Theme = Theme {
    scene: Scene::Sunset,
    panel: [rgb(0x1A1027), rgb(0x0F0B18)],
    text: rgb(0xF6F7FB),
    muted: rgb(0xA79DB8),
    accent: [rgb(0xFF4D8D), rgb(0xFFA24C)],
    on: rgb(0x24061A),
    tint: rgb(0xFF7FA6),
    veil: rgb(0xFFFFFF),
    trouble: rgb(0xFF8A6B),
    solid: false,
};

pub const THEMES: [Theme; 9] = [
    DARK,
    // Oceano.
    Theme {
        scene: Scene::Ocean,
        panel: [rgb(0x0A1C28), rgb(0x07131C)],
        muted: rgb(0x8FAAB9),
        accent: [rgb(0x22C1E6), rgb(0x6FF0CF)],
        on: rgb(0x02222B),
        tint: rgb(0x5FDDEB),
        ..DARK
    },
    // Neon.
    Theme {
        scene: Scene::Neon,
        panel: [rgb(0x140A2B), rgb(0x0A0618)],
        muted: rgb(0xA394C4),
        accent: [rgb(0xB45CFF), rgb(0x4FE3FF)],
        on: rgb(0x10052B),
        tint: rgb(0xC98CFF),
        ..DARK
    },
    // Grafite.
    Theme {
        scene: Scene::Rain,
        panel: [rgb(0x171A1E), rgb(0x0E1012)],
        muted: rgb(0x99A1AA),
        accent: [rgb(0xFFFFFF), rgb(0xC9D1DA)],
        on: rgb(0x101317),
        tint: rgb(0xE6EBF0),
        ..DARK
    },
    // Miami à noite.
    Theme {
        scene: Scene::Miami,
        panel: [rgb(0x071A26), rgb(0x050F18)],
        muted: rgb(0x8BA9B8),
        accent: [rgb(0xFF4FA3), rgb(0xFF86C8)],
        on: rgb(0x2B0418),
        tint: rgb(0x43E8DA),
        ..DARK
    },
    // Pantanal.
    Theme {
        scene: Scene::Swamp,
        panel: [rgb(0x10201A), rgb(0x0A1410)],
        muted: rgb(0x97AF9F),
        accent: [rgb(0x8FD85A), rgb(0xF4D35E)],
        on: rgb(0x14230A),
        tint: rgb(0xB9E57A),
        ..DARK
    },
    // Praia de manhã: o único claro.
    Theme {
        scene: Scene::Morning,
        panel: [rgb(0xFFF8EE), rgb(0xF7EADA)],
        text: rgb(0x2C2A33),
        muted: rgb(0x685D59),
        accent: [rgb(0xFF8A70), rgb(0xFFC071)],
        on: rgb(0x3A1408),
        tint: rgb(0xB03E26),
        veil: rgb(0x4A2E1C),
        trouble: rgb(0xB3341C),
        solid: false,
    },
    // Preto OLED: preto de verdade, com o pixel apagado.
    Theme {
        scene: Scene::Night,
        panel: [rgb(0x000000), rgb(0x000000)],
        muted: rgb(0x9A958C),
        accent: [rgb(0xFFC45A), rgb(0xFF8A45)],
        on: rgb(0x241200),
        tint: rgb(0xFFC76B),
        solid: true,
        ..DARK
    },
    // Natal: pinheiro, vermelho e dourado.
    Theme {
        scene: Scene::Christmas,
        panel: [rgb(0x0B211B), rgb(0x071510)],
        muted: rgb(0x9DB5A6),
        accent: [rgb(0xE8453C), rgb(0xF6B84B)],
        on: rgb(0x2A0705),
        tint: rgb(0xF4C76A),
        ..DARK
    },
];

/// O tema de verdade, na ordem de `Choice::Theme`: "Hora do jogo" (o quinto) usa a manhã, o dia, o
/// pôr do sol ou o neon da noite.
pub fn worn(pick: usize, hour: Option<u32>) -> usize {
    match pick {
        0..=3 => pick,
        4 => match hour.unwrap_or(18) {
            5..=8 => 6,
            9..=16 => 1,
            17..=19 => 0,
            _ => 2,
        },
        _ => (pick - 1).min(THEMES.len() - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(c: Rgba) -> f32 {
        let part = |v: f32| if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(c[0]) + 0.7152 * part(c[1]) + 0.0722 * part(c[2])
    }

    /// Dá para ler: 4,5 de contraste em todo texto, nas duas pontas de cada degradê.
    #[test]
    fn every_theme_can_be_read() {
        let apart = |a: Rgba, b: Rgba| {
            let (a, b) = (light(a), light(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for (i, t) in THEMES.iter().enumerate() {
            for back in t.panel {
                for ink in [t.text, t.muted, t.tint, t.trouble] {
                    assert!(apart(ink, back) >= 4.5, "tema {i}: {}", apart(ink, back));
                }
            }
            for back in t.accent {
                assert!(apart(t.on, back) >= 4.5, "tema {i}: {}", apart(t.on, back));
            }
        }
    }
}
