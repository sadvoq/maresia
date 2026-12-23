//! O painel do Maresia: cabeçalho, categorias, lista, animações. As cores ficam em `temas`, as cenas em
//! `cena`, os ícones em `icones` e o que aparece fora do painel em `cartoes`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pengvin_mod::overlay::Overlay;
use pengvin_mod::vehicles::Vehicle;

use crate::cartoes::{self, PHOTO_W, Slide, WELCOME_H, WELCOME_W, key};
use crate::cena;
use crate::estudio;
use crate::fotos::Shelf;
use crate::icones::{Icon, Mood, RAIL};
use crate::menu::{Hud, Look, Menu, Row, Toast, VISIBLE, Value, View, WELCOME_TIME};
use crate::teclado;
use crate::temas::{THEMES, Theme, worn};
use crate::tinta::{Align, Face, Ink, Kit, Rgba, fade, mix, rgb};

const WHITE: Rgba = rgb(0xFFFFFF);
const BLACK: Rgba = rgb(0x000000);
/// Quadros por segundo da cena do topo: devagar o bastante para quase não custar.
const FILM: f32 = 24.0;
/// Sem ninguém mexer, a cena vai parando depois deste tempo, em segundos.
const AWAKE: f32 = 25.0;
/// Duração da troca de uma foto por outra, em segundos.
const FLIP: f32 = 0.16;

/// O que está se mexendo na tela. As medidas de linha são em linhas, não em pixels.
#[derive(Default)]
struct Motion {
    last: Option<Instant>,
    /// Alguma coisa ainda anda: o próximo quadro sai diferente.
    moving: bool,
    open: f32,
    /// O último quadro do menu, para ele sumir aos poucos ao fechar.
    view: Option<View>,
    /// O quadro de antes de rolar ou de trocar de página, que sai enquanto o novo entra.
    gone: Option<View>,
    /// Primeira linha à vista e as duas beiras do destaque: a da frente chega antes e ele estica.
    top: f32,
    lead: f32,
    trail: f32,
    tab: f32,
    /// Abertura do menu: o nome aparece da esquerda para a direita, com uma luz na ponta.
    intro: f32,
    /// Entrada da página: 0 acabou de abrir, 1 parada. O lado diz de onde ela vem.
    page: f32,
    side: f32,
    knobs: HashMap<&'static str, f32>,
    /// Largura da escolha aberta, para as setas não pularem.
    wide: f32,
    speed: f32,
    gauge: f32,
    /// Relógio da cena, em segundos, e há quanto tempo ninguém mexe.
    life: f32,
    idle: f32,
    air: cena::Air,
    bars: f32,
}

/// O que aparece fora do painel com o menu fechado.
#[derive(Default, PartialEq)]
pub struct Loose {
    pub toasts: Vec<Toast>,
    pub welcome: Option<f32>,
    pub lang: crate::idioma::Lang,
    pub getaway: Option<(crate::fuga::Card, f32)>,
}

impl Loose {
    pub fn of(menu: &Menu) -> Self {
        let mut toasts = menu.toasts();
        for t in &mut toasts {
            t.age = cartoes::settle(t.age, t.length);
        }
        let welcome = menu.welcome().map(|a| cartoes::settle(a * 0.5, WELCOME_TIME * 0.5) * 2.0);
        let getaway = menu.getaway().map(|(c, age)| (c, crate::cartao_fuga::settle(age, menu.look().calm)));
        Self { toasts, welcome, lang: menu.lang(), getaway }
    }
}

/// Tudo o que muda o desenho fora o que `Motion` acompanha. Igual ao quadro anterior, nada é refeito.
#[derive(PartialEq)]
struct Shown {
    size: (f32, f32),
    look: Look,
    hud: Hud,
    loose: Loose,
    pad: bool,
    film: u32,
    art: Option<[u32; 2]>,
    slide: Option<Slide>,
}

#[derive(Default)]
pub struct Painter {
    kit: Kit,
    motion: Motion,
    shown: Option<Shown>,
    /// Cena na tela: qual é, o fundo e a frente.
    art: Option<(Wanted, [u32; 2])>,
    /// Cena sendo pintada em outra thread, para o jogo não engasgar.
    painting: Option<(Wanted, JoinHandle<cena::Art>)>,
    /// Tamanho em que as letras e os ícones do menu já foram preparados.
    ready: f32,
    album: Album,
    /// Última vez que o menu esteve na tela, enquanto houver o que soltar.
    seen: Option<Instant>,
}

/// Fechado por este tempo, o menu solta o que só serve com ele aberto.
const REST: Duration = Duration::from_secs(60);

