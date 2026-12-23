//! Clima e hora emprestados: guarda o que estava valendo, troca e devolve. A devolução é a do Kerosene
//! (MIT, `releaseWeather`): solta o clima forçado e entrega ao ciclo do jogo o que ele mostrava antes.

use crate::corpo::n;
use crate::game::{BUILD, Game, id, joaat};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sky {
    /// O clima que o jogo mostrava; 0, não deu para ler.
    pub hash: u32,
    /// O que a pessoa tinha escolhido no menu, se escolheu.
    pub picked: Option<u32>,
}

pub fn now(g: &Game) -> u32 {
    g.0.call(id::NEXT_WEATHER, &[]).map_or(0, |r| r[0] as u32)
}

pub fn read(g: &Game, picked: Option<u32>) -> Sky {
    Sky { hash: now(g), picked }
}

pub fn force(g: &Game, hash: u32) -> bool {
    g.run(id::WEATHER, &[u64::from(hash), 1, 1, 0, 0, 0, 0])
}

pub fn named(g: &Game, name: &str) -> bool {
    force(g, joaat(name))
}

pub fn give_back(g: &Game, was: Sky) {
    if let Some(hash) = was.picked {
        force(g, hash);
        return;
    }
    for native in id::FREE_WEATHER {
        g.run(native, &[]);
    }
    if was.hash != 0 {
        g.run(id::WEATHER, &[u64::from(was.hash), 1, 0, 0, 0, 0, 0]);
    }
}

/// Minutos desde a meia-noite.
pub fn minutes(g: &Game) -> Option<u32> {
    let read = |native| g.0.call(native, &[]).map(|r| r[0] as u32);
    read(id::HOURS).zip(read(id::MINUTES)).filter(|t| t.0 < 24 && t.1 < 60).map(|(h, m)| h * 60 + m)
}

pub fn set_minutes(g: &Game, m: u32) -> bool {
    g.run(id::SET_CLOCK, &[u64::from(m / 60 % 24), u64::from(m % 60), 0, 0])
}

/// Bytes que o jogo liga em missão e em atividade, na versão conhecida. Achados e conferidos na
/// instrução que os usa pelo Kerosene (`weatherfix.cpp`) e pelo VISE. Só são lidos.
const BUSY: [u64; 2] = [0x098F_84A8, 0x09E4_0E38];

/// Uma cena do jogo ou uma missão em andamento.
pub fn playing(g: &Game) -> Option<&'static str> {
    if g.yes(n::CUTSCENE, &[]) {
        return Some("Espere a cena acabar");
    }
    let on = |at: u64| {
        let mut byte = [0u8];
        g.0.read(g.0.image_base() + at, &mut byte) && byte[0] == 1
    };
    (g.0.build() == BUILD && BUSY.into_iter().any(on)).then_some("Termine a missão ou atividade antes")
}

/// O motivo para não começar nada agora.
pub fn story(g: &Game) -> Option<&'static str> {
    if g.yes(n::FADED_OUT, &[]) || g.yes(n::FADING_OUT, &[]) {
        return Some("Espere a tela voltar");
    }
    if g.yes(n::SWITCHING, &[]) || g.yes(n::SWAPPING, &[]) {
        return Some("Espere a troca de personagem acabar");
    }
    playing(g)
}
