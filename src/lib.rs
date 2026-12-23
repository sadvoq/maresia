//! Maresia: menu de mods para GTA VI no PengVIn (mod nativo de Linux, ABI v1).
//!
//! `menu` guarda as páginas e o que está ligado, `draw` mostra, `engine` aplica no jogo.

pub mod animacoes;
mod bagunca;
mod cerco;
pub mod clima;
pub mod camera;
mod atalhos;
mod busca;
mod catalogo;
pub mod arma;
pub mod arsenal;
pub mod bancada;
pub mod cartoes;
mod character;
mod cena;
pub mod corpo;
pub mod cuidados;
mod criar;
pub mod data;
pub mod direcao;
pub mod draw;
mod encaixe;
pub mod engine;
pub mod estudio;
pub mod fly;
pub mod fotos;
pub mod game;
pub mod gente;
pub mod garagem;
mod give;
mod guards;
pub mod icones;
pub mod idioma;
mod idioma_personagem;
pub mod menu;
mod meu;
mod lugares;
mod mira;
pub mod natal;
mod movement;
pub mod objetos;
mod nascer;
pub mod oficina;
pub mod paint;
pub mod pecas;
mod portas;
pub mod pessoas;
pub mod pessoal;
mod presets_limpos;
pub mod rastreador;
pub mod poderes;
mod ponte;
pub mod placar;
pub mod story;
mod surface;
mod task;
pub mod teclas;
mod teclado;
mod teleport;
mod temas;
mod tempo;
pub mod tinta;
mod training;
pub mod versoes;
pub mod vitrine;
mod wallet;
pub mod cartao_fuga;
pub mod diretor;
pub mod fuga;
pub mod viaturas;
pub mod copias;
pub mod corrida;
pub mod duble;
pub mod gravador;
mod idioma_fantasma;
pub mod mostrador;
pub mod pistas;
pub mod reprise;
pub mod cenas;
mod ceu;
pub mod desafio_dia;
pub mod minhas_cenas;
mod perseguicao;

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use pengvin_mod::actions::{ActionId, KeyChord};
use pengvin_mod::input::{
    BLOCK_KEYBOARD, PAD_A, PAD_ALL_BUTTONS, PAD_B, PAD_X, PAD_Y, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP,
    PAD_LEFT_SHOULDER, PAD_LEFT_THUMB, PAD_RIGHT_SHOULDER, Pad, VK_F6, VK_F7, VK_F8, VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP, VK_BACK,
};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, Utf8, declare_mod};

use crate::direcao::Controls;
use crate::camera::{Lens, Sticks};
use crate::atalhos::{Press, RESCUE};
use crate::draw::Painter;
use crate::engine::Engine;
use crate::estudio::Studio;
use crate::fly::{Fly, Motion};
use crate::fotos::Shelf;
use crate::game::{Api, BUILD, Game};
use crate::idioma::Lang;
use crate::objetos::Hand;
use crate::menu::{Command, Hud, Menu, Nav, Toggle};
use crate::story::{Ask, Story};

const MENU_PAD: u32 =
    PAD_DPAD_UP | PAD_DPAD_DOWN | PAD_DPAD_LEFT | PAD_DPAD_RIGHT | PAD_A | PAD_B
        | PAD_LEFT_SHOULDER | PAD_RIGHT_SHOULDER | PAD_X | PAD_Y;
