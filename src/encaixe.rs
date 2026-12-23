//! Guarda uma peça num encaixe da arma pela transação do próprio jogo, como `wallet.rs` faz com o
//! dinheiro. O caminho e os endereços são de `wallet.cpp` do Kerosene (MIT); o pedido que entra num
//! encaixe já ocupado é de Maxello1. Cada endereço é conferido pelos bytes antes do primeiro uso.

use pengvin_mod::hooks::Memory;
use pengvin_mod::{Host, LogLevel};

use crate::game::{BUILD, Entity};
use crate::wallet::*;

const ADD_REASON: u32 = 0xE4DF_46D5;
const MANAGER: usize = 0x0A92_2BD8;
const MUTEX: usize = 0x0AAD_44E0;
const LOCK: usize = 0x0000_4B40;
const UNLOCK: usize = 0x04D9_DAB0;
const FIND: usize = 0x00B4_4D50;
const CONSTRUCT: usize = 0x05A7_6220;
const FILL: usize = 0x03EA_46A0;
const VALIDATE: usize = 0x03EA_4B70;
const THREAD: usize = 0x055D_B994;
const SUBMIT: usize = 0x0583_D700;
const SUBMIT_BODY: usize = 0x01B1_11B0;

fn known(host: Host) -> Option<(Memory, usize)> {
    let (mem, base) = (host.memory(), host.title_base());
    (host.title_timestamp() == BUILD && base != 0 && verify(&mem, base) && verify_bank(&mem, base))
        .then_some((mem, base))
}

fn known_request(mem: &Memory, base: usize) -> bool {
    [
        (FIND, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8D, 0xB1, 0x00, 0x78]),
        (CONSTRUCT, [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC]),
        (FILL, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x50, 0x8B, 0x01, 0x48, 0x8D, 0x5C]),
        (VALIDATE, [0x48, 0x83, 0xEC, 0x28, 0x89, 0xCA, 0xB1, 0x01, 0xE8, 0xA3, 0x13, 0x01]),
        (THREAD, [0x45, 0x33, 0xC0, 0x33, 0xC9, 0x41, 0x8D, 0x50, 0x02, 0xE9, 0x52, 0x1B]),
        (SUBMIT, [0xE9, 0xAB, 0x3A, 0x2D, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC]),
        (SUBMIT_BODY, [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x18, 0x02, 0x00, 0x00]),
        (LOCK, [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28]),
        (UNLOCK, [0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00]),
    ]
    .into_iter()
    .all(|(rva, bytes)| read::<12>(mem, (base + rva) as u64) == Some(bytes))
}

/// Um lugar que o jogo oferece para a peça: de quem é, quantas cabem, e o registro inteiro.
struct Place {
    owner: Entity,
    fits: i64,
    raw: [u8; SLOT_SIZE],
}

/// Só dentro da proteção contra falhas, com os endereços conferidos.
unsafe fn places(base: usize, query: u64, part: u32, slot: u32) -> Vec<Place> {
    type FindSlots = unsafe extern "win64" fn(u64, u32, i64, *mut SlotList, u64, u64) -> u8;
    type Free = unsafe extern "win64" fn(*mut u8);
    let mut found = Vec::with_capacity(16);
    unsafe {
        let mut slots = SlotList { capacity: 4, count: 0, data: std::ptr::null_mut(), own: [0; 4 * SLOT_SIZE] };
        slots.data = slots.own.as_mut_ptr();
        let find: FindSlots = std::mem::transmute(base + RVA_FIND_SLOTS);
        let any = find(query, part, 1, &raw mut slots, 0, 0) != 0;
        let count = if any && !slots.data.is_null() { slots.count.min(256) } else { 0 };
        for k in 0..count as usize {
            let raw = slots.data.add(k * SLOT_SIZE).cast::<[u8; SLOT_SIZE]>().read_unaligned();
            let word = |at: usize| u64::from_le_bytes(raw[at..at + 8].try_into().unwrap_or_default());
            if word(0x30) as u32 != slot {
                continue;
            }
            // O jogo escreve cada metade do dono com as duas palavras trocadas.
            let owner = [word(0).rotate_left(32), word(8).rotate_left(32)];
            found.push(Place { owner, fits: word(0x20) as i64, raw });
        }
        if !slots.data.is_null() && slots.data != slots.own.as_mut_ptr() {
            let free: Free = std::mem::transmute(base + RVA_FREE);
            free(slots.data);
        }
    }
    found
}