/// A foto do veículo escolhido.
#[derive(Default)]
struct Album {
    /// As tiradas aqui e as que vieram com o mod.
    folders: Vec<PathBuf>,
    /// As que já vêm no jogo.
    shelf: Arc<Shelf>,
    want: Option<(&'static Vehicle, Instant)>,
    /// Foto sendo aberta em outra thread.
    opening: Option<(&'static Vehicle, JoinHandle<Option<estudio::Frame>>)>,
    /// O último sem foto, para não procurar de novo a cada quadro.
    none: Option<&'static Vehicle>,
    shown: Option<Photo>,
    /// A foto anterior, até a nova cobrir.
    before: Option<Photo>,
}

#[derive(Clone, Copy)]
struct Photo {
    car: &'static Vehicle,
    canvas: u32,
    /// Altura dividida pela largura.
    ratio: f32,
    since: Instant,
}

/// Passando rápido pela lista, só abre a foto de quem fica escolhido um instante.
const LINGER: Duration = Duration::from_millis(70);

impl Album {
    fn turn(&mut self, o: &Overlay, car: Option<&'static Vehicle>, now: Instant) -> Option<Slide> {
        let same = |v: &'static Vehicle| car.is_some_and(|c| std::ptr::eq(c, v));
        if self.want.is_none_or(|w| !same(w.0)) {
            self.want = car.map(|c| (c, now));
        }
        if let Some((whose, job)) = self.opening.take_if(|j| j.1.is_finished()) {
            if let Some((w, h, px)) = job.join().ok().flatten() {
                if let Some(canvas) = o.canvas_create(w, h) {
                    o.canvas_update(canvas, &px, w * 4);
                    let new = Photo { car: whose, canvas, ratio: h as f32 / w as f32, since: now };
                    if let Some(old) = std::mem::replace(&mut self.before, self.shown.replace(new)) {
                        o.canvas_destroy(old.canvas);
                    }
                }
            } else {
                self.none = Some(whose);
            }
        }
        let Some((car, since)) = self.want else {
            // Saiu da lista: a próxima foto não vem por cima de uma velha.
            for old in [self.before.take(), self.shown.take()].into_iter().flatten() {
                o.canvas_destroy(old.canvas);
            }
            return None;
        };
        let missing = self.none.is_some_and(|n| std::ptr::eq(n, car));
        let here = self.shown.is_some_and(|p| std::ptr::eq(p.car, car));
        let settled = now.saturating_duration_since(since) >= LINGER;
        if !here && settled && self.opening.is_none() && !missing {
            let (shelf, files) = (Arc::clone(&self.shelf), self.folders.iter().map(|f| estudio::file(f, car)).collect::<Vec<_>>());
            let open = move || {
                let mut frame = shelf.picture(car).or_else(|| files.iter().find_map(|f| estudio::open(f)))?;
                estudio::round(&mut frame, CORNER / PHOTO_W);
                Some(frame)
            };
            self.opening = std::thread::Builder::new().name("maresia-foto".into()).spawn(open).ok().map(|j| (car, j));
        }
        // Enquanto a nova não abre, fica a anterior mais apagada, já com o nome certo.
        let p = self.shown.filter(|_| !missing || here)?;
        let show = (now.saturating_duration_since(p.since).as_secs_f32() / FLIP).min(1.0);
        if show >= 1.0 && let Some(old) = self.before.take() {
            o.canvas_destroy(old.canvas);
        }
        let before = self.before.map(|b| b.canvas);
        Some(Slide { car, canvas: p.canvas, ratio: p.ratio, before, show: if here { show } else { show * 0.45 } })
    }
}

/// Tema, largura e altura de uma cena.
type Wanted = (usize, u32, u32);

impl Drop for Painter {
    fn drop(&mut self) {
        // A thread roda código deste mod: ele não pode sair da memória antes dela.
        if let Some((_, job)) = self.painting.take() {
            let _ = job.join();
        }
        if let Some((_, job)) = self.album.opening.take() {
            let _ = job.join();
        }
    }
}

/// Medidas do painel na tela.
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u: f32,
}

const WIDTH: f32 = 560.0;
const HEAD: f32 = 138.0;
const CRUMB: f32 = 46.0;
const ROW: f32 = 43.0;
/// Respiro em cima e embaixo da lista.
const GAP: f32 = 6.0;
const HELP: f32 = 74.0;
const KEYS: f32 = 48.0;
const RAIL_W: f32 = 64.0;
const CORNER: f32 = 18.0;

impl Frame {
    fn new(o: &Overlay, look: Look) -> Self {
        let screen = o.height / 1080.0;
        let u = screen * [1.0, 1.18, 0.85][look.size];
        let w = (WIDTH * u).round();
        let h = ((HEAD + CRUMB + GAP * 2.0 + HELP + KEYS) * u).round() + (ROW * u).round() * VISIBLE as f32;
        let edge = (48.0 * screen).round();
        // Em telas baixas e largas o Grande encosta embaixo: sobe para caber.
        let y = edge.min(((o.height - h) * 0.5).floor()).max(0.0);
        Self { x: if look.right { o.width.round() - w - edge } else { edge }, y, w, h, u }
    }
}

impl Painter {
    /// As pastas onde procurar as fotos dos veículos, na ordem.
    pub fn with_photos(folders: impl Into<Vec<PathBuf>>, shelf: Arc<Shelf>) -> Self {
        let mut painter = Self::default();
        (painter.album.folders, painter.album.shelf) = (folders.into(), shelf);
        painter
    }

    /// Se a cena certa ainda está sendo pintada.
    pub fn busy(&self) -> bool {
        self.painting.is_some() || self.album.opening.is_some()
    }

    pub fn can_write(&self, text: &str) -> bool {
        text.chars().all(|c| self.kit.can_write(c))
    }

