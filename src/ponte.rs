//! O que as partes vindas do Cheat Menu do PengVIn usam para falar com o jogo de verdade.

use pengvin_mod::Host;

use crate::game::id;

pub type Ped = [u64; 2];

/// Só na thread de script do jogo.
pub struct Natives(pub Host);

impl Natives {
    pub fn exists(&self, hash: u64) -> bool {
        self.0.natives().exists(hash)
    }
    pub fn call<const N: usize>(&self, hash: u64, args: &[u64]) -> Option<[u64; N]> {
        if !self.exists(hash) {
            return None;
        }
        // SAFETY: chamada na thread de script, com os argumentos que o Cheat Menu usa no jogo.
        unsafe { self.0.natives().call::<N>(hash, args) }
    }
    pub fn call_void(&self, hash: u64, args: &[u64]) -> bool {
        self.call::<1>(hash, args).is_some()
    }
    pub fn player(&self) -> Ped {
        self.call::<2>(id::PLAYER_PED, &[]).unwrap_or([0, 0])
    }
}
