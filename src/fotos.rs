//! As fotos dos veículos que já vêm no jogo (a página Veículos do menu Progresso), lidas na hora do
//! arquivo dele: nada é copiado nem vai junto com o mod.
//!
//! O formato e a decodificação são do bcpack-rs (Ahmet Dedeler, MIT ou Apache-2.0); os nomes das
//! imagens e o jeito de achar o arquivo, do Kerosene (MIT).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use bcpack::bc1::{QuadTable, Window};
use bcpack::ttpf::{Store, Texture};
use pengvin_mod::vehicles::Vehicle;

use crate::estudio::Frame;

const STORE: &str = "data/ttdb/ui/ttdb_ui.ttpf";
const MOST_SIDE: u32 = 2048;

/// Modelos cuja imagem não se chama `GRID_SML_L_VEH_<MODELO>`.
const NAMES: [(&str, &str); 13] = [
    ("cometretro", "comet_retro"),
    ("italirsx", "itali_rsx"),
    ("wymankitcar", "wyman_kitcar"),
    ("216cstreamer", "216c_streamer"),
    ("comet7", "comet7_excon_motel_salton_preset1"),
    ("gauntlet5", "gauntlet5_excon_shippingcontainer_preset1"),
    ("tulip2", "tulip2_cmp_s4s_importgarage_preset01"),
    ("baller8", "baller8_unique_washingtonbeach_black_preset1"),
    ("coastguard", "coastguard_police"),
    ("polmav", "polmav_unique_policespecial_preset1"),
    ("digger", "digger_bucket"),
    ("taco", "taco_truck"),
    ("inflatableflamingo", "flamingo"),
];

struct Pool {
    store: Store,
    pictures: HashMap<u64, Texture>,
    window: Window,
    quads: QuadTable,
}

/// Onde mais procurar a pasta do jogo, para quem não a recebe pronta (o Windows).
pub static ELSEWHERE: OnceLock<fn() -> Vec<PathBuf>> = OnceLock::new();

/// O arquivo só é aberto quando a primeira foto é pedida.
#[derive(Default)]
pub struct Shelf {
    game: PathBuf,
    /// Vazio antes da primeira foto; `None` dentro, se o jogo não tem o arquivo.
    pool: Mutex<Option<Option<Arc<Pool>>>>,
}

impl Shelf {
    pub fn new(game: impl Into<PathBuf>) -> Self {
        Self { game: game.into(), pool: Mutex::default() }
    }

    /// Solta o índice das fotos; a próxima abre o arquivo de novo. Não espera quem estiver usando.
    pub fn rest(&self) {
        if let Ok(mut pool) = self.pool.try_lock()
            && matches!(*pool, Some(Some(_)))
        {
            *pool = None;
        }
    }

    fn pool(&self) -> Option<Arc<Pool>> {
        self.pool.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| {
            let store = Store::open(&find(&self.game)?).ok()?;
            let pictures = store.textures().ok()?.into_iter().map(|t| (t.hash, t)).collect();
            Some(Arc::new(Pool { store, pictures, window: Window::default_table(), quads: QuadTable::default_table() }))
        })
        .clone()
    }

    pub fn has(&self, v: &Vehicle) -> bool {
        self.pool().is_some_and(|p| p.pictures.contains_key(&key(v.model)))
    }

    /// A foto em RGBA; leva alguns milissegundos.
    pub fn picture(&self, v: &Vehicle) -> Option<Frame> {
        let pool = self.pool()?;
        let t = pool.pictures.get(&key(v.model)).filter(|t| t.width <= MOST_SIDE && t.height <= MOST_SIDE)?;
        let (mode, signed) = bcpack::pixels::mode_from_dxgi(t.dxgi)?;
        let mip = bcpack::texture_mip0(&pool.store, t, &pool.window, &pool.quads).ok()?;
        let (w, h) = (t.width, t.height);
        let px = bcpack::pixels::blocks_to_rgba(mode, signed, &mip.blocks, mip.bw, mip.bh, w as usize, h as usize).ok()?;
        Some((w, h, px))
    }
}

/// O maior arquivo da pasta do jogo ou até quatro acima: as camadas de `pack` têm um igual, mas sem as fotos.
fn find(game: &Path) -> Option<PathBuf> {
    let size = |p: &PathBuf| std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len());
    let mut dirs = if game.as_os_str().is_empty() { ELSEWHERE.get().map_or_else(Vec::new, |f| f()) } else { vec![game.into()] };
    dirs.sort();
    dirs.dedup();
    dirs.iter().flat_map(|d| d.ancestors().take(5)).map(|d| d.join(STORE)).filter_map(|p| Some((size(&p)?, p))).max().map(|b| b.1)
}

fn key(model: &str) -> u64 {
    let known = NAMES.iter().find(|n| model.eq_ignore_ascii_case(n.0));
    name64(&format!("grid_sml_l_veh_{}", known.map_or(model, |n| n.1)).to_ascii_lowercase())
}

/// Os 64 bits de baixo do MurmurHash3 x64 128 (Austin Appleby, domínio público).
fn name64(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    let word = |b: &[u8]| b.iter().rev().fold(0u64, |all, &c| all << 8 | u64::from(c));
    let one = |k: u64| k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    let two = |k: u64| k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    let end = |mut k: u64| {
        k = (k ^ k >> 33).wrapping_mul(0xff51_afd7_ed55_8ccd);
        k = (k ^ k >> 33).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ k >> 33
    };
    let (mut a, mut b) = (0u64, 0u64);
    let mut blocks = name.as_bytes().chunks_exact(16);
    for block in &mut blocks {
        a = (a ^ one(word(&block[..8]))).rotate_left(27).wrapping_add(b).wrapping_mul(5).wrapping_add(0x52dc_e729);
        b = (b ^ two(word(&block[8..]))).rotate_left(31).wrapping_add(a).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let tail = blocks.remainder();
    b ^= two(word(tail.get(8..).unwrap_or(&[])));
    a ^= one(word(&tail[..tail.len().min(8)]));
    let len = name.len() as u64;
    (a, b) = (a ^ len, b ^ len);
    a = a.wrapping_add(b);
    b = b.wrapping_add(a);
    end(a).wrapping_add(end(b))
}
