//! Criminal profile and the leads' relationship, for title 1.0.2.1. Vem de `character.rs` do Cheat
//! Menu do PengVIn (GPL-3.0-or-later), com avisos em português.

use pengvin_mod::Host;

use crate::ponte::Natives as NativeWorld;

const H_GET_TEMPERAMENT_SCORE: u64 = 0xDBC5_FD94_E329_B1B7;
const H_SET_TEMPERAMENT_SCORE: u64 = 0x4FA3_A918_D3A6_2600;
const H_GET_TEMPERAMENT_PROFILE: u64 = 0x6FD0_83FF_CF8D_1155;
const H_GET_TEMPERAMENT_CONDITION: u64 = 0x8E7E_5529_D775_CC9F;
const H_SET_TEMPERAMENT_CONDITION: u64 = 0xB99B_A0E3_611E_FFBB;

const H_GET_RELATIONSHIP: u64 = 0x90E7_41FD_01D3_9097;
const H_SET_RELATIONSHIP: u64 = 0xE511_D254_B392_363D;
const H_SET_RELATIONSHIP_GRADE: u64 = 0x3F29_BC09_7139_E9E0;

const LEAD_KEYS: [u32; 2] = [0x257E_5BAC, 0x2FE5_AF54];
/// The title's profile value for Professional, Hardened, Violent and Psycho.
const PROFILE_VALUES: [i32; 4] = [7, 5, 4, 2];
/// The score each profile is set to (oakboat/gta6master, MIT).
const PROFILE_SCORES: [f32; 4] = [0.0, -26.0, -56.0, -85.0];
const IRREDEEMABLE: usize = 4;
const IRREDEEMABLE_CONDITION: i32 = 3;

/// Image offset of the pointer to the relationship object, and its story range fields.
const RVA_RELATIONSHIP: usize = 0x0A94_B7A8;
const REL_HIGH: usize = 0x188;
const REL_LOW: usize = 0x18C;
const REL_BLOCKED: usize = 0x191;

fn f32_of(cell: u64) -> f32 {
    f32::from_bits(cell as u32)
}

fn int_of(n: &NativeWorld, hash: u64, args: &[u64]) -> Option<i32> {
    n.call::<1>(hash, args).map(|r| r[0] as i32)
}

pub(crate) fn profile_supported(n: &NativeWorld) -> bool {
    [
        H_GET_TEMPERAMENT_SCORE,
        H_SET_TEMPERAMENT_SCORE,
        H_GET_TEMPERAMENT_PROFILE,
        H_GET_TEMPERAMENT_CONDITION,
        H_SET_TEMPERAMENT_CONDITION,
    ]
    .into_iter()
    .all(|hash| n.exists(hash))
}

pub(crate) fn profile(n: &NativeWorld, who: usize) -> Option<usize> {
    if !profile_supported(n) {
        return None;
    }
    let key = u64::from(LEAD_KEYS[who]);
    if int_of(n, H_GET_TEMPERAMENT_CONDITION, &[key])? == IRREDEEMABLE_CONDITION {
        return Some(IRREDEEMABLE);
    }
    let value = int_of(n, H_GET_TEMPERAMENT_PROFILE, &[key])?;
    if let Some(index) = PROFILE_VALUES.iter().position(|&v| v == value) {
        return Some(index);
    }
    let score = f32_of(n.call::<1>(H_GET_TEMPERAMENT_SCORE, &[key])?[0]);
    score.is_finite().then_some(match score {
        s if s > -11.0 => 0,
        s if s > -41.0 => 1,
        s if s > -71.0 => 2,
        _ => 3,
    })
}

