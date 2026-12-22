//! Maresia: menu de mods para GTA VI no PengVIn (mod nativo de Linux, ABI v1).
//!
//! `menu` guarda as páginas e o que está ligado, `draw` mostra, `engine` aplica no jogo.

mod character;
mod cena;
pub mod data;
pub mod draw;
pub mod engine;
pub mod estudio;
pub mod fly;
pub mod fotos;
pub mod game;
mod give;
mod guards;
pub mod idioma;
pub mod menu;
mod movement;
pub mod paint;
mod ponte;
pub mod story;
mod surface;
mod task;
mod teleport;
mod tinta;
mod training;
mod wallet;

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pengvin_mod::actions::{ActionId, KeyChord};
use pengvin_mod::input::{
    PAD_A, PAD_B, VK_NEXT, VK_PRIOR, PAD_VIEW, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP,
    PAD_LEFT_SHOULDER, PAD_RIGHT_SHOULDER, Pad, VK_BACK, VK_DOWN, VK_F6, VK_F7, VK_F8, VK_LEFT,
    VK_RETURN, VK_RIGHT, VK_UP,
};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, Utf8, declare_mod};

use crate::draw::Painter;
use crate::engine::Engine;
use crate::estudio::Studio;
use crate::fly::{Fly, Motion};
use crate::fotos::Shelf;
use crate::game::{Api, BUILD, Game};
use crate::idioma::Lang;
use crate::menu::{Command, Menu, Nav};
use crate::story::{Ask, Story};

const MENU_PAD: u32 =
    PAD_DPAD_UP | PAD_DPAD_DOWN | PAD_DPAD_LEFT | PAD_DPAD_RIGHT | PAD_A | PAD_B
        | PAD_LEFT_SHOULDER | PAD_RIGHT_SHOULDER;
/// Qualquer um abre e fecha, na ordem em que os botões forem apertados.
const CHORDS: [u32; 3] = [
    PAD_RIGHT_SHOULDER | PAD_DPAD_RIGHT,
    PAD_LEFT_SHOULDER | PAD_DPAD_RIGHT,
    PAD_RIGHT_SHOULDER | PAD_VIEW,
];
const HOW: &str = "RB + setinha direita, ou RB + View";
const REPEAT_FIRST: Duration = Duration::from_millis(400);
const REPEAT_NEXT: Duration = Duration::from_millis(90);
/// LB e RB trocam de categoria só num toque curto: segurar acelera o voo ou faz parte do atalho.
const TAP: Duration = Duration::from_millis(300);

struct Live<'a>(Host, &'a Mutex<Story>);

