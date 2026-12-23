//! Quanto o mod pesa: tempo, memória pedida e chamadas ao jogo por quadro. As medições ficam de fora do teste comum:
//! `cargo test --release --test leve -- --ignored --nocapture --test-threads=1`
//! O jogo aqui é de mentira e responde na hora: o tempo é só o do Maresia.

mod falso;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use falso::{CAR, ME, NEAR, v};
use maresia::PadState;
use maresia::draw::{Loose, Painter};
use maresia::engine::Engine;
use maresia::fly::Fly;
use maresia::game::{Api, BUILD, Game, id};
use maresia::menu::*;
use pengvin_mod::overlay::{MeshVertex, Overlay, Utf8};

struct Counter;

thread_local! {
    static ASKED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(n: usize) {
    PEAK.fetch_max(LIVE.fetch_add(n, Relaxed) + n, Relaxed);
    let _ = ASKED.try_with(|a| a.set((a.get().0 + 1, a.get().1 + n)));
}

// SAFETY: só conta e passa adiante.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        grew(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        grew(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        LIVE.fetch_sub(l.size(), Relaxed);
        grew(n);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static COUNTER: Counter = Counter;

/// Vizinhos de cada tipo na lista do jogo.
const CROWD: u64 = 24;

/// Um jogo que responde sem pedir memória. As respostas são as do `falso`, com uma rua cheia.
struct Quiet {
    in_car: bool,
    count: Cell<usize>,
    by: RefCell<HashMap<u64, usize>>,
    /// Conta por função; pede memória, então só fora da medição.
    detail: Cell<bool>,
}

impl Api for Quiet {
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        self.count.set(self.count.get() + 1);
        if self.detail.get() {
            *self.by.borrow_mut().entry(hash).or_default() += 1;
        }
        let yes = |b: bool| [u64::from(b), 0];
        let put = |i: usize, w: [u64; 2]| unsafe { (args[i] as *mut [u64; 2]).write(w) };
        let one = |f: f32| [u64::from(f.to_bits()), 0];
        let crowd = args.first().is_some_and(|a| *a >= 0x1000 && *a < 0x3000);
        Some(match hash {
            id::PLAYER_PED => ME,
            id::VEHICLE if args[0] == ME[0] && self.in_car => CAR,
            id::COORDS if crowd => v([10.0 + (args[0] % 32) as f32 * 2.0, 28.0, 5.0]),
            id::COORDS => v([10.0, 20.0, 5.0]),
            id::EXISTS | id::WAYPOINT_ACTIVE | id::COLLISION_LOADED | id::MODEL_LOADED | id::FOCUS_ON => yes(true),
            id::IS_PED => yes(args[0] == ME[0] || (0x1000..0x2000).contains(&args[0])),
            id::IS_VEHICLE => yes(args[0] == CAR[0] || (0x2000..0x3000).contains(&args[0])),
            id::NEARBY_PEDS => { put(2, [0x10_0000, 0]); [0, 0] }
            id::NEARBY_CARS => { put(2, [0x20_0000, 0]); [0, 0] }
            id::HEALTH => [150, 0],
            id::MAX_HEALTH => [200, 0],
            id::LAST_VEHICLE => NEAR,
            id::SPEED => one(31.0),
            id::VITAL_MAX => one(100.0),
            id::HOURS => [14, 0],
            id::MINUTES => [5, 0],
            id::ON_FOOT => yes(!self.in_car),
            id::CAM_COORD => v([10.0, 10.0, 5.4]),
            id::CARRYING => yes(true),
            id::AMMO_TYPE => [0xABCD, 0],
            id::MAX_AMMO => { put(2, [250, 0]); yes(true) }
            id::WEAPON_IN_HAND => { put(2, [0x6370_1876, 0]); yes(true) }
            id::GROUND_Z => { put(2, one(5.0)); yes(true) }
            id::MODEL_SIZE => { put(1, v([-1.0, -2.4, -0.7])); put(2, v([1.0, 2.3, 0.8])); [0, 0] }
            _ => [0, 0],
        })
    }
    fn read(&self, addr: u64, out: &mut [u8]) -> bool {
        // Duas listas: gente em 0x100000 e carros em 0x200000.
        let (list, first) = if addr >= 0x20_0000 { (0x20_0000, 0x2000) } else { (0x10_0000, 0x1000) };
        if !(list..list + 0x1000).contains(&addr) {
            return false;
        }
        match addr - list {
            0x10 if out.len() == 8 => out.copy_from_slice(&CROWD.to_le_bytes()),
            0x28 => {
                for (i, c) in out.chunks_exact_mut(16).enumerate() {
                    c[..8].copy_from_slice(&(first + i as u64).to_le_bytes());
                    c[8..].copy_from_slice(&1u64.to_le_bytes());
                }
            }
            _ => return false,
        }
        true
    }
    fn build(&self) -> u32 { BUILD }
    fn script_thread(&self) -> u64 { 0 }
    fn tls_block(&self) -> u64 { 0 }
    fn call_internal(&self, _: u64, _: &[u64]) -> bool { false }
    fn spawn_vehicle(&self, _: &str) -> bool { false }
    fn image_base(&self) -> u64 { 0x1_0000_0000 }
    fn wallet(&self, _: i64) -> Result<(i64, i64), &'static str> { Err("cheia") }
    fn bank(&self, _: i64) -> Result<i64, &'static str> { Err("") }
    fn story(&self, _: maresia::story::Ask) -> String { String::new() }
    fn run_speed(&self, _: f32) -> bool { true }
    fn camera(&self) -> Option<u32> { Some(9) }
    fn ask_frame(&self, _: u32, _: f32) {}
    fn take_frame(&self, _: u32) -> Option<maresia::estudio::Frame> { None }
    fn log(&self, _: &str) {}
}

