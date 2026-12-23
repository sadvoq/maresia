//! `Maresia.asi`: entrega ao Maresia a tabela que o PengVIn entregaria, feita com o ViceHook.
//!
//! O jogo chama três partes: a fibra principal (`script`), a que cria veículos (`maker`) e o
//! teclado. O menu é pintado numa thread própria e a fibra só manda a imagem pronta para a tela.

pub mod pasta;
pub mod table;
pub mod vicehook;

use std::collections::VecDeque;
use std::ffi::{CString, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pengvin_canvas::ModCanvas;
use pengvin_mod::actions::ActionFn;
use pengvin_mod::events::EventFn;
use pengvin_mod::input::{
    PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER,
    PAD_LEFT_THUMB, PAD_MENU, PAD_RIGHT_SHOULDER, PAD_RIGHT_THUMB, PAD_VIEW, PAD_X, PAD_Y, Pad,
    VK_BACK,
};
use pengvin_mod::{ModCallbacks, Utf8};

use vicehook as vh;

/// A versão do jogo para a qual o Maresia foi conferido.
const GAME: u32 = maresia::game::BUILD;
const PLAYER_PED: u64 = maresia::game::id::PLAYER_PED;
const VISIBLE: u64 = maresia::game::id::VISIBLE;
const MODEL_LOADED: u64 = maresia::game::id::MODEL_LOADED;
const LOAD_MODEL: u64 = maresia::game::id::LOAD_MODEL;
const FORGET_MODEL: u64 = 0xD742_B065_B526_9106;
const LOAD_TIME: Duration = Duration::from_secs(8);
/// Do Backspace até antes dos botões do controle; as teclas do menu mudam com a página e os atalhos.
const KEYS: std::ops::Range<u8> = VK_BACK..0xC3;
/// Os botões do controle: o número do XInput e o do PengVIn.
const BITS: [(u16, u32); 14] = [
    (0x0001, PAD_DPAD_UP), (0x0002, PAD_DPAD_DOWN), (0x0004, PAD_DPAD_LEFT), (0x0008, PAD_DPAD_RIGHT),
    (0x0010, PAD_MENU), (0x0020, PAD_VIEW), (0x0040, PAD_LEFT_THUMB), (0x0080, PAD_RIGHT_THUMB),
    (0x0100, PAD_LEFT_SHOULDER), (0x0200, PAD_RIGHT_SHOULDER),
    (0x1000, PAD_A), (0x2000, PAD_B), (0x4000, PAD_X), (0x8000, PAD_Y),
];

struct Action {
    vk: u8,
    call: ActionFn,
    user: usize,
}

#[derive(Clone, Copy)]
struct Listener {
    id: u64,
    call: EventFn,
    user: usize,
}

struct Order {
    key: u64,
    at: [f32; 3],
    heading: f32,
}

/// A imagem que está na tela: textura do ViceHook e onde ela vai, em pixels.
#[derive(Clone, Copy, Default)]
struct Shown {
    texture: Option<i32>,
    visible: bool,
    at: [f32; 4],
}

struct Bridge {
    callbacks: Mutex<Option<ModCallbacks>>,
    actions: Mutex<Vec<Action>>,
    listeners: Mutex<Vec<Listener>>,
    orders: Mutex<VecDeque<Order>>,
    shown: Mutex<Shown>,
    screen: Mutex<(u32, u32)>,
    /// Quadros do jogo, para a pintura andar junto.
    frames: Mutex<u64>,
    frame: Condvar,
    painter: Mutex<Option<JoinHandle<()>>>,
    stop: AtomicBool,
    module: AtomicPtr<c_void>,
    script_thread: AtomicU32,
    tls_slot: AtomicUsize,
}

static BRIDGE: Bridge = Bridge {
    callbacks: Mutex::new(None),
    actions: Mutex::new(Vec::new()),
    listeners: Mutex::new(Vec::new()),
    orders: Mutex::new(VecDeque::new()),
    shown: Mutex::new(Shown { texture: None, visible: false, at: [0.0; 4] }),
    screen: Mutex::new((0, 0)),
    frames: Mutex::new(0),
    frame: Condvar::new(),
    painter: Mutex::new(None),
    stop: AtomicBool::new(false),
    module: AtomicPtr::new(std::ptr::null_mut()),
    script_thread: AtomicU32::new(0),
    tls_slot: AtomicUsize::new(usize::MAX),
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn log(text: &str) {
    if let Ok(line) = CString::new(format!("Maresia: {text}")) {
        unsafe { vh::logLine(line.as_ptr()) };
    }
}

/// Uma função do jogo com um resultado de até duas células; só nas fibras.
fn native(id: u64, args: &[u64]) -> [u64; 2] {
    let mut out = [0; 2];
    // SAFETY: chamada de dentro de uma fibra do ViceHook; o resultado tem 16 células.
    unsafe {
        if vh::nativeExists(id) == 0 {
            return out;
        }
        vh::nativeInit(id);
        args.iter().for_each(|&a| vh::nativePush64(a));
        let cells = vh::nativeCall();
        if !cells.is_null() {
            out = [*cells, *cells.add(1)];
        }
    }
    out
}

/// A pasta `Maresia` ao lado do .asi, onde vêm as fotos.
fn mod_folder() -> PathBuf {
    let mut name = vec![0u16; 4096];
    let module = BRIDGE.module.load(Ordering::Relaxed);
    let n = unsafe { vh::GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    let asi = PathBuf::from(String::from_utf16_lossy(&name[..n.min(4096)]));
    asi.parent().unwrap_or(&asi).join("Maresia")
}

/// Onde ficam as opções: a pasta do jogo pode não aceitar escrita.
fn data_folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(mod_folder, |d| PathBuf::from(d).join("Maresia"))
}

/// O Maresia pergunta o idioma pelo `LANG`, que no Windows quase nunca existe.
fn tell_language() {
    if std::env::var_os("LANG").is_none() {
        let mut name = [0u16; 85];
        let n = unsafe { vh::GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        if n > 1 {
            let text = String::from_utf16_lossy(&name[..n as usize - 1]).replace('-', "_");
            // SAFETY: no Windows, mudar o ambiente é seguro com outras threads.
            unsafe { std::env::set_var("LANG", text) };
        }
    }
}

fn start() -> bool {
    let version = unsafe { vh::getGameVersion() };
    if version != GAME {
        log(&format!("feito para o GTA VI 1.0.2.1 ({GAME}); este é {version}. Não vou ligar."));
        return false;
    }
    let data = data_folder();
    if let Err(e) = std::fs::create_dir_all(&data) {
        log(&format!("não criei a pasta das opções: {e}"));
    }
    tell_language();
    // O ViceHook 0.28.1 só esconde do jogo o direcional, A e B.
    maresia::pessoal::XY.store(vh::pad_hold().is_some(), Ordering::Relaxed);
    // O ViceHook não segura uma falha dentro das funções internas: oficina lida e conta-giros ficam desligados.
    maresia::game::GUARDED.store(false, Ordering::Relaxed);
    let _ = maresia::fotos::ELSEWHERE.set(pasta::places);
    let table = table::build(&data, &mod_folder());
    let mut callbacks = ModCallbacks::default();
    // SAFETY: a tabela nunca é devolvida, e tem todas as entradas que o mod usa.
    if !unsafe { maresia::pengvin_mod_entry(table, &raw mut callbacks) } {
        return false;
    }
    *lock(&BRIDGE.callbacks) = Some(callbacks);
    match std::thread::Builder::new().name("maresia-tela".into()).spawn(paint) {
        Ok(job) => *lock(&BRIDGE.painter) = Some(job),
        Err(e) => log(&format!("a thread da tela não abriu: {e}")),
    }
    true
}

/// # Safety
/// Só o ViceHook chama, como fibra.
pub unsafe extern "C" fn script() {
    BRIDGE.script_thread.store(unsafe { vh::GetCurrentThreadId() }, Ordering::Relaxed);
    let alive = catch_unwind(start).unwrap_or(false);
    let (mut frame, mut last) = (0u32, Instant::now());
    loop {
        if alive && !BRIDGE.stop.load(Ordering::Acquire) {
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f64().min(0.25);
            last = now;
            frame = frame.wrapping_add(1);
            // As fibras podem trocar de thread entre um quadro e outro.
            BRIDGE.script_thread.store(unsafe { vh::GetCurrentThreadId() }, Ordering::Relaxed);
            if catch_unwind(|| tick(frame, dt)).is_err() && frame.is_multiple_of(600) {
                log("um quadro falhou");
            }
        }
        unsafe { vh::scriptWait(if alive { 0 } else { 1000 }) };
    }
}

fn tick(frame: u32, dt: f64) {
    let Some(mod_) = *lock(&BRIDGE.callbacks) else { return };
    *lock(&BRIDGE.screen) = window_size();
    if let Some(on_gamepad) = mod_.on_gamepad {
        let (connected, mut pad) = read_pad();
        // SAFETY: o mod está vivo até `unload`.
        let mask = unsafe { on_gamepad(mod_.user, 0, connected, &raw mut pad) };
        if mask != 0 {
            unsafe { vh::blockGameInput(vh::BLOCK_PAD_NAV) };
            if let Some(hold) = vh::pad_hold() {
                // O Menu (Start) o ViceHook nunca segura.
                let bits = BITS.iter().filter(|b| mask & b.1 != 0 && b.1 != PAD_MENU).fold(0, |all, b| all | u32::from(b.0));
                unsafe { hold(BRIDGE.module.load(Ordering::Relaxed), c"Maresia".as_ptr(), bits) };
            }
        }
    }
    if let Some(on_key) = mod_.on_key {
        // Soltar uma tecla não faz nada no menu, mas a resposta diz se ela é dele agora.
        for vk in KEYS.filter(|&vk| unsafe { on_key(mod_.user, vk, false, 0, 0) }) {
            unsafe { vh::blockGameKey(i32::from(vk)) };
        }
    }
    if let Some(call) = mod_.tick {
        unsafe { call(mod_.user, frame, dt, native(PLAYER_PED, &[])[0] != 0) };
    }
    draw();
    *lock(&BRIDGE.frames) += 1;
    BRIDGE.frame.notify_one();
}

fn draw() {
    let shown = lock(&BRIDGE.shown);
    let (w, h) = *lock(&BRIDGE.screen);
    if let Some(texture) = shown.texture.filter(|_| shown.visible && w > 0 && h > 0) {
        let [x, y, pw, ph] = shown.at;
        let (w, h) = (w as f32, h as f32);
        unsafe { vh::drawImage(texture, x / w, y / h, pw / w, ph / h, 1.0) };
    }
}

/// A thread da tela: pinta quando algo mudou.
fn paint() {
    let mut canvas = ModCanvas::default();
    let (mut last, mut seen) = (None, 0u64);
    while !BRIDGE.stop.load(Ordering::Acquire) {
        {
            let frames = lock(&BRIDGE.frames);
            let wait = BRIDGE.frame.wait_timeout_while(frames, Duration::from_millis(50), |f| *f == seen);
            seen = *wait.unwrap_or_else(|e| e.into_inner()).0;
        }
        let Some(mod_) = *lock(&BRIDGE.callbacks) else { continue };
        let size = *lock(&BRIDGE.screen);
        let (Some(overlay), true) = (mod_.overlay, size.0 > 0 && size.1 > 0) else { continue };
        let painted = catch_unwind(AssertUnwindSafe(|| {
            let list = canvas.collect(size, |o| unsafe { overlay(mod_.user, o) });
            if last.as_ref().is_some_and(|l| list.paints_as(l)) {
                return;
            }
            match list.rasterize() {
                Some(f) => show(f.origin, f.size, &f.pixels),
                None => lock(&BRIDGE.shown).visible = false,
            }
            last = Some(list.remember());
        }));
        if painted.is_err() {
            last = None;
        }
    }
}

fn show(origin: (u32, u32), size: (u32, u32), pixels: &[[u8; 4]]) {
    // Já vem com a transparência aplicada; o ViceHook quer B, G, R, A.
    let bgra: Vec<u32> = pixels.iter().map(|&[r, g, b, a]| u32::from_le_bytes([b, g, r, a])).collect();
    let (w, h) = (size.0 as i32, size.1 as i32);
    if w <= 0 || h <= 0 || bgra.len() != size.0 as usize * size.1 as usize {
        return;
    }
    let mut shown = lock(&BRIDGE.shown);
    let same = shown.texture.is_some_and(|t| unsafe { vh::setTexturePixels(t, bgra.as_ptr(), w, h) } != 0);
    if !same {
        let id = unsafe { vh::createTextureFromPixels(bgra.as_ptr(), w, h) };
        shown.texture = (id >= 0).then_some(id);
    }
    shown.at = [origin.0, origin.1, size.0, size.1].map(|v| v as f32);
    shown.visible = true;
}

/// A maior janela visível deste processo é a do jogo.
fn window_size() -> (u32, u32) {
    static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    unsafe extern "system" fn each(window: *mut c_void, best: isize) -> i32 {
        // SAFETY: `best` é a variável de `window_size`, viva durante a busca.
        unsafe {
            let best = &mut *(best as *mut (*mut c_void, i64));
            let (mut pid, mut r) = (0, vh::Rect::default());
            vh::GetWindowThreadProcessId(window, &raw mut pid);
            if pid == vh::GetCurrentProcessId()
                && vh::IsWindowVisible(window) != 0
                && vh::GetClientRect(window, &raw mut r) != 0
            {
                let area = i64::from(r.right) * i64::from(r.bottom);
                if area > best.1 {
                    *best = (window, area);
                }
            }
        }
        1
    }
    let size = |window: *mut c_void| {
        let mut r = vh::Rect::default();
        let ok = !window.is_null() && unsafe { vh::GetClientRect(window, &raw mut r) } != 0;
        (ok && r.right > 0 && r.bottom > 0).then_some((r.right as u32, r.bottom as u32))
    };
    if let Some(found) = size(WINDOW.load(Ordering::Relaxed)) {
        return found;
    }
    let mut best = (std::ptr::null_mut(), 0i64);
    unsafe { vh::EnumWindows(each, &raw mut best as isize) };
    WINDOW.store(best.0, Ordering::Relaxed);
    size(best.0).unwrap_or_default()
}

fn read_pad() -> (bool, Pad) {
    let mut p = vh::VhPad::default();
    let connected = unsafe { vh::getPadState(&raw mut p) } != 0;
    let axis = |v: i16| (f32::from(v) / 32767.0).max(-1.0);
    (connected, Pad {
        buttons: BITS.iter().filter(|b| p.buttons & b.0 != 0).fold(0, |all, b| all | b.1),
        left_trigger: f32::from(p.left_trigger) / 255.0,
        right_trigger: f32::from(p.right_trigger) / 255.0,
        left_x: axis(p.lx),
        left_y: axis(p.ly),
        right_x: axis(p.rx),
        right_y: axis(p.ry),
    })
}

/// # Safety
/// Só o ViceHook chama, na thread de script.
pub unsafe extern "C" fn keyboard(key: u32, repeats: u16, _: u8, _: i32, _: i32, was_down: i32, up: i32) {
    let Some(vk) = u8::try_from(key).ok().filter(|&vk| vk < 0xC3) else { return };
    let _ = catch_unwind(|| {
        let Some(mod_) = *lock(&BRIDGE.callbacks) else { return };
        let action = lock(&BRIDGE.actions).iter().position(|a| a.vk == vk);
        if let Some(i) = action {
            unsafe { vh::blockGameKey(i32::from(vk)) };
            if up == 0 && was_down == 0 {
                let (call, user) = { let all = lock(&BRIDGE.actions); (all[i].call, all[i].user) };
                unsafe { call(user, i as u32 as _) };
            }
            return;
        }
        if up == 0
            && let Some(on_key) = mod_.on_key
        {
            // O ViceHook conta a primeira batida como 1; o Maresia, como 0.
            let again = if was_down == 0 { 0 } else { repeats.max(1) };
            if unsafe { on_key(mod_.user, vk, true, again, 0) } {
                unsafe { vh::blockGameKey(i32::from(vk)) };
            }
        }
    });
}

/// A fibra que cria veículos: o ViceHook espera o jogo dentro da chamada.
///
/// # Safety
/// Só o ViceHook chama, como fibra.
pub unsafe extern "C" fn maker() {
    loop {
        let order = lock(&BRIDGE.orders).pop_front();
        if let Some(order) = order {
            let result = make(&order);
            tell("pengvin:spawn_vehicle_result", result);
        }
        unsafe { vh::scriptWait(0) };
    }
}

fn make(order: &Order) -> &'static str {
    let since = Instant::now();
    native(LOAD_MODEL, &[order.key, 0]);
    while native(MODEL_LOADED, &[order.key])[0] & 0xFF == 0 {
        if since.elapsed() > LOAD_TIME {
            return "err:model did not load";
        }
        unsafe { vh::scriptWait(50) };
        native(LOAD_MODEL, &[order.key, 0]);
    }
    let [x, y, z] = order.at;
    let mut car = [0u64; 2];
    let made = unsafe { vh::spawnVehicle(order.key, vh::Vector3([x, y, z, 0.0]), order.heading, &raw mut car) };
    native(FORGET_MODEL, &[order.key]);
    if made == 0 || car[0] == 0 {
        return "err:the game refused it";
    }
    native(VISIBLE, &[car[0], car[1], 1]);
    "ok"
}

fn tell(name: &str, payload: &str) {
    let all = lock(&BRIDGE.listeners).clone();
    for l in all {
        unsafe { (l.call)(l.user, Utf8::new(name), Utf8::new(payload)) };
    }
}

/// Roda antes de o ViceHook tirar o mod da memória: nenhuma thread nossa pode sobrar.
///
/// # Safety
/// Só o ViceHook chama, na thread de script.
pub unsafe extern "C" fn unload() {
    let _ = catch_unwind(|| {
        BRIDGE.stop.store(true, Ordering::Release);
        BRIDGE.frame.notify_all();
        if let Some(job) = lock(&BRIDGE.painter).take() {
            let _ = job.join();
        }
        let taken = lock(&BRIDGE.callbacks).take();
        if let Some(mod_) = taken
            && let Some(shutdown) = mod_.shutdown
        {
            unsafe { shutdown(mod_.user) };
        }
    });
}

/// Liga tudo no ViceHook. Pode rodar dentro do `DllMain`.
pub fn attach(module: *mut c_void) {
    BRIDGE.module.store(module, Ordering::Relaxed);
    unsafe {
        vh::unloadHandlerRegister(module, unload);
        vh::keyboardHandlerRegister(keyboard);
        vh::scriptRegister(module, script);
        vh::scriptRegisterAdditionalThread(module, maker);
    }
}

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn DllMain(module: *mut c_void, reason: u32, exiting: *mut c_void) -> i32 {
    const ATTACH: u32 = 1;
    const DETACH: u32 = 0;
    match reason {
        ATTACH => attach(module),
        // Com o jogo fechando, o ViceHook pode já ter saído.
        DETACH if exiting.is_null() => unsafe {
            vh::keyboardHandlerUnregister(keyboard);
            vh::scriptUnregister(module);
        },
        _ => {}
    }
    1
}