impl Api for Live<'_> {
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        let n = self.0.natives();
        if !n.exists(hash) {
            return None;
        }
        // SAFETY: só chega aqui por `NativeMod::tick`, na thread de script, com os argumentos de
        // cada função conferidos em `game.rs`; os ponteiros são de variáveis vivas na chamada.
        unsafe { n.call::<2>(hash, args) }
    }
    fn read(&self, addr: u64, out: &mut [u8]) -> bool {
        addr >= 0x1_0000 && self.0.memory().read(addr as usize, out)
    }
    fn build(&self) -> u32 {
        self.0.title_timestamp()
    }
    fn script_thread(&self) -> u64 {
        self.0.natives().script_thread() as u64
    }
    fn tls_block(&self) -> u64 {
        self.0.memory().title_tls_block() as u64
    }
    fn call_internal(&self, offset: u64, args: &[u64]) -> bool {
        // SAFETY: os dois deslocamentos usados são da versão 1.0.2.1, conferida antes em `task.rs`.
        unsafe {
            self.0.memory().call_win64(self.0.title_base() + offset as usize, args).is_ok()
        }
    }
    fn image_base(&self) -> u64 {
        self.0.title_base() as u64
    }
    fn wallet(&self, amount: i64) -> Result<(i64, i64), &'static str> {
        if amount < 0 { wallet::remove(self.0, -amount) } else { wallet::add(self.0, amount) }
    }
    fn bank(&self, amount: i64) -> Result<i64, &'static str> {
        wallet::deposit(self.0, amount).map(|(paid, _)| paid)
    }
    fn story(&self, ask: Ask) -> String {
        lock(self.1).ask(self.0, ask)
    }
    fn run_speed(&self, times: f32) -> bool {
        movement::update(
            Some(&self.0.memory()), self.0.title_base(), times != 1.0, times, 1.0,
        );
        true
    }
    fn spawn_vehicle(&self, payload: &str) -> bool {
        self.0.events().emit("pengvin:spawn_vehicle", payload, 0)
    }
    fn camera(&self) -> Option<u32> {
        // O jogo só cria câmera de script com este byte ligado; liga para a chamada e devolve.
        const ALLOWED: usize = 0x0AB7_F998;
        const SCRIPTED: u64 = 0x0192_86A9;
        if self.0.title_timestamp() != BUILD {
            return None;
        }
        let (memory, at) = (self.0.memory(), self.0.title_base() + ALLOWED);
        let mut was = [0u8];
        // SAFETY: endereço da versão conferida acima, lido antes, na thread de script.
        let changed = memory.read(at, &mut was) && was[0] == 0 && unsafe { memory.write(at, &[1]) };
        let made = self.call(0x15B9_93B9_A832_0786, &[SCRIPTED, 0]);
        if changed {
            unsafe { memory.write(at, &was) };
        }
        made.map(|r| r[0] as u32).filter(|&c| c != 0)
    }
    fn ask_frame(&self, seq: u32, share: f32) {
        let gpu = self.0.gpu_ext();
        while gpu.card_grab_take_cropped().is_some() {}
        gpu.card_grab_request_cropped(seq, gpu.card_grab_last_extent().map(|(w, h)| estudio::middle(w, h, share)));
    }
    fn take_frame(&self, seq: u32) -> Option<estudio::Frame> {
        let (got, w, h, _, rgba) = self.0.gpu_ext().card_grab_take_cropped()?;
        (got == seq).then_some((w, h, rgba))
    }
    fn log(&self, text: &str) {
        self.0.log(LogLevel::Info, text);
    }
}

/// O controle visto pelo menu: o que está apertado e o que ainda não pode chegar ao jogo.
#[derive(Default)]
pub struct PadState {
    prev: [u32; 4],
    latched: [u32; 4],
    repeat: Option<(u32, Instant)>,
    /// LB ou RB apertado sozinho com o menu aberto.
    tap: Option<(u32, usize, Instant)>,
}

impl PadState {
    /// Devolve os botões que o jogo não deve ver.
    pub fn poll(&mut self, slot: usize, buttons: u32, now: Instant, menu: &mut Menu) -> u32 {
        let Some(prev) = self.prev.get_mut(slot) else { return 0 };
        let pressed = buttons & !std::mem::replace(prev, buttons);
        self.latched[slot] &= buttons;
        // Completou agora: vale em qualquer ordem, e uma vez só até soltar.
        let done = |c: &&u32| buttons & **c == **c && pressed & **c != 0;
        if let Some(chord) = CHORDS.iter().find(done) {
            menu.open = !menu.open;
            (self.repeat, self.tap) = (None, None);
            self.latched[slot] |= buttons & (MENU_PAD | (chord & PAD_VIEW));
            return self.latched[slot];
        }
        if !menu.open {
            return self.latched[slot];
        }
        const KEYS: [(u32, Nav); 6] = [
            (PAD_DPAD_UP, Nav::Up),
            (PAD_DPAD_DOWN, Nav::Down),
            (PAD_DPAD_LEFT, Nav::Left),
            (PAD_DPAD_RIGHT, Nav::Right),
            (PAD_A, Nav::Enter),
            (PAD_B, Nav::Back),
        ];
        for (bit, nav) in KEYS {
            if pressed & bit != 0 {
                menu.nav(nav);
                self.repeat = (!matches!(nav, Nav::Enter | Nav::Back))
                    .then_some((bit | (slot as u32) << 30, now + REPEAT_FIRST));
            }
        }
        if let Some((key, at)) = self.repeat
            && key >> 30 == slot as u32
        {
            let bit = key & 0x3FFF_FFFF;
            if buttons & bit == 0 {
                self.repeat = None;
            } else if now >= at {
                self.repeat = Some((key, now + REPEAT_NEXT));
                if let Some(&(_, nav)) = KEYS.iter().find(|k| k.0 == bit) {
                    menu.nav(nav);
                }
            }
        }
        const TABS: [(u32, Nav); 2] =
            [(PAD_LEFT_SHOULDER, Nav::PrevTab), (PAD_RIGHT_SHOULDER, Nav::NextTab)];
        if let Some((bit, at_slot, since)) = self.tap
            && at_slot == slot
            && buttons & bit == 0
        {
            self.tap = None;
            if now.saturating_duration_since(since) <= TAP
                && let Some(&(_, nav)) = TABS.iter().find(|t| t.0 == bit)
            {
                menu.nav(nav);
            }
        }
        if pressed != 0 {
            self.tap = TABS.iter().find(|t| buttons == t.0).map(|t| (t.0, slot, now));
        }
        // Só os botões do menu: dá para andar e dirigir com ele aberto.
        self.latched[slot] |= buttons & MENU_PAD;
        MENU_PAD | self.latched[slot]
    }
}