const HOW: &str = "RB + setinha direita, ou RB + View";
const REPEAT_FIRST: Duration = Duration::from_millis(400);
const REPEAT_NEXT: Duration = Duration::from_millis(90);
/// Depois de um tempo apertado, a lista corre.
const REPEAT_FAST: Duration = Duration::from_millis(45);
const FAST_AFTER: Duration = Duration::from_millis(1200);
/// Y curto marca favorito; segurado, cria um atalho.
const HOLD: Duration = Duration::from_millis(500);
const RESCUE_TIME: Duration = Duration::from_secs(2);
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
    fn internal(&self, offset: u64, args: &[u64]) -> Option<u64> {
        if !game::GUARDED.load(Ordering::Relaxed) {
            return None;
        }
        // SAFETY: os deslocamentos são da versão 1.0.2.1, conferida antes em `pecas.rs`.
        unsafe { self.0.memory().call_win64(self.0.title_base() + offset as usize, args).ok() }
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
    fn steady(&self, weapon: u32, spread: bool, recoil: bool) -> bool {
        mira::steady(self.0, weapon, spread, recoil)
    }
    fn part_homes(&self, part: u32, slot: u32) -> Vec<(game::Entity, i64)> {
        encaixe::homes(self.0, part, slot)
    }
    fn book_part(&self, inventory: u32, part: u32, slot: u32, owner: game::Entity) -> bool {
        encaixe::book(self.0, inventory, part, slot, owner)
    }
    fn log(&self, text: &str) {
        self.0.log(LogLevel::Info, text);
    }
    fn lookup(&self, offset: u64, args: &[u64]) -> u64 {
        // Falhou uma vez: nunca mais, ou falharia trinta vezes por segundo.
        static BROKEN: AtomicBool = AtomicBool::new(false);
        if !game::GUARDED.load(Ordering::Relaxed) || BROKEN.load(Ordering::Relaxed) {
            return 0;
        }
        // SAFETY: buscas da versão conferida em `direcao.rs`, que só leem.
        let got = unsafe { self.0.memory().call_win64(self.0.title_base() + offset as usize, args) };
        got.unwrap_or_else(|_| {
            BROKEN.store(true, Ordering::Relaxed);
            self.log("painel: a leitura de marcha e giro falhou e foi desligada");
            0
        })
    }
}

/// O controle visto pelo menu: o que está apertado e o que ainda não pode chegar ao jogo.
#[derive(Default)]
pub struct PadState {
    prev: [u32; 4],
    latched: [u32; 4],
    /// Botão, próxima repetição e quando foi apertado.
    repeat: Option<(u32, Instant, Instant)>,
    /// LB ou RB apertado sozinho com o menu aberto.
    tap: Option<(u32, usize, Instant)>,
    /// Y apertado e ainda sem resposta.
    hold: Option<(usize, Instant)>,
    /// RB + View segurado, e se já abriu.
    rescue: [Option<(Instant, bool)>; 4],
    /// O atalho que está sendo esperado, e o que cada controle já apertou desde que soltou tudo.
    wait: (u32, [Option<u32>; 4]),
}

