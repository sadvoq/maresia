//! A tabela do PengVIn (ABI 1.6) feita com o ViceHook. O que o Maresia não usa responde "não tem".

use std::ffi::{CString, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};

use pengvin_mod::actions::{ActionDesc, ActionId};
use pengvin_mod::events::EventFn;
use pengvin_mod::gpu::CardGrabTakeFn;
use pengvin_mod::hooks::GuardedFn;
use pengvin_mod::{ABI_VERSION, HostApi, Utf8};

use crate::vicehook as vh;
use crate::{Action, BRIDGE, Listener, Order, lock, log};

/// Onde o jogo guarda, no bloco TLS, o script que está rodando.
const TLS_SCRIPT: usize = 0x1478;
const TLS_SLOTS: usize = 128;

/// Fica no lugar de tudo que não existe aqui: zero é "não" em toda a tabela.
extern "C" fn missing() -> usize {
    0
}

pub fn build(data: &Path, folder: &Path) -> &'static HostApi {
    const CELLS: usize = size_of::<HostApi>() / 8;
    let cells = [missing as *const () as usize; CELLS];
    // SAFETY: `HostApi` só tem inteiros, textos (ponteiro e tamanho) e ponteiros de função, e
    // `missing` aceita qualquer chamada nesta convenção. Os inteiros e textos são postos abaixo.
    let mut t: HostApi = unsafe { std::mem::transmute(cells) };
    let text = |p: &Path| Utf8::new(Box::leak(p.to_string_lossy().into_owned().into_boxed_str()));
    let mut size = 0usize;
    t.abi_version = ABI_VERSION;
    t.size = size_of::<HostApi>() as u32;
    t.title_base = unsafe { vh::getGameImage(&raw mut size) } as usize;
    t.title_image_size = size as u32;
    t.title_timestamp = unsafe { vh::getGameVersion() };
    t.mod_id = Utf8::new("maresia");
    t.data_dir = text(data);
    t.mod_dir = text(folder);
    t.title_dir = Utf8::empty();
    t.register_command = None;
    t.log = log_line;
    t.actions.register = register;
    t.natives.exists = native_exists;
    t.natives.invoke = invoke;
    t.natives.on_script_thread = on_script_thread;
    t.natives.script_thread = script_thread;
    t.memory.read = read;
    t.memory.write = write;
    t.memory.is_readable = is_readable;
    t.memory.call_win64 = call_win64;
    t.memory.title_tls_block = tls_block;
    t.memory.win32_tid = thread_id;
    t.memory_ext.run_guarded = run;
    t.memory_ext.output_size = output_size;
    t.hooks.install_detour = install_detour;
    t.input.is_key_down = is_key_down;
    t.events.subscribe = subscribe;
    t.events.unsubscribe = unsubscribe;
    t.events.emit = emit;
    t.gpu_ext.card_grab_last_extent = last_extent;
    t.gpu_ext.card_grab_request_cropped = grab;
    t.gpu_ext.card_grab_has_ready = grab_ready;
    t.gpu_ext.card_grab_take_cropped = grab_take;
    let _ = CAPTURE.set(data.join("captura.png"));
    Box::leak(Box::new(t))
}

unsafe extern "C" fn log_line(_: usize, _: u8, text: Utf8) {
    if let Some(text) = unsafe { text.text(8192) } {
        log(text);
    }
}

unsafe extern "C" fn register(_: usize, desc: *const ActionDesc) -> ActionId {
    let Some(desc) = (unsafe { desc.as_ref() }) else { return 0 };
    let Some(call) = desc.callback else { return 0 };
    let mut all = lock(&BRIDGE.actions);
    all.push(Action { vk: desc.default_key.vk, call, user: desc.user });
    all.len() as ActionId
}

extern "C" fn native_exists(id: u64) -> bool {
    unsafe { vh::nativeExists(id) != 0 }
}

unsafe extern "C" fn invoke(id: u64, args: *const u64, n: usize, out: *mut u64, cap: usize) -> bool {
    if n > 32 || cap > 16 || !native_exists(id) {
        return false;
    }
    // SAFETY: quem chama garante `args` e `out`; o ViceHook devolve 16 células.
    unsafe {
        vh::nativeInit(id);
        (0..n).for_each(|i| vh::nativePush64(*args.add(i)));
        let cells = vh::nativeCall();
        if cells.is_null() {
            return false;
        }
        if cap > 0 {
            std::ptr::copy_nonoverlapping(cells, out, cap);
        }
    }
    true
}