/// Uma tela que não pinta nada: só conta o que chega.
#[derive(Default)]
struct Screen {
    points: usize,
    calls: usize,
    sent: usize,
    canvases: HashMap<u32, usize>,
    next: u32,
}

mod tela {
    use super::*;
    fn me(ctx: usize) -> &'static mut Screen {
        unsafe { &mut *(ctx as *mut Screen) }
    }
    pub unsafe extern "C" fn shape(_: usize, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    pub unsafe extern "C" fn shape10(_: usize, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    pub unsafe extern "C" fn text(_: usize, _: f32, _: f32, _: Utf8, _: f32, _: f32, _: f32, _: f32, _: f32, _: i32) {}
    pub unsafe extern "C" fn measure(_: usize, _: Utf8, _: f32, _: *mut f32, _: *mut f32) {}
    pub unsafe extern "C" fn image(_: usize, _: Utf8, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) -> i32 { 0 }
    pub unsafe extern "C" fn clip(c: usize, _: f32, _: f32, _: f32, _: f32) { me(c).calls += 1 }
    pub unsafe extern "C" fn unclip(c: usize) { me(c).calls += 1 }
    pub unsafe extern "C" fn create(c: usize, w: u32, h: u32) -> u32 {
        let s = me(c);
        s.next += 1;
        s.canvases.insert(s.next, (w * h * 4) as usize);
        s.next
    }
    pub unsafe extern "C" fn update(c: usize, _: u32, _: *const u8, n: usize, _: u32) -> i32 { me(c).sent += n; 1 }
    pub unsafe extern "C" fn draw(c: usize, _: u32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) -> i32 { me(c).calls += 1; 1 }
    pub unsafe extern "C" fn destroy(c: usize, id: u32) { me(c).canvases.remove(&id); }
    pub unsafe extern "C" fn release(_: usize, _: Utf8) -> i32 { 0 }
    pub unsafe extern "C" fn load(_: usize, _: u64, _: *const u8, _: usize, _: *mut u32, _: *mut u32) -> i32 { 0 }
    pub unsafe extern "C" fn drawmem(_: usize, _: u64, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: i32) -> i32 { 0 }
    pub unsafe extern "C" fn relmem(_: usize, _: u64) -> i32 { 0 }
    pub unsafe extern "C" fn part(c: usize, _: u32, _: u32, _: u32, _: u32, _: u32, _: *const u8, n: usize, _: u32) -> i32 { me(c).sent += n; 1 }
    pub unsafe extern "C" fn circle(_: usize, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    pub unsafe extern "C" fn grad(_: usize, _: f32, _: f32, _: f32, _: f32, _: *const [f32; 4]) {}
    pub unsafe extern "C" fn mesh(c: usize, _: u32, _: *const MeshVertex, n: usize, _: *const u32, _: usize) {
        let s = me(c);
        (s.points, s.calls) = (s.points + n, s.calls + 1);
    }
}

fn overlay(s: &mut Screen, (w, h): (u32, u32)) -> Overlay {
    Overlay {
        size: size_of::<Overlay>() as u32, ctx: std::ptr::from_mut(s) as usize, width: w as f32, height: h as f32,
        rect: tela::shape, outline: tela::shape10, line: tela::shape, text: tela::text, measure: tela::measure,
        image: tela::image, push_clip: tela::clip, pop_clip: tela::unclip, canvas_create: tela::create,
        canvas_update: tela::update, canvas_draw: tela::draw, canvas_destroy: tela::destroy, image_add: tela::image,
        image_release: tela::release, image_load_memory: tela::load, image_draw_memory: tela::drawmem,
        image_release_memory: tela::relmem, canvas_update_rect: tela::part, canvas_draw_add: tela::draw,
        circle: tela::circle, triangle: tela::shape10, rect_gradient: tela::grad, draw_mesh: tela::mesh,
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn rss() -> f64 {
    let all = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = all.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|l| l.trim().split(' ').next()?.parse::<f64>().ok());
    kb.unwrap_or(0.0) / 1024.0
}

fn mb(n: usize) -> f64 {
    n as f64 / 1048576.0
}

const FRAMES: u32 = 600;

fn motor(name: &str, in_car: bool, setup: impl Fn(&mut Menu)) {
    let api = Quiet { in_car, count: Cell::new(0), by: RefCell::default(), detail: Cell::new(false) };
    let mut engine = Engine::new(std::env::temp_dir().join(format!("maresia-leve-{}", std::process::id())), Arc::new(Fly::default()));
    let mut menu = Menu::default();
    setup(&mut menu);
    let mut frame = 0;
    let mut go = |n: u32| {
        for _ in 0..n {
            frame += 1;
            let (t, c, q) = maresia::engine::take(&mut menu);
            engine.senses.open = menu.open;
            std::hint::black_box(engine.tick(&Game(&api), frame, 0.016, true, t, c, q));
            engine.display(&mut menu);
        }
    };
    go(400);
    // Várias rodadas, e fica a do meio: a máquina está ocupada com outras coisas.
    let mut times = Vec::new();
    for _ in 0..15 {
        let t = Instant::now();
        go(FRAMES);
        times.push(t.elapsed().as_secs_f64() * 1e6 / f64::from(FRAMES));
    }
    api.count.set(0);
    let before = ASKED.get();
    go(FRAMES);
    let after = ASKED.get();
    let per = |n: usize| n as f64 / f64::from(FRAMES);
    let best = times.iter().copied().fold(f64::MAX, f64::min);
    println!("motor {name:<14} {:7.2} us (min {best:.2})  {:6.1} chamadas  {:6.1} pedidos  {:7.0} B",
        median(times), per(api.count.get()), per(after.0 - before.0), per(after.1 - before.1));
    if std::env::var_os("MARESIA_DETALHE").is_some() {
        api.detail.set(true);
        go(FRAMES);
        let mut all: Vec<_> = api.by.borrow().iter().map(|(h, n)| (*n, *h)).collect();
        all.sort_by(|a, b| b.cmp(a));
        all.iter().take(14).for_each(|(n, h)| println!("      {:6.2}  {h:#018x}", per(*n)));
    }
}

fn nearly_all(m: &mut Menu) {
    m.toggles = [true; TOGGLES];
    // Voo, câmera livre e os que se excluem ficam de fora; os outros valem juntos.
    for t in [Toggle::Fly, Toggle::FreeCam, Toggle::CamAim, Toggle::CamHand, Toggle::CamClean] {
        m.toggles[t as usize] = false;
    }
    m.choices = [1; CHOICES];
    for c in [Choice::Theme, Choice::Side, Choice::Size, Choice::Language, Choice::Motion] {
        m.choices[c as usize] = 0;
    }
}

fn everyday(m: &mut Menu) {
    for t in [Toggle::God, Toggle::NeverWanted, Toggle::InfAmmo, Toggle::CarGod, Toggle::Fuel, Toggle::Stamina, Toggle::ShowSpeed] {
        m.toggles[t as usize] = true;
    }
}

#[test]
#[ignore = "medição"]
fn quanto_pesa_o_motor() {
    motor("desligado", false, |_| {});
    motor("menu aberto", false, |m| m.open = true);
    motor("desligado carro", true, |_| {});
    motor("uso comum", true, everyday);
    motor("quase tudo", true, nearly_all);
}

#[test]
#[ignore = "medição"]
fn quanto_pesa_o_controle() {
    let (mut pad, mut menu, now) = (PadState::default(), Menu::default(), Instant::now());
    pad.poll(0, 0, now, &mut menu);
    let before = ASKED.get();
    let t = Instant::now();
    (0..10_000).for_each(|_| { std::hint::black_box(pad.poll(0, 0, now, &mut menu)); });
    println!("controle parado   {:.3} us  {} pedidos", t.elapsed().as_secs_f64() * 1e2, (ASKED.get().0 - before.0) / 10_000);
}

struct Film {
    painter: Painter,
    screen: Screen,
    size: (u32, u32),
    now: Instant,
}

impl Film {
    fn new(size: (u32, u32)) -> Self {
        Self { painter: Painter::default(), screen: Screen::default(), size, now: Instant::now() }
    }
    /// Um quadro como em `Maresia::overlay`.
    fn show(&mut self, menu: &Menu, ms: u64) {
        self.now += Duration::from_millis(ms);
        let o = overlay(&mut self.screen, self.size);
        self.painter.paint(&o, menu.view(), &menu.hud, menu.look(), Loose::of(menu), true, self.now);
    }
    /// Espera a cena que outra thread pinta.
    fn settle(&mut self, menu: &Menu) {
        for _ in 0..1000 {
            self.show(menu, 16);
            if !self.painter.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (0..90).for_each(|_| self.show(menu, 16));
    }
}

fn desenho(name: &str, size: (u32, u32), setup: impl Fn(&mut Menu)) {
    let mut menu = Menu::default();
    setup(&mut menu);
    let mut film = Film::new(size);
    // O brilho da última escolha usa o relógio de verdade.
    std::thread::sleep(Duration::from_millis(300));
    film.settle(&menu);
    let (mut all, mut new) = (Vec::new(), Vec::new());
    for _ in 0..12 {
        // Mexer acorda a cena, que dorme depois de 25 s.
        if menu.open {
            menu.nav(Nav::Down);
            (0..60).for_each(|_| film.show(&menu, 16));
        }
        let t = Instant::now();
        (0..300).for_each(|_| film.show(&menu, 16));
        all.push(t.elapsed().as_secs_f64() * 1e6 / 300.0);
        // Todo quadro diferente: 42 ms é um passo da cena.
        let t = Instant::now();
        (0..100).for_each(|_| film.show(&menu, 42));
        new.push(t.elapsed().as_secs_f64() * 1e6 / 100.0);
    }
    if menu.open {
        menu.nav(Nav::Down);
        (0..60).for_each(|_| film.show(&menu, 16));
    }
    (film.screen.points, film.screen.calls, film.screen.sent) = (0, 0, 0);
    let before = ASKED.get();
    (0..300).for_each(|_| film.show(&menu, 16));
    let after = ASKED.get();
    println!("desenho {name:<13} {:>4}p {:7.2} us (repintando {:7.2})  {:6.1} pedidos  {:7.0} B  {:6} pontos  {:4} peças  {} B enviados",
        size.1, median(all), median(new), (after.0 - before.0) as f64 / 300.0, (after.1 - before.1) as f64 / 300.0,
        film.screen.points / 300, film.screen.calls / 300, film.screen.sent);
}

/// O quadro que prepara as letras e os ícones: o mais caro de todos.
#[test]
#[ignore = "medição"]
fn quanto_pesa_o_primeiro_quadro() {
    for size in [(1920, 1080), (3840, 2160)] {
        let times = (0..15).map(|_| {
            let mut film = Film::new(size);
            let t = Instant::now();
            film.show(&Menu::default(), 16);
            t.elapsed().as_secs_f64() * 1e3
        });
        println!("primeiro quadro {}p: {:.2} ms", size.1, median(times.collect()));
    }
}

#[test]
#[ignore = "medição"]
fn quanto_pesa_o_desenho() {
    let open = |m: &mut Menu| {
        m.open = true;
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        m.nav(Nav::Enter);
    };
    for size in [(1920, 1080), (3840, 2160)] {
        desenho("fechado", size, |_| {});
        desenho("velocímetro", size, |m| m.hud.speed = Some(31.0));
        desenho("aberto", size, open);
        desenho("raiz", size, |m| m.open = true);
        desenho("natal", size, |m| { open(m); m.choices[Choice::Theme as usize] = 9; });
        desenho("chuva+polícia", size, |m| { open(m); (m.hud.rain, m.hud.chase) = (1.0, true); });
    }
}

/// Entra em toda página que se abre pelo menu.
fn visit(film: &mut Film, menu: &mut Menu, pages: &mut usize, deep: usize) {
    *pages += 1;
    (0..6).for_each(|_| film.show(menu, 120));
    let Some(total) = menu.view().map(|v| v.total) else { return };
    for i in 0..total {
        let Some(v) = menu.view() else { return };
        let title = v.title.clone();
        if v.selected == i && matches!(v.rows[v.selected - v.top].value, Value::Link(_)) && deep < 6 {
            menu.nav(Nav::Enter);
            if menu.view().is_some_and(|v| v.title != title) {
                visit(film, menu, pages, deep + 1);
                menu.nav(Nav::Back);
            }
            menu.open = true;
        }
        menu.nav(Nav::Down);
        film.show(menu, 120);
    }
}

/// Com o jogo de verdade: `MARESIA_JOGO=<pasta do jogo>`, só leitura.
#[test]
#[ignore = "medição"]
fn quanta_memoria_das_fotos() {
    let Ok(game) = std::env::var("MARESIA_JOGO") else { return };
    let from = LIVE.load(Relaxed);
    let shelf = maresia::fotos::Shelf::new(game);
    let some = &pengvin_mod::vehicles::VEHICLES[0];
    let t = Instant::now();
    let photo = shelf.picture(some).map(|p| p.2.len());
    let first = t.elapsed();
    let t = Instant::now();
    shelf.picture(some);
    println!("fotos: {:.2} MB guardados depois de abrir ({} B a foto); 1a em {first:?}, as outras em {:?}", mb(LIVE.load(Relaxed) - from), photo.unwrap_or(0), t.elapsed());
    shelf.rest();
    println!("fotos: {:.2} MB depois de soltar", mb(LIVE.load(Relaxed) - from));
    assert_eq!(shelf.picture(some).map(|p| p.2.len()), photo);
}

#[test]
#[ignore = "medição"]
fn quanta_memoria() {
    for size in [(1920, 1080), (3840, 2160)] {
        let (from, start) = (LIVE.load(Relaxed), rss());
        PEAK.store(from, Relaxed);
        let say = |what: &str, film: &Film| {
            let held: usize = film.screen.canvases.values().sum();
            println!("memória {:>4}p {what:<22} {:6.2} MB nossos (pico {:6.2})  {:6.2} MB em texturas  RSS {:6.1} (+{:.1}) MB",
                size.1, mb(LIVE.load(Relaxed).saturating_sub(from)), mb(PEAK.load(Relaxed).saturating_sub(from)), mb(held), rss(), rss() - start);
        };
        let mut menu = Menu::default();
        let mut film = Film::new(size);
        film.settle(&menu);
        say("fechado, no começo", &film);
        menu.open = true;
        film.settle(&menu);
        let mut pages = 0;
        visit(&mut film, &mut menu, &mut pages, 0);
        film.settle(&menu);
        say(&format!("{pages} páginas abertas"), &film);
        for theme in 0..Choice::Theme.labels().len() {
            menu.choices[Choice::Theme as usize] = theme;
            film.settle(&menu);
        }
        menu.choices[Choice::Theme as usize] = 0;
        film.settle(&menu);
        say("e todos os temas", &film);
        menu.open = false;
        (0..60).for_each(|_| film.show(&menu, 1000));
        film.settle(&menu);
        say("fechado há um minuto", &film);
    }
}

/// Com tudo desligado, o motor não pede memória e quase não fala com o jogo.
#[test]
fn desligado_nao_pesa() {
    for in_car in [false, true] {
        let api = Quiet { in_car, count: Cell::new(0), by: RefCell::default(), detail: Cell::new(false) };
        let mut engine = Engine::new(std::env::temp_dir().join(format!("maresia-parado-{}", std::process::id())), Arc::new(Fly::default()));
        let mut menu = Menu::default();
        let mut go = |from: u32, to: u32| {
            for frame in from..to {
                let (t, c, q) = maresia::engine::take(&mut menu);
                assert!(engine.tick(&Game(&api), frame, 0.016, true, t, c, q).is_empty());
                engine.display(&mut menu);
            }
        };
        go(0, 200);
        api.count.set(0);
        let before = ASKED.get().0;
        go(200, 800);
        assert_eq!(ASKED.get().0 - before, 0);
        assert!(api.count.get() <= 600 * 4, "{} chamadas em 600 quadros", api.count.get());
    }
}

/// A textura das letras cresce e recomeça no caminho; o desenho tem que sair igual ao de quem abriu agora.
#[test]
fn a_textura_cheia_desenha_igual() {
    let calm = || {
        let mut m = Menu::default();
        m.open = true;
        m.choices[Choice::Motion as usize] = 1;
        m
    };
    let mut film = Film::new((1920, 1080));
    let mut menu = calm();
    let mut heights = Vec::new();
    film.settle(&menu);
    visit(&mut film, &mut menu, &mut 0, 0);
    heights.extend(film.screen.canvases.values().copied());
    assert!(heights.contains(&(1024 * 1024 * 4)), "nenhuma textura chegou ao fim: {heights:?}");
    let shot = |painter: &mut Painter, menu: &Menu| {
        let (mut canvas, t) = (pengvin_canvas::ModCanvas::default(), Instant::now() + Duration::from_secs(100_000));
        let mut last = None;
        for s in 0..400 {
            last = canvas.render((1920, 1080), |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, t + Duration::from_secs(s)));
            if s > 4 && !painter.busy() { break }
            std::thread::sleep(Duration::from_millis(5));
        }
        let f = last.unwrap();
        (f.origin, f.size, f.pixels)
    };
    // Do começo ao fim com o mesmo pincel, contra um novo de vez em quando.
    let (mut used, mut menu, mut canvas) = (Painter::default(), calm(), pengvin_canvas::ModCanvas::default());
    let mut now = Instant::now();
    menu.nav(Nav::Enter);
    std::thread::sleep(Duration::from_millis(300));
    for step in 0..24 {
        menu.nav(if step % 3 == 0 { Nav::NextTab } else { Nav::Down });
        let mut last = None;
        for i in 0.. {
            now += Duration::from_secs(1);
            last = canvas.render((1920, 1080), |o| used.paint(o, menu.view(), &menu.hud, menu.look(), Loose::default(), true, now));
            if i > 1 && !used.busy() { break }
            std::thread::sleep(Duration::from_millis(1));
        }
        if step % 8 == 7 {
            let f = last.unwrap();
            let fresh = shot(&mut Painter::default(), &menu);
            assert_eq!((f.origin, f.size), (fresh.0, fresh.1));
            // O lugar da letra na textura muda o último bit da conta: um degrau de cor em 255 não se vê.
            let near = |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1);
            let off: Vec<_> = f.pixels.iter().zip(&fresh.2).enumerate().filter(|(_, (a, b))| !near(a, b)).map(|(i, (a, b))| (i as u32 % f.size.0, i as u32 / f.size.0, *a, *b)).collect();
            assert!(off.is_empty(), "passo {step}, {}: {} pontos, {:?}", menu.view().unwrap().title, off.len(), &off[..off.len().min(5)]);
        }
    }
}