struct Maresia {
    host: Host,
    menu: Mutex<Menu>,
    painter: Mutex<draw::Painter>,
    engine: Mutex<Engine>,
    pad: Mutex<PadState>,
    pad_used: AtomicBool,
    spawned: Mutex<VecDeque<String>>,
    subscription: Mutex<Option<u64>>,
    story: Mutex<Story>,
    fly: Arc<Fly>,
    presents: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    pad_seen: AtomicBool,
    takeover: AtomicBool,
    greeted: AtomicBool,
    prefs_file: PathBuf,
    /// O que está no disco agora.
    prefs: Mutex<String>,
}

/// Quanto o analógico precisa andar para contar.
const DEAD_ZONE: f32 = 0.2;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl NativeMod for Maresia {
    const HAS_OVERLAY: bool = true;
    const HAS_KEY_LISTENER: bool = true;
    const HAS_GAMEPAD_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let version = env!("CARGO_PKG_VERSION");
        host.log(LogLevel::Info, &format!("Maresia {version}: F6 abre o menu; no controle, {HOW}"));
        let dir = Path::new(host.data_dir());
        let prefs_file = dir.join("opcoes.txt");
        let mut menu = Menu::default();
        if let Ok(text) = std::fs::read_to_string(&prefs_file) {
            menu.load_prefs(&text);
        } else {
            menu.first_language(Lang::of_system(|name| std::env::var(name).ok()));
        }
        let prefs = Mutex::new(menu.prefs());
        let fly = Arc::new(Fly::default());
        let folders = [dir.join("fotos"), Path::new(host.mod_dir()).join("fotos")];
        let shelf = Arc::new(Shelf::new(host.title_dir()));
        let mut engine = Engine::new(dir.join("lugar.txt"), Arc::clone(&fly));
        engine.studio = Studio::new(folders[0].clone(), folders[1].clone(), Arc::clone(&shelf));
        // O gancho só é aceito aqui, antes de o jogo começar a rodar.
        movement::install(host, Arc::clone(&fly));
        Ok(Self {
            host,
            menu: Mutex::new(menu),
            painter: Mutex::new(Painter::with_photos(folders, shelf)),
            engine: Mutex::new(engine),
            pad: Mutex::default(),
            pad_used: AtomicBool::new(false),
            spawned: Mutex::default(),
            subscription: Mutex::default(),
            story: Mutex::default(),
            fly,
            presents: Arc::default(),
            stop: Arc::default(),
            worker: Mutex::default(),
            pad_seen: AtomicBool::new(false),
            takeover: AtomicBool::new(false),
            greeted: AtomicBool::new(false),
            prefs_file,
            prefs,
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let user = std::ptr::from_ref(self) as usize;
        let lang = lock(&self.menu).lang();
        for (id, label, help, key, callback) in [
            ("menu", "Abrir o Maresia", "Abre e fecha o menu.", VK_F6, on_menu as _),
            ("turbo", "Turbo", "Empurra o veículo para a frente.", VK_F7, on_boost as _),
            ("pulo", "Pulo do carro", "Faz o veículo saltar.", VK_F8, on_hop as _),
        ] {
            host.actions()
                .action(id, lang.text(label))
                .description(lang.text(help))
                .default_key(KeyChord::key(key))
                .consume(true)
                .on_trigger(callback, user)
                .ok_or_else(|| format!("não consegui registrar o atalho {label}"))?;
        }
        let handle = host.events().subscribe("pengvin:spawn_vehicle_result", on_spawned, user);
        if handle.is_none() {
            host.log(LogLevel::Warn, "sem aviso de veículo criado");
        }
        *lock(&self.subscription) = handle;
        *lock(&self.worker) =
            fly::spawn(host, Arc::clone(&self.fly), Arc::clone(&self.presents), Arc::clone(&self.stop));
        Ok(())
    }

    fn tick(&self, frame: u32, dt: f64, player_ready: bool) {
        let Ok(mut engine) = self.engine.try_lock() else { return };
        let mut notes: Vec<String> = Vec::new();
        for text in lock(&self.spawned).drain(..) {
            notes.extend(engine.spawn_result(&text));
        }
        let (toggles, choices, commands) = {
            let mut menu = lock(&self.menu);
            let taken = engine::take(&mut menu);
            if menu.open && engine.studio.on() {
                engine.studio.stop();
            }
            taken
        };
        self.keys();
        engine.takeover |= self.takeover.swap(false, Ordering::Relaxed);
        let live = Live(self.host, &self.story);
        notes.extend(engine.tick(
            &Game(&live), frame, dt as f32, player_ready, toggles, choices, commands,
        ));
        let hud = engine.hud;
        drop(engine);
        if player_ready {
            notes.extend(lock(&self.story).tick(self.host));
            if !self.greeted.swap(true, Ordering::Relaxed) {
                lock(&self.menu).notify("Maresia pronto. Abre com RB + setinha direita, ou F6".into(), 7.0);
            }
        }
        lock(&self.menu).hud = hud;
        if frame.is_multiple_of(120) {
            self.save_prefs();
        }
        if let Some(text) = notes.pop() {
            let mut menu = lock(&self.menu);
            if !menu.open {
                menu.notify(text.clone(), 3.2);
            }
            menu.say(text);
        }
    }

    fn overlay(&self, surface: &Overlay) {
        self.presents.fetch_add(1, Ordering::Relaxed);
        let (view, hud, look, toast) = {
            let menu = lock(&self.menu);
            (menu.view(), menu.hud, menu.look(), menu.toast())
        };
        let pad = self.pad_used.load(Ordering::Relaxed);
        lock(&self.painter).paint(surface, view, &hud, look, toast.as_ref(), pad, Instant::now());
    }

    fn on_key(&self, vk: u8, down: bool, repeats: u16, _modifiers: u8) -> bool {
        let nav = match vk {
            VK_UP => Nav::Up,
            VK_DOWN => Nav::Down,
            VK_LEFT => Nav::Left,
            VK_RIGHT => Nav::Right,
            VK_RETURN => Nav::Enter,
            VK_BACK => Nav::Back,
            VK_PRIOR => Nav::PrevTab,
            VK_NEXT => Nav::NextTab,
            _ => return false,
        };
        let mut menu = lock(&self.menu);
        if !menu.open {
            return false;
        }
        if down {
            self.pad_used.store(false, Ordering::Relaxed);
            let once = matches!(nav, Nav::Enter | Nav::Back | Nav::PrevTab | Nav::NextTab);
            if repeats == 0 || !once {
                menu.nav(nav);
            }
        }
        true
    }

    fn on_gamepad(&self, slot: u32, connected: bool, pad: &mut Pad) -> u32 {
        let buttons = if connected { pad.buttons } else { 0 };
        if connected && !self.pad_seen.swap(true, Ordering::Relaxed) {
            self.host.log(LogLevel::Info, &format!("controle na entrada {slot}: {HOW}"));
        }
        let mut mask = {
            let mut menu = lock(&self.menu);
            let was = menu.open;
            let mask = lock(&self.pad).poll(slot as usize, buttons, Instant::now(), &mut menu);
            if menu.open && !was {
                self.pad_used.store(true, Ordering::Relaxed);
                self.host.log(LogLevel::Info, &format!("aberto pelo controle ({buttons:#x})"));
            }
            mask
        };
        if buttons & mask != 0 {
            self.pad_used.store(true, Ordering::Relaxed);
        }
        if connected {
            let moved = |v: f32| v.abs() > DEAD_ZONE;
            if moved(pad.left_x) || moved(pad.left_trigger) || moved(pad.right_trigger) {
                self.takeover.store(true, Ordering::Relaxed);
            }
            if self.fly.on() {
                let axis = |v: f32| if moved(v) { v } else { 0.0 };
                self.fly.steer(1, Motion {
                    forward: axis(pad.left_y),
                    right: axis(pad.left_x),
                    up: pad.right_trigger - pad.left_trigger,
                    fast: buttons & PAD_RIGHT_SHOULDER != 0,
                });
                // Voando, estes comandos são do voo: sem isso ele atiraria e andaria.
                (pad.left_x, pad.left_y, pad.left_trigger, pad.right_trigger) = (0.0, 0.0, 0.0, 0.0);
                mask |= PAD_RIGHT_SHOULDER;
            }
        }
        pad.buttons &= !mask;
        mask
    }

    fn shutdown(&self) {
        self.save_prefs();
        self.fly.set(false, 1.0);
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = lock(&self.worker).take() {
            let _ = worker.join();
        }
        if let Some(handle) = lock(&self.subscription).take() {
            self.host.events().unsubscribe(handle);
        }
    }
}

impl Maresia {
    /// Teclado do voo e do volante: W A S D, espaço, Ctrl e Shift.
    fn keys(&self) {
        let input = self.host.input();
        let down = |vk: u8| f32::from(u8::from(input.is_key_down(vk)));
        let (w, a, s, d) = (down(b'W'), down(b'A'), down(b'S'), down(b'D'));
        if w + a + s + d > 0.0 {
            self.takeover.store(true, Ordering::Relaxed);
        }
        if self.fly.on() {
            self.fly.steer(0, Motion {
                forward: w - s,
                right: d - a,
                up: down(0x20) - down(0x11),
                fast: down(0x10) > 0.0,
            });
        }
    }

    fn save_prefs(&self) {
        let now = lock(&self.menu).prefs();
        let mut saved = lock(&self.prefs);
        if *saved == now {
            return;
        }
        // Escreve ao lado e troca: nunca fica um arquivo pela metade.
        let part = self.prefs_file.with_extension("novo");
        if let Err(e) =
            std::fs::write(&part, &now).and_then(|()| std::fs::rename(&part, &self.prefs_file))
        {
            self.host.log(LogLevel::Warn, &format!("não guardei as opções: {e}"));
        }
        *saved = now;
    }
}

/// # Safety
/// `user` é o ponteiro do `Maresia` vivo registrado em `register`.
unsafe fn with(user: usize, f: impl FnOnce(&Maresia)) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user != 0 {
            f(unsafe { &*(user as *const Maresia) });
        }
    }));
}

unsafe extern "C" fn on_menu(user: usize, _: ActionId) {
    unsafe {
        with(user, |m| {
            let mut menu = lock(&m.menu);
            menu.open = !menu.open;
            m.pad_used.store(false, Ordering::Relaxed);
        });
    }
}

unsafe extern "C" fn on_boost(user: usize, _: ActionId) {
    unsafe { with(user, |m| lock(&m.menu).push(Command::Boost)) }
}

unsafe extern "C" fn on_hop(user: usize, _: ActionId) {
    unsafe { with(user, |m| lock(&m.menu).push(Command::CarJump)) }
}

unsafe extern "C" fn on_spawned(user: usize, _: Utf8, payload: Utf8) {
    unsafe {
        with(user, |m| {
            if let Some(text) = payload.text(1024) {
                lock(&m.spawned).push_back(text.to_owned());
            }
        });
    }
}

declare_mod!(Maresia);
