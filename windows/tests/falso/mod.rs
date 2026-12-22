//! Um ViceHook e um Windows de mentira, para rodar a ponte no Linux.
#![allow(non_snake_case, dead_code, clippy::missing_safety_doc)]

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use maresia_windows::vicehook::*;

pub static VERSION: AtomicU32 = AtomicU32::new(maresia::game::BUILD);
pub static OVER: AtomicBool = AtomicBool::new(false);
pub static TICKS: AtomicU64 = AtomicU64::new(0);
pub static DRAWS: AtomicU64 = AtomicU64::new(0);
pub static PAD: AtomicU32 = AtomicU32::new(0);
pub static PAD_BLOCKS: AtomicU64 = AtomicU64::new(0);
pub static KEYS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
pub static KEY_BLOCKS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
pub static CALLS: Mutex<Vec<(u64, Vec<u64>)>> = Mutex::new(Vec::new());
pub static LOGS: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub static SPAWNS: Mutex<Vec<(u64, [f32; 3], f32)>> = Mutex::new(Vec::new());
pub static HOOKS: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());
/// Textura: largura, altura e pixels; e o último lugar em que foi desenhada.
pub static TEXTURE: Mutex<(i32, i32, Vec<u32>)> = Mutex::new((0, 0, Vec::new()));
pub static PLACE: Mutex<[f32; 4]> = Mutex::new([0.0; 4]);

const IMAGE: usize = 0x0C00_0000;
pub struct World { pub base: usize, pub tls: usize, pub script: usize, spans: Vec<(usize, usize)> }

pub fn world() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| {
        let room = |bytes: usize| Box::leak(vec![0u64; bytes / 8].into_boxed_slice()).as_mut_ptr() as usize;
        let (base, tls, block, script) = (room(IMAGE), room(128 * 8), room(0x2000), room(0x100));
        unsafe {
            // Outro módulo tem um bloco sem script; o do jogo está no 33.
            *((tls + 16 * 8) as *mut usize) = room(0x2000);
            *((tls + 33 * 8) as *mut usize) = block;
            *((block + 0x1478) as *mut usize) = script;
            *(script as *mut usize) = base + 0x1000;
            let code = (base + 0x444_7040) as *mut u8;
            code.copy_from([0x41, 0x57, 0x41, 0x56, 0x41, 0x55].as_ptr(), 6);
            code.add(0x9c).copy_from([0x48, 0x8b, 0x41, 0x08, 0xc5, 0xf8, 0x28, 0xb9, 0xd0, 0, 0, 0].as_ptr(), 12);
        }
        World { base, tls, script, spans: vec![(base, IMAGE), (tls, 1024), (block, 0x2000), (script, 0x100)] }
    })
}

thread_local!(static CELLS: RefCell<(u64, Vec<u64>, [u64; 16])> = const { RefCell::new((0, Vec::new(), [0; 16])) });

