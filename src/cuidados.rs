//! Pequenos cuidados com quem você é: não cair do veículo, respirar debaixo d'água e se limpar.
//! Não cair das motos vem do Kerosene (MIT); os sinais 6 e 211 da pessoa, do VISE, de letilav0 (MIT).

use crate::corpo::n::SET_FLAG;
use crate::game::{Entity, Game, NONE};

pub const KNOCKED_OFF: u64 = 0xE4B8_83B7_859A_CA96;
pub const WASH: [u64; 3] = [0x5A5B_A7E8_701D_D98A, 0x597B_AD5A_9A7A_26AA, 0x255B_C181_638D_F889];
/// Não sair voando pelo para-brisa.
pub const BELT: u64 = 6;
/// Afoga: ligado é o normal do jogo.
pub const DROWNS: u64 = 211;

#[derive(Default)]
pub struct Care {
    ped: Entity,
    on: [bool; 2],
}

fn stay(g: &Game, e: Entity, on: bool) {
    g.on(KNOCKED_OFF, e, &[u64::from(on)]);
    g.on(SET_FLAG, e, &[BELT, u64::from(on)]);
}

fn breathe(g: &Game, e: Entity, on: bool) {
    g.on(SET_FLAG, e, &[DROWNS, u64::from(!on)]);
}

impl Care {
    /// `slow`: de vez em quando, para o caso de o jogo ter desfeito.
    pub fn tick(&mut self, g: &Game, me: Entity, want: [bool; 2], slow: bool) {
        if self.ped != me {
            if self.ped != NONE && self.on != [false; 2] && g.exists(self.ped) {
                self.set(g, self.ped, [false; 2], false);
            }
            (self.ped, self.on) = (me, [false; 2]);
        }
        self.set(g, me, want, slow);
    }

    fn set(&mut self, g: &Game, e: Entity, want: [bool; 2], again: bool) {
        for (i, apply) in [stay, breathe].into_iter().enumerate() {
            if want[i] != self.on[i] || want[i] && again {
                apply(g, e, want[i]);
            }
        }
        self.on = want;
    }

    /// Carregando: quem voltar pode ser outro, e recebe tudo de novo.
    pub fn lost(&mut self) {
        *self = Self::default();
    }
}

pub fn wash(g: &Game, me: Entity) -> &'static str {
    let done = WASH.map(|native| g.on(native, me, &[]));
    if done.contains(&true) { "Tudo limpo" } else { "Esta versão do jogo não tem essa função" }
}
