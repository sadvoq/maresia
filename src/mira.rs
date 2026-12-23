//! Sem recuo e sem espalhar: zera os números da arma na memória do jogo e devolve depois. Os lugares
//! foram achados por Gamen0ut para o Kerosene (MIT). Vale para todos que usam a mesma arma.

use std::sync::Mutex;

use pengvin_mod::Host;
use pengvin_mod::hooks::Memory;

use crate::game::BUILD;
use crate::wallet::{RVA_PLAYER, read};

const WEAPON_DATA: usize = 0x0008_1790;
const WEAPON_DATA_IS: [u8; 16] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x85, 0xC9, 0x0F];
const RECOIL_OWNER: usize = 0x0509_75B0;
const ENTITY: usize = 0x04F3_A1D0;
const RANGE_BOX: u64 = 0x063E_5680;
/// Espalhar parado e quanto cresce atirando.
const SPREAD: [u64; 2] = [0x24, 0x50];

/// Endereço, o que o jogo tinha, e um ponteiro que prova que ainda é o mesmo objeto, para nunca escrever em outro.
struct Kept {
    at: u64,
    was: Vec<u8>,
    kind: (u64, u64),
    recoil: bool,
}

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn number(mem: &Memory, at: u64) -> Option<u64> {
    read::<8>(mem, at).map(u64::from_le_bytes).filter(|&p| p > 0x1_0000)
}

fn small(mem: &Memory, at: u64, most: u64) -> u64 {
    read::<2>(mem, at).map_or(0, |b| u64::from(u16::from_le_bytes(b))).min(most)
}

fn zero(mem: &Memory, all: &mut Vec<Kept>, at: u64, size: usize, kind: (u64, u64), recoil: bool) {
    if all.iter().any(|k| k.at == at) {
        return;
    }
    let mut was = vec![0u8; size];
    if !mem.read(at as usize, &mut was) || was.iter().all(|b| *b == 0) {
        return;
    }
    // SAFETY: campo de números da versão conferida, na thread de script; o valor antigo fica guardado.
    if unsafe { mem.write(at as usize, &vec![0; size]) } {
        all.push(Kept { at, was, kind, recoil });
    }
}

fn give_back(mem: &Memory, all: &mut Vec<Kept>, spread: bool, recoil: bool) {
    all.retain(|k| {
        if if k.recoil { recoil } else { spread } {
            return true;
        }
        let same = number(mem, k.kind.0) == Some(k.kind.1);
        let mut now = vec![1u8; k.was.len()];
        // Só devolve se ainda for o zero que pusemos.
        if same && mem.read(k.at as usize, &mut now) && now.iter().all(|b| *b == 0) {
            unsafe { mem.write(k.at as usize, &k.was) };
        }
        false
    });
}

/// Aplica na arma da mão o que está ligado e devolve o que foi desligado. Falso se a versão não serve.
pub(crate) fn steady(host: Host, weapon: u32, spread: bool, recoil: bool) -> bool {
    let (mem, base) = (host.memory(), host.title_base());
    let mut all = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if base == 0 || host.title_timestamp() != BUILD {
        return false;
    }
    give_back(&mem, &mut all, spread, recoil);
    if weapon == 0 || !(spread || recoil) {
        return true;
    }
    if spread {
        if read::<16>(&mem, (base + WEAPON_DATA) as u64) != Some(WEAPON_DATA_IS) {
            return false;
        }
        // SAFETY: função conferida pelos bytes, na thread de script.
        let data = unsafe { mem.call_win64(base + WEAPON_DATA, &[u64::from(weapon)]) }.unwrap_or(0);
        let link = (data > 0x1_0000).then(|| number(&mem, data + 0x28)).flatten().map(|d| d + 0x68);
        if let Some((link, stats)) = link.and_then(|l| Some((l, number(&mem, l)?))) {
            for at in SPREAD.map(|o| stats + o) {
                // Só devolve se a arma ainda apontar para estes mesmos números.
                zero(&mem, &mut all, at, 4, (link, stats), false);
            }
        }
    }
    if recoil {
        let _ = quiet_recoil(&mem, base, &mut all);
    }
    true
}

fn quiet_recoil(mem: &Memory, base: usize, all: &mut Vec<Kept>) -> Option<()> {
    let player = number(mem, (base + RVA_PLAYER) as u64)?;
    let handle = read::<4>(mem, player + 0x9C).map(u32::from_le_bytes)?;
    // Só o número de um personagem serve.
    if handle & 0x3E_0000 != 0x6_0000 {
        return None;
    }
    // SAFETY: funções da versão conferida, na thread de script; a câmera do jogo faz o mesmo caminho.
    let body = unsafe { mem.call_win64(base + ENTITY, &[u64::from(handle)]) }.ok().filter(|&b| b > 0x1_0000)?;
    let owner = unsafe { mem.call_win64(base + RECOIL_OWNER, &[body + 0x1410, 0]) }.ok().filter(|&o| o > 0x1_0000)?;
    let holder = number(mem, owner + 0xBB0)?;
    let count = read::<4>(mem, holder + 0x28).map_or(0, u32::from_le_bytes).min(8);
    for k in 0..u64::from(count) {
        let Some(pattern) = number(mem, holder + 0x10 + k * 8).and_then(|s| number(mem, s)) else { continue };
        let Some(entries) = number(mem, pattern + 0x30) else { continue };
        for i in 0..small(mem, pattern + 0x38, 16) {
            let entry = entries + i * 0x18;
            let Some(list) = number(mem, entry + 8) else { continue };
            for j in 0..small(mem, entry + 0x10, 16) {
                let kind = base as u64 + RANGE_BOX;
                if let Some(at) = number(mem, list + j * 8).filter(|&b| number(mem, b) == Some(kind)) {
                    zero(mem, all, at + 0x10, 32, (at, kind), true);
                }
            }
        }
    }
    Some(())
}