#[unsafe(no_mangle)] extern "C" fn fake_tls_array() -> usize { world().tls }
#[unsafe(no_mangle)] extern "C" fn scriptRegister(_: *mut c_void, main: unsafe extern "C" fn()) {
    std::thread::spawn(move || unsafe { MAIN.set(true); main() });
}
thread_local!(static MAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
#[unsafe(no_mangle)] extern "C" fn scriptRegisterAdditionalThread(_: *mut c_void, main: unsafe extern "C" fn()) {
    std::thread::spawn(move || unsafe { main() });
}
#[unsafe(no_mangle)] extern "C" fn scriptUnregister(_: *mut c_void) {}
#[unsafe(no_mangle)] extern "C" fn scriptWait(_: u32) {
    if OVER.load(SeqCst) { loop { std::thread::park() } }
    if MAIN.get() {
        TICKS.fetch_add(1, SeqCst);
        for vk in std::mem::take(&mut *KEYS.lock().unwrap()) {
            unsafe {
                maresia_windows::keyboard(vk, 1, 0, 0, 0, 0, 0);
                maresia_windows::keyboard(vk, 1, 0, 0, 0, 1, 1);
            }
        }
    }
    std::thread::sleep(Duration::from_millis(4));
}
#[unsafe(no_mangle)] extern "C" fn nativeInit(id: u64) { CELLS.with_borrow_mut(|c| { c.0 = id; c.1.clear() }) }
#[unsafe(no_mangle)] extern "C" fn nativePush64(v: u64) { CELLS.with_borrow_mut(|c| c.1.push(v)) }
#[unsafe(no_mangle)] extern "C" fn nativeCall() -> *mut u64 {
    use maresia::game::id;
    CELLS.with_borrow_mut(|c| {
        c.2 = [0; 16];
        match c.0 {
            id::PLAYER_PED => (c.2[0], c.2[1]) = (0x11, 0x12),
            id::EXISTS | id::MODEL_LOADED | id::ON_FOOT => c.2[0] = 1,
            id::COORDS => { let v = maresia::game::vector([10.0, 20.0, 5.0]); (c.2[0], c.2[1]) = (v[0], v[1]) }
            _ => {}
        }
        CALLS.lock().unwrap().push((c.0, c.1.clone()));
        c.2.as_mut_ptr()
    })
}
#[unsafe(no_mangle)] extern "C" fn nativeExists(_: u64) -> i32 { 1 }
#[unsafe(no_mangle)] extern "C" fn keyboardHandlerRegister(_: KeyHandler) {}
#[unsafe(no_mangle)] extern "C" fn keyboardHandlerUnregister(_: KeyHandler) {}
#[unsafe(no_mangle)] extern "C" fn unloadHandlerRegister(_: *mut c_void, _: unsafe extern "C" fn()) {}
#[unsafe(no_mangle)] extern "C" fn blockGameInput(what: u32) { assert_eq!(what, 2); PAD_BLOCKS.fetch_add(1, SeqCst); }
#[unsafe(no_mangle)] extern "C" fn blockGameKey(vk: i32) { KEY_BLOCKS.lock().unwrap().push(vk) }
#[unsafe(no_mangle)] unsafe extern "C" fn getPadState(out: *mut VhPad) -> i32 {
    unsafe { *out = VhPad { buttons: PAD.load(SeqCst) as u16, ..VhPad::default() } };
    1
}
#[unsafe(no_mangle)] unsafe extern "C" fn createTextureFromPixels(p: *const u32, w: i32, h: i32) -> i32 {
    unsafe { *TEXTURE.lock().unwrap() = (w, h, std::slice::from_raw_parts(p, (w * h) as usize).to_vec()) };
    0
}
#[unsafe(no_mangle)] unsafe extern "C" fn setTexturePixels(_: i32, p: *const u32, w: i32, h: i32) -> i32 {
    unsafe { createTextureFromPixels(p, w, h) };
    1
}
#[unsafe(no_mangle)] extern "C" fn drawImage(id: i32, x: f32, y: f32, w: f32, h: f32, a: f32) {
    assert!(id == 0 && a == 1.0);
    *PLACE.lock().unwrap() = [x, y, w, h];
    DRAWS.fetch_add(1, SeqCst);
}
#[unsafe(no_mangle)] unsafe extern "C" fn spawnVehicle(key: u64, at: Vector3, heading: f32, out: *mut [u64; 2]) -> i32 {
    SPAWNS.lock().unwrap().push((key, [at.0[0], at.0[1], at.0[2]], heading));
    unsafe { *out = [0x61, 0x62] };
    1
}
/// Metade esquerda vermelha, direita azul, no dobro do tamanho da janela.
#[unsafe(no_mangle)] unsafe extern "C" fn captureScreen(path: *const c_char, overlay: i32) -> i32 {
    assert_eq!(overlay, 0);
    let path = unsafe { CStr::from_ptr(path) }.to_str().unwrap();
    image::RgbaImage::from_fn(3840, 2160, |x, _| image::Rgba(if x < 1920 { [255, 0, 0, 255] } else { [0, 0, 255, 255] })).save(path).unwrap();
    5
}
#[unsafe(no_mangle)] extern "C" fn captureScreenState(id: i32) -> i32 { i32::from(id == 5) }
#[unsafe(no_mangle)] extern "C" fn getGameVersion() -> u32 { VERSION.load(SeqCst) }
#[unsafe(no_mangle)] unsafe extern "C" fn getGameImage(size: *mut usize) -> *mut c_void {
    unsafe { *size = IMAGE };
    world().base as *mut c_void
}
fn known(at: usize, n: usize) -> bool { world().spans.iter().any(|&(b, s)| at >= b && at + n <= b + s) }
#[unsafe(no_mangle)] unsafe extern "C" fn memRead(at: *const c_void, out: *mut c_void, n: usize) -> i32 {
    if !known(at as usize, n) { return 0 }
    unsafe { out.cast::<u8>().copy_from(at.cast(), n) };
    1
}
#[unsafe(no_mangle)] unsafe extern "C" fn memWrite(at: *mut c_void, data: *const c_void, n: usize) -> i32 {
    if !known(at as usize, n) { return 0 }
    unsafe { at.cast::<u8>().copy_from(data.cast(), n) };
    1
}
#[unsafe(no_mangle)] unsafe extern "C" fn hookInstall(
    _: *mut c_void, target: *mut c_void, _: *mut c_void, original: *mut *mut c_void, expected: *const c_void, n: i32,
) -> i32 {
    let bytes = unsafe { std::slice::from_raw_parts(expected.cast::<u8>(), n as usize) }.to_vec();
    HOOKS.lock().unwrap().push((target as usize - world().base, bytes));
    unsafe { *original = target };
    1
}
#[unsafe(no_mangle)] extern "C" fn hookRemove(_: i32) -> i32 { 1 }
#[unsafe(no_mangle)] extern "C" fn gameInView() -> i32 { 1 }
#[unsafe(no_mangle)] unsafe extern "C" fn logLine(t: *const c_char) {
    LOGS.lock().unwrap().push(unsafe { CStr::from_ptr(t) }.to_str().unwrap().into());
}
#[unsafe(no_mangle)] extern "system" fn GetAsyncKeyState(_: i32) -> i16 { 0 }
#[unsafe(no_mangle)] unsafe extern "system" fn EnumWindows(each: unsafe extern "system" fn(*mut c_void, isize) -> i32, user: isize) -> i32 {
    // Uma janela de outro programa, uma pequena nossa e a do jogo.
    unsafe { (1..=3).for_each(|w| { each(w as *mut c_void, user); }) };
    1
}
#[unsafe(no_mangle)] unsafe extern "system" fn GetWindowThreadProcessId(w: *mut c_void, pid: *mut u32) -> u32 {
    unsafe { *pid = if w as usize == 1 { 8 } else { 9 } };
    1
}
#[unsafe(no_mangle)] extern "system" fn IsWindowVisible(_: *mut c_void) -> i32 { 1 }
#[unsafe(no_mangle)] unsafe extern "system" fn GetClientRect(w: *mut c_void, r: *mut Rect) -> i32 {
    let (right, bottom) = [(5000, 5000), (300, 200), (1920, 1080)][w as usize - 1];
    unsafe { *r = Rect { left: 0, top: 0, right, bottom } };
    1
}
#[unsafe(no_mangle)] extern "system" fn GetCurrentProcessId() -> u32 { 9 }
#[unsafe(no_mangle)] extern "system" fn GetCurrentThreadId() -> u32 { 7 }
#[unsafe(no_mangle)] unsafe extern "system" fn GetModuleFileNameW(_: *mut c_void, out: *mut u16, _: u32) -> u32 {
    let name: Vec<u16> = "/tmp/maresia-asi-que-nao-existe/Maresia.asi".encode_utf16().collect();
    unsafe { out.copy_from(name.as_ptr(), name.len()) };
    name.len() as u32
}
#[unsafe(no_mangle)] unsafe extern "system" fn GetUserDefaultLocaleName(out: *mut u16, _: i32) -> i32 {
    let name: Vec<u16> = "en-US\0".encode_utf16().collect();
    unsafe { out.copy_from(name.as_ptr(), name.len()) };
    name.len() as i32
}