pub(crate) fn set_profile(n: &NativeWorld, who: usize, index: usize) -> Result<(), String> {
    if !profile_supported(n) {
        return Err("Perfil criminal indisponível".into());
    }
    let key = u64::from(LEAD_KEYS[who]);
    if index == IRREDEEMABLE {
        n.call_void(
            H_SET_TEMPERAMENT_CONDITION,
            &[key, IRREDEEMABLE_CONDITION as u64],
        );
    } else {
        if int_of(n, H_GET_TEMPERAMENT_CONDITION, &[key]) != Some(0) {
            n.call_void(H_SET_TEMPERAMENT_CONDITION, &[key, 0]);
        }
        n.call_void(
            H_SET_TEMPERAMENT_SCORE,
            &[key, u64::from(PROFILE_SCORES[index].to_bits())],
        );
    }
    match profile(n, who) {
        Some(now) if now == index => Ok(()),
        _ => Err("O jogo manteve o perfil antigo".into()),
    }
}

pub(crate) fn relationship(n: &NativeWorld) -> Option<i32> {
    let value = f32_of(n.call::<1>(H_GET_RELATIONSHIP, &[])?[0]);
    value.is_finite().then(|| value.round() as i32)
}

/// The relationship object while its story range fields read sane.
fn relationship_object(host: Host) -> Option<usize> {
    let base = host.title_base();
    let mem = host.memory();
    if base == 0 {
        return None;
    }
    // SAFETY: plain integers read through the host's guarded read.
    let object = unsafe { mem.read_val::<u64>(base + RVA_RELATIONSHIP) }? as usize;
    if object < 0x10000 {
        return None;
    }
    let (high, low, blocked) = unsafe {
        (
            mem.read_val::<i32>(object + REL_HIGH)?,
            mem.read_val::<i32>(object + REL_LOW)?,
            mem.read_val::<u8>(object + REL_BLOCKED)?,
        )
    };
    (0 <= low && low <= high && high <= 100 && blocked <= 1).then_some(object)
}

/// Runs `call` with the story's lock cleared and its range widened to take `points`, then puts
/// the range and the lock back at once: the new value stays.
fn unlocked(host: Host, object: usize, points: Option<i32>, call: impl FnOnce() -> bool) -> bool {
    let mem = host.memory();
    // SAFETY: fields of the validated relationship object, through guarded reads and writes.
    unsafe {
        let (Some(high), Some(low), Some(blocked)) = (
            mem.read_val::<i32>(object + REL_HIGH),
            mem.read_val::<i32>(object + REL_LOW),
            mem.read_val::<u8>(object + REL_BLOCKED),
        ) else {
            return false;
        };
        let opened = points.is_none_or(|p| {
            mem.write(object + REL_HIGH, &high.max(p).to_le_bytes())
                && mem.write(object + REL_LOW, &low.min(p).to_le_bytes())
        }) && mem.write(object + REL_BLOCKED, &[0]);
        let called = opened && call();
        let restored = mem.write(object + REL_HIGH, &high.to_le_bytes())
            && mem.write(object + REL_LOW, &low.to_le_bytes())
            && mem.write(object + REL_BLOCKED, &[blocked]);
        called && restored
    }
}

/// Sets the relationship even outside the story's range; its grade follows with
/// [`set_relationship_grade`] a moment later.
pub(crate) fn set_relationship(host: Host, n: &NativeWorld, points: i32) -> Result<usize, String> {
    if !n.exists(H_SET_RELATIONSHIP) || !n.exists(H_SET_RELATIONSHIP_GRADE) {
        return Err("Relação indisponível".into());
    }
    let points = points.clamp(0, 100);
    let object = relationship_object(host).ok_or("Relação indisponível agora")?;
    if !unlocked(host, object, Some(points), || {
        n.call_void(H_SET_RELATIONSHIP, &[points as u64, 0])
    }) {
        return Err("Relação indisponível agora".into());
    }
    Ok(object)
}

pub(crate) fn set_relationship_grade(
    host: Host,
    n: &NativeWorld,
    object: usize,
    points: i32,
) -> bool {
    let grade: u64 = match points {
        p if p < 21 => 0,
        p if p < 61 => 1,
        p if p < 86 => 2,
        _ => 3,
    };
    relationship_object(host) == Some(object)
        && unlocked(host, object, None, || {
            n.call_void(H_SET_RELATIONSHIP_GRADE, &[grade])
        })
}