unsafe fn ready(base: usize, id: u32, storage: u64) -> bool {
    type Ready = unsafe extern "win64" fn(u32, u64) -> u32;
    unsafe { std::mem::transmute::<usize, Ready>(base + RVA_READY)(id, storage) != 0 }
}

/// Os donos de encaixe que o jogo oferece para esta peça, e quantas cabem em cada um.
pub(crate) fn homes(host: Host, part: u32, slot: u32) -> Vec<(Entity, i64)> {
    let Some((_, base)) = known(host) else { return Vec::new() };
    let Ok((id, storage, query)) = purse(host) else { return Vec::new() };
    // SAFETY: endereços conferidos em `known`, na thread de script, sob a proteção do PengVIn.
    let found = host.memory_ext().run_guarded(|| unsafe {
        if ready(base, id, storage) { places(base, query, part, slot) } else { Vec::new() }
    });
    found.map_or_else(|_| Vec::new(), |all| all.into_iter().map(|p| (p.owner, p.fits)).collect())
}

/// Pede ao jogo para guardar a peça no encaixe do dono. Verdadeiro quando ele aceitou o pedido; a
/// peça aparece um pouco depois.
pub(crate) fn book(host: Host, inventory: u32, part: u32, slot: u32, owner: Entity) -> bool {
    let Some((mem, base)) = known(host) else { return false };
    let Ok((id, storage, query)) = purse(host) else { return false };
    // SAFETY: igual a `homes`; a ordem das chamadas é a da compra do próprio jogo.
    let bought = host.memory_ext().run_guarded(|| unsafe {
        if !ready(base, id, storage) {
            return Some(false);
        }
        let place = places(base, query, part, slot).into_iter().find(|p| p.owner == owner)?;
        Some(place.fits > 0 && buy(&mem, base, query, part, slot, &place.raw))
    });
    let done = match bought {
        Ok(Some(true)) => true,
        // Encaixe cheio ou compra recusada: o pedido direto põe a peça ao lado da outra.
        Ok(Some(false)) => known_request(&mem, base) && request(host, &mem, base, inventory, part, slot, owner),
        Ok(None) => false,
        Err((signal, at)) => {
            host.log(LogLevel::Warn, &format!("peça {part:#010x}: falha {signal} em {at:#x}"));
            false
        }
    };
    host.log(LogLevel::Info, &format!("peça {part:#010x} no encaixe {slot:#010x}: {bought:?}, {done}"));
    done
}

unsafe fn buy(mem: &Memory, base: usize, query: u64, part: u32, slot: u32, raw: &[u8; SLOT_SIZE]) -> bool {
    type NewTransaction = unsafe extern "win64" fn(u64, u32, u8, u32) -> u64;
    type MakeChange =
        unsafe extern "win64" fn(*mut u8, u32, i64, *const u8, u32, u8, u32, *const u8, u64, u8);
    type AddChange = unsafe extern "win64" fn(u64, *mut u8, u8);
    type FreeChange = unsafe extern "win64" fn(*mut u8);
    type Commit = unsafe extern "win64" fn(u64, *mut u32, *mut u64);
    type Delete = unsafe extern "win64" fn(u64, u32);
    let Some(none) = read::<4>(mem, (base + RVA_NO_TRANSACTION) as u64).map(u32::from_le_bytes) else { return false };
    let Some(new_item) = read::<16>(mem, (base + RVA_NO_ITEM_ID) as u64) else { return false };
    unsafe {
        let new: NewTransaction = std::mem::transmute(base + RVA_NEW_TRANSACTION);
        let mut tx = new(query, PAY_REASON, 0, 0);
        if tx == 0 {
            return false;
        }
        let mut place = Aligned([0u8; 0x40]);
        place.0[..SLOT_SIZE].copy_from_slice(raw);
        let (mut change, item_id) = (Aligned([0u8; 0x200]), Aligned(new_item));
        let make: MakeChange = std::mem::transmute(base + RVA_MAKE_CHANGE);
        let add: AddChange = std::mem::transmute(base + RVA_ADD_CHANGE);
        let free: FreeChange = std::mem::transmute(base + RVA_FREE_CHANGE);
        let change = change.0.as_mut_ptr();
        make(change, part, 1, place.0.as_ptr(), slot, 0, PAY_REASON, item_id.0.as_ptr(), 0, 1);
        add(tx, change, 0);
        free(change);
        let mut transaction = none;
        if (tx as *const u8).add(TX_CHANGES_OFFSET as usize).cast::<u32>().read_unaligned() != 0 {
            let commit: Commit = std::mem::transmute(base + RVA_COMMIT);
            commit(query, &raw mut transaction, &raw mut tx);
        } else {
            let vtable = (tx as *const *const usize).read();
            std::mem::transmute::<usize, Delete>(vtable.add(3).read())(tx, 1);
        }
        transaction != none
    }
}