pub fn wait(what: &str, ok: impl Fn() -> bool) {
    for _ in 0..1500 {
        if ok() { return }
        std::thread::sleep(Duration::from_millis(4));
    }
    panic!("não aconteceu: {what}; {:?}", LOGS.lock().unwrap());
}
pub fn frames(n: u64) {
    let end = TICKS.load(SeqCst) + n;
    wait("quadros", || TICKS.load(SeqCst) >= end);
}
pub fn home(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("maresia-win-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    unsafe { std::env::set_var("LOCALAPPDATA", &dir); std::env::remove_var("LANG") };
    dir
}

/// O jogo de mentira tem um arquivo aberto: o de `MARESIA_JOGO`, dito do jeito do Windows.
#[unsafe(no_mangle)] extern "C" fn GetFileType(h: *mut c_void) -> u32 { u32::from(h as usize == 0x84) }
#[unsafe(no_mangle)] extern "C" fn GetFinalPathNameByHandleW(_: *mut c_void, name: *mut u16, size: u32, _: u32) -> u32 {
    let text: Vec<u16> = format!(r"\\?\{}\pack\x\data\a.rpf", std::env::var("MARESIA_JOGO").unwrap_or_default()).encode_utf16().collect();
    assert!(text.len() < size as usize);
    unsafe { name.copy_from(text.as_ptr(), text.len()) };
    text.len() as u32
}