    /// Desenha um quadro. Parado, sai sempre igual, e o PengVIn nem repinta.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self, o: &Overlay, view: Option<View>, hud: &Hud, look: Look, loose: Loose, pad: bool, now: Instant,
    ) {
        if o.width < 480.0 || o.height < 360.0 {
            return;
        }
        let look = Look { theme: worn(look.theme, hud.hour), ..look };
        let f = Frame::new(o, look);
        // Pronta antes de abrir pela primeira vez, para não engasgar.
        let art = self.scene(o, look.theme, &f);
        let m = &mut self.motion;
        let dt = m.last.map_or(1.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(1.0);
        m.last = Some(now);
        m.moving = false;
        m.follow(view, if look.calm { 1.0 } else { dt }, f.u, &self.kit);
        m.drive(hud, dt);
        m.sense(hud, if look.calm { 1.0 } else { dt });
        Motion::ease(&mut m.moving, &mut m.bars, f32::from(u8::from(hud.bars)), if look.calm { 1.0 } else { dt }, 7.0, 0.01);
        m.breathe(dt, loose.welcome.is_some(), look.calm);
        if m.view.is_some() {
            self.seen = Some(now);
        } else if self.seen.is_some_and(|t| now.saturating_duration_since(t) >= REST) {
            self.seen = None;
            self.album.shelf.rest();
        }
        let slide = self.album.turn(o, m.view.as_ref().and_then(|v| v.car), now);
        let shown = Shown { size: (o.width, o.height), look, hud: *hud, loose, pad, film: (m.life * FILM) as u32, art, slide };
        if !m.moving && self.ready == f.u && self.shown.as_ref() == Some(&shown) {
            return self.kit.again(o);
        }
        let theme = &THEMES[look.theme];
        let screen = o.height / 1080.0;
        let (width, height) = (o.width, o.height);
        // Prepara letras e ícones ainda na tela de carregamento: abrir o menu depois é na hora.
        let cold = std::mem::replace(&mut self.ready, f.u) != f.u;
        let first = cold.then(Menu::default).and_then(|mut menu| {
            menu.open = true;
            menu.view()
        });
        let life = shown.film as f32 / FILM;
        self.kit.frame(o, |k| {
            if let Some(v) = &first {
                panel(k, v, m, theme, &f, None, look, life, pad);
                k.discard();
            }
            crate::cartao_fuga::bars(k, m.bars, width, height);
            cartoes::hud_info(k, hud, theme, screen, width, shown.loose.lang);
            let below = crate::mostrador::draw(k, hud, theme, screen, (width, height), shown.loose.lang, look.calm);
            if m.gauge > 0.0 {
                // Com o menu do mesmo lado, o velocímetro abre espaço.
                let aside = if look.right { (f.w + 24.0 * screen) * m.open } else { 0.0 };
                k.alpha = m.gauge;
                cartoes::gauge(k, m.speed, look.miles, hud, theme, screen, width - 44.0 * screen - aside, height - 44.0 * screen);
                k.alpha = 1.0;
            }
            if let Some(age) = shown.loose.welcome {
                greeting(k, age, theme, &f, art, life, (width, screen), shown.loose.lang);
            } else {
                let mut top = (68.0 + below) * screen;
                if let Some((card, age)) = &shown.loose.getaway {
                    top = crate::cartao_fuga::draw(k, card, *age, theme, screen, width, below, look.miles, shown.loose.lang);
                }
                cartoes::notices(k, &shown.loose.toasts, theme, screen, width, top);
            }
            if let Some(v) = &m.view {
                panel(k, v, m, theme, &f, art, look, life, pad);
                if let Some(p) = &slide {
                    let w = (PHOTO_W * f.u).round();
                    let x = if look.right { f.x - w - 18.0 * f.u } else { f.x + f.w + 18.0 * f.u }.round();
                    let y = (f.y + (HEAD + CRUMB) * f.u).round();
                    cartoes::photo(k, p, theme, x, y, f.u, CORNER * f.u, theme.cover(look.glass), v.lang);
                }
            }
        });
        self.shown = Some(shown);
    }

    /// A cena deste tema, ou a anterior enquanto a nova não fica pronta.
    fn scene(&mut self, o: &Overlay, theme: usize, f: &Frame) -> Option<[u32; 2]> {
        let want = (theme, f.w as u32, (HEAD * f.u).round() as u32);
        if let Some((what, job)) = self.painting.take_if(|p| p.1.is_finished())
            && let Ok(art) = job.join()
        {
            for old in self.art.take().into_iter().flat_map(|a| a.1) {
                o.canvas_destroy(old);
            }
            if let (Some(back), Some(front)) = (o.canvas_create(what.1, what.2), o.canvas_create(what.1, what.2)) {
                o.canvas_update(back, &art.back, what.1 * 4);
                o.canvas_update(front, &art.front, what.1 * 4);
                self.art = Some((what, [back, front]));
            }
        }
        if self.painting.is_none() && self.art.is_none_or(|a| a.0 != want) {
            let corner = (CORNER * f.u).round();
            let job = std::thread::Builder::new().name("maresia-cena".into()).spawn(move || {
                cena::paint(THEMES[theme].scene, want.1, want.2, corner, THEMES[theme].panel[0])
            });
            self.painting = job.ok().map(|j| (want, j));
        }
        self.art.map(|a| a.1)
    }
}

impl Motion {
    /// Anda até o alvo sem passar dele, e para de vez quando chega perto.
    fn ease(moving: &mut bool, v: &mut f32, to: f32, dt: f32, speed: f32, near: f32) {
        if *v == to {
            return;
        }
        *moving = true;
        *v += (to - *v) * (1.0 - (-dt * speed).exp());
        if (to - *v).abs() < near {
            *v = to;
        }
    }

    fn follow(&mut self, view: Option<View>, dt: f32, u: f32, kit: &Kit) {
        let moving = &mut self.moving;
        let Some(mut v) = view else {
            Self::ease(moving, &mut self.open, 0.0, dt, 20.0, 0.02);
            if self.open == 0.0 && self.view.is_some() {
                *moving = true;
                (self.view, self.gone) = (None, None);
            }
            return;
        };
        // Passado o brilho da escolha, o tempo dela não importa mais.
        if v.pressed >= FLASH {
            v.pressed = f32::MAX;
        }
        let (row, top, tab) = (v.selected as f32, v.top as f32, v.tab as f32 - v.rail as f32);
        let mut jump = false;
        match self.view.take() {
            Some(old) if old == v => {}
            Some(old) => {
                (*moving, self.idle) = (true, 0.0);
                if old.title != v.title {
                    let ahead = (v.depth, v.tab) > (old.depth, old.tab);
                    (self.page, self.side) = (0.0, if ahead { 1.0 } else { -1.0 });
                    jump = true;
                    self.gone = Some(old);
                } else if old.top != v.top {
                    self.gone = Some(old);
                }
            }
            None => {
                // Reaberto antes de sumir, continua de onde estava.
                if self.open == 0.0 {
                    (self.intro, self.page, self.side) = (0.0, 0.0, 1.0);
                }
                (*moving, self.idle, self.tab) = (true, 0.0, tab);
                jump = true;
            }
        }
        // Dar a volta na lista ou pular uma tela vai direto: atravessar tudo só distrai.
        if jump || (self.top - top).abs() > 3.0 {
            (self.top, self.lead, self.trail) = (top, row, row);
            if self.page == 1.0 || self.intro == 0.0 {
                self.gone = None;
            }
        }
        if (self.lead - row).abs() > 6.0 {
            (self.lead, self.trail) = (row, row);
        }
        if jump {
            self.knobs.clear();
            self.wide = 0.0;
        }
        let near = 0.4 / (ROW * u);
        Self::ease(moving, &mut self.open, 1.0, dt, 18.0, 0.01);
        Self::ease(moving, &mut self.top, top, dt, 24.0, near);
        Self::ease(moving, &mut self.lead, row, dt, 34.0, near);
        Self::ease(moving, &mut self.trail, row, dt, 21.0, near);
        Self::ease(moving, &mut self.tab, tab, dt, 22.0, near);
        Self::ease(moving, &mut self.intro, 1.0, dt, 5.5, 0.01);
        Self::ease(moving, &mut self.page, 1.0, dt, 11.0, 0.01);
        if self.page == 1.0 && self.top == top {
            self.gone = None;
        }
        for r in &v.rows {
            if let Value::Switch(on) = r.value {
                let to = f32::from(u8::from(on));
                Self::ease(moving, self.knobs.entry(r.label).or_insert(to), to, dt, 20.0, 0.02);
            }
        }
        if let Some(Value::Choice { label, of, .. }) = v.rows.get(v.selected - v.top).map(|r| r.value) {
            let (marks, step) = marks(of, u);
            let own = kit.width(Face::Semi, 16.0 * u, label, 0.0).min(190.0 * u);
            let to = own.max(if marks { step * of as f32 } else { 0.0 }).max(64.0 * u).round();
            if self.wide == 0.0 {
                self.wide = to;
            }
            Self::ease(moving, &mut self.wide, to, dt, 24.0, 0.6);
        } else {
            self.wide = 0.0;
        }
        self.view = Some(v);
    }