extern "C" fn thread_id() -> u32 {
    unsafe { vh::GetCurrentThreadId() }
}

extern "C" fn on_script_thread() -> bool {
    thread_id() == BRIDGE.script_thread.load(Ordering::Relaxed)
}

fn word(at: usize) -> Option<usize> {
    let mut b = [0; 8];
    unsafe { read(at, b.as_mut_ptr(), 8) }.then(|| usize::from_le_bytes(b))
}

/// O bloco TLS do jogo é o que aponta para um script cuja classe mora no próprio jogo. O número
/// dele muda conforme a camada que roda o jogo, então é procurado uma vez e conferido sempre.
fn script_block(array: usize, slot: usize) -> Option<usize> {
    let block = word(array + slot * 8).filter(|&b| b != 0)?;
    let script = word(block + TLS_SCRIPT).filter(|&s| s != 0)?;
    let mut size = 0;
    let base = unsafe { vh::getGameImage(&raw mut size) } as usize;
    word(script).is_some_and(|class| (base..base + size).contains(&class)).then_some(block)
}

extern "C" fn tls_block() -> usize {
    if !on_script_thread() {
        return 0;
    }
    let array = vh::tls_array();
    let known = BRIDGE.tls_slot.load(Ordering::Relaxed);
    if array == 0 {
        return 0;
    }
    if known < TLS_SLOTS
        && let Some(block) = script_block(array, known)
    {
        return block;
    }
    let found = (0..TLS_SLOTS).find_map(|slot| script_block(array, slot).map(|b| (slot, b)));
    if let Some((slot, block)) = found {
        BRIDGE.tls_slot.store(slot, Ordering::Relaxed);
        return block;
    }
    0
}

extern "C" fn script_thread() -> usize {
    let block = tls_block();
    if block == 0 { 0 } else { word(block + TLS_SCRIPT).unwrap_or(0) }
}

unsafe extern "C" fn read(at: usize, out: *mut u8, len: usize) -> bool {
    len == 0 || (at >= 0x1_0000 && unsafe { vh::memRead(at as *const c_void, out.cast(), len) } != 0)
}

unsafe extern "C" fn write(at: usize, data: *const u8, len: usize) -> bool {
    len == 0 || (at >= 0x1_0000 && unsafe { vh::memWrite(at as *mut c_void, data.cast(), len) } != 0)
}

extern "C" fn is_readable(at: usize, len: usize) -> bool {
    let mut page = [0u8; 4096];
    let end = at.saturating_add(len);
    let mut now = at;
    while now < end {
        let n = (end - now).min(page.len());
        if !unsafe { read(now, page.as_mut_ptr(), n) } {
            return false;
        }
        now += n;
    }
    true
}

/// Sem rede de proteção: o Maresia confere os bytes de cada endereço antes de chamar.
unsafe extern "C" fn call_win64(at: usize, args: *const u64, n: usize, rax: *mut u64, _: *mut u32) -> bool {
    type Eight = unsafe extern "win64" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64;
    if at == 0 || n > 8 {
        return false;
    }
    let mut a = [0u64; 8];
    // SAFETY: quem chama garante a função e os argumentos; os que sobram são ignorados.
    unsafe {
        (0..n).for_each(|i| a[i] = *args.add(i));
        let call: Eight = std::mem::transmute(at);
        let got = call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
        if !rax.is_null() {
            *rax = got;
        }
    }
    true
}

unsafe extern "C" fn run(_: usize, call: GuardedFn, arg: usize, _: *mut u32, _: *mut usize) -> bool {
    unsafe { call(arg) };
    true
}

unsafe extern "C" fn output_size(_: usize, w: *mut u32, h: *mut u32) {
    unsafe { (*w, *h) = *lock(&BRIDGE.screen) };
}

unsafe extern "C" fn install_detour(
    _: usize, target: usize, expected: *const u8, len: usize, detour: usize, out: *mut usize,
) -> bool {
    let module = BRIDGE.module.load(Ordering::Relaxed);
    // SAFETY: o ViceHook confere os bytes e desfaz o gancho antes de descarregar o mod.
    unsafe {
        vh::hookInstall(module, target as *mut c_void, detour as *mut c_void, out.cast(), expected.cast(), len as i32) > 0
    }
}

extern "C" fn is_key_down(vk: u8) -> bool {
    unsafe { vh::gameInView() != 0 && vh::GetAsyncKeyState(i32::from(vk)) < 0 }
}