#[repr(C)]
struct Fields {
    reason: u32,
    reserved: [u32; 6],
    item: u32,
    quantity: i32,
    parent: [u32; 4],
    slot: u32,
    flags: u32,
    options: u32,
    more: u64,
}
const _: () = assert!(
    std::mem::offset_of!(Fields, quantity) == 0x20
        && std::mem::offset_of!(Fields, parent) == 0x24
        && std::mem::offset_of!(Fields, slot) == 0x34
        && std::mem::offset_of!(Fields, more) == 0x40
);

fn request(host: Host, mem: &Memory, base: usize, inventory: u32, part: u32, slot: u32, owner: Entity) -> bool {
    type One = unsafe extern "win64" fn(*mut u8);
    type Find = unsafe extern "win64" fn(u64, u32) -> u64;
    type Validate = unsafe extern "win64" fn(u32) -> u8;
    type Fill = unsafe extern "win64" fn(*const Fields, *mut u8);
    type Thread = unsafe extern "win64" fn();
    type Submit = unsafe extern "win64" fn(u64, *mut u32, *const u8, u8);
    let number = |rva| read::<8>(mem, (base + rva) as u64).map(u64::from_le_bytes);
    let none = read::<4>(mem, (base + RVA_NO_TRANSACTION) as u64).map(u32::from_le_bytes);
    let (Some(manager), Some(none)) = (number(MANAGER).filter(|&m| m != 0), none) else { return false };
    let half = |w: u64| [w as u32, (w >> 32) as u32];
    let ([a, b], [c, d]) = (half(owner[0]), half(owner[1]));
    let fields = Fields {
        reason: ADD_REASON,
        reserved: [0; 6],
        item: part,
        quantity: 1,
        parent: [a, b, c, d],
        slot,
        flags: 0,
        options: 0,
        more: 0,
    };
    let (guard, mutex) = (host.memory_ext(), (base + MUTEX) as *mut u8);
    // SAFETY: endereços conferidos em `known_request`. Trancar, pedir e destrancar são três proteções:
    // se o pedido falhar no meio, o inventário do jogo não fica trancado.
    unsafe {
        if guard.run_guarded(|| std::mem::transmute::<usize, One>(base + LOCK)(mutex)).is_err() {
            return false;
        }
        let sent = guard.run_guarded(|| {
            let found = std::mem::transmute::<usize, Find>(base + FIND)(manager, inventory);
            if found == 0 || std::mem::transmute::<usize, Validate>(base + VALIDATE)(ADD_REASON) == 0 {
                return false;
            }
            let mut body = Aligned([0u8; 0x200]);
            let body = body.0.as_mut_ptr();
            std::mem::transmute::<usize, One>(base + CONSTRUCT)(body);
            std::mem::transmute::<usize, Fill>(base + FILL)(&raw const fields, body);
            std::mem::transmute::<usize, Thread>(base + THREAD)();
            let mut transaction = none;
            std::mem::transmute::<usize, Submit>(base + SUBMIT)(found, &raw mut transaction, body, 0);
            std::mem::transmute::<usize, One>(base + RVA_FREE_CHANGE)(body);
            transaction != none
        });
        let _ = guard.run_guarded(|| std::mem::transmute::<usize, One>(base + UNLOCK)(mutex));
        sent.unwrap_or(false)
    }
}