    fn drive(&mut self, hud: &Hud, dt: f32) {
        let on = hud.speed.is_some();
        Self::ease(&mut self.moving, &mut self.gauge, f32::from(u8::from(on)), dt, 9.0, 0.02);
        // Saindo do carro, o último número fica até o mostrador sumir.
        let to = hud.speed.map_or(self.speed, |v| v.abs() * 3.6);
        Self::ease(&mut self.moving, &mut self.speed, to, dt, 14.0, 0.05);
    }

    /// Chuva, polícia e hora entram e saem da cena aos poucos.
    fn sense(&mut self, hud: &Hud, dt: f32) {
        if self.view.is_none() {
            // Abre já no estado certo.
            self.air = air(hud);
            return;
        }
        let to = air(hud);
        let a = &mut self.air;
        for (v, to) in [(&mut a.rain, to.rain), (&mut a.chase, to.chase), (&mut a.night, to.night), (&mut a.dusk, to.dusk)] {
            Self::ease(&mut self.moving, v, to, dt, 4.0, 0.02);
        }
    }

    /// 1 com alguém mexendo; depois de um tempo parado, vai a 0.
    fn pace(&self) -> f32 {
        (1.0 - (self.idle - AWAKE) / 4.0).clamp(0.0, 1.0)
    }

