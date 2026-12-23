//! As funções do ViceHook e do Windows que a ponte usa, como em `sdk/inc/main.h` do ViceHook 0.28.1.

use std::ffi::{c_char, c_void};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VhPad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

/// Cabe em 16 bytes e passa por endereço, como o C++ do ViceHook faz.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vector3(pub [f32; 4]);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub type KeyHandler = unsafe extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

pub const BLOCK_PAD_NAV: u32 = 2;

#[cfg_attr(windows, link(name = "ViceHook", kind = "raw-dylib"))]
unsafe extern "C" {
    pub fn scriptRegister(module: *mut c_void, main: unsafe extern "C" fn());
    pub fn scriptRegisterAdditionalThread(module: *mut c_void, main: unsafe extern "C" fn());
    pub fn scriptUnregister(module: *mut c_void);
    pub fn scriptWait(ms: u32);
    pub fn nativeInit(id: u64);
    pub fn nativePush64(cell: u64);
    pub fn nativeCall() -> *mut u64;
    pub fn nativeExists(id: u64) -> i32;
    pub fn keyboardHandlerRegister(handler: KeyHandler);
    pub fn keyboardHandlerUnregister(handler: KeyHandler);
    pub fn unloadHandlerRegister(module: *mut c_void, handler: unsafe extern "C" fn());
    pub fn blockGameInput(what: u32);
    pub fn blockGameKey(vk: i32);
    pub fn getPadState(out: *mut VhPad) -> i32;
    pub fn createTextureFromPixels(bgra: *const u32, width: i32, height: i32) -> i32;
    pub fn setTexturePixels(texture: i32, bgra: *const u32, width: i32, height: i32) -> i32;
    pub fn drawImage(texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32);
    pub fn spawnVehicle(key: u64, at: Vector3, heading: f32, out: *mut [u64; 2]) -> i32;
    pub fn captureScreen(path: *const c_char, overlay: i32) -> i32;
    pub fn captureScreenState(id: i32) -> i32;
    pub fn getGameVersion() -> u32;
    pub fn getGameImage(size: *mut usize) -> *mut c_void;
    pub fn memRead(at: *const c_void, out: *mut c_void, size: usize) -> i32;
    pub fn memWrite(at: *mut c_void, data: *const c_void, size: usize) -> i32;
    pub fn hookInstall(
        module: *mut c_void, target: *mut c_void, detour: *mut c_void, original: *mut *mut c_void,
        expected: *const c_void, expected_size: i32,
    ) -> i32;
    pub fn hookRemove(id: i32) -> i32;
    pub fn gameInView() -> i32;
    pub fn logLine(text: *const c_char);
}

#[cfg_attr(windows, link(name = "user32"))]
unsafe extern "system" {
    pub fn GetAsyncKeyState(vk: i32) -> i16;
    pub fn EnumWindows(each: unsafe extern "system" fn(*mut c_void, isize) -> i32, user: isize) -> i32;
    pub fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
    pub fn IsWindowVisible(window: *mut c_void) -> i32;
    pub fn GetClientRect(window: *mut c_void, rect: *mut Rect) -> i32;
}

#[cfg_attr(windows, link(name = "kernel32"))]
unsafe extern "system" {
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetCurrentThreadId() -> u32;
    pub fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    pub fn GetFileType(file: *mut c_void) -> u32;
    pub fn GetFinalPathNameByHandleW(file: *mut c_void, name: *mut u16, size: u32, flags: u32) -> u32;
    pub fn GetUserDefaultLocaleName(name: *mut u16, size: i32) -> i32;
}

/// A lista de blocos TLS desta thread (`gs:[0x58]`).
#[cfg(windows)]
pub fn tls_array() -> usize {
    let array: usize;
    // SAFETY: lê o campo ThreadLocalStoragePointer do TEB da própria thread.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) array, options(nostack, readonly, preserves_flags)) };
    array
}

#[cfg(not(windows))]
unsafe extern "C" {
    fn fake_tls_array() -> usize;
}
#[cfg(not(windows))]
pub fn tls_array() -> usize {
    unsafe { fake_tls_array() }
}

/// `blockGamePad`: esconde do jogo qualquer botão. Ainda não existe no ViceHook 0.28.1.
pub type PadHold = unsafe extern "C" fn(*mut c_void, *const c_char, u32) -> i32;

#[cfg(windows)]
pub fn pad_hold() -> Option<PadHold> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    static FOUND: std::sync::OnceLock<Option<PadHold>> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| {
        // SAFETY: a assinatura é a de `main.h` do ViceHook, que já está carregado.
        unsafe {
            let at = GetProcAddress(GetModuleHandleA(c"ViceHook.dll".as_ptr()), c"blockGamePad".as_ptr());
            (!at.is_null()).then(|| std::mem::transmute::<*mut c_void, PadHold>(at))
        }
    })
}
#[cfg(not(windows))]
pub fn pad_hold() -> Option<PadHold> {
    None
}