unsafe extern "C" fn subscribe(_: usize, name: Utf8, call: EventFn, user: usize) -> u64 {
    if unsafe { name.text(256) } != Some("pengvin:spawn_vehicle_result") {
        return 0;
    }
    let mut all = lock(&BRIDGE.listeners);
    let id = all.iter().map(|l| l.id).max().unwrap_or(0) + 1;
    all.push(Listener { id, call, user });
    id
}

unsafe extern "C" fn unsubscribe(_: usize, id: u64) -> bool {
    let mut all = lock(&BRIDGE.listeners);
    let before = all.len();
    all.retain(|l| l.id != id);
    all.len() != before
}

unsafe extern "C" fn emit(_: usize, name: Utf8, payload: Utf8, _: u32) -> bool {
    let (name, payload) = unsafe { (name.text(256), payload.text(1024)) };
    let order = payload.filter(|_| name == Some("pengvin:spawn_vehicle")).and_then(order);
    let ok = order.is_some();
    lock(&BRIDGE.orders).extend(order);
    ok
}

/// `chave x y z direção`, com a chave em hexadecimal.
fn order(text: &str) -> Option<Order> {
    let mut parts = text.split_whitespace();
    let key = u64::from_str_radix(parts.next()?.strip_prefix("0x")?, 16).ok()?;
    let mut number = || parts.next()?.parse::<f32>().ok().filter(|v| v.is_finite());
    Some(Order { key, at: [number()?, number()?, number()?], heading: number()? })
}

/// A foto pedida: número, recorte e o pedido no ViceHook.
struct Grab {
    seq: u32,
    crop: Option<[u32; 4]>,
    id: i32,
}
static GRAB: Mutex<Option<Grab>> = Mutex::new(None);
static CAPTURE: OnceLock<PathBuf> = OnceLock::new();

unsafe extern "C" fn last_extent(_: usize, w: *mut u32, h: *mut u32) -> bool {
    let size = *lock(&BRIDGE.screen);
    if w.is_null() || h.is_null() || size.0 == 0 || size.1 == 0 {
        return false;
    }
    unsafe { (*w, *h) = size };
    true
}

unsafe extern "C" fn grab(_: usize, seq: u32, has: bool, crop: *const [u32; 4]) {
    let crop = (has && !crop.is_null()).then(|| unsafe { *crop });
    let path = CAPTURE.get().and_then(|p| CString::new(p.to_string_lossy().as_bytes()).ok());
    // Sem o menu: só a imagem do jogo.
    let id = path.map_or(0, |p| unsafe { vh::captureScreen(p.as_ptr(), 0) });
    *lock(&GRAB) = Some(Grab { seq, crop, id });
}

unsafe extern "C" fn grab_ready(_: usize) -> bool {
    lock(&GRAB).as_ref().is_some_and(|g| g.id > 0 && unsafe { vh::captureScreenState(g.id) } == 1)
}

unsafe extern "C" fn grab_take(ctx: usize, call: CardGrabTakeFn, user: usize) -> bool {
    if !unsafe { grab_ready(ctx) } {
        return false;
    }
    let (Some(g), Some(path)) = (lock(&GRAB).take(), CAPTURE.get()) else { return false };
    let picture = image::open(path).ok();
    let _ = std::fs::remove_file(path);
    let Some(picture) = picture.map(|p| p.into_rgba8()) else { return false };
    // O recorte foi pedido no tamanho da janela; a imagem pode ter outro.
    let (iw, ih) = picture.dimensions();
    let (sw, sh) = *lock(&BRIDGE.screen);
    let cut = g.crop.filter(|_| sw > 0 && sh > 0).map(|[x, y, w, h]| {
        let to = |v: u32, from: u32, all: u32| (u64::from(v) * u64::from(all) / u64::from(from)) as u32;
        [to(x, sw, iw), to(y, sh, ih), to(w, sw, iw), to(h, sh, ih)]
    });
    let [x, y, w, h] = cut.unwrap_or([0, 0, iw, ih]);
    let part = image::imageops::crop_imm(&picture, x, y, w, h).to_image();
    let (w, h) = part.dimensions();
    let px = part.as_raw();
    let rect = cut.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    // SAFETY: tudo continua vivo durante a chamada.
    unsafe { call(user, g.seq, w, h, cut.is_some(), rect, px.as_ptr(), px.len()) };
    true
}