    fn breathe(&mut self, dt: f32, greeting: bool, calm: bool) {
        self.idle += dt;
        let pace = self.pace();
        // No Windows o menu inteiro é pintado no processador: lá a cena fica parada.
        if !cfg!(windows) && !calm && (greeting || self.view.is_some()) {
            self.life = (self.life + dt * if greeting { 1.0 } else { pace }) % 3600.0;
        }
    }
}

/// O que o jogo pede à cena agora.
fn air(hud: &Hud) -> cena::Air {
    let (night, dusk) = match hud.hour {
        Some(0..=4 | 21..) => (1.0, 0.0),
        Some(5 | 6 | 18 | 19) => (0.0, 1.0),
        Some(20) => (0.6, 0.4),
        _ => (0.0, 0.0),
    };
    cena::Air { rain: hud.rain, chase: f32::from(u8::from(hud.chase)), night, dusk }
}

/// De quantos em quantos segundos a luz passa pela linha escolhida, e quanto ela demora.
const SWEEP: f32 = 7.0;
const SWEEP_TIME: f32 = 1.1;
/// Segundos do brilho na linha escolhida.
const FLASH: f32 = 0.28;

/// O topo: fundo, vida, frente e o nome.
#[allow(clippy::too_many_arguments)]
fn header(k: &mut Kit, theme: &Theme, x: f32, y: f32, w: f32, u: f32, art: Option<[u32; 2]>, life: f32, air: cena::Air, intro: f32) {
    let h = (HEAD * u).round();
    if let Some([back, front]) = art {
        k.art(back, x, y, w, h);
        cena::tone(k, theme.scene, x, y, w, h, CORNER * u, air);
        k.clip(x, y + 1.0, w, h - 1.0);
        cena::life(k, theme.scene, x, y, h / 128.0, life);
        cena::weather(k, theme.scene, x, y, h / 128.0, life, air);
        k.unclip();
        k.art(front, x, y, w, h);
        if theme.scene == cena::Scene::Christmas {
            cena::wreath(k, x, y, w, u, life);
        }
    }
    // O nome, inclinado, com sombra.
    let (nx, ny, npx) = (x + 26.0 * u, y + 57.0 * u, 47.0 * u);
    let wide = 270.0 * u;
    if intro < 1.0 {
        k.clip(x, y, wide * intro, h);
    }
    for (d, a) in [(5.0, 0.10), (3.0, 0.18), (1.5, 0.28)] {
        k.styled(Face::Bold, npx, nx + 1.0 * u, ny + d * u, "MARESIA", fade(BLACK, a).into(), Align::Left, -0.4 * u, 0.2);
    }
    let shine = Ink::Down(WHITE, mix(WHITE, theme.accent[1], 0.42));
    k.styled(Face::Bold, npx, nx, ny, "MARESIA", shine, Align::Left, -0.4 * u, 0.2);
    if intro < 1.0 {
        k.unclip();
        let (at, left) = (x + wide * intro, (intro * std::f32::consts::PI).sin().sqrt());
        k.glow(at, ny, 46.0 * u, 40.0 * u, fade(theme.accent[1], 0.55 * left));
        k.glow(at, ny, 5.0 * u, 34.0 * u, fade(WHITE, 0.9 * left));
    }
}

/// O cartão da primeira vez, no alto da tela, com a mesma cena do menu.
#[allow(clippy::too_many_arguments)]
fn greeting(k: &mut Kit, age: f32, theme: &Theme, f: &Frame, art: Option<[u32; 2]>, life: f32, screen: (f32, f32), lang: crate::idioma::Lang) {
    let u = f.u;
    let show = cartoes::welcome_show(age);
    let (w, h) = ((WELCOME_W * u).round(), (WELCOME_H * u).round());
    let (x, y) = (((screen.0 - w) * 0.5).round(), (64.0 * screen.1 - (1.0 - show) * 22.0 * u).round());
    let corner = CORNER * u;
    k.alpha = show;
    k.blur(x, y + 10.0 * u, w, h, corner, 34.0 * u, fade(BLACK, 0.55));
    k.rect(x, y, w, h, corner, Ink::Down(theme.panel[0], theme.panel[1]));
    header(k, theme, x, y, w, u, art, life, cena::Air::default(), 1.0);
    cartoes::welcome(k, theme, x, y, u, HEAD * u, lang);
    k.ring(x, y, w, h, corner, u.max(1.0), Ink::Down(theme.veil(0.26), theme.veil(0.08)));
    k.alpha = 1.0;
}

#[allow(clippy::too_many_arguments)]
fn panel(k: &mut Kit, v: &View, m: &Motion, theme: &Theme, f: &Frame, art: Option<[u32; 2]>, look: Look, life: f32, pad: bool) {
    let Frame { x, y, w, h, u } = *f;
    let row = (ROW * u).round();
    let [accent, accent2] = theme.accent;
    k.alpha = m.open;
    k.shift = ((m.open - 1.0) * 28.0 * u).round() * if look.right { -1.0 } else { 1.0 };

    // Fundo: sombra, painel e um fio de luz em cima.
    let corner = CORNER * u;
    let cover = theme.cover(look.glass);
    k.blur(x, y + 10.0 * u, w, h, corner, 34.0 * u, fade(BLACK, 0.55));
    let [top, bottom] = theme.panel.map(|c| fade(c, cover));
    k.rect(x, y, w, h, corner, Ink::Down(top, bottom));
    if theme.scene == cena::Scene::Christmas {
        cena::flurry(k, x, y + HEAD * u, w, h - (HEAD + 8.0) * u, u, life);
    }
    header(k, theme, x, y, w, u, art, life, m.air, m.intro);

    // Caminho e posição.
    let cy = y + (HEAD + CRUMB * 0.5 - 2.0) * u;
    let mut cx = x + 26.0 * u;
    let (small, body) = (14.5 * u, 18.0 * u);
    let count = format!("{} / {}", (v.selected + 1).min(v.total), v.total);
    let end = x + w - 26.0 * u - k.width(Face::Semi, 13.0 * u, &count, 0.0);
    k.text(Face::Semi, 13.0 * u, end, cy, &count, theme.muted, Align::Left);
    let crumbs: Vec<&str> = v.title.split(" > ").collect();
    let last = crumbs.last().copied().unwrap_or("");
    let own = k.width(Face::Bold, body, last, 0.0);
    // Sem lugar para o caminho todo, os primeiros saem.
    let mut parents = &crumbs[..crumbs.len().saturating_sub(1)];
    let long = |k: &Kit, p: &[&str]| p.iter().map(|c| k.width(Face::Medium, small, c, 0.0) + 24.0 * u).sum::<f32>();
    while !parents.is_empty() && long(k, parents) + own > end - cx - 14.0 * u {
        parents = &parents[1..];
    }
    for c in parents {
        cx += k.text(Face::Medium, small, cx, cy, c, theme.muted, Align::Left) + 12.0 * u;
        k.icon(Icon::Right, cx, cy, 13.0 * u, 2.6, fade(theme.muted, 0.7));
        cx += 12.0 * u;
    }
    let title = k.fit(Face::Bold, body, last, end - cx - 14.0 * u);
    k.text(Face::Bold, body, cx, cy, &title, theme.text, Align::Left);

    // Lista, com a coluna das categorias sempre à vista.
    let edge = (y + (HEAD + CRUMB) * u).round();
    let gap = (GAP * u).round();
    let list = edge + gap;
    let tall = row * VISIBLE as f32;
    let rail = (RAIL_W * u).round();
    k.rect(x, edge, rail, tall + gap * 2.0, 0.0, fade(mix(BLACK, theme.veil, if theme.veil[0] < 0.5 { 1.0 } else { 0.0 }), if theme.veil[0] < 0.5 { 0.05 } else { 0.20 }));
    k.rect(x, edge, w, 1.0, 0.0, theme.veil(0.07));

    let (left, right) = (x + if v.root { 10.0 } else { RAIL_W + 8.0 } * u, x + w - 14.0 * u);
    k.clip(x, edge + 1.0, w, tall + gap * 2.0 - 1.0);
    if !v.root {
        // Página curta: o ícone da categoria enche o espaço vazio.
        let own = RAIL.get(v.tab).copied().unwrap_or(Icon::Dot);
        if v.rows.len() + 4 <= VISIBLE {
            k.icon(own, x + w - 100.0 * u, list + tall - 92.0 * u, 168.0 * u, 1.3, fade(theme.tint, 0.06 * m.page));
        }
        let ty = list + row * m.tab;
        k.rect(x + 11.0 * u, ty + 2.0 * u, 42.0 * u, row - 4.0 * u, 11.0 * u, fade(theme.tint, 0.17));
        k.rect(x + 3.0 * u, ty + 9.0 * u, 4.0 * u, row - 18.0 * u, 2.0 * u, Ink::Down(accent, accent2));
        for (i, &icon) in RAIL.iter().enumerate().skip(v.rail).take(VISIBLE) {
            let c = if i == v.tab { theme.tint } else { fade(theme.muted, 0.55) };
            k.icon(icon, x + 32.0 * u, list + row * ((i - v.rail) as f32 + 0.5), 22.0 * u, 2.0, c);
        }
    }
    // A linha escolhida, com brilho em volta.
    let typing = v.selected.checked_sub(v.top).and_then(|i| v.rows.get(i)).is_some_and(|r| r.keys.is_some());
    if v.total > 0 && !typing {
        let from = (list + (m.lead.min(m.trail) - m.top) * row + 2.0 * u).round();
        let to = (list + (m.lead.max(m.trail) - m.top + 1.0) * row - 2.0 * u).round();
        let (rw, rh, r) = (right - left, to - from, 11.0 * u);
        k.blur(left, from, rw, rh, r, 13.0 * u, Ink::Across(fade(accent, 0.42), fade(accent2, 0.42)));
        k.rect(left, from, rw, rh, r, Ink::Across(accent, accent2));
        k.rect(left, from, rw, rh, r, Ink::Down(fade(WHITE, 0.20), fade(WHITE, 0.0)));
        // De tempos em tempos uma luz atravessa a linha. Vai no compasso da cena e para junto com ela.
        let sweep = (life / SWEEP).fract() * SWEEP / SWEEP_TIME;
        if sweep > 0.0 && sweep < 1.0 {
            let (half, at) = (46.0 * u, sweep * sweep * (3.0 - 2.0 * sweep));
            let mid = left + r + half + (rw - 2.0 * (r + half)) * at;
            let c = fade(WHITE, 0.30 * (sweep * std::f32::consts::PI).sin() * m.pace());
            k.rect(mid - half, from, half, rh, 0.0, Ink::Across(fade(c, 0.0), c));
            k.rect(mid, from, half, rh, 0.0, Ink::Across(c, fade(c, 0.0)));
        }
        if v.pressed < FLASH {
            k.rect(left, from, rw, rh, r, fade(WHITE, 0.55 * (1.0 - v.pressed / FLASH)));
        }
    }

    let whole = k.alpha;
    let changing = m.gone.as_ref().is_some_and(|g| g.title != v.title);
    if let Some(g) = &m.gone {
        // Rolando, só o que saiu da vista; trocando de página, tudo, para o lado de onde veio.
        k.alpha = whole * if changing { (1.0 - m.page * 2.2).max(0.0) } else { 1.0 };
        let slide = if changing { -m.page * 40.0 * u * m.side } else { 0.0 };
        if k.alpha > 0.0 {
            let from = if changing { g.top as f32 } else { m.top };
            let inside = v.top..v.top + v.rows.len();
            let rows = g.rows.iter().enumerate().map(|(i, r)| (g.top + i, r));
            for (i, r) in rows.filter(|(i, _)| changing || !inside.contains(i)) {
                let mid = list + row * (i as f32 - from + 0.5);
                if r.keys.is_some() {
                    continue;
                }
                line(k, r, m, g, theme, x, right - 16.0 * u, mid, slide.round(), u, 0.0, false, pad);
            }
        }
    }
    for (i, r) in v.rows.iter().enumerate() {
        // Cada linha entra um tico depois da de cima.
        let step = if m.page < 1.0 { (m.page * 1.35 - i as f32 * 0.029).clamp(0.0, 1.0) } else { 1.0 };
        k.alpha = whole * step;
        let slide = (1.0 - step) * 30.0 * u * m.side;
        let mid = list + row * ((v.top + i) as f32 - m.top + 0.5);
        let at = v.top + i;
        if let Some(keys) = &r.keys {
            teclado::draw(k, keys, theme, [left, right - 8.0 * u, mid, row], u, v.lang);
            continue;
        }
        line(k, r, m, v, theme, x, right - 16.0 * u, mid, slide.round(), u, lit(m, at), at == v.selected, pad);
    }
    k.alpha = whole;
    k.unclip();

    if v.total > VISIBLE {
        let size = (tall * VISIBLE as f32 / v.total as f32).max(36.0 * u);
        let at = m.top / (v.total - VISIBLE) as f32;
        k.rect(x + w - 7.0 * u, list + 3.0 * u + (tall - 6.0 * u - size) * at, 3.0 * u, size, 1.5 * u, theme.veil(0.30));
    }

    // Explicação, ou o último aviso.
    let hy = list + tall + gap;
    k.rect(x, hy, w, 1.0, 0.0, theme.veil(0.07));
    let mid = hy + HELP * 0.5 * u;
    let (icon, hue, text, ink) = match &v.status {
        Some(s) => {
            let c = if v.mood.1 == Mood::Trouble { theme.trouble } else { theme.tint };
            k.rect(x + 12.0 * u, hy + 9.0 * u, w - 24.0 * u, HELP * u - 18.0 * u, 12.0 * u, fade(c, 0.15));
            (v.mood.0, c, s.as_str(), theme.text)
        }
        None => (Icon::Info, theme.tint, v.help, mix(theme.muted, theme.text, 0.45)),
    };
    if !text.is_empty() {
        k.icon(icon, x + 36.0 * u, mid, 22.0 * u, 2.0, hue);
        let lines = k.wrap(Face::Medium, 15.5 * u, text, w - 88.0 * u);
        let from = mid - (lines.len() - 1) as f32 * 10.5 * u;
        for (i, l) in lines.iter().enumerate() {
            k.text(Face::Medium, 15.5 * u, x + 62.0 * u, from + i as f32 * 21.0 * u, l, ink, Align::Left);
        }
    }
    hints(k, v, theme, f, hy + HELP * u, pad);
    // Contorno por último, por cima da cena.
    k.ring(x, y, w, h, corner, u.max(1.0), Ink::Down(theme.veil(0.26), theme.veil(0.07)));
}

/// Os botões que valem para a linha escolhida. O que não couber fica de fora.
fn hints(k: &mut Kit, v: &View, theme: &Theme, f: &Frame, ky: f32, pad: bool) {
    let Frame { x, w, u, .. } = *f;
    k.rect(x + 20.0 * u, ky, w - 40.0 * u, 1.0, 0.0, theme.veil(0.07));
    let mid = ky + KEYS * 0.5 * u;
    let value = v.selected.checked_sub(v.top).and_then(|i| v.rows.get(i)).map(|r| r.value);
    let (enter, sides) = match value {
        Some(Value::Link(_)) => ("Abrir", None),
        Some(Value::Switch(on)) => (if on { "Desligar" } else { "Ligar" }, None),
        Some(Value::Choice { .. }) => ("Escolher", Some("Mudar")),
        _ => ("Escolher", None),
    };
    let sides = sides.or((v.total > VISIBLE && !matches!(value, Some(Value::Switch(_)))).then_some("Pular"));
    let back = if v.root { "Fechar" } else { "Voltar" };
    let [extra, star] = if pad && !crate::pessoal::xy() { [""; 2] } else { v.hints };
    let some = |s: &'static str| (!s.is_empty()).then_some(s);
    let names: [&[&str]; 6] = if pad {
        [&["A"], &["B"], &["X"], &["Y"], &["+"], &["LB", "RB"]]
    } else {
        [&["Enter"], &["Bksp"], &["Del"], &["Home"], &["<", ">"], &["PgUp", "PgDn"]]
    };
    let mut kx = x + 24.0 * u;
    let px = 14.0 * u;
    for (keys, label) in names.into_iter().zip([Some(enter), Some(back), some(extra), some(star), sides, Some("Categoria")]) {
        let Some(label) = label.map(|l| v.lang.text(l)) else { continue };
        let wide = keys.iter().map(|n| k.width(Face::Bold, 11.5 * u, n, 0.0).max(8.0 * u) + 19.0 * u).sum::<f32>();
        if kx + wide + 6.0 * u + k.width(Face::Medium, px, label, 0.0) > x + w - 16.0 * u {
            break;
        }
        for name in keys {
            kx += button(k, name, kx, mid, u, theme) + 5.0 * u;
        }
        kx += 3.0 * u + k.text(Face::Medium, px, kx + 3.0 * u, mid, label, theme.muted, Align::Left) + 17.0 * u;
    }
}

/// Quanto a linha `i` está coberta pelo destaque, que desliza.
fn lit(m: &Motion, i: usize) -> f32 {
    (1.0 - (m.lead - i as f32).abs() * 1.6).clamp(0.0, 1.0)
}

/// Uma linha da lista. `x` é a beira do painel.
#[allow(clippy::too_many_arguments)]
fn line(k: &mut Kit, r: &Row, m: &Motion, v: &View, theme: &Theme, x: f32, right: f32, mid: f32, slide: f32, u: f32, lit: f32, chosen: bool, pad: bool) {
    let ink = mix(theme.text, theme.on, lit);
    let soft = mix(theme.muted, theme.on, lit);
    let px = 17.5 * u;
    let mut left = x + if v.root { RAIL_W + 12.0 } else { RAIL_W + 24.0 } * u + slide + (4.0 * u * lit).round();
    let right = right + slide;
    // Na página principal o ícone fica na coluna das categorias; nas outras, junto do nome.
    let icon = r.icon.filter(|_| r.swatch.is_none());
    if v.root {
        k.icon(icon.unwrap_or(Icon::Dot), x + 32.0 * u, mid, 22.0 * u, 2.0, soft);
    } else if let Some(icon) = icon {
        k.icon(icon, left + 10.0 * u, mid, 20.0 * u, 1.9, mix(fade(theme.tint, 0.85), theme.on, lit));
    }
    if let Some([r, g, b]) = r.swatch {
        k.dot(left + 10.0 * u, mid, 11.5 * u, mix(theme.veil(0.55), fade(WHITE, 0.95), lit));
        k.dot(left + 10.0 * u, mid, 9.5 * u, rgb(u32::from_be_bytes([0, r, g, b])));
    }
    // Um ícone na página basta para todas as linhas começarem na mesma coluna.
    if !v.root && v.rows.iter().any(|r| r.icon.is_some() || r.swatch.is_some()) {
        left += 34.0 * u;
    }
    // O valor nunca toma mais da metade da linha.
    let most = (right - left) * 0.5;
    let used = match r.value {
        Value::None if chosen => {
            if pad {
                k.dot(right - 11.0 * u, mid, 11.0 * u, fade(theme.on, lit));
                k.text(Face::Bold, 13.0 * u, right - 11.0 * u, mid, "A", fade(WHITE, lit), Align::Centre);
            } else {
                k.icon(Icon::Enter, right - 9.0 * u, mid, 19.0 * u, 2.2, fade(theme.on, lit));
            }
            24.0 * u
        }
        Value::None => 0.0,
        Value::Record(what, best) => {
            let text = best.map_or("-".to_owned(), |v| what.show(v));
            let c = mix(if best.is_some() { theme.tint } else { theme.muted }, theme.on, lit);
            k.text(Face::Semi, 16.0 * u, right, mid, &text, c, Align::Right);
            k.width(Face::Semi, 16.0 * u, &text, 0.0)
        }
        Value::Note(text) => {
            let text = k.fit(Face::Semi, 14.5 * u, text, most);
            k.text(Face::Semi, 14.5 * u, right, mid, &text, soft, Align::Right);
            k.width(Face::Semi, 14.5 * u, &text, 0.0)
        }
        Value::Link(active) => {
            k.icon(Icon::Right, right - 6.0 * u, mid, 17.0 * u, 2.4, fade(soft, 0.6 + 0.4 * lit));
            if active > 0 {
                let text = active.to_string();
                let w = (k.width(Face::Bold, 13.0 * u, &text, 0.0) + 16.0 * u).max(24.0 * u);
                let bx = right - 22.0 * u - w;
                k.rect(bx, mid - 12.0 * u, w, 24.0 * u, 12.0 * u, mix(fade(theme.tint, 0.22), theme.on, lit));
                k.text(Face::Bold, 13.0 * u, bx + w * 0.5, mid, &text, mix(theme.tint, WHITE, lit), Align::Centre);
                26.0 * u + w
            } else {
                20.0 * u
            }
        }
        Value::Switch(on) => {
            let t = m.knobs.get(r.label).copied().unwrap_or(f32::from(u8::from(on)));
            switch(k, t, right, mid, u, lit, theme)
        }
        Value::Choice { label, changed, at, of } => {
            let c = mix(if changed { theme.tint } else { theme.muted }, theme.on, lit);
            let px = 16.0 * u;
            let label = k.fit(Face::Semi, px, label, most);
            let w = k.width(Face::Semi, px, &label, 0.0);
            if chosen {
                stepper(k, &label, m.wide.max(w), at, of, right, mid, u, lit, theme)
            } else {
                k.text(Face::Semi, px, right, mid, &label, c, Align::Right);
                w
            }
        }
    };
    let face = if chosen { Face::Semi } else { Face::Medium };
    let heart = if r.favorite { 24.0 * u } else { 0.0 };
    let label = k.fit(face, px, r.label, right - left - used - heart - 14.0 * u);
    let wide = k.text(face, px, left, mid, &label, ink, Align::Left);
    if r.favorite {
        k.icon(Icon::Heart, left + wide + 15.0 * u, mid, 15.0 * u, 2.6, mix(theme.tint, theme.on, lit));
    }
}

/// Interruptor: desligado é só o contorno; ligado enche de cor e a bola ganha um visto.
fn switch(k: &mut Kit, t: f32, right: f32, mid: f32, u: f32, lit: f32, theme: &Theme) -> f32 {
    let (w, h) = ((46.0 * u).round(), (26.0 * u).round());
    let (x, y) = (right - w, (mid - h * 0.5).round());
    k.rect(x, y, w, h, h * 0.5, mix(theme.veil(0.07), fade(theme.on, 0.14), lit));
    k.ring(x, y, w, h, h * 0.5, (1.5 * u).max(1.0), mix(theme.veil(0.26), fade(theme.on, 0.55), lit));
    if t > 0.0 {
        let [a, b] = theme.accent.map(|c| fade(mix(c, theme.on, lit), t));
        k.rect(x, y, w, h, h * 0.5, Ink::Across(a, b));
    }
    let (cx, r) = (x + h * 0.5 + (w - h) * t, h * 0.5 - (6.0 - 3.0 * t) * u);
    let off = mix(mix(theme.muted, theme.panel[0], 0.1), theme.on, lit);
    // No meio do caminho a bola estica, como uma gota.
    let long = 14.0 * u * t * (1.0 - t);
    let ink = mix(off, WHITE, t);
    k.bead(cx, mid + 1.0, r, fade(BLACK, 0.22 * t));
    if long > 0.5 {
        k.bead(cx - long, mid, r, ink);
        k.rect(cx - long, mid - r, long * 2.0, r * 2.0, 0.0, ink);
        k.bead(cx + long, mid, r, ink);
    } else {
        k.bead(cx, mid, r, ink);
    }
    k.icon(Icon::Check, cx, mid, 13.0 * u, 3.6, fade(mix(theme.accent[0], theme.on, 0.55), t * t));
    w
}

/// Se a escolha mostra uma marca para cada opção, e a distância entre elas.
fn marks(of: usize, u: f32) -> (bool, f32) {
    ((2..=12).contains(&of), if of > 8 { 9.0 } else { 12.0 } * u)
}

/// A escolha aberta: caixa com setas dos lados e uma marca para cada opção.
#[allow(clippy::too_many_arguments)]
fn stepper(k: &mut Kit, label: &str, wide: f32, at: usize, of: usize, right: f32, mid: f32, u: f32, lit: f32, theme: &Theme) -> f32 {
    let (marks, step) = marks(of, u);
    let w = wide.round();
    let bw = w + 52.0 * u;
    let x = right - bw + 6.0 * u;
    k.rect(x, mid - 16.0 * u, bw, 32.0 * u, 9.0 * u, fade(theme.on, 0.13 * lit));
    let c = fade(theme.on, lit);
    k.icon(Icon::Left, x + 13.0 * u, mid, 15.0 * u, 3.0, c);
    k.icon(Icon::Right, x + bw - 13.0 * u, mid, 15.0 * u, 3.0, c);
    let centre = x + bw * 0.5;
    k.text(Face::Semi, 16.0 * u, centre, mid - if marks { 3.5 * u } else { 0.0 }, label, c, Align::Centre);
    if marks {
        for i in 0..of {
            let mx = centre + (i as f32 - of as f32 * 0.5) * step + 1.5 * u;
            k.rect(mx, mid + 9.0 * u, step - 3.0 * u, (2.6 * u).max(2.0), 1.0 * u, fade(c, if i == at { 1.0 } else { 0.26 }));
        }
    }
    bw
}

/// Botão do controle ou tecla. Devolve a largura.
fn button(k: &mut Kit, name: &str, x: f32, mid: f32, u: f32, theme: &Theme) -> f32 {
    let colour = match name {
        "A" => rgb(0x5FC85A),
        "B" => rgb(0xEF5350),
        "X" => rgb(0x4F9DF7),
        "Y" => rgb(0xF5C542),
        "+" => {
            k.icon(Icon::Pad, x + 10.0 * u, mid, 22.0 * u, 2.0, mix(theme.muted, theme.text, 0.7));
            return 21.0 * u;
        }
        "<" | ">" => {
            k.rect(x, mid - 10.0 * u, 22.0 * u, 20.0 * u, 6.0 * u, theme.veil(0.13));
            let icon = if name == "<" { Icon::Left } else { Icon::Right };
            k.icon(icon, x + 11.0 * u, mid, 13.0 * u, 3.0, mix(theme.muted, theme.text, 0.7));
            return 22.0 * u;
        }
        _ => return key(k, name, x, mid, u, theme),
    };
    k.dot(x + 11.0 * u, mid, 11.0 * u, colour);
    k.text(Face::Bold, 13.0 * u, x + 11.0 * u, mid, name, rgb(0x0B1210), Align::Centre);
    22.0 * u
}