impl PadState {
    /// Devolve os botões que o jogo não deve ver.
    pub fn poll(&mut self, slot: usize, buttons: u32, now: Instant, menu: &mut Menu) -> u32 {
        let Some(prev) = self.prev.get_mut(slot) else { return 0 };
        let pressed = buttons & !std::mem::replace(prev, buttons);
        self.latched[slot] &= buttons;
        menu.settle();
        if let Some(id) = menu.waiting() {
            if self.wait.0 != id {
                self.wait = (id, [None; 4]);
                (self.repeat, self.tap, self.hold) = (None, None, None);
            }
            // Só conta o que for apertado depois de soltar o botão que começou a espera.
            match &mut self.wait.1[slot] {
                None if buttons == 0 => self.wait.1[slot] = Some(0),
                None => {}
                Some(all) if buttons == 0 && *all != 0 => {
                    let all = std::mem::take(all);
                    menu.got(Press::Pad(all));
                }
                Some(all) => {
                    *all |= buttons;
                    if buttons != 0 {
                        menu.holding(*all);
                    }
                }
            }
            self.latched[slot] |= buttons;
            return PAD_ALL_BUTTONS;
        }
        // Completou agora: vale em qualquer ordem, e uma vez só até soltar.
        let done = |c: &&u32| buttons & **c == **c && pressed & **c != 0;
        if let Some(chord) = menu.open_chords().iter().find(done).copied() {
            menu.open = !menu.open;
            (self.repeat, self.tap, self.hold) = (None, None, None);
            self.latched[slot] |= buttons & (MENU_PAD | chord);
            // O mesmo aperto não pode contar de novo como resgate.
            self.rescue[slot] = Some((now, true));
            return self.latched[slot];
        }
        if buttons & RESCUE != RESCUE {
            self.rescue[slot] = None;
        } else {
            let (since, used) = self.rescue[slot].get_or_insert((now, false));
            if !*used && now.saturating_duration_since(*since) >= RESCUE_TIME {
                *used = true;
                menu.open = true;
                self.latched[slot] |= buttons & (MENU_PAD | RESCUE);
                return self.latched[slot];
            }
        }
        if !menu.open {
            (self.repeat, self.tap, self.hold) = (None, None, None);
            if pressed != 0 {
                self.latched[slot] |= menu.pad_shortcut(buttons, pressed);
            }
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
                    .then_some((bit | (slot as u32) << 30, now + REPEAT_FIRST, now));
            }
        }
        if let Some((key, at, since)) = self.repeat
            && key >> 30 == slot as u32
        {
            let bit = key & 0x3FFF_FFFF;
            if buttons & bit == 0 {
                self.repeat = None;
            } else if now >= at {
                let time = now.saturating_duration_since(since);
                let next = if time >= FAST_AFTER { REPEAT_FAST } else { REPEAT_NEXT };
                self.repeat = Some((key, now + next, since));
                if let Some(&(_, nav)) = KEYS.iter().find(|k| k.0 == bit) {
                    menu.held(nav, time);
                }
            }
        }
        // Onde o jogo também receberia X e Y, o menu não os usa.
        let pressed_xy = if pessoal::xy() { pressed } else { 0 };
        if pressed_xy & PAD_X != 0 {
            menu.extra();
        }
        if pressed_xy & PAD_Y != 0 {
            self.hold = Some((slot, now));
        } else if let Some((_, since)) = self.hold.filter(|h| h.0 == slot) {
            let long = now.saturating_duration_since(since) >= HOLD;
            if long {
                menu.bind_here();
            } else if buttons & PAD_Y == 0 {
                menu.favorite();
            }
            if long || buttons & PAD_Y == 0 {
                self.hold = None;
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
    lens: Arc<Lens>,
    hand: Arc<Hand>,
    grip: Arc<poderes::Grip>,
    /// RB estava apertado, por entrada.
    rb: AtomicU32,
    presents: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    pad_seen: AtomicBool,
    takeover: AtomicBool,
    /// LB apertado, um bit por controle: no carro ele mira.
    lb: AtomicU32,
    walked: AtomicBool,
    /// Acelerador, freio, volante e buzina de cada controle, em bits de `f32`.
    wheel: [[AtomicU32; 4]; 4],
    greeted: AtomicBool,
    prefs_file: PathBuf,
    /// O que está no disco agora.
    prefs: Mutex<String>,
    /// Favoritos, recentes, atalhos e perfis.
    personal_file: PathBuf,
    /// A cena da batida, para os comandos fecharem.
    stage: Arc<reprise::Stage>,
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
    const HAS_MOUSE_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let version = env!("CARGO_PKG_VERSION");
        host.log(LogLevel::Info, &format!("Maresia {version}: F6 abre o menu; no controle, {HOW}"));
        let dir = Path::new(host.data_dir());
        let prefs_file = dir.join("opcoes.txt");
        let mut menu = Menu::default();
        if let Some(text) = data::read_text(&prefs_file) {
            menu.load_prefs(&text);
        } else {
            menu.first_language(Lang::of_system(|name| std::env::var(name).ok()));
        }
        let personal_file = dir.join("meu_menu.txt");
        if let Some(text) = data::read_text(&personal_file) {
            menu.load_personal(&text);
        }
        menu.christmas(natal::today(SystemTime::now()), false);
        // Monta a lista da busca agora: depois, seria no meio do jogo.
        catalogo::all();
        let prefs = Mutex::new(menu.prefs());
        let fly = Arc::new(Fly::default());
        let folders = [dir.join("fotos"), Path::new(host.mod_dir()).join("fotos")];
        let shelf = Arc::new(Shelf::new(host.title_dir()));
        let mut engine = Engine::new(dir.join("lugar.txt"), Arc::clone(&fly));
        engine.studio = Studio::new(folders[0].clone(), folders[1].clone(), Arc::clone(&shelf));
        engine.scores.open(dir.join("recordes.txt"));
        engine.getaway.open(dir.join("fuga.txt"));
        let lens = Arc::clone(&engine.camera.lens);
        let hand = Arc::clone(&engine.objects.hand);
        engine.garage = garagem::Garage::open(dir.join("garagem.txt"));
        engine.arsenal = arsenal::Arsenal::load(dir.join("conjuntos.txt"));
        engine.moments = minhas_cenas::Moments::open(dir.join("cenas.txt"));
        engine.daily.open(dir.join("desafio.txt"));
        engine.day = natal::day(SystemTime::now());
        let grip = Arc::clone(&engine.tele);
        engine.race.tracks = pistas::Tracks::open(dir.join("pistas.bin"));
        let stage = Arc::clone(&engine.replay.stage);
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
            lens,
            hand,
            grip,
            rb: AtomicU32::new(0),
            presents: Arc::default(),
            stop: Arc::default(),
            worker: Mutex::default(),
            pad_seen: AtomicBool::new(false),
            takeover: AtomicBool::new(false),
            lb: AtomicU32::new(0),
            walked: AtomicBool::new(false),
            wheel: Default::default(),
            greeted: AtomicBool::new(false),
            prefs_file,
            prefs,
            personal_file,
            stage,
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
            engine.senses.open = menu.open;
            if menu.open && engine.studio.on() {
                engine.studio.stop();
            }
            taken
        };
        if frame.is_multiple_of(120) {
            engine.day = natal::day(SystemTime::now());
        }
        self.keys();
        engine.controls = self.controls();
        engine.director.aim = self.aiming();
        engine.takeover |= self.takeover.swap(false, Ordering::Relaxed);
        engine.walked |= self.walked.swap(false, Ordering::Relaxed);
        let live = Live(self.host, &self.story);
        notes.extend(engine.tick(
            &Game(&live), frame, dt as f32, player_ready, toggles, choices, commands,
        ));
        let (hud, records) = (engine.hud, engine.scores.best());
        let close = engine.camera.take_close();
        engine.display(&mut lock(&self.menu));
        drop(engine);
        if close {
            lock(&self.menu).toggles[Toggle::FreeCam as usize] = false;
        }
        if player_ready {
            notes.extend(lock(&self.story).tick(self.host));
            if !self.greeted.swap(true, Ordering::Relaxed) {
                self.greet();
            }
        }
        {
            let mut menu = lock(&self.menu);
            (menu.hud, menu.records) = (hud, records);
        }
        if frame.is_multiple_of(120) {
            let ready = self.greeted.load(Ordering::Relaxed);
            lock(&self.menu).christmas(natal::today(SystemTime::now()), ready);
            self.save_prefs();
        }
        for text in notes {
            let mut menu = lock(&self.menu);
            if !menu.open {
                menu.notify(text.clone(), 3.2);
            }
            menu.say(text);
        }
    }

    fn overlay(&self, surface: &Overlay) {
        self.presents.fetch_add(1, Ordering::Relaxed);
        let (view, hud, look, loose) = {
            let menu = lock(&self.menu);
            let hud = if self.lens.clean() { Hud::default() } else { menu.hud };
            (menu.view(), hud, menu.look(), draw::Loose::of(&menu))
        };
        let pad = self.pad_used.load(Ordering::Relaxed);
        lock(&self.painter).paint(surface, view, &hud, look, loose, pad, Instant::now());
    }

    fn on_key(&self, vk: u8, down: bool, repeats: u16, _modifiers: u8) -> bool {
        let mut menu = lock(&self.menu);
        if !menu.open && self.stage.on() && matches!(vk, VK_RETURN | VK_BACK) {
            if !down {
                teclas::press(&mut menu, vk, down, repeats);
            } else if repeats == 0 {
                self.stage.stop();
            }
            return true;
        }
        if !menu.open && self.lens.on() && matches!(vk, VK_RETURN | VK_BACK) {
            // A tecla que fechou o menu ainda pode estar apertada.
            if !down {
                teclas::press(&mut menu, vk, down, repeats);
            } else if repeats == 0 && vk == VK_RETURN {
                menu.push(Command::CamMark);
            } else if repeats == 0 {
                menu.toggles[Toggle::FreeCam as usize] = false;
            }
            return true;
        }
        const HAND: [(u8, u32); 6] = [
            (VK_LEFT, PAD_DPAD_LEFT), (VK_RIGHT, PAD_DPAD_RIGHT), (VK_UP, PAD_DPAD_UP),
            (VK_DOWN, PAD_DPAD_DOWN), (VK_RETURN, PAD_A), (VK_BACK, PAD_B),
        ];
        if !menu.open && self.hand.on() && let Some((_, bit)) = HAND.iter().find(|h| h.0 == vk) {
            if !down {
                teclas::press(&mut menu, vk, down, repeats);
            }
            if !down || repeats == 0 {
                self.hand.key(*bit, down);
            }
            return true;
        }
        let mine = teclas::press(&mut menu, vk, down, repeats);
        if mine && down {
            menu.buzz = None;
            self.pad_used.store(false, Ordering::Relaxed);
        }
        mine
    }

    fn on_mouse(&self, _buttons: u8, dx: i32, dy: i32, _wheel: i32) -> bool {
        let ours = self.lens.on();
        if ours && !lock(&self.menu).open {
            self.lens.mouse(dx, dy);
        }
        ours || self.stage.on()
    }

    fn on_gamepad(&self, slot: u32, connected: bool, pad: &mut Pad) -> u32 {
        let buttons = if connected { pad.buttons } else { 0 };
        if connected && !self.pad_seen.swap(true, Ordering::Relaxed) {
            self.host.log(LogLevel::Info, &format!("controle na entrada {slot}: {HOW}"));
        }
        let (mut mask, shake) = {
            let mut menu = lock(&self.menu);
            let was = menu.open;
            let mask = lock(&self.pad).poll(slot as usize, buttons, Instant::now(), &mut menu);
            if menu.open && !was {
                self.pad_used.store(true, Ordering::Relaxed);
                self.host.log(LogLevel::Info, &format!("aberto pelo controle ({buttons:#x})"));
            }
            (mask, menu.shake())
        };
        if let Some((low, high, ms)) = shake {
            let more = &self.host.raw().input_more;
            // SAFETY: a tabela é do PengVIn e vale enquanto o mod existir; sem a função, responde `false`.
            unsafe { (more.rumble)(more.ctx, slot, low, high, ms) };
        }
        if buttons & mask != 0 {
            self.pad_used.store(true, Ordering::Relaxed);
        }
        if connected && buttons & PAD_LEFT_SHOULDER != 0 {
            self.lb.fetch_or(1 << (slot & 3), Ordering::Relaxed);
        } else {
            self.lb.fetch_and(!(1 << (slot & 3)), Ordering::Relaxed);
        }
        if let Some(cells) = self.wheel.get(slot as usize) {
            let horn = f32::from(u8::from(buttons & PAD_LEFT_THUMB != 0));
            let now = if connected { [pad.right_trigger, pad.left_trigger, pad.left_x, horn] } else { [0.0; 4] };
            cells.iter().zip(now).for_each(|(c, v)| c.store(v.to_bits(), Ordering::Relaxed));
        }
        if connected {
            if self.lens.on() {
                self.fly.steer(1, Motion::default());
                mask |= self.lens.pad(&mut lock(&self.menu), pad, buttons & !mask);
            } else if self.stage.on() {
                let open = lock(&self.menu).open;
                mask |= self.stage.pad(open, pad, buttons & !mask);
            } else {
                mask |= self.stage.leftover(buttons);
                mask |= self.lens.leftover(buttons);
                let free = !lock(&self.menu).open && mask & buttons == 0;
                mask |= self.hand.press(1, if free { buttons } else { 0 });
            }
            let moved = |v: f32| v.abs() > DEAD_ZONE;
            if moved(pad.left_x) || moved(pad.left_y) {
                self.walked.store(true, Ordering::Relaxed);
            }
            if moved(pad.left_x) || moved(pad.left_trigger) || moved(pad.right_trigger) {
                self.takeover.store(true, Ordering::Relaxed);
            }
            let (bit, rb) = (1 << (slot & 3), buttons & PAD_RIGHT_SHOULDER != 0);
            let before = if rb { self.rb.fetch_or(bit, Ordering::Relaxed) } else { self.rb.fetch_and(!bit, Ordering::Relaxed) };
            // Com o menu aberto RB já está na máscara: lá ele troca de categoria.
            let free = mask & PAD_RIGHT_SHOULDER == 0 && !self.fly.on() && !self.lens.on() && !self.hand.on();
            if self.grip.pad(free && pad.left_trigger > 0.4, rb, before & bit != 0) {
                mask |= PAD_RIGHT_SHOULDER;
            }
            if self.fly.on() && !self.lens.on() {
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
        mira::steady(self.host, 0, false, false);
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
        if self.lens.on() {
            input.block_title(BLOCK_KEYBOARD);
            self.fly.steer(0, Motion::default());
            // As setas são do menu quando ele está aberto.
            let arrow = |vk: u8| if lock(&self.menu).open { 0.0 } else { down(vk) };
            self.lens.steer(0, Sticks {
                forward: w - s,
                right: d - a,
                up: down(0x20) - down(0x11),
                turn: arrow(VK_RIGHT) - arrow(VK_LEFT),
                tilt: arrow(VK_UP) - arrow(VK_DOWN),
                zoom: down(b'Z') - down(b'X'),
                roll: down(b'E') - down(b'Q'),
                pace: down(0x10) - down(0x12),
            });
            return;
        }
        if self.stage.on() {
            input.block_title(BLOCK_KEYBOARD);
            return;
        }
        if w + a + s + d > 0.0 {
            self.walked.store(true, Ordering::Relaxed);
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

    /// O volante deste quadro: o controle que estiver mais apertado, somado ao teclado.
    fn controls(&self) -> Controls {
        let input = self.host.input();
        let down = |vk: u8| f32::from(u8::from(input.is_key_down(vk)));
        let pad = |i: usize| {
            let all = self.wheel.iter().map(|w| f32::from_bits(w[i].load(Ordering::Relaxed)));
            all.fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a })
        };
        let past = |v: f32| if v.abs() > DEAD_ZONE { v } else { 0.0 };
        Controls {
            gas: past(pad(0)).max(down(b'W')),
            brake: past(pad(1)).max(down(b'S')),
            steer: (past(pad(2)) + down(b'D') - down(b'A')).clamp(-1.0, 1.0),
            horn: pad(3) + down(b'E') > 0.0,
        }
    }

    /// Mirando: LB, que é a mira do carro no controle, ou o botão direito do mouse.
    fn aiming(&self) -> bool {
        let more = &self.host.raw().input_more;
        // SAFETY: a tabela é do PengVIn e vale enquanto o mod existir; sem a função, responde zero.
        let mouse = unsafe { (more.mouse_buttons)(more.ctx) };
        self.lb.load(Ordering::Relaxed) != 0 || mouse & pengvin_mod::input::MOUSE_RIGHT != 0
    }

    /// Versão nova ganha o cartão de boas-vindas, uma vez; nas outras, só o aviso de sempre.
    fn greet(&self) {
        let file = self.prefs_file.with_file_name("versao.txt");
        let version = env!("CARGO_PKG_VERSION");
        if data::read_text(&file).is_some_and(|v| v.trim() == version) {
            lock(&self.menu).say_ready();
            return;
        }
        lock(&self.menu).greet();
        if let Err(e) = std::fs::write(&file, version) {
            self.host.log(LogLevel::Warn, &format!("não guardei a versão: {e}"));
        }
    }

    fn save_prefs(&self) {
        let (now, personal) = {
            let mut menu = lock(&self.menu);
            (menu.prefs(), menu.personal())
        };
        if let Some(text) = personal {
            self.write(&self.personal_file, &text);
        }
        let mut saved = lock(&self.prefs);
        if *saved == now {
            return;
        }
        self.write(&self.prefs_file, &now);
        *saved = now;
    }

    /// Escreve ao lado e troca: nunca fica um arquivo pela metade.
    fn write(&self, file: &Path, text: &str) {
        let part = file.with_extension("novo");
        if let Err(e) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file)) {
            self.host.log(LogLevel::Warn, &format!("não guardei as opções: {e}"));
        }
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
